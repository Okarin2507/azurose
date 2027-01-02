//! Off-thread scan orchestration: start, progress/result messages and pending-work drain.
//!
//! Split from [`super::library`] to keep files under the 600-line rule.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use azurose_core::scanner::{
    DirectoryWalker, ExternalFeed, Gone, PrunePolicy, RootStatus, RootWalker, ScanOptions, ScanProgress,
    TrackSource, Walk, is_root_id, is_saf_path,
};
use azurose_core::{Album, CoverPaths, ScanResult, Scanner, deduplicate_and_sweep_covers};
use tokio::sync::mpsc;
use tracing::warn;

use super::roots::RemovedRoots;
use super::{ScanJob, ScanKind, ScanMsg, ScanOutcome, album_cover_paths};
use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{NoticeCode, NoticeKind, NoticeParam};

pub(crate) fn resolve_open_uri(raw: &str) -> Option<PathBuf> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let path = if raw.len() >= 7 && raw[..7].eq_ignore_ascii_case("file://") {
        CoverPaths::to_local_path(Some(raw))?
    } else {
        PathBuf::from(raw)
    };
    azurose_core::paths::os_fs_path(&path)
        .exists()
        .then(|| azurose_core::paths::canonicalize_clean(&path).unwrap_or(path))
}

pub(crate) fn library_roots(folders: &[String], albums: &[Album]) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = folders
        .iter()
        .filter(|f| !f.trim().is_empty())
        .map(PathBuf::from)
        .chain(
            albums
                .iter()
                .flat_map(|a| a.tracks.iter())
                .filter_map(|t| Path::new(&t.file_path).parent())
                .filter(|d| !d.as_os_str().is_empty())
                .map(Path::to_path_buf),
        )
        .collect();
    dirs.sort_by(|a, b| {
        a.as_os_str()
            .len()
            .cmp(&b.as_os_str().len())
            .then_with(|| a.cmp(b))
    });
    dirs.dedup();
    let mut roots: Vec<PathBuf> = Vec::new();
    for d in dirs {
        if !roots
            .iter()
            .any(|r| azurose_core::paths::path_starts_with(&d, r))
        {
            roots.push(d);
        }
    }
    roots
}

/// Feed-host folder walk (WP6.4 review fix 3; iOS too): a configured folder that lists but shows
/// no audio entries (Android 11+ without media permission hides the files) must never be
/// decisive evidence — downgrade its `Complete` root to `EmptySuspect`, so `Safe` prune
/// keeps the tracks. They count as suspect, and on a feed host a manual scan emits
/// `MissingTracks` for suspect tracks, so the user can still remove them with a
/// `PruneMissing` (ForceAll) confirmation. Desktop scans never wrap the walker, so
/// desktop behaviour is unchanged.
struct NonDecisiveEmptyWalker<S> {
    inner: S,
}

impl<S: TrackSource> TrackSource for NonDecisiveEmptyWalker<S> {
    fn walk(&self, cancel: &dyn Fn() -> bool) -> Walk {
        let mut walk = self.inner.walk(cancel);
        for evidence in &mut walk.roots {
            if evidence.status == RootStatus::Complete
                && !walk
                    .entries
                    .iter()
                    .any(|entry| self.inner.is_under(&entry.id, &evidence.root))
            {
                evidence.status = RootStatus::EmptySuspect;
            }
        }
        walk
    }

    fn key(&self, id: &str) -> String {
        self.inner.key(id)
    }

    fn play_uri(&self, id: &str) -> Option<String> {
        self.inner.play_uri(id)
    }

    fn open(&self, id: &str) -> Option<std::fs::File> {
        self.inner.open(id)
    }

    fn stamp(&self, id: &str) -> Option<(i64, i64)> {
        self.inner.stamp(id)
    }

    fn confirm_gone(&self, id: &str) -> Gone {
        self.inner.confirm_gone(id)
    }

    fn folder_images(&self, folder: &str) -> Option<Vec<PathBuf>> {
        self.inner.folder_images(folder)
    }

