//! Library scans, path import, the folder watcher and album maintenance.
//!
//! Port of `legacy/desktop-iced/src/controller/library.rs`. Off-thread scans report progress and
//! their result through [`ScanMsg`]; the coordinator is the only emitter.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[cfg(not(any(target_os = "android", target_os = "ios")))]
use azurose_core::FolderWatcher;
use azurose_core::scanner::PrunePolicy;
use azurose_core::{
    Album, LibraryStore, PlayableTrack, ScanResult, Scanner, Track, TrackLocator,
    build_track_map, nearest_watched_ancestor,
};
use tokio::sync::mpsc;
use tracing::{info, warn};

pub(crate) mod external;
mod entry;
mod maintenance;
pub(crate) mod online;
mod roots;
mod scan;

pub(crate) use online::OnlineMsg;
pub(crate) use scan::resolve_open_uri;

use crate::coordinator::Coordinator;
use crate::protocol::command::library::Command as LibraryCommand;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{NoticeCode, NoticeKind, NoticeParam, SourceDescriptor};

pub(crate) struct ScanOutcome {
    pub(crate) result: ScanResult,
    pub(crate) covers_migrated: bool,
    pub(crate) changed_paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScanKind {
    Startup,
    Manual,
    Watch,
    CoverResync,
}

#[derive(Debug, Clone)]
pub(crate) struct ScanJob {
    pub(crate) kind: ScanKind,
    pub(crate) roots: Vec<PathBuf>,
    pub(crate) prune: PrunePolicy,
}

/// Messages an off-thread scan sends back to the coordinator.
pub(crate) enum ScanMsg {
    Progress { phase: &'static str, scanned: usize, total: usize },
    Done(Option<Result<ScanOutcome, String>>),
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
type WatchStartOutcome = Result<(FolderWatcher, mpsc::UnboundedReceiver<Vec<PathBuf>>), String>;

/// Owns the optional desktop folder watcher and its async startup channel as an independent field
/// so `Coordinator::run`'s `tokio::select!` can borrow it disjointly from `scan_rx` / `online_rx`.
#[derive(Default)]
pub(crate) struct FolderWatchSlot {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub(crate) watcher: Option<FolderWatcher>,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub(crate) rx: Option<mpsc::UnboundedReceiver<Vec<PathBuf>>>,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub(crate) init_rx: Option<tokio::sync::oneshot::Receiver<WatchStartOutcome>>,
}

impl FolderWatchSlot {
    pub(crate) fn clear(&mut self) {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            self.init_rx = None;
            self.watcher = None;
            self.rx = None;
        }
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(crate) async fn next_paths(&mut self) -> Vec<PathBuf> {
        std::future::pending().await
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub(crate) async fn next_paths(&mut self) -> Vec<PathBuf> {
        loop {
            if let Some(init_rx) = self.init_rx.as_mut() {
                let res = init_rx.await;
                self.init_rx = None;
                match res {
                    Ok(Ok((watcher, rx))) => {
                        self.watcher = Some(watcher);
                        self.rx = Some(rx);
                    }
                    Ok(Err(err)) => warn!(error = %err, "Failed starting folder watcher"),
                    Err(_) => {}
                }
                continue;
            }
            match self.rx.as_mut() {
                Some(rx) => match rx.recv().await {
                    Some(paths) => return paths,
                    None => self.rx = None,
                },
                None => std::future::pending::<()>().await,
            }
        }
    }
}

/// Library-owned coordinator state (scan job, watcher and pending work).
pub(crate) struct LibraryState {
    pub(crate) watch: FolderWatchSlot,
    pub(crate) suppress_watch_paths: HashMap<PathBuf, Instant>,
    pub(crate) pending_watch_paths: Vec<PathBuf>,
    pub(crate) pending_manual_paths: Vec<PathBuf>,
    pub(crate) pending_startup_sync: bool,
    pub(crate) pending_full_rescan: bool,
    pub(crate) pending_cover_resync: bool,
    pub(crate) pending_prune: Option<Vec<PathBuf>>,
    pub(crate) scan_job: Option<ScanJob>,
    pub(crate) scan_cancel: Option<Arc<AtomicBool>>,
    /// `CancelScan` reached the coordinator: the cancelled scan keeps queued full rescans for later.
    pub(crate) cancel_requested_by_user: bool,
    pub(crate) scan_rx: Option<mpsc::UnboundedReceiver<ScanMsg>>,
    /// GAP-B2/GAP-B3 online operations (album cover set, artist pictures) report here.
    pub(crate) online_tx: mpsc::UnboundedSender<OnlineMsg>,
    pub(crate) online_rx: Option<mpsc::UnboundedReceiver<OnlineMsg>>,
    pub(crate) pending_open_play: Vec<PathBuf>,
    /// The Android platform feed (WP6.4): `None` on desktop, where scans are folder-only.
    pub(crate) external_feed: Option<azurose_core::scanner::ExternalFeed>,
    /// The platform opener, kept apart from the feed so registration order does not matter.
    pub(crate) uri_opener: Option<Arc<dyn azurose_core::scanner::UriOpener>>,
    /// Results of platform-measured ReplayGain applies (WP6.4), consumed by the actor loop.
    pub(crate) rg_apply_rx: Option<mpsc::UnboundedReceiver<Result<azurose_core::RgApplyReport, String>>>,
    /// An external ReplayGain apply is in flight (one at a time, like scans and tag writes).
    pub(crate) rg_apply_pending: bool,
    /// Platform-measured ReplayGain batches waiting for the apply slot (WP6.4 review:
    /// busy batches queue here instead of being dropped after reporting success).
    pub(crate) rg_apply_queue: std::collections::VecDeque<Vec<azurose_core::RgAlbumJob>>,
    /// Set at init when the host feeds entries from a platform source (Android): scan
    /// roots are then `library_folders` only, even before the first feed snapshot lands.
    pub(crate) external_feed_expected: bool,
}

impl LibraryState {
    pub(crate) fn new() -> Self {
        let (online_tx, online_rx) = mpsc::unbounded_channel();
        Self {
            watch: FolderWatchSlot::default(),
            suppress_watch_paths: HashMap::new(),
            pending_watch_paths: Vec::new(),
            pending_manual_paths: Vec::new(),
            pending_startup_sync: false,
            pending_full_rescan: false,
            pending_cover_resync: false,
            pending_prune: None,
            scan_job: None,
            scan_cancel: None,
            cancel_requested_by_user: false,
            scan_rx: None,
            online_tx,
            online_rx: Some(online_rx),
            pending_open_play: Vec::new(),
            external_feed: None,
            uri_opener: None,
            rg_apply_rx: None,
            rg_apply_pending: false,
            rg_apply_queue: std::collections::VecDeque::new(),
            external_feed_expected: false,
        }
    }

    pub(crate) fn with_uri_opener(
        mut self,
        opener: Option<Arc<dyn azurose_core::scanner::UriOpener>>,
    ) -> Self {
        self.uri_opener = opener;
        self
    }

    pub(crate) fn with_external_feed_expected(mut self, expected: bool) -> Self {
        self.external_feed_expected = expected;
        self
    }
}

fn album_cover_paths(albums: &[Album]) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    albums
        .iter()
        .flat_map(|a| [a.cover_thumb_path.clone(), a.cover_full_path.clone()])
        .flatten()
        .filter(|p| seen.insert(p.clone()))
        .collect()
}

pub(crate) fn reconcile_queue_with_library(
    queue: &mut crate::queue::PlaybackQueue,
    track_map: &HashMap<&str, &Track>,
) -> (bool, bool) {
    if queue.is_empty() {
        return (false, false);
    }
    let missing_ids: HashSet<String> = queue
        .all_track_ids()
        .into_iter()
        .filter(|id| !track_map.contains_key(id.as_str()))
        .collect();
    let (q_changed, cur_removed) = if missing_ids.is_empty() {
        (false, false)
    } else {
        queue.remove_tracks_by_id(&missing_ids)
    };
    if !queue.is_empty() {
        queue.refresh_from_library(track_map);
    }
    (q_changed, cur_removed)
}

/// The rescan root for a missing track: its album folder, else the covering library root. On iOS the
/// answer is the `root:` ID of that folder, which is what a scan stores.
pub(crate) fn failed_track_rescan_target(
    file_path: &Path,
    library_folders: &[String],
) -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::with_capacity(library_folders.len() * 2);
    for folder in library_folders {
        let p = TrackLocator::path(folder);
        if let Ok(canon) = azurose_core::paths::canonicalize_clean(&p)
            && !roots.contains(&canon)
        {
            roots.push(canon);
        }
        if !roots.contains(&p) {
            roots.push(p);
        }
    }
    let target = nearest_watched_ancestor(file_path, &roots)?;
    Some(TrackLocator::id_for(&target.to_string_lossy()).map_or(target, PathBuf::from))
}

const WATCH_SUPPRESS_TTL: Duration = Duration::from_secs(5);

impl Coordinator {
    /// Updates `self.albums` and rebuilds the O(1) `track_id -> album_idx` lookup map.
    pub(crate) fn set_albums(&mut self, albums: Arc<[Album]>) {
        let total: usize = albums.iter().map(|a| a.tracks.len()).sum();
        let mut index = HashMap::with_capacity(total);
        for (album_idx, album) in albums.iter().enumerate() {
            for track in &album.tracks {
                index.insert(track.id.clone(), album_idx);
            }
        }
        self.albums = albums;
        self.track_album_index = index;
    }

