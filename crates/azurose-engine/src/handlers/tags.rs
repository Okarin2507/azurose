//! Batched tag writes with the "don't write while scanning" guards.
//!
//! Port of `legacy/desktop-iced/src/controller/tags.rs`. The worker sends [`TagBatchResult`];
//! the coordinator emits `TagsSaved` and reloads the library.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use azurose_core::scanner::{PrunePolicy, ScanOptions, is_saf_path};
use azurose_core::{CoverPaths, LibraryStore, Scanner, TagEdit, TagWriter, TrackLocator};
use tokio::sync::mpsc;

use crate::coordinator::Coordinator;
use crate::protocol::command::tags::Command as TagsCommand;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{NoticeCode, NoticeKind, NoticeParam};

pub(crate) struct TagBatchResult {
    pub(crate) first_path: Option<PathBuf>,
    pub(crate) written: usize,
    pub(crate) ok_paths: Vec<PathBuf>,
    pub(crate) failed: Vec<String>,
    pub(crate) changes_cover: bool,
    pub(crate) old_covers: Vec<PathBuf>,
    /// Fresh `(logical id, mtime_ms, size)` for edited SAF documents (WP6.4 review):
    /// the coordinator patches the stored feed so its stamps are not stale until the
    /// next platform gather.
    pub(crate) refreshed_stamps: Vec<(String, i64, i64)>,
}

pub(crate) struct TagState {
    pub(crate) done_tx: mpsc::UnboundedSender<TagBatchResult>,
    pub(crate) done_rx: Option<mpsc::UnboundedReceiver<TagBatchResult>>,
    pub(crate) in_flight: bool,
}

impl TagState {
    pub(crate) fn new() -> Self {
        let (done_tx, done_rx) = mpsc::unbounded_channel();
        Self {
            done_tx,
            done_rx: Some(done_rx),
            in_flight: false,
        }
    }
}

/// [`TagWriter::write_batch`] for track IDs: an iOS `root:` ID is written through the file it names,
/// and a failure names the ID again.
fn write_tags_by_id(ids: &[PathBuf], edit: &TagEdit) -> (usize, Vec<(PathBuf, String)>) {
    let files: Vec<PathBuf> = ids
        .iter()
        .map(|id| TrackLocator::path(&id.to_string_lossy()))
        .collect();
    let (written, failed) = TagWriter::write_batch(&files, edit);
    let id_of: HashMap<&PathBuf, &PathBuf> = files.iter().zip(ids).collect();
    let failed = failed
        .into_iter()
        .map(|(file, error)| (id_of.get(&file).map_or(file.clone(), |id| (*id).clone()), error))
        .collect();
    (written, failed)
}

fn push_unique_path(out: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>, path: PathBuf) {
    if seen.insert(path.clone()) {
        out.push(path);
    }
}

impl Coordinator {
    pub(crate) async fn handle_tags_command(&mut self, cmd: TagsCommand) {
        match cmd {
            TagsCommand::Save {
                paths,
                album_key,
                edit,
            } => self.save_tags(paths, album_key, edit).await,
        }
    }

