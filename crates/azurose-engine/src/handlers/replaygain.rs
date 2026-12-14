//! ReplayGain scanning through core's in-process `r128` pipeline.
//!
//! Owner decision (2026-12-12): measure with `azurose_core::replaygain::decode::measure_file`
//! (core feature `rg-scan`) and write through `apply_replay_gain_results`; the legacy external
//! `rsgain` runner is only an optional fallback behind the engine feature `rsgain` (off by
//! default), used when the in-process path cannot measure a file.
//!
//! Port of the coordinator half of `legacy/desktop-iced/src/controller/replaygain.rs`; the
//! planning, progress, cancellation, deferred-auto-RG and notice semantics are preserved.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use azurose_core::{ReplayGainPlan, plan_replaygain_batches};
use tokio::sync::mpsc;

mod scan;

use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{NoticeCode, NoticeKind, NoticeParam};
#[cfg(not(feature = "rg-scan"))]
use scan::BatchRunOutcome;
use scan::format_replaygain_notice;
#[cfg(feature = "rg-scan")]
use scan::run_replay_gain_batches;
#[cfg(feature = "rsgain")]
use scan::run_rsgain_fallback;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReplayGainKind {
    Manual,
    Auto,
}

pub(crate) struct ReplayGainOutcome {
    pub(crate) kind: ReplayGainKind,
    pub(crate) tagged_tracks: usize,
    pub(crate) skipped_tracks: usize,
    pub(crate) failed_tracks: usize,
    pub(crate) modified_paths: Vec<PathBuf>,
    /// Files the write-time re-check found playing and left for a later drain.
    pub(crate) deferred_paths: Vec<PathBuf>,
    pub(crate) errors: Vec<String>,
    pub(crate) cancelled: bool,
    pub(crate) deferred_count: usize,
    pub(crate) unsupported_tracks: usize,
    pub(crate) total_planned: usize,
}

pub(crate) enum RgMsg {
    #[cfg_attr(not(feature = "rg-scan"), allow(dead_code))] // only rg-scan emits progress
    Progress {
        completed: usize,
        total: usize,
    },
    Done(Option<ReplayGainOutcome>),
}

/// What an album-scoped ReplayGain request should do, given the current coordinator state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AlbumScanAction {
    /// The album key names no library album.
    Missing,
    /// The album has no tracks.
    Empty,
    /// No ReplayGain scanner is compiled in.
    Unavailable,
    /// A ReplayGain pass is already running.
    Running,
    /// A library scan or tag write is running: remember the album for the drain.
    Queue,
    /// Start now.
    Start,
}

pub(crate) fn album_scan_action(
    album_exists: bool,
    album_empty: bool,
    available: bool,
    replaygain_busy: bool,
    scan_busy: bool,
    tags_busy: bool,
) -> AlbumScanAction {
    if !album_exists {
        AlbumScanAction::Missing
    } else if album_empty {
        AlbumScanAction::Empty
    } else if !available {
        AlbumScanAction::Unavailable
    } else if replaygain_busy {
        AlbumScanAction::Running
    } else if scan_busy || tags_busy {
        AlbumScanAction::Queue
    } else {
        AlbumScanAction::Start
    }
}

fn queue_manual_paths(state: &mut ReplayGainState, targets: impl IntoIterator<Item = PathBuf>) {
    for path in targets {
        if !state.pending_manual_paths.contains(&path) {
            state.pending_manual_paths.push(path);
        }
    }
}

pub(crate) struct ReplayGainState {
    pub(crate) cancel: Option<Arc<AtomicBool>>,
    pub(crate) msg_rx: Option<mpsc::UnboundedReceiver<RgMsg>>,
    pub(crate) active_paths: HashSet<PathBuf>,
    /// The coordinator's active-playback paths, published while a scan runs: the worker re-checks
    /// them before writing each batch so a file that started playing is deferred.
    pub(crate) active_playback: Arc<Mutex<HashSet<PathBuf>>>,
    pub(crate) pending_full: bool,
    /// One album's tracks queued by `ScanReplayGainAlbum` while a scan or tag write is running.
    pub(crate) pending_manual_paths: Vec<PathBuf>,
    pub(crate) pending_paths: Vec<PathBuf>,
    pub(crate) deferred_paths: Vec<PathBuf>,
    pub(crate) missing_warned: bool,
}

