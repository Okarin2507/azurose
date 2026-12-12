//! Pictures for listening-history items (Stats tab, recaps).
//!
//! A listen linked to a library track uses that album's cover; an artist uses the Artists-tab
//! picture cache (`artist_art.rs`, which also looks up artists outside the library). Tracks and
//! albums that only exist in imported history get covers looked up online, like [`ArtistArt`]
//! but simpler:
//!
//! 1. [`App::ensure_listen_art`] picks the items of a summary without a library match and
//!    checks `~/.azurose/listen-art/<id>.jpg` off the UI thread
//!    ([`azurose_core::listen_art_cache`]; the id is album-level when the listen has an album).
//! 2. Those without a cover, and without a recent miss, go into a shared queue.
//! 3. [`WORKERS`] background streams resolve each one with the album-artwork providers enabled
//!    in Settings (`OnlineArtworkResolver::resolve`), download and downscale it, and report back.
//!
//! No enabled provider means nothing is fetched. Network errors are not recorded as misses (the
//! item waits until the providers change); three in a row stop the queue.
//!
//! [`ArtistArt`]: crate::media::artist_art::ArtistArt

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use azurose_core::listen_art_cache::{
    ListenArtMisses, listen_art_id, resolve_listen_art_path, save_listen_art,
};
use azurose_core::listens::RecapSummary;
use azurose_linux::artwork_lookup::{
    ArtworkProviders, ArtworkQuery, ArtworkResolver, LookupOutcome, is_generic_album, now_unix_u64,
    shared_resolver,
};
use iced::Task;
use iced::widget::image::Handle;

use crate::{App, Message};

const WORKERS: usize = 2;
const MAX_ERRORS_IN_A_ROW: usize = 3;
/// Top tracks / albums of a summary that get a lookup.
const TOP_ITEMS: usize = 15;
/// Top artists of a summary that get a picture lookup.
const TOP_ARTISTS: usize = 12;

/// One cover to look up: its id and the metadata to search with.
#[derive(Debug, Clone)]
pub struct Job {
    id: String,
    artist: String,
    album: String,
    title: String,
}

#[derive(Debug, Clone)]
pub enum ListenArtEvent {
    /// A disk check finished: covers found, items without one, and `misses.json` if read.
    Checked {
        found: Vec<(String, PathBuf)>,
        missing: Vec<Job>,
        misses: Option<ListenArtMisses>,
    },
    Fetched(Job, Fetched),
    WorkerDone {
        gave_up: bool,
    },
    MissesSaved,
    Idle,
}

#[derive(Debug, Clone)]
pub enum Fetched {
    Saved(PathBuf),
    /// No cover, or one that could not be decoded: recorded in `misses.json`.
    Missed,
    /// A network or disk error: asked again once the providers change.
    Failed,
    /// Every provider is off: the worker stops at once.
    Off,
}

#[derive(Default)]
pub struct ListenArt {
    handles: HashMap<String, Handle>,
    /// Ids checked or queued this session.
    seen: HashSet<String>,
    /// Ids in `seen` whose lookup failed or was skipped, asked again when the providers change.
    retry: Vec<Job>,
    misses: Option<ListenArtMisses>,
    misses_dirty: bool,
    saving: bool,
    queue: Arc<Mutex<VecDeque<Job>>>,
    workers: usize,
    /// The providers last seen, to tell when they change.
    providers: Option<ArtworkProviders>,
}

impl ListenArt {
    fn lock_queue(&self) -> std::sync::MutexGuard<'_, VecDeque<Job>> {
        self.queue.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// A lookup job for an item, or `None` when it has no usable metadata.
fn job_for(artist: &str, album: &str, title: &str) -> Option<Job> {
    let album = if is_generic_album(album) { "" } else { album };
    let id = listen_art_id(artist, album, title)?;
    // The resolver needs a usable query (non-generic artist, album or title).
    ArtworkQuery::from_metadata(artist, album, title)?;
    Some(Job {
        id,
        artist: artist.to_owned(),
        album: album.to_owned(),
        title: title.to_owned(),
    })
}

impl App {
    /// Cover for a track or album from the history: the library cover when `id` is a library
    /// track, else an online-fetched one; `None` → the caller draws its placeholder.
    pub(crate) fn listen_cover(
        &self,
        id: Option<&str>,
        artist: &str,
        album: &str,
        title: &str,
    ) -> Option<Handle> {
        // Library track: its album's cover from the shared cover cache (the library snapshot
        // already holds a lazy slot for every album thumbnail, so no `ensure_thumb` is needed).
        if let Some(track) = id.and_then(|id| self.lookup_track(id))
            && let Some(h) = self.covers.get_first(&[
                track.cover_thumb_path.as_deref(),
                track.cover_full_path.as_deref(),
            ])
        {
            return Some(h.clone());
        }
        let album = if is_generic_album(album) { "" } else { album };
        let key = listen_art_id(artist, album, title)?;
        self.listen_art.handles.get(&key).cloned()
    }