    fn adopt(&self, stored: &str) -> Option<String> {
        self.inner.adopt(stored)
    }

    fn owns(&self, id: &str) -> bool {
        self.inner.owns(id)
    }

    fn is_under(&self, id: &str, root: &str) -> bool {
        self.inner.is_under(id, root)
    }
}

/// The roots the folder walker may walk on a feed host: SAF logical ids are the feed's and
/// `root:` ids the [`RootWalker`]'s, never real folders (WP6.4).
fn real_walker_paths(paths: &[PathBuf]) -> Vec<PathBuf> {
    paths
        .iter()
        .filter(|p| {
            let s = p.to_string_lossy();
            !is_saf_path(&s) && !is_root_id(&s)
        })
        .cloned()
        .collect()
}

/// Feed volume roots the folder walker must not walk (WP6.4 review round 3, finding 1):
/// `MissingTracks` carries them so a `PruneMissing` confirmation reaches the feed's
/// evidence, but walking e.g. `/storage/emulated/0` would import every file MediaStore
/// excluded (ringtones, recordings). The feed decides those roots. A volume root the user
/// configured as a library folder stays walkable — regular scans walk it too.
fn feed_only_volume_roots(feed: &ExternalFeed, folders: &[String]) -> Vec<PathBuf> {
    let configured: Vec<PathBuf> = folders
        .iter()
        .filter(|f| !f.trim().is_empty())
        .map(PathBuf::from)
        .collect();
    feed.volume_roots()
        .iter()
        .map(|v| PathBuf::from(&v.root))
        .filter(|root| !configured.contains(root))
        .collect()
}

impl Coordinator {
    /// Whether library entries come (also) from a platform feed: declared at init
    /// (`external_feed_expected`) or already pushed. Gates the scan-roots rule below.
    pub(crate) fn external_feed_expected(&self) -> bool {
        self.library.external_feed_expected || self.library.external_feed.is_some()
    }

    /// Roots a full scan walks with the folder walker.
    ///
    /// Desktop: configured folders plus every stored track's parent (so a moved library
    /// still rescans). With a platform feed (Android, expected at init or already pushed)
    /// **only** `settings.library_folders` — never track parents: the parent walk would
    /// prune on a revoked MediaStore permission (files look absent), downgrade a deleted
    /// album folder to suspect (walker `Absent` overriding the volume's `Complete`), and
    /// import files MediaStore excluded (WP6.4 review findings 1–3). Legacy Android
    /// likewise passed only the settings folders to its walker. iOS declares a feed for the same
    /// reason and never pushes one: its folders are the `root:` IDs in the settings.
    pub(crate) fn scan_roots(&mut self) -> Vec<PathBuf> {
        self.adopt_library_folders();
        if self.external_feed_expected() {
            self.settings
                .library_folders
                .iter()
                .filter(|f| !f.trim().is_empty())
                .map(PathBuf::from)
                .collect()
        } else {
            library_roots(&self.settings.library_folders, &self.albums)
        }
    }

    pub(crate) async fn handle_scan_msg(&mut self, msg: Option<ScanMsg>) {
        match msg {
            Some(ScanMsg::Progress {
                phase,
                scanned,
                total,
            }) => {
                self.emit(EventKind::Library(event::library::Event::ScanProgress {
                    phase: phase.to_owned(),
                    scanned,
                    total,
                }));
            }
            Some(ScanMsg::Done(result)) => self.handle_scan_done(result).await,
            None => {
                self.library.scan_rx = None;
                self.library.scan_cancel = None;
                self.library.scan_job = None;
            }
        }
    }

