//! In-process ReplayGain measurement and the optional `rsgain` fallback.
//!
//! Split from [`super::replaygain`] to keep files under the 600-line rule. Kept free of the
//! coordinator so the integration test can drive the pipeline directly.

use std::collections::HashSet;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use azurose_core::{
    ReplayGainBatch, RgAccess, RgAlbumJob, RgApplyReport, RgOutcome as CoreRgOutcome,
    RgTrackMeasure, RgWriteAccess, TrackLocator, apply_replay_gain_results,
};

use super::{ReplayGainKind, ReplayGainOutcome, replay_gain_available};
use crate::protocol::types::{NoticeCode, NoticeKind, NoticeParam};

/// The platform gate for core's apply pipeline: a plain path backend with a read-only check.
#[cfg_attr(not(feature = "rg-scan"), allow(dead_code))] // only the in-process apply path builds it
struct EngineRgAccess;

impl RgWriteAccess for EngineRgAccess {
    fn check(&self, id: &str) -> RgAccess {
        match std::fs::metadata(TrackLocator::path(id)) {
            Ok(meta) if meta.permissions().readonly() => RgAccess::ReadOnly,
            _ => RgAccess::Writable,
        }
    }

    fn open_rw(&self, _id: &str) -> Option<File> {
        None
    }
}

#[cfg(feature = "rg-scan")]
fn measure_file(path: &Path) -> Result<azurose_core::r128::R128TrackResult, String> {
    azurose_core::replaygain::decode::measure_file(path).map_err(|e| e.to_string())
}

#[cfg(not(feature = "rg-scan"))]
#[allow(dead_code)] // kept in parity with the `rg-scan` build; callers are gated out without it
fn measure_file(_path: &Path) -> Result<azurose_core::r128::R128TrackResult, String> {
    Err("the in-process ReplayGain decoder is not compiled in".to_owned())
}

fn outcome_params(outcome: &ReplayGainOutcome) -> Vec<NoticeParam> {
    vec![
        NoticeParam::new("tagged", outcome.tagged_tracks.to_string()),
        NoticeParam::new("skipped", outcome.skipped_tracks.to_string()),
        NoticeParam::new("deferred", outcome.deferred_count.to_string()),
        NoticeParam::new("failed", outcome.failed_tracks.to_string()),
    ]
}