    /// Artist picture by display name; `None` → the generic artist placeholder.
    pub(crate) fn listen_artist_picture(&self, name: &str) -> Option<Handle> {
        self.artist_art
            .handle(&crate::playback::library_view::artist_key(name))
            .cloned()
    }

    /// Queue picture lookups for the items a summary shows (top lists, first listen, monthly
    /// tops) that have no library cover/picture.
    pub(crate) fn ensure_listen_art(&mut self, summary: &RecapSummary) -> Task<Message> {
        let mut artists: Vec<String> = summary
            .top_artists
            .iter()
            .take(TOP_ARTISTS)
            .map(|a| a.name.clone())
            .collect();
        let mut candidates: Vec<(Option<&str>, &str, &str, &str)> = Vec::new();
        for t in summary.top_tracks.iter().take(TOP_ITEMS) {
            candidates.push((t.id.as_deref(), &t.artist, &t.album, &t.title));
        }
        for a in summary.top_albums.iter().take(TOP_ITEMS) {
            candidates.push((a.id.as_deref(), &a.artist, &a.title, ""));
        }
        let extra = summary
            .first_listen
            .iter()
            .chain(summary.monthly_top.iter().map(|(_, t)| t));
        for t in extra {
            artists.push(t.artist.clone());
            candidates.push((t.id.as_deref(), &t.artist, &t.album, &t.title));
        }

        let providers = ArtworkProviders::from_settings(&self.settings);
        let changed = self.listen_art.providers.as_ref() != Some(&providers);
        let mut jobs: Vec<Job> = Vec::new();
        if changed {
            self.listen_art.providers = Some(providers);
            // A provider may have been added: failed items and recorded misses get another try.
            // Retry jobs stay in `seen`, so the candidates loop below cannot queue them again.
            for job in std::mem::take(&mut self.listen_art.retry) {
                if !jobs.iter().any(|j| j.id == job.id) {
                    jobs.push(job);
                }
            }
            if let Some(old) = self.listen_art.misses.take() {
                // Cleared misses become eligible again.
                for id in old.misses.keys() {
                    self.listen_art.seen.remove(id);
                }
                self.listen_art.misses = Some(ListenArtMisses::default());
                self.listen_art.misses_dirty = true;
            }
        }
        for (id, artist, album, title) in candidates {
            if id.is_some_and(|id| self.lookup_track(id).is_some()) {
                continue;
            }
            let Some(job) = job_for(artist, album, title) else {
                continue;
            };
            if !self.listen_art.handles.contains_key(&job.id)
                && self.listen_art.seen.insert(job.id.clone())
            {
                jobs.push(job);
            }
        }
        let artist_task = self.queue_artist_names(&artists);
        if jobs.is_empty() {
            return artist_task;
        }
        let read_misses = self.listen_art.misses.is_none();
        let check = Task::perform(
            async move {
                tokio::task::spawn_blocking(move || check_on_disk(jobs, read_misses))
                    .await
                    .ok()
            },
            |ev| Message::ListenArt(ev.unwrap_or(ListenArtEvent::Idle)),
        );
        Task::batch([artist_task, check])
    }

    pub(crate) fn handle_listen_art(&mut self, ev: ListenArtEvent) -> Task<Message> {
        match ev {
            ListenArtEvent::Idle => Task::none(),
            ListenArtEvent::Checked {
                found,
                missing,
                misses,
            } => {
                if let Some(m) = misses
                    && self.listen_art.misses.is_none()
                {
                    self.listen_art.misses = Some(m);
                }
                for (id, path) in found {
                    self.listen_art.handles.insert(id, Handle::from_path(path));
                }
                if !ArtworkProviders::from_settings(&self.settings).any_enabled() {
                    self.listen_art.retry.extend(missing);
                    return Task::none();
                }
                let now = now_unix_u64();
                let misses = self.listen_art.misses.as_ref();
                let fetch: Vec<Job> = missing
                    .into_iter()
                    .filter(|j| !misses.is_some_and(|m| m.is_fresh(&j.id, now)))
                    .collect();
                if fetch.is_empty() {
                    return Task::none();
                }
                self.listen_art.lock_queue().extend(fetch);
                self.start_listen_workers()
            }
            ListenArtEvent::Fetched(job, result) => {
                match result {
                    Fetched::Saved(path) => {
                        self.listen_art
                            .handles
                            .insert(job.id, Handle::from_path(path));
                    }
                    Fetched::Missed => {
                        let misses = self.listen_art.misses.get_or_insert_default();
                        misses.misses.insert(job.id, now_unix_u64());
                        self.listen_art.misses_dirty = true;
                    }
                    Fetched::Failed | Fetched::Off => self.listen_art.retry.push(job),
                }
                Task::none()
            }
            ListenArtEvent::WorkerDone { gave_up } => {
                self.listen_art.workers = self.listen_art.workers.saturating_sub(1);
                if gave_up {
                    let dropped: Vec<Job> = self.listen_art.lock_queue().drain(..).collect();
                    self.listen_art.retry.extend(dropped);
                }
                Task::batch([self.start_listen_workers(), self.save_listen_misses()])
            }
            ListenArtEvent::MissesSaved => {
                self.listen_art.saving = false;
                self.save_listen_misses()
            }
        }
    }