    pub(crate) async fn handle_library_command(&mut self, cmd: LibraryCommand) {
        match cmd {
            LibraryCommand::DeleteAlbums(targets) => self.delete_albums(targets).await,
            LibraryCommand::ScanFolders(folders) => self.scan_folders(folders).await,
            LibraryCommand::ScanFiles(files) => self.scan_files(files),
            LibraryCommand::ImportPaths(paths) => self.import_paths(paths).await,
            LibraryCommand::RemoveFolder(folder) => {
                self.settings
                    .library_folders
                    .retain(|f| !azurose_core::paths::paths_equal(Path::new(f), Path::new(&folder)));
                self.save_settings_async();
                self.emit(EventKind::Settings(event::settings::Event::Saved(
                    Box::new(self.settings.clone()),
                )));
                self.sync_folder_watcher().await;
                self.drop_removed_root(&folder);
            }
            LibraryCommand::Rescan => self.rescan_library(),
            LibraryCommand::ResyncCovers => self.resync_covers(),
            LibraryCommand::ScanReplayGain => self.scan_replay_gain_library(),
            LibraryCommand::ScanReplayGainAlbum(key) => self.scan_replay_gain_album(&key),
            LibraryCommand::CancelReplayGain => self.cancel_replay_gain(),
            LibraryCommand::PruneMissing { roots } => {
                if !roots.is_empty() {
                    if self.is_scan_or_rg_busy() {
                        self.library.pending_prune = Some(roots);
                    } else {
                        self.start_scan_paths(roots, ScanKind::Manual, PrunePolicy::ForceAll);
                    }
                }
            }
            LibraryCommand::CancelScan => self.cancel_scan(),
            LibraryCommand::SetExternalFeed(feed) => self.set_external_feed(feed.0),
            LibraryCommand::SetUriOpener(opener) => {
                self.library.uri_opener = Some(Arc::clone(&opener.0));
                if let Some(f) = &mut self.library.external_feed {
                    f.set_opener(opener.0);
                }
            }
            LibraryCommand::ApplyReplayGain(jobs) => self.start_external_replay_gain(jobs),
            LibraryCommand::SetAlbumCoverFromUrls { album_key, urls } => self.start_set_album_cover(album_key, urls),
            LibraryCommand::SetAlbumCoverFromFile { album_key, image_path } => self.start_set_album_cover_from_file(album_key, image_path),
            LibraryCommand::ResetAlbumCover { album_key } => self.start_reset_album_cover(album_key),
            LibraryCommand::ChangeArtistPicture { artist_key, image_path } => self.start_change_artist_picture(artist_key, image_path),
            LibraryCommand::ResetArtistPicture { artist_key } => self.start_reset_artist_picture(artist_key),
            LibraryCommand::RefreshArtistPicture { artist_key, artist_name } => self.start_refresh_artist_picture(artist_key, artist_name),
            LibraryCommand::RefreshAllArtistPictures => self.start_refresh_all_artist_pictures(),
        }
    }