impl ReplayGainState {
    pub(crate) fn new() -> Self {
        Self {
            cancel: None,
            msg_rx: None,
            active_paths: HashSet::new(),
            active_playback: Arc::new(Mutex::new(HashSet::new())),
            pending_full: false,
            pending_manual_paths: Vec::new(),
            pending_paths: Vec::new(),
            deferred_paths: Vec::new(),
            missing_warned: false,
        }
    }
}

/// Whether any ReplayGain measurement backend is compiled in.
pub(crate) fn replay_gain_available() -> bool {
    cfg!(feature = "rg-scan") || cfg!(feature = "rsgain")
}

impl Coordinator {
    pub(crate) fn is_scan_or_rg_busy(&self) -> bool {
        // WP6.4 review: a platform ReplayGain apply rewrites the same files tag writes
        // touch, so it counts as busy everywhere a scan/ReplayGain scan does.
        self.library.scan_cancel.is_some()
            || self.replaygain.cancel.is_some()
            || self.library.rg_apply_pending
    }

    /// Availability replaces the old rsgain tool probe.
    pub(crate) fn spawn_rsgain_probe(&mut self, warn_if_missing: bool) {
        let available = replay_gain_available();
        self.emit(EventKind::Audio(event::audio::Event::ReplayGainStatus {
            available,
        }));
        if available {
            self.replaygain.missing_warned = false;
        } else if warn_if_missing
            && self.settings.auto_replay_gain
            && !self.replaygain.missing_warned
        {
            self.replaygain.missing_warned = true;
            self.notice_coded(
                NoticeKind::Warn,
                "Automatic ReplayGain · no ReplayGain scanner is compiled in",
                Some(NoticeCode::ReplayGainNotAvailable),
                Vec::new(),
            );
        }
    }

    pub(crate) fn cancel_replay_gain(&mut self) {
        self.replaygain.pending_full = false;
        self.replaygain.pending_manual_paths.clear();
        self.replaygain.pending_paths.clear();
        if let Some(cancel) = &self.replaygain.cancel {
            cancel.store(true, Ordering::Release);
        }
    }

    pub(crate) fn active_playback_paths(&self) -> HashSet<PathBuf> {
        let mut active = HashSet::new();
        if self.is_playing
            && let Some(local) = self.queue.current().and_then(|t| t.local_track())
        {
            active.insert(PathBuf::from(&local.file_path));
        }
        if let Some(ap) = self.crossfade.active_target_path() {
            active.insert(PathBuf::from(ap));
        }
        for p in &self.library.pending_open_play {
            active.insert(p.clone());
        }
        active
    }

    /// Publishes the active-playback paths for the ReplayGain worker's write-time re-check. Called
    /// when a scan starts and on the 1 s housekeeping tick while one runs, so a track that starts
    /// playing during the scan is deferred before its batch is written.
    pub(crate) fn refresh_active_playback_watch(&self) {
        if self.replaygain.cancel.is_none() {
            return;
        }
        let active = self.active_playback_paths();
        match self.replaygain.active_playback.lock() {
            Ok(mut shared) => *shared = active,
            Err(poisoned) => *poisoned.into_inner() = active,
        }
    }

    pub(crate) fn scan_replay_gain_library(&mut self) {
        if self.albums.is_empty() {
            self.notice_coded(
                NoticeKind::Info,
                "ReplayGain · library is empty",
                Some(NoticeCode::ReplayGainEmpty),
                Vec::new(),
            );
            return;
        }
        if !replay_gain_available() {
            self.notice_coded(
                NoticeKind::Error,
                "ReplayGain failed · no ReplayGain scanner is compiled in",
                Some(NoticeCode::ReplayGainNotAvailable),
                Vec::new(),
            );
            return;
        }
        if self.replaygain.cancel.is_some() {
            self.notice_coded(
                NoticeKind::Info,
                "ReplayGain in progress",
                Some(NoticeCode::ScanInProgress),
                vec![NoticeParam::new("operation", "replay_gain")],
            );
            return;
        }
        if self.library.scan_cancel.is_some()
            || self.tags.in_flight
            || self.library.rg_apply_pending
        {
            // WP6.4 review nit: defer behind a platform ReplayGain apply too (pending
            // flag), instead of reaching start_replay_gain's busy guard and dropping.
            self.replaygain.pending_full = true;
            self.notice_coded(
                NoticeKind::Info,
                "Scan in progress · ReplayGain queued",
                Some(NoticeCode::ScanInProgress),
                vec![NoticeParam::new("operation", "replay_gain")],
            );
            return;
        }
        self.start_replay_gain(ReplayGainKind::Manual, None);
    }