pub(crate) fn format_replaygain_notice(
    outcome: &ReplayGainOutcome,
    missing_warned: bool,
) -> Option<(NoticeKind, String, NoticeCode, Vec<NoticeParam>)> {
    if outcome.cancelled {
        // A manual cancel keeps the batches already written: report them as the partial outcome.
        return (outcome.kind == ReplayGainKind::Manual && outcome.tagged_tracks > 0).then(|| {
            (
                NoticeKind::Info,
                format!(
                    "ReplayGain cancelled · {} tagged, changes kept",
                    outcome.tagged_tracks
                ),
                NoticeCode::ReplayGainCancelled,
                vec![NoticeParam::new("tagged", outcome.tagged_tracks.to_string())],
            )
        });
    }
    if outcome.tagged_tracks == 0
        && outcome.failed_tracks == 0
        && outcome.skipped_tracks == 0
        && !replay_gain_available()
    {
        return match outcome.kind {
            ReplayGainKind::Manual => Some((
                NoticeKind::Error,
                "ReplayGain failed · no ReplayGain scanner is compiled in".to_owned(),
                NoticeCode::ReplayGainNotAvailable,
                Vec::new(),
            )),
            ReplayGainKind::Auto => (!missing_warned).then(|| {
                (
                    NoticeKind::Warn,
                    "Automatic ReplayGain · no ReplayGain scanner is compiled in".to_owned(),
                    NoticeCode::ReplayGainNotAvailable,
                    Vec::new(),
                )
            }),
        };
    }
    match outcome.kind {
        ReplayGainKind::Manual => {
            if outcome.tagged_tracks > 0 {
                let mut parts = vec![format!("{} tagged", outcome.tagged_tracks)];
                if outcome.skipped_tracks > 0 {
                    parts.push(format!("{} skipped", outcome.skipped_tracks));
                }
                if outcome.deferred_count > 0 {
                    parts.push(format!("{} deferred", outcome.deferred_count));
                }
                if outcome.failed_tracks > 0 {
                    parts.push(format!("{} failed", outcome.failed_tracks));
                }
                let kind = if outcome.failed_tracks > 0 {
                    NoticeKind::Warn
                } else {
                    NoticeKind::Success
                };
                Some((
                    kind,
                    format!("ReplayGain complete · {}", parts.join(", ")),
                    NoticeCode::ReplayGainFinished,
                    outcome_params(outcome),
                ))
            } else if outcome.failed_tracks > 0 {
                let detail = outcome
                    .errors
                    .first()
                    .map(String::as_str)
                    .unwrap_or("check logs");
                Some((
                    NoticeKind::Error,
                    format!("ReplayGain failed · {detail}"),
                    NoticeCode::ReplayGainFailed,
                    vec![NoticeParam::new("error", detail.to_owned())],
                ))
            } else if outcome.deferred_count > 0 {
                Some((
                    NoticeKind::Info,
                    "ReplayGain · playing album deferred until track changes".to_owned(),
                    NoticeCode::ReplayGainFinished,
                    outcome_params(outcome),
                ))
            } else if outcome.unsupported_tracks > 0 && outcome.total_planned == 0 {
                Some((
                    NoticeKind::Info,
                    "ReplayGain complete · no supported tracks".to_owned(),
                    NoticeCode::ReplayGainFinished,
                    outcome_params(outcome),
                ))
            } else {
                Some((
                    NoticeKind::Info,
                    "ReplayGain complete · all tracks already tagged".to_owned(),
                    NoticeCode::ReplayGainFinished,
                    outcome_params(outcome),
                ))
            }
        }
        ReplayGainKind::Auto => {
            if outcome.tagged_tracks > 0 {
                let mut parts = vec![format!("{} tagged", outcome.tagged_tracks)];
                if outcome.skipped_tracks > 0 {
                    parts.push(format!("{} skipped", outcome.skipped_tracks));
                }
                if outcome.deferred_count > 0 {
                    parts.push(format!("{} deferred", outcome.deferred_count));
                }
                if outcome.failed_tracks > 0 {
                    parts.push(format!("{} failed", outcome.failed_tracks));
                }
                let kind = if outcome.failed_tracks > 0 {
                    NoticeKind::Warn
                } else {
                    NoticeKind::Success
                };
                Some((
                    kind,
                    format!("ReplayGain applied · {}", parts.join(", ")),
                    NoticeCode::ReplayGainFinished,
                    outcome_params(outcome),
                ))
            } else if outcome.failed_tracks > 0 {
                let detail = outcome
                    .errors
                    .first()
                    .map(String::as_str)
                    .unwrap_or("check logs");
                Some((
                    NoticeKind::Error,
                    format!("ReplayGain failed · {detail}"),
                    NoticeCode::ReplayGainFailed,
                    vec![NoticeParam::new("error", detail.to_owned())],
                ))
            } else {
                None
            }
        }
    }
}

/// One scan's outcome, built batch by batch by [`run_replay_gain_batches`].
pub(crate) struct BatchRunOutcome {
    pub(crate) tagged: usize,
    pub(crate) skipped: usize,
    pub(crate) failed: usize,
    /// Files a write-time re-check found playing: they are deferred exactly like the plan-time
    /// deferral and the coordinator retries them once playback moves on.
    pub(crate) deferred_paths: Vec<PathBuf>,
    pub(crate) modified_paths: Vec<PathBuf>,
    #[cfg_attr(not(feature = "rsgain"), allow(dead_code))] // only the rsgain fallback consumes the list
    pub(crate) decode_failed_paths: Vec<PathBuf>,
    pub(crate) errors: Vec<String>,
    pub(crate) cancelled: bool,
}