    /// Cancels the running scan the same way shutdown does; the worker still reports
    /// `ScanFinished` (with `ScanResult::cancelled`).
    pub(crate) fn cancel_scan(&mut self) {
        if let Some(cancel) = &self.library.scan_cancel {
            cancel.store(true, Ordering::Release);
            self.library.cancel_requested_by_user = true;
        }
    }

    pub(crate) fn emit_library_changed(&mut self) {
        self.library_generation += 1;
        let track_count: usize = self.albums.iter().map(|a| a.tracks.len()).sum();
        self.emit(EventKind::Library(event::library::Event::Changed {
            generation: self.library_generation,
            album_count: self.albums.len() as u32,
            track_count: track_count as u32,
            library_folder_count: self.library_folder_count(),
            restored_from_backup: LibraryStore::restored_from_backup(),
        }));
    }
    pub(crate) async fn reload_library(&mut self, reconcile_queue: bool) {
        let old_ids = self.capture_undo_library_ids();
        let albums = match tokio::task::spawn_blocking(LibraryStore::load).await {
            Ok(Ok(albums)) => Arc::<[Album]>::from(albums),
            Ok(Err(err)) => {
                warn!(error = %err, "Failed loading library");
                self.notice_coded(
                    NoticeKind::Error,
                    format!("Library error · {err}"),
                    Some(NoticeCode::LibraryError),
                    vec![NoticeParam::new("error", err.to_string())],
                );
                return;
            }
            Err(err) => {
                warn!(error = %err, "Library load task panicked");
                self.notice_coded(
                    NoticeKind::Error,
                    format!("Library error · {err}"),
                    Some(NoticeCode::LibraryError),
                    vec![NoticeParam::new("error", err.to_string())],
                );
                return;
            }
        };
        info!(albums = albums.len(), "Loaded library");
        self.set_albums(Arc::clone(&albums));
        self.emit_library_changed();
        self.drop_undo_for_library_reload(old_ids);
        if reconcile_queue && !self.queue.is_empty() {
            let track_map = build_track_map(&self.albums);
            let (q_changed, cur_removed) =
                reconcile_queue_with_library(&mut self.queue, &track_map);
            if cur_removed {
                self.crossfade
                    .cancel(&mut *self.backend, self.shared_vol, self.shared_muted);
                self.emit_queue();
                self.save_queue_async();
                self.stop_to_idle().await;
            } else if q_changed {
                self.cancel_crossfade_if_target_missing();
                self.save_queue_async();
                self.sync_mpv_next();
                self.sync_mpris();
            }
            if !cur_removed {
                if let Some(cur) = self.queue.current().cloned() {
                    self.emit(EventKind::Transport(
                        event::transport::Event::CurrentChanged {
                            track: Some(self.track_ref(&cur)),
                        },
                    ));
                    self.load_accent_async(Some(&cur));
                    self.sync_discord_rpc();
                }
                self.emit_queue();
            }
        }
    }