    /// Album-scoped ReplayGain scan (GAP-E7): one album's files through the same planner, worker,
    /// progress events and notices as the library-wide scan. It writes tags exactly like the
    /// existing scan (ADR 0003 R3/R4); the scope only narrows the target set.
    pub(crate) fn scan_replay_gain_album(&mut self, album_key: &str) {
        let album = self
            .albums
            .iter()
            .find(|album| crate::protocol::query::album_key(&album.name, &album.artist) == album_key);
        let action = album_scan_action(
            album.is_some(),
            album.is_some_and(|album| album.tracks.is_empty()),
            replay_gain_available(),
            self.replaygain.cancel.is_some(),
            self.library.scan_cancel.is_some(),
            self.tags.in_flight,
        );
        match action {
            AlbumScanAction::Missing => {
                self.notice_coded(
                    NoticeKind::Error,
                    "ReplayGain · album not found",
                    Some(NoticeCode::ReplayGainAlbumNotFound),
                    vec![NoticeParam::new("album", album_key)],
                );
            }
            AlbumScanAction::Empty => {
                self.notice_coded(
                    NoticeKind::Info,
                    "ReplayGain · album is empty",
                    Some(NoticeCode::ReplayGainEmpty),
                    vec![NoticeParam::new("album", album_key)],
                );
            }
            AlbumScanAction::Unavailable => {
                self.notice_coded(
                    NoticeKind::Error,
                    "ReplayGain failed · no ReplayGain scanner is compiled in",
                    Some(NoticeCode::ReplayGainNotAvailable),
                    Vec::new(),
                );
            }
            AlbumScanAction::Running => {
                self.notice_coded(
                NoticeKind::Info,
                "ReplayGain in progress",
                Some(NoticeCode::ScanInProgress),
                vec![NoticeParam::new("operation", "replay_gain")],
            );
            }
            AlbumScanAction::Queue => {
                let targets = album
                    .expect("an existing album for a queued scan")
                    .tracks
                    .iter()
                    .map(|track| PathBuf::from(&track.file_path));
                queue_manual_paths(&mut self.replaygain, targets);
                self.notice_coded(
                NoticeKind::Info,
                "Scan in progress · ReplayGain queued",
                Some(NoticeCode::ScanInProgress),
                vec![NoticeParam::new("operation", "replay_gain")],
            );
            }
            AlbumScanAction::Start => {
                let targets: HashSet<PathBuf> = album
                    .expect("an existing album for a started scan")
                    .tracks
                    .iter()
                    .map(|track| PathBuf::from(&track.file_path))
                    .collect();
                self.start_replay_gain(ReplayGainKind::Manual, Some(targets));
            }
        }
    }

    pub(crate) fn queue_auto_replay_gain(&mut self, paths: Vec<PathBuf>) {
        for p in paths {
            if azurose_core::is_rsgain_supported(&p) && !self.replaygain.pending_paths.contains(&p)
            {
                self.replaygain.pending_paths.push(p);
            }
        }
    }

    pub(crate) fn try_drain_deferred_replay_gain(&mut self) {
        if self.shutting_down
            || self.replaygain.deferred_paths.is_empty()
            || self.is_scan_or_rg_busy()
            || self.tags.in_flight
        {
            return;
        }
        let active = self.active_playback_paths();
        let targets: HashSet<PathBuf> = self.replaygain.deferred_paths.iter().cloned().collect();
        let plan = plan_replaygain_batches(&self.albums, Some(&targets), &active);
        if plan.batches.is_empty() {
            self.replaygain.deferred_paths = plan.deferred_paths;
            return;
        }
        self.replaygain.deferred_paths.clear();
        self.start_replay_gain_with_plan(ReplayGainKind::Auto, plan);
    }