    pub(crate) async fn save_tags(
        &mut self,
        paths: Vec<PathBuf>,
        album_key: Option<String>,
        edit: TagEdit,
    ) {
        let first_path = paths.first().cloned();
        let reject = |this: &Self, msg: String| {
            this.notice_coded(
                NoticeKind::Error,
                msg.clone(),
                Some(NoticeCode::TagsSaveFailed),
                vec![NoticeParam::new("error", msg.clone())],
            );
            this.emit(EventKind::Tags(event::tags::Event::Saved {
                first_path: first_path.clone(),
                written: 0,
                failed: vec![msg],
            }));
        };

        if self.library.scan_cancel.is_some() {
            reject(
                self,
                "Wait for the running scan before saving tags.".to_owned(),
            );
            return;
        }
        if self.replaygain.cancel.is_some() || self.library.rg_apply_pending {
            reject(
                self,
                "Wait for the ReplayGain scan to finish before saving tags.".to_owned(),
            );
            return;
        }
        if self.tags.in_flight {
            reject(self, "Tag write already in progress.".to_owned());
            return;
        }

        let path_set: HashSet<&Path> = paths.iter().map(PathBuf::as_path).collect();
        let playing_conflict = self.is_playing
            && self
                .queue
                .current()
                .and_then(|t| t.local_track())
                .is_some_and(|t| path_set.contains(Path::new(&t.file_path)));
        if playing_conflict {
            reject(
                self,
                "Pause or switch tracks before editing the currently playing file.".to_owned(),
            );
            return;
        }
        let spare_conflict = self
            .crossfade
            .active_target_path()
            .is_some_and(|ap| path_set.contains(Path::new(ap)));
        if spare_conflict {
            reject(
                self,
                "Unload or switch tracks before editing the currently active file.".to_owned(),
            );
            return;
        }

        let changes_cover = edit.changes_cover();
        let mut affected_targets: Vec<(String, String)> = Vec::new();
        let mut target_seen: HashSet<(String, String)> = HashSet::new();
        let mut old_covers: Vec<PathBuf> = Vec::new();
        let mut cover_seen: HashSet<PathBuf> = HashSet::new();

        if changes_cover {
            for a in self.albums.iter() {
                if a.tracks
                    .iter()
                    .any(|t| path_set.contains(Path::new(&t.file_path)))
                {
                    if target_seen.insert((a.name.clone(), a.artist.clone())) {
                        affected_targets.push((a.name.clone(), a.artist.clone()));
                    }
                    if let Some(p) = &a.cover_thumb_path {
                        push_unique_path(&mut old_covers, &mut cover_seen, p.clone());
                    }
                    if let Some(p) = &a.cover_full_path {
                        push_unique_path(&mut old_covers, &mut cover_seen, p.clone());
                    }
                }
            }
            if let Some(k) = &album_key
                && !k.is_empty()
            {
                push_unique_path(&mut old_covers, &mut cover_seen, CoverPaths::thumb_path(k));
                push_unique_path(&mut old_covers, &mut cover_seen, CoverPaths::full_path(k));
            }
            if let Some(new_name) = &edit.album {
                let trimmed = new_name.trim();
                if !trimmed.is_empty() {
                    push_unique_path(
                        &mut old_covers,
                        &mut cover_seen,
                        CoverPaths::thumb_path(trimmed),
                    );
                    push_unique_path(
                        &mut old_covers,
                        &mut cover_seen,
                        CoverPaths::full_path(trimmed),
                    );
                }
            }
        }

        if changes_cover && !affected_targets.is_empty() {
            self.flush_persist().await;
        }
        let now = Instant::now();
        for p in &paths {
            self.library.suppress_watch_paths.insert(p.clone(), now);
        }

        self.tags.in_flight = true;
        let extra_pinned = self
            .playlists
            .live_covers
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        let tx = self.tags.done_tx.clone();
        // WP6.4: with a platform feed (Android), SAF/MediaStore writes go through the
        // opener's descriptors; desktop keeps the plain path batch below untouched.
        let feed = self.library.external_feed.clone();
        tokio::task::spawn_blocking(move || {
            let (written, errs): (usize, Vec<(PathBuf, String)>) = if feed.is_some() {
                let mut ok = 0usize;
                let mut list = Vec::new();
                for p in &paths {
                    match crate::handlers::library::external::write_tag_for_id(
                        feed.as_ref(),
                        p,
                        &edit,
                    ) {
                        Ok(()) => ok += 1,
                        Err(e) => list.push((p.clone(), e)),
                    }
                }
                (ok, list)
            } else {
                write_tags_by_id(&paths, &edit)
            };
            let err_paths: HashSet<PathBuf> = errs.iter().map(|(p, _)| p.clone()).collect();
            let ok_paths: Vec<PathBuf> = paths
                .into_iter()
                .filter(|p| !err_paths.contains(p))
                .collect();
            let failed: Vec<String> = errs
                .into_iter()
                .map(|(p, e)| {
                    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("file");
                    format!("{name}: {e}")
                })
                .collect();
            let mut refreshed_stamps: Vec<(String, i64, i64)> = Vec::new();
            if !ok_paths.is_empty() {
                if changes_cover && !affected_targets.is_empty() {
                    let _ = LibraryStore::clear_covers(&affected_targets, &extra_pinned);
                }
                let options = ScanOptions {
                    prune: PrunePolicy::Never,
                    max_threads: None,
                    force: true,
                    resync_covers: false,
                };
                match &feed {
                    Some(feed) => {
                        // Review fix 5 (legacy shape): rescan only the edited files —
                        // real paths through the walker, SAF docs through a narrowed
                        // feed with fresh stamps and no roots. The full feed here would
                        // re-read the whole library on every tag edit.
                        let saf_ok: Vec<PathBuf> = ok_paths
                            .iter()
                            .filter(|p| is_saf_path(&p.to_string_lossy()))
                            .cloned()
                            .collect();
                        let (narrowed, stamps) =
                            crate::handlers::library::external::narrowed_feed_after_write(
                                feed, &saf_ok,
                            );
                        refreshed_stamps = stamps;
                        let real_ok: Vec<PathBuf> = ok_paths
                            .iter()
                            .filter(|p| !is_saf_path(&p.to_string_lossy()))
                            .cloned()
                            .collect();
                        let walker =
                            azurose_core::scanner::DirectoryWalker::new(real_ok);
                        let _ = Scanner::scan_sources(
                            &[&walker, &narrowed],
                            options,
                            None,
                            None,
                        );
                    }
                    None => {
                        let _ = Scanner::scan(&ok_paths, options, None, None);
                    }
                }
            }
            let _ = tx.send(TagBatchResult {
                first_path,
                written,
                ok_paths,
                failed,
                changes_cover,
                old_covers,
                refreshed_stamps,
            });
        });
    }