    pub(crate) async fn handle_scan_done(&mut self, scan_res: Option<Result<ScanOutcome, String>>) {
        self.library.scan_cancel = None;
        self.library.scan_rx = None;
        let user_cancelled = std::mem::take(&mut self.library.cancel_requested_by_user);
        let job = self.library.scan_job.take();
        let cancelled = scan_res
            .as_ref()
            .is_some_and(|r| r.as_ref().is_ok_and(|o| o.result.cancelled));
        self.emit(EventKind::Library(event::library::Event::ScanFinished {
            cancelled,
        }));
        if cancelled {
            self.notice_coded(
                NoticeKind::Info,
                "Scan cancelled · no changes applied",
                Some(NoticeCode::ScanCancelled),
                Vec::new(),
            );
        }
        let resynced = job
            .as_ref()
            .is_some_and(|j| j.kind == ScanKind::CoverResync);
        let mut auto_rg_paths = Vec::new();
        match scan_res {
            Some(Ok(outcome)) => {
                if self.settings.auto_replay_gain && !resynced {
                    // The scanner reports opaque ids; on desktop they are the stored paths.
                    auto_rg_paths.extend(outcome.result.added_ids.iter().map(PathBuf::from));
                    auto_rg_paths.extend(outcome.result.updated_ids.iter().map(PathBuf::from));
                }
                if resynced {
                    let mut seen = HashSet::new();
                    let mut cover_paths = album_cover_paths(&self.albums);
                    seen.extend(cover_paths.iter().cloned());
                    self.reload_library(true).await;
                    for p in album_cover_paths(&self.albums) {
                        if seen.insert(p.clone()) {
                            cover_paths.push(p);
                        }
                    }
                    self.emit(EventKind::Library(event::library::Event::CoversResynced(
                        cover_paths,
                    )));
                } else {
                    if outcome.result.changed() || outcome.covers_migrated {
                        self.reload_library(true).await;
                        self.remap_stored_ids_after_scan().await;
                    }
                    if !outcome.changed_paths.is_empty() {
                        self.emit(EventKind::Library(
                            event::library::Event::CoversInvalidated(outcome.changed_paths),
                        ));
                    }
                }
                if let Some(job) = job {
                    self.report_scan(&job, &outcome.result);
                }
            }
            Some(Err(err)) => {
                self.notice_coded(
                    NoticeKind::Error,
                    format!("Scan failed · {err}"),
                    Some(NoticeCode::ScanFailed),
                    vec![NoticeParam::new("error", err.to_string())],
                );
            }
            None => {}
        }
        self.play_pending_open().await;
        if !auto_rg_paths.is_empty() {
            self.queue_auto_replay_gain(auto_rg_paths);
        }
        // A scan the user cancelled must not immediately run the full rescans or prune queued
        // behind it: they stay queued for the next drain. Incremental work still runs.
        self.drain_pending_work_with(!(cancelled && user_cancelled))
            .await;
        if !self.is_scan_or_rg_busy() {
            self.platform.reclaim_memory();
        }
    }

    pub(crate) async fn drain_pending_work(&mut self) {
        self.drain_pending_work_with(true).await;
    }