    pub(crate) fn start_replay_gain(
        &mut self,
        kind: ReplayGainKind,
        target_paths: Option<HashSet<PathBuf>>,
    ) {
        if self.shutting_down || self.is_scan_or_rg_busy() || self.tags.in_flight {
            return;
        }
        let plan = plan_replaygain_batches(
            &self.albums,
            target_paths.as_ref(),
            &self.active_playback_paths(),
        );
        self.start_replay_gain_with_plan(kind, plan);
    }

    fn start_replay_gain_with_plan(&mut self, kind: ReplayGainKind, plan: ReplayGainPlan) {
        for p in &plan.deferred_paths {
            if !self.replaygain.deferred_paths.contains(p) {
                self.replaygain.deferred_paths.push(p.clone());
            }
        }
        let total_planned = plan.total_tracks();
        let deferred_count = plan.deferred_paths.len();
        let unsupported_tracks = plan.unsupported_tracks;

        if plan.batches.is_empty() {
            if kind == ReplayGainKind::Manual {
                if deferred_count > 0 {
                    self.notice_coded(
                        NoticeKind::Info,
                        "ReplayGain · playing album deferred until track changes",
                        Some(NoticeCode::ReplayGainFinished),
                        vec![NoticeParam::new("deferred", deferred_count.to_string())],
                    );
                } else if unsupported_tracks > 0 {
                    self.notice_coded(
                        NoticeKind::Info,
                        "ReplayGain complete · no supported tracks",
                        Some(NoticeCode::ReplayGainFinished),
                        vec![NoticeParam::new(
                            "unsupported",
                            unsupported_tracks.to_string(),
                        )],
                    );
                } else {
                    self.notice_coded(
                NoticeKind::Info,
                "ReplayGain · library is empty",
                Some(NoticeCode::ReplayGainEmpty),
                Vec::new(),
            );
                }
            }
            return;
        }

        self.replaygain.active_paths = plan.all_batch_paths();
        let report_skips = kind == ReplayGainKind::Manual;
        if report_skips {
            self.notice_coded(
                NoticeKind::Info,
                "ReplayGain started",
                Some(NoticeCode::ReplayGainStarted),
                Vec::new(),
            );
            self.emit(EventKind::Library(event::library::Event::ScanProgress {
                phase: "replaygain".to_owned(),
                scanned: 0,
                total: total_planned,
            }));
        }

        #[cfg(feature = "rsgain")]
        let threads = self.render_tier.scan_threads;
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = Arc::clone(&cancel);
        let active_watch = Arc::clone(&self.replaygain.active_playback);
        let (tx, rx) = mpsc::unbounded_channel();
        self.replaygain.cancel = Some(cancel);
        self.replaygain.msg_rx = Some(rx);
        self.refresh_active_playback_watch();

        tokio::task::spawn_blocking(move || {
            #[cfg(feature = "rg-scan")]
            #[cfg_attr(not(feature = "rsgain"), allow(unused_mut))]
            let mut run = run_replay_gain_batches(
                &plan.batches,
                &cancel_worker,
                move || match active_watch.lock() {
                    Ok(active) => active.clone(),
                    Err(poisoned) => poisoned.into_inner().clone(),
                },
                |completed, total| {
                    if report_skips {
                        let _ = tx.send(RgMsg::Progress { completed, total });
                    }
                },
            );
            #[cfg(not(feature = "rg-scan"))]
            #[allow(unused_mut)]
            let mut run = BatchRunOutcome {
                tagged: 0,
                skipped: 0,
                failed: plan.total_tracks(),
                deferred_paths: Vec::new(),
                modified_paths: Vec::new(),
                decode_failed_paths: plan
                    .batches
                    .iter()
                    .flat_map(|b| b.files.iter().cloned())
                    .collect(),
                errors: vec!["the in-process ReplayGain decoder is not compiled in".to_owned()],
                cancelled: false,
            };
            #[cfg(not(feature = "rg-scan"))]
            let _ = &cancel_worker;
            #[cfg(not(feature = "rg-scan"))]
            let _ = &active_watch;

            // Optional fallback: only files the in-process path could not measure.
            #[cfg(feature = "rsgain")]
            if !cancel_worker.load(Ordering::Relaxed) {
                let decode_failed = run.decode_failed_paths.len();
                let fallback: Vec<azurose_core::ReplayGainBatch> = plan
                    .batches
                    .iter()
                    .filter_map(|batch| {
                        let files: Vec<PathBuf> = batch
                            .files
                            .iter()
                            .filter(|p| run.decode_failed_paths.contains(p))
                            .cloned()
                            .collect();
                        (!files.is_empty()).then_some(azurose_core::ReplayGainBatch {
                            files,
                            album_mode: batch.album_mode,
                        })
                    })
                    .collect();
                if !fallback.is_empty() {
                    let fb = run_rsgain_fallback(&fallback, threads, &cancel_worker);
                    run.errors.clear();
                    run.tagged += fb.tagged;
                    run.skipped += fb.skipped;
                    run.failed = run.failed.saturating_sub(decode_failed) + fb.failed;
                    run.modified_paths.extend(fb.modified_paths);
                    run.errors.extend(fb.errors);
                    run.cancelled |= fb.cancelled;
                }
            }

            let _ = tx.send(RgMsg::Done(Some(ReplayGainOutcome {
                kind,
                tagged_tracks: run.tagged,
                skipped_tracks: run.skipped,
                failed_tracks: run.failed,
                modified_paths: run.modified_paths,
                deferred_paths: run.deferred_paths,
                errors: run.errors,
                cancelled: run.cancelled,
                deferred_count,
                unsupported_tracks,
                total_planned,
            })));
        });
    }