/// Measures and applies batches in process, one album batch at a time.
///
/// Applying right after each batch is measured makes the write phase cancellable between batches:
/// a cancel keeps the tags already written and reports the partial counts. `active` is re-queried
/// before every write, so a file that started playing during the scan is deferred instead of being
/// rewritten under the player. Kept free of the coordinator so the ReplayGain integration test can
/// drive it directly.
#[cfg_attr(not(feature = "rg-scan"), allow(dead_code))] // the rg-scan handler is its only caller
pub(crate) fn run_replay_gain_batches(
    batches: &[ReplayGainBatch],
    cancel: &AtomicBool,
    mut active: impl FnMut() -> HashSet<PathBuf>,
    mut progress: impl FnMut(usize, usize),
) -> BatchRunOutcome {
    let total: usize = batches.iter().map(|b| b.files.len()).sum();
    let mut outcome = BatchRunOutcome {
        tagged: 0,
        skipped: 0,
        failed: 0,
        deferred_paths: Vec::new(),
        modified_paths: Vec::new(),
        decode_failed_paths: Vec::new(),
        errors: Vec::new(),
        cancelled: false,
    };
    let mut decode_failed: HashSet<String> = HashSet::new();
    let mut completed = 0usize;
    let access = EngineRgAccess;

    for (index, batch) in batches.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            outcome.cancelled = true;
            break;
        }
        // Album batches skip only when every file already carries the album tags (rsgain's
        // whole-batch `-S` check); otherwise the whole album is measured so the pool has every
        // track. Track-only batches are single `Unknown Album` files and skip an already tagged one.
        if batch.files.iter().all(|path| {
            let file = TrackLocator::path(&path.to_string_lossy());
            azurose_core::has_replaygain_tags(&file, batch.album_mode)
        }) {
            completed += batch.files.len();
            outcome.skipped += batch.files.len();
            progress(completed, total);
            continue;
        }

        let mut tracks = Vec::with_capacity(batch.files.len());
        let mut interrupted = false;
        for path in &batch.files {
            if cancel.load(Ordering::Relaxed) {
                interrupted = true;
                break;
            }
            let id = path.to_string_lossy().into_owned();
            match measure_file(&TrackLocator::path(&id)) {
                Ok(result) => tracks.push(RgTrackMeasure::measured(id, result)),
                Err(error) => {
                    decode_failed.insert(id.clone());
                    tracks.push(RgTrackMeasure::failed(id, error));
                }
            }
            completed += 1;
            progress(completed, total);
        }
        if interrupted {
            // A half-measured album must not be written: its pooled gain would miss the rest.
            outcome.cancelled = true;
            break;
        }

        // The next batch's write must not touch a file that is playing now, even though the plan
        // found it idle (the same rule as the plan-time deferral: an album moves together).
        let playing = active();
        if batch.files.iter().any(|path| playing.contains(path)) {
            for path in &batch.files {
                if !outcome.deferred_paths.contains(path) {
                    outcome.deferred_paths.push(path.clone());
                }
            }
            continue;
        }

        let job = RgAlbumJob {
            album_mode: batch.album_mode,
            tracks,
        };
        match apply_replay_gain_results(std::slice::from_ref(&job), &access, false) {
            Ok(report) => apply_report_to_outcome(&report, &decode_failed, &mut outcome),
            Err(error) => {
                outcome.failed += batches[index..].iter().map(|b| b.files.len()).sum::<usize>();
                outcome.errors.push(error.to_string());
                break;
            }
        }
    }

    outcome.decode_failed_paths = decode_failed.iter().map(PathBuf::from).collect();
    outcome
}

#[cfg_attr(not(feature = "rg-scan"), allow(dead_code))] // only the in-process apply path calls it
fn apply_report_to_outcome(
    report: &RgApplyReport,
    decode_failed: &HashSet<String>,
    outcome: &mut BatchRunOutcome,
) {
    for file in &report.files {
        match &file.outcome {
            CoreRgOutcome::Written => {
                outcome.tagged += 1;
                outcome.modified_paths.push(PathBuf::from(&file.id));
            }
            CoreRgOutcome::WriteFailed(error) => {
                outcome.failed += 1;
                outcome.errors.push(error.clone());
            }
            CoreRgOutcome::NeedsPermission => {
                outcome.failed += 1;
                outcome
                    .errors
                    .push("the file needs a user-facing write grant".to_owned());
            }
            CoreRgOutcome::Skipped(reason) => {
                if decode_failed.contains(&file.id) {
                    outcome.failed += 1;
                    outcome.errors.push(reason.clone());
                } else {
                    outcome.skipped += 1;
                }
            }
        }
    }
}

#[cfg(feature = "rsgain")]
pub(super) fn run_rsgain_fallback(
    batches: &[ReplayGainBatch],
    threads: usize,
    cancel: &AtomicBool,
) -> BatchRunOutcome {
    use azurose_core::{ReplayGainOptions, run_replaygain_scan};

    let mut outcome = BatchRunOutcome {
        tagged: 0,
        skipped: 0,
        failed: 0,
        deferred_paths: Vec::new(),
        modified_paths: Vec::new(),
        decode_failed_paths: Vec::new(),
        errors: Vec::new(),
        cancelled: false,
    };
    match run_replaygain_scan(
        batches,
        &ReplayGainOptions {
            max_threads: Some(threads),
            skip_existing: true,
            binary: None,
            report_skips_as_progress: false,
        },
        Some(cancel),
        None,
    ) {
        Ok(result) => {
            outcome.tagged = result.tagged_tracks;
            outcome.skipped = result.skipped_tracks;
            outcome.failed = result.failed_tracks;
            outcome.modified_paths = result.modified_paths;
            outcome.errors = result.errors;
            outcome.cancelled = result.cancelled;
        }
        Err(error) => {
            outcome.failed = batches.iter().map(|b| b.files.len()).sum();
            outcome.errors.push(error.to_string());
        }
    }
    outcome
}