    /// Starts queued work. `full_work = false` leaves the full-library jobs (prune, cover resync,
    /// full rescan) queued, which is what a user-requested scan cancel does; the rest still runs.
    async fn drain_pending_work_with(&mut self, full_work: bool) {
        if self.shutting_down || self.is_scan_or_rg_busy() || self.tags.in_flight {
            return;
        }
        if full_work && let Some(roots) = self.library.pending_prune.take() {
            self.start_scan_paths(roots, ScanKind::Manual, PrunePolicy::ForceAll);
            return;
        }
        if full_work && self.library.pending_cover_resync {
            self.library.pending_cover_resync = false;
            let roots = self.scan_roots();
            if !roots.is_empty() || self.external_feed_expected() {
                self.library.pending_full_rescan = false;
                self.library
                    .pending_watch_paths
                    .retain(|p| !roots.iter().any(|r| azurose_core::paths::path_starts_with(p, r)));
                self.start_scan_paths(roots, ScanKind::CoverResync, PrunePolicy::Never);
                return;
            }
        }
        if full_work && self.library.pending_full_rescan {
            self.library.pending_full_rescan = false;
            let roots = self.scan_roots();
            self.library
                .pending_watch_paths
                .retain(|p| !roots.iter().any(|r| azurose_core::paths::path_starts_with(p, r)));
            if !roots.is_empty() || self.external_feed_expected() {
                self.start_scan_paths(roots, ScanKind::Manual, PrunePolicy::Safe);
                return;
            }
        }
        if self.library.pending_startup_sync {
            self.library.pending_startup_sync = false;
            let roots = if self.settings.scan_on_startup {
                self.scan_roots()
            } else {
                Vec::new()
            };
            self.library
                .pending_watch_paths
                .retain(|p| !roots.iter().any(|r| azurose_core::paths::path_starts_with(p, r)));
            self.start_scan_paths(roots, ScanKind::Startup, PrunePolicy::Safe);
            return;
        }
        if !self.library.pending_manual_paths.is_empty() {
            let batch = std::mem::take(&mut self.library.pending_manual_paths);
            self.start_scan_paths(batch, ScanKind::Manual, PrunePolicy::Safe);
            return;
        }
        if !self.library.pending_watch_paths.is_empty() {
            let batch = std::mem::take(&mut self.library.pending_watch_paths);
            self.start_scan_paths(batch, ScanKind::Watch, PrunePolicy::Safe);
            return;
        }
        if self.replaygain.pending_full {
            self.replaygain.pending_full = false;
            self.replaygain.pending_manual_paths.clear();
            self.replaygain.pending_paths.clear();
            self.start_replay_gain(crate::handlers::replaygain::ReplayGainKind::Manual, None);
            return;
        }
        if !self.replaygain.pending_manual_paths.is_empty() {
            let batch: HashSet<PathBuf> = std::mem::take(&mut self.replaygain.pending_manual_paths)
                .into_iter()
                .collect();
            self.start_replay_gain(
                crate::handlers::replaygain::ReplayGainKind::Manual,
                Some(batch),
            );
            return;
        }
        if !self.replaygain.pending_paths.is_empty() {
            let batch: HashSet<PathBuf> = std::mem::take(&mut self.replaygain.pending_paths)
                .into_iter()
                .collect();
            self.start_replay_gain(
                crate::handlers::replaygain::ReplayGainKind::Auto,
                Some(batch),
            );
            return;
        }
        self.try_drain_deferred_replay_gain();
        // Queued platform ReplayGain applies start once nothing else is running.
        self.kick_external_replay_gain();
    }