    pub(crate) async fn handle_tag_msg(&mut self, msg: Option<TagBatchResult>) {
        let Some(res) = msg else {
            self.tags.done_rx = None;
            return;
        };
        self.handle_tag_done(res).await;
    }

    pub(crate) async fn handle_tag_done(&mut self, res: TagBatchResult) {
        self.tags.in_flight = false;
        // WP6.4 review: patch the stored feed's SAF stamps with the edited files' fresh
        // ones, so the next scan does not trust pre-edit metadata.
        if let Some(feed) = &mut self.library.external_feed {
            for (id, mtime_ms, size) in &res.refreshed_stamps {
                feed.update_saf_stamp(id, *mtime_ms, *size);
            }
        }
        let now = Instant::now();
        for p in &res.ok_paths {
            self.library.suppress_watch_paths.insert(p.clone(), now);
        }

        let mut invalidated = res.old_covers;
        if res.written > 0 {
            self.reload_library(true).await;
            if let Some(cur) = self.queue.current().cloned()
                && cur
                    .local_track()
                    .is_some_and(|t| res.ok_paths.iter().any(|p| p == Path::new(&t.file_path)))
            {
                self.load_lyrics_async(&cur);
            }
            if res.changes_cover {
                let ok_set: HashSet<&Path> = res.ok_paths.iter().map(PathBuf::as_path).collect();
                let mut seen: HashSet<PathBuf> = invalidated.iter().cloned().collect();
                for a in self.albums.iter() {
                    if a.tracks
                        .iter()
                        .any(|t| ok_set.contains(Path::new(&t.file_path)))
                    {
                        for p in [&a.cover_thumb_path, &a.cover_full_path]
                            .into_iter()
                            .flatten()
                        {
                            push_unique_path(&mut invalidated, &mut seen, p.clone());
                        }
                    }
                }
            }
            if res.failed.is_empty() {
                self.notice_coded(
                    NoticeKind::Success,
                    format!("Tags saved · {} file(s)", res.written),
                    Some(NoticeCode::TagsSaved),
                    vec![
                        NoticeParam::new("written", res.written.to_string()),
                        NoticeParam::new("failed", "0"),
                    ],
                );
            } else {
                self.notice_coded(
                    NoticeKind::Error,
                    format!(
                        "Tags saved · {} written, {} failed",
                        res.written,
                        res.failed.len()
                    ),
                    Some(NoticeCode::TagsSaved),
                    vec![
                        NoticeParam::new("written", res.written.to_string()),
                        NoticeParam::new("failed", res.failed.len().to_string()),
                    ],
                );
            }
        } else if let Some(first) = res.failed.first() {
            self.notice_coded(
                NoticeKind::Error,
                format!("Tag write failed · {first}"),
                Some(NoticeCode::TagsSaveFailed),
                vec![NoticeParam::new("error", first.clone())],
            );
        }
        if !invalidated.is_empty() {
            self.emit(EventKind::Library(
                event::library::Event::CoversInvalidated(invalidated),
            ));
        }
        self.emit(EventKind::Tags(event::tags::Event::Saved {
            first_path: res.first_path,
            written: res.written,
            failed: res.failed,
        }));
        self.drain_pending_work().await;
    }

    pub(crate) fn shutdown_tags(&mut self) {
        self.tags.done_rx = None;
        self.tags.in_flight = false;
    }
}