    pub(crate) async fn open_uris(&mut self, uris: Vec<String>) {
        let paths: Vec<PathBuf> = uris.iter().filter_map(|u| resolve_open_uri(u)).collect();
        if paths.is_empty() {
            return;
        }
        let audio: Vec<PathBuf> = paths
            .iter()
            .filter(|p| azurose_core::paths::os_fs_path(p).is_file() && Scanner::is_audio_file(p))
            .cloned()
            .collect();
        if !audio.is_empty() {
            let found = self.tracks_for_paths(&audio);
            if found.len() == audio.len() {
                self.library.pending_open_play.clear();
                self.play_track_list(
                    SourceDescriptor::default(),
                    found.into_iter().map(PlayableTrack::Local).collect(),
                    Some(0),
                    None,
                )
                .await;
            } else {
                self.library.pending_open_play = audio;
            }
        }
        self.import_paths(paths).await;
    }

    async fn play_pending_open(&mut self) {
        if self.library.pending_open_play.is_empty() {
            return;
        }
        let found = self.tracks_for_paths(&self.library.pending_open_play);
        if found.len() < self.library.pending_open_play.len() && self.library.scan_cancel.is_some()
        {
            return;
        }
        self.library.pending_open_play.clear();
        if !found.is_empty() {
            self.play_track_list(
                SourceDescriptor::default(),
                found.into_iter().map(PlayableTrack::Local).collect(),
                Some(0),
                None,
            )
            .await;
        }
    }