    fn save_listen_misses(&mut self) -> Task<Message> {
        let art = &mut self.listen_art;
        if art.workers > 0 || art.saving || !art.misses_dirty {
            return Task::none();
        }
        let Some(mut misses) = art.misses.clone() else {
            return Task::none();
        };
        art.misses_dirty = false;
        art.saving = true;
        Task::perform(
            async move {
                let _ = tokio::task::spawn_blocking(move || {
                    misses.prune(now_unix_u64());
                    if let Err(e) = misses.save() {
                        tracing::warn!(error = %e, "listen art misses not saved");
                    }
                })
                .await;
            },
            |()| Message::ListenArt(ListenArtEvent::MissesSaved),
        )
    }

    fn start_listen_workers(&mut self) -> Task<Message> {
        let queued = self.listen_art.lock_queue().len();
        let mut tasks = Vec::new();
        while self.listen_art.workers < WORKERS.min(queued) {
            self.listen_art.workers += 1;
            tasks.push(Task::run(
                fetch_worker(Arc::clone(&self.listen_art.queue)),
                Message::ListenArt,
            ));
        }
        Task::batch(tasks)
    }
}

/// Splits `jobs` into covers on disk and those without one. Blocking.
fn check_on_disk(jobs: Vec<Job>, read_misses: bool) -> ListenArtEvent {
    let mut found = Vec::new();
    let mut missing = Vec::new();
    for job in jobs {
        match resolve_listen_art_path(&job.id) {
            Some(path) => found.push((job.id, path)),
            None => missing.push(job),
        }
    }
    ListenArtEvent::Checked {
        found,
        missing,
        misses: read_misses.then(ListenArtMisses::load),
    }
}

/// Looks up, downloads and saves one cover. Blocking.
fn fetch_one(job: &Job) -> Fetched {
    static NEVER: AtomicBool = AtomicBool::new(false);
    let resolver = shared_resolver();
    if !resolver.providers().any_enabled() {
        return Fetched::Off;
    }
    let Some(query) = ArtworkQuery::from_metadata(&job.artist, &job.album, &job.title) else {
        return Fetched::Missed;
    };
    let url = match resolver.resolve(&query, &NEVER) {
        LookupOutcome::Found(url) => url,
        LookupOutcome::NotFound => return Fetched::Missed,
        LookupOutcome::TransientError => return Fetched::Failed,
    };
    let bytes = match resolver.download_first(&[url], &NEVER) {
        Ok(b) => b,
        Err(azurose_linux::artwork_lookup::FetchCoverError::NotFound) => return Fetched::Missed,
        Err(_) => return Fetched::Failed,
    };
    match save_listen_art(&job.id, &bytes) {
        Ok(path) => Fetched::Saved(path),
        Err(azurose_core::covers::CoverError::Io(e)) => {
            tracing::warn!(error = %e, "listen art not saved");
            Fetched::Failed
        }
        Err(_) => Fetched::Missed,
    }
}

/// Takes jobs off `queue` one at a time until it is empty, reporting each one.
fn fetch_worker(
    queue: Arc<Mutex<VecDeque<Job>>>,
) -> impl iced::futures::Stream<Item = ListenArtEvent> {
    use iced::futures::SinkExt;
    iced::stream::channel(
        4,
        move |mut out: iced::futures::channel::mpsc::Sender<ListenArtEvent>| async move {
            let mut errors = 0;
            loop {
                let next = queue.lock().unwrap_or_else(|p| p.into_inner()).pop_front();
                let Some(job) = next else {
                    let _ = out
                        .send(ListenArtEvent::WorkerDone { gave_up: false })
                        .await;
                    return;
                };
                let fetch_job = job.clone();
                let result = tokio::task::spawn_blocking(move || fetch_one(&fetch_job))
                    .await
                    .unwrap_or(Fetched::Failed);
                errors = match result {
                    Fetched::Failed => errors + 1,
                    Fetched::Off => MAX_ERRORS_IN_A_ROW,
                    Fetched::Saved(_) | Fetched::Missed => 0,
                };
                if out
                    .send(ListenArtEvent::Fetched(job, result))
                    .await
                    .is_err()
                {
                    return;
                }
                if errors >= MAX_ERRORS_IN_A_ROW {
                    let _ = out.send(ListenArtEvent::WorkerDone { gave_up: true }).await;
                    return;
                }
            }
        },
    )
}