    pub(crate) fn start_scan_paths(
        &mut self,
        paths: Vec<PathBuf>,
        kind: ScanKind,
        prune: PrunePolicy,
    ) {
        let is_startup = kind == ScanKind::Startup;
        if (!is_startup && paths.is_empty() && !self.external_feed_expected())
            || self.is_scan_or_rg_busy()
        {
            return;
        }
        let threads = self.render_tier.scan_threads;
        let report_progress = matches!(kind, ScanKind::Manual | ScanKind::CoverResync);
        let resync_covers = kind == ScanKind::CoverResync;
        if report_progress {
            self.notice(
                NoticeKind::Info,
                if prune == PrunePolicy::ForceAll {
                    "Scan started · removing missing files"
                } else if resync_covers {
                    "Cover resync started"
                } else {
                    "Scan started"
                },
            );
            self.emit(EventKind::Library(event::library::Event::ScanProgress {
                phase: "discovering".to_owned(),
                scanned: 0,
                total: 0,
            }));
        }
        self.library.scan_job = Some(ScanJob {
            kind,
            roots: paths.clone(),
            prune,
        });

        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = Arc::clone(&cancel);
        let (tx, rx) = mpsc::unbounded_channel();
        self.library.scan_cancel = Some(cancel);
        self.library.scan_rx = Some(rx);
        let collections_snapshot = is_startup.then(|| self.collections.clone());
        let live_playlist_covers = Arc::clone(&self.playlists.live_covers);
        // WP6.4: the Android feed snapshot rides along; scans fold it in as a second source.
        let external_feed = self.library.external_feed.clone();
        let uri_opener = self.library.uri_opener.clone();
        let feed_expected = self.external_feed_expected();
        let skip_walk = external_feed
            .as_ref()
            .map(|feed| feed_only_volume_roots(feed, &self.settings.library_folders))
            .unwrap_or_default();
        let removed = RemovedRoots::find(&self.albums, &self.settings.library_folders);

        tokio::task::spawn_blocking(move || {
            let mut last = Instant::now();
            let mut last_phase: Option<&'static str> = None;
            let progress_tx = tx.clone();
            let mut cb = |p: ScanProgress| {
                let phase = p.phase.as_str();
                let phase_changed = last_phase != Some(phase);
                let finished_phase = p.total > 0 && p.scanned >= p.total;
                if report_progress
                    && (phase_changed
                        || finished_phase
                        || last.elapsed() >= Duration::from_millis(120))
                {
                    last = Instant::now();
                    last_phase = Some(phase);
                    let _ = progress_tx.send(ScanMsg::Progress {
                        phase,
                        scanned: p.scanned,
                        total: p.total,
                    });
                }
            };
            let options = ScanOptions {
                prune,
                max_threads: Some(threads),
                force: false,
                resync_covers,
            };
            let result = if is_startup
                && paths.is_empty()
                && external_feed.is_none()
                && !feed_expected
            {
                Ok(ScanResult::default())
            } else if let Some(mut feed) = external_feed {
                if let Some(opener) = uri_opener {
                    feed.set_opener(opener);
                }
                let mut walker_paths = real_walker_paths(&paths);
                walker_paths.retain(|p| !skip_walk.contains(p));
                let walker: Box<dyn TrackSource> =
                    if feed_expected {
                        Box::new(NonDecisiveEmptyWalker {
                            inner: DirectoryWalker::new(walker_paths),
                        })
                    } else {
                        Box::new(DirectoryWalker::new(walker_paths))
                    };
                Scanner::scan_sources(
                    &[&*walker, &feed],
                    options,
                    Some(&cancel_worker),
                    Some(&mut cb),
                )
                .map_err(|e| e.to_string())
            } else if feed_expected {
                // Feed declared but no snapshot: the start-up window on Android, always on iOS.
                // Still never let an empty configured folder decide pruning (review fix 3).
                let roots = NonDecisiveEmptyWalker {
                    inner: RootWalker::new(&paths),
                };
                let walker = NonDecisiveEmptyWalker {
                    inner: DirectoryWalker::new(real_walker_paths(&paths)),
                };
                Scanner::scan_sources(
                    &[&removed, &roots, &walker],
                    options,
                    Some(&cancel_worker),
                    Some(&mut cb),
                )
                .map_err(|e| e.to_string())
            } else {
                Scanner::scan(&paths, options, Some(&cancel_worker), Some(&mut cb))
                    .map_err(|e| e.to_string())
            };
            let (covers_migrated, changed_paths) =
                if is_startup && result.is_ok() && !cancel_worker.load(Ordering::Relaxed) {
                    match deduplicate_and_sweep_covers(
                        collections_snapshot.as_deref(),
                        Some(&live_playlist_covers),
                    ) {
                        Ok(dedup) => (dedup.migrated_albums > 0, dedup.changed_paths),
                        Err(err) => {
                            warn!(error = %err, "Cover deduplication/sweep failed");
                            (false, Vec::new())
                        }
                    }
                } else {
                    (false, Vec::new())
                };
            let _ = tx.send(ScanMsg::Done(Some(result.map(|r| ScanOutcome {
                result: r,
                covers_migrated,
                changed_paths,
            }))));
        });
    }
}

pub(crate) fn scan_summary(r: &ScanResult) -> String {
    let mut parts = Vec::new();
    if r.added_tracks > 0 {
        parts.push(format!("{} new", r.added_tracks));
    }
    if r.updated_tracks > 0 {
        parts.push(format!("{} updated", r.updated_tracks));
    }
    if r.removed_tracks > 0 {
        parts.push(format!("{} removed", r.removed_tracks));
    } else if r.removed_albums > 0 {
        parts.push(format!("{} empty albums removed", r.removed_albums));
    }
    if r.covers > 0 {
        parts.push(format!("{} covers", r.covers));
    }
    if r.merged_albums > 0 {
        parts.push(format!("{} split albums joined", r.merged_albums));
    }
    parts.join(", ")
}
