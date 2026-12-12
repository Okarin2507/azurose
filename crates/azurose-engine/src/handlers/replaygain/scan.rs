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
    RgTrackMeasure, RgWriteAccess, apply_replay_gain_results,
};

use super::{ReplayGainKind, ReplayGainOutcome, replay_gain_available};
use crate::protocol::types::NoticeKind;

/// The platform gate for core's apply pipeline: a plain path backend with a read-only check.
#[cfg_attr(not(feature = "rg-scan"), allow(dead_code))] // only the in-process apply path builds it
struct EngineRgAccess;

impl RgWriteAccess for EngineRgAccess {
    fn check(&self, id: &str) -> RgAccess {
        match std::fs::metadata(id) {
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
#[allow(dead_code)] // the external rsgain fallback still calls the stub without `rg-scan`
fn measure_file(_path: &Path) -> Result<azurose_core::r128::R128TrackResult, String> {
    Err("the in-process ReplayGain decoder is not compiled in".to_owned())
}

pub(crate) fn format_replaygain_notice(
    outcome: &ReplayGainOutcome,
    missing_warned: bool,
) -> Option<(NoticeKind, String)> {
    if outcome.cancelled {
        return None;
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
            )),
            ReplayGainKind::Auto => (!missing_warned).then(|| {
                (
                    NoticeKind::Warn,
                    "Automatic ReplayGain · no ReplayGain scanner is compiled in".to_owned(),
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
                Some((kind, format!("ReplayGain complete · {}", parts.join(", "))))
            } else if outcome.failed_tracks > 0 {
                let detail = outcome
                    .errors
                    .first()
                    .map(String::as_str)
                    .unwrap_or("check logs");
                Some((NoticeKind::Error, format!("ReplayGain failed · {detail}")))
            } else if outcome.deferred_count > 0 {
                Some((
                    NoticeKind::Info,
                    "ReplayGain · playing album deferred until track changes".to_owned(),
                ))
            } else if outcome.unsupported_tracks > 0 && outcome.total_planned == 0 {
                Some((
                    NoticeKind::Info,
                    "ReplayGain complete · no supported tracks".to_owned(),
                ))
            } else {
                Some((
                    NoticeKind::Info,
                    "ReplayGain complete · all tracks already tagged".to_owned(),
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
                Some((kind, format!("ReplayGain applied · {}", parts.join(", "))))
            } else if outcome.failed_tracks > 0 {
                let detail = outcome
                    .errors
                    .first()
                    .map(String::as_str)
                    .unwrap_or("check logs");
                Some((NoticeKind::Error, format!("ReplayGain failed · {detail}")))
            } else {
                None
            }
        }
    }
}

/// One scan's measured outcome, built by [`run_replay_gain_batches`].
pub(crate) struct BatchRunOutcome {
    pub(crate) tagged: usize,
    pub(crate) skipped: usize,
    pub(crate) failed: usize,
    pub(crate) modified_paths: Vec<PathBuf>,
    #[cfg_attr(not(feature = "rsgain"), allow(dead_code))] // only the rsgain fallback consumes the list
    pub(crate) decode_failed_paths: Vec<PathBuf>,
    pub(crate) errors: Vec<String>,
    pub(crate) cancelled: bool,
}

/// Measures every batch in process and applies the results through core's pipeline.
///
/// Kept free of the coordinator so the ReplayGain integration test can drive it directly.
#[cfg_attr(not(feature = "rg-scan"), allow(dead_code))] // the rg-scan handler is its only caller
pub(crate) fn run_replay_gain_batches(
    batches: &[ReplayGainBatch],
    cancel: &AtomicBool,
    mut progress: impl FnMut(usize, usize),
) -> BatchRunOutcome {
    let total: usize = batches.iter().map(|b| b.files.len()).sum();
    let mut jobs: Vec<RgAlbumJob> = Vec::with_capacity(batches.len());
    let mut decode_failed: HashSet<String> = HashSet::new();
    let mut completed = 0usize;
    let mut skipped_existing = 0usize;
    let mut cancelled = false;

    for batch in batches {
        let mut tracks = Vec::with_capacity(batch.files.len());
        for path in &batch.files {
            if cancel.load(Ordering::Relaxed) {
                cancelled = true;
                break;
            }
            if azurose_core::has_replaygain_tags(path, batch.album_mode) {
                completed += 1;
                skipped_existing += 1;
                progress(completed, total);
                continue;
            }
            let id = path.to_string_lossy().into_owned();
            match measure_file(path) {
                Ok(result) => tracks.push(RgTrackMeasure::measured(id, result)),
                Err(error) => {
                    decode_failed.insert(id.clone());
                    tracks.push(RgTrackMeasure::failed(id, error));
                }
            }
            completed += 1;
            progress(completed, total);
        }
        if cancelled {
            break;
        }
        jobs.push(RgAlbumJob { tracks });
    }

    if cancelled {
        return BatchRunOutcome {
            tagged: 0,
            skipped: 0,
            failed: 0,
            modified_paths: Vec::new(),
            decode_failed_paths: Vec::new(),
            errors: Vec::new(),
            cancelled: true,
        };
    }

    let mut outcome = BatchRunOutcome {
        tagged: 0,
        skipped: skipped_existing,
        failed: 0,
        modified_paths: Vec::new(),
        decode_failed_paths: decode_failed.iter().map(PathBuf::from).collect(),
        errors: Vec::new(),
        cancelled: false,
    };
    let access = EngineRgAccess;
    let report: RgApplyReport = match apply_replay_gain_results(&jobs, &access, false) {
        Ok(report) => report,
        Err(error) => {
            outcome.failed = jobs.iter().map(|job| job.tracks.len()).sum();
            outcome.errors.push(error.to_string());
            return outcome;
        }
    };
    apply_report_to_outcome(&report, &decode_failed, &mut outcome);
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