    fn tracks_for_paths(&self, paths: &[PathBuf]) -> Vec<Track> {
        paths
            .iter()
            .filter_map(|p| {
                let canon = azurose_core::paths::canonicalize_clean(p).ok();
                let file_name = p.file_name();
                self.albums
                    .iter()
                    .flat_map(|a| a.tracks.iter())
                    .find(|t| {
                        let tp = Path::new(&t.file_path);
                        if azurose_core::paths::paths_equal(tp, p) {
                            return true;
                        }
                        tp.file_name() == file_name
                            && canon.is_some()
                            && azurose_core::paths::canonicalize_clean(&t.local_path()).ok()
                                == canon
                    })
                    .cloned()
            })
            .collect()
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(crate) fn start_folder_watcher_async(&mut self) {}

    /// Starts the desktop folder watcher on the blocking pool without delaying `Coordinator::run`.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub(crate) fn start_folder_watcher_async(&mut self) {
        if !self.settings.watch_folders || self.settings.library_folders.is_empty() {
            return;
        }
        let roots: Vec<PathBuf> = self
            .settings
            .library_folders
            .iter()
            .map(PathBuf::from)
            .collect();
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.library.watch.init_rx = Some(rx);
        tokio::task::spawn_blocking(move || {
            let outcome = FolderWatcher::start(&roots).map_err(|err| err.to_string());
            let _ = tx.send(outcome);
        });
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(crate) async fn sync_folder_watcher(&mut self) {}

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub(crate) async fn sync_folder_watcher(&mut self) {
        self.library.watch.init_rx = None;
        if !self.settings.watch_folders || self.settings.library_folders.is_empty() {
            self.library.watch.clear();
            return;
        }
        let roots: Vec<PathBuf> = self
            .settings
            .library_folders
            .iter()
            .map(PathBuf::from)
            .collect();
        if let Some(mut watcher) = self.library.watch.watcher.take() {
            match tokio::task::spawn_blocking(move || {
                watcher.update_roots(&roots);
                watcher
            })
            .await
            {
                Ok(w) => self.library.watch.watcher = Some(w),
                Err(err) => warn!(error = %err, "Failed updating folder watcher roots"),
            }
        } else {
            match tokio::task::spawn_blocking(move || FolderWatcher::start(&roots)).await {
                Ok(Ok((watcher, rx))) => {
                    self.library.watch.watcher = Some(watcher);
                    self.library.watch.rx = Some(rx);
                }
                Ok(Err(err)) => warn!(error = %err, "Failed starting folder watcher"),
                Err(err) => warn!(error = %err, "Folder watcher init task failed"),
            }
        }
    }

    pub(crate) fn handle_watched_paths(&mut self, paths: Vec<PathBuf>) {
        let now = Instant::now();
        self.library
            .suppress_watch_paths
            .retain(|_, at| now.saturating_duration_since(*at) < WATCH_SUPPRESS_TTL);
        let paths: Vec<PathBuf> = paths
            .into_iter()
            .filter(|p| {
                !self
                    .library
                    .suppress_watch_paths
                    .keys()
                    .any(|s| azurose_core::paths::paths_equal(s, p))
                    && !self
                        .replaygain
                        .active_paths
                        .iter()
                        .any(|a| azurose_core::paths::paths_equal(a, p))
            })
            .collect();
        if paths.is_empty() {
            return;
        }
        if self.is_scan_or_rg_busy() {
            for p in paths {
                if !self
                    .library
                    .pending_watch_paths
                    .iter()
                    .any(|q| azurose_core::paths::paths_equal(q, &p))
                    && !self
                        .library
                        .pending_manual_paths
                        .iter()
                        .any(|q| azurose_core::paths::paths_equal(q, &p))
                {
                    self.library.pending_watch_paths.push(p);
                }
            }
        } else {
            self.start_scan_paths(paths, ScanKind::Watch, PrunePolicy::Safe);
        }
    }
}

#[cfg(test)]
mod tests;