    pub(crate) async fn handle_rg_msg(&mut self, msg: Option<RgMsg>) {
        match msg {
            Some(RgMsg::Progress { completed, total }) => {
                if completed <= total {
                    self.emit(EventKind::Library(event::library::Event::ScanProgress {
                        phase: "replaygain".to_owned(),
                        scanned: completed,
                        total,
                    }));
                }
            }
            Some(RgMsg::Done(done)) => self.handle_replay_gain_done(done).await,
            None => {
                self.replaygain.msg_rx = None;
                self.replaygain.cancel = None;
            }
        }
    }

    pub(crate) async fn handle_replay_gain_done(&mut self, done: Option<ReplayGainOutcome>) {
        self.replaygain.cancel = None;
        self.replaygain.msg_rx = None;
        self.replaygain.active_paths.clear();
        let cancelled = done.as_ref().is_some_and(|o| o.cancelled);
        self.emit(EventKind::Library(event::library::Event::ScanFinished {
            cancelled,
        }));

        if let Some(outcome) = done {
            let now = Instant::now();
            for p in &outcome.modified_paths {
                self.library.suppress_watch_paths.insert(p.clone(), now);
            }
            // The write-time re-check deferred albums that started playing: queue them for the
            // regular deferred drain instead of writing under the player.
            let mut outcome = outcome;
            for p in &outcome.deferred_paths {
                if !self.replaygain.deferred_paths.contains(p) {
                    self.replaygain.deferred_paths.push(p.clone());
                }
            }
            outcome.deferred_count += outcome.deferred_paths.len();
            if let Some((kind, text, code, params)) =
                format_replaygain_notice(&outcome, self.replaygain.missing_warned)
            {
                if !replay_gain_available() && outcome.kind == ReplayGainKind::Auto {
                    self.replaygain.missing_warned = true;
                }
                self.notice_coded(kind, text, Some(code), params);
            }
            if outcome.tagged_tracks > 0 || outcome.failed_tracks > 0 {
                // The library cache changed (written gains or the write-failed marker);
                // clients should re-read the affected rows.
                self.reload_library(false).await;
            }
        }
        self.drain_pending_work().await;
    }

    pub(crate) fn shutdown_replay_gain(&mut self) {
        self.cancel_replay_gain();
        self.replaygain.msg_rx = None;
        self.replaygain.active_paths.clear();
    }
}

#[cfg(test)]
mod tests;
