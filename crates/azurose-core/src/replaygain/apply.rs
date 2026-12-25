//! ReplayGain apply pipeline: measured `r128` results to file tags and the library cache.
//!
//! This is the decoder-agnostic part after measurement (ADR 0003 R2-R4). The platform measures
//! loudness (Android `MediaCodec`; Symphonia's `decode::measure_file` behind `rg-scan` on
//! desktop) and hands the results to [`apply_replay_gain_results`], which:
//!
//! 1. computes the track gain and the pooled album gain with clip prevention (`-c p` semantics;
//!    [`crate::r128::track_gain_with_clip_prevention`]);
//! 2. asks the platform's [`RgWriteAccess`] gate whether the file can be written, and writes the
//!    tags through [`TagWriter`] — the path backend for a real path, the fd backend when the gate
//!    supplies an open descriptor (Android SAF, iOS security-scoped URL);
//! 3. applies every result to `library.json` in ONE atomic save: the gain cache, the
//!    write-failed marker, and the refreshed stamps of a successful write.
//!
//! A file that cannot be written (read-only, refused permission, or an error on either backend)
//! gets a per-file outcome; the rest of the batch continues. Its **new** cached value and
//! `replayGainWriteFailed` stay in `library.json`, so the scanner keeps the cache over the stale
//! tag in the file until a later write succeeds (see [`crate::library`] and the scanner).
//!
//! A decoded track with no loudness (shorter than one 400 ms gating block, or fully gated) is a
//! normal track, like rsgain: it is written as track gain 0.00 dB / peak 0.000000, with the
//! pooled album tags of the job (an all-silent album gets album gain 0.0 and peak 0). Only a
//! decode failure or an unresolvable track is skipped.
//!
//! Core never prompts. With `attended = false` (an automatic or background scan) a gate that says
//! [`RgAccess::NeedsPermission`] gets a [`RgOutcome::NeedsPermission`] outcome and the platform is
//! not asked again. With `attended = true` the gate's `check` is called once more after the
//! platform had its chance to ask the user (its second `check` may block on a system dialog and
//! return `Writable`); if it still is not writable the outcome is `NeedsPermission` or
//! `WriteFailed` and the cached value is kept.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::path::{Path, PathBuf};
#[cfg(feature = "fd-io")]
use std::time::UNIX_EPOCH;

use crate::library::{
    LibraryError, LibraryStore, ReplayGainUpdate, ReplayGainUpdateKind, TrackDto,
};
use crate::models::ReplayGain;
use crate::r128::{
    R128TrackResult, album_gain_with_clip_prevention, track_gain_with_clip_prevention,
};
use crate::scanner::{TrackLocator, file_stamp};
use crate::tag_writer::{TagEdit, TagWriter};

use super::ReplayGainTags;

/// Whether the platform can write a track's file right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RgAccess {
    /// The file is writable through the gate.
    Writable,
    /// A user-facing grant is missing. An attended scan may ask for it; an unattended one must not.
    NeedsPermission,
    /// The file cannot be written at all (read-only media, a provider without write support).
    ReadOnly,
}

/// The platform's write-access gate for ReplayGain tags (SAF / MediaStore / iOS security scope).
///
/// `check` is a cheap status query; on `attended` scans core calls it a second time after the
/// platform had its chance to prompt. `open_rw` opens the file for the fd backend, which is how
/// Android SAF and iOS security-scoped files are written; returning `None` means the id is a real
/// path and the path backend is used instead. `open_rw` is only called with feature `fd-io`;
/// without it a gate's descriptor is ignored and every write goes through the path backend. The
/// gate is called from the scan worker thread.
pub trait RgWriteAccess {
    fn check(&self, id: &str) -> RgAccess;
    fn open_rw(&self, id: &str) -> Option<File>;

    /// Scratch directory for the fd backend's backup and work copies (an app-private cache dir on
    /// Android/iOS). The backend needs at least 2x the file size; the platform calls
    /// [`crate::tag_writer::sweep_scratch`] at start-up after a kill.
    fn scratch_dir(&self) -> PathBuf {
        std::env::temp_dir()
    }

    /// The `(mtime_ms, size)` stamp to store after a successful write to `id`.
    ///
    /// The default reads the real path, which is right for the path backend. A gate for logical
    /// ids (SAF, iOS security scope) can override it; the fd backend first tries the written
    /// descriptor's own metadata and falls back to this method.
    fn stamp_after_write(&self, id: &str) -> Option<(i64, i64)> {
        file_stamp(&TrackLocator::path(id))
    }
}

/// One track's measured loudness (or why the platform could not decode it).
#[derive(Debug, Clone)]
pub struct RgTrackMeasure {
    pub id: String,
    /// The decoder runs on the platform, so a decode failure is carried as text and becomes a
    /// per-file [`RgOutcome::Skipped`] reason; it never stops the rest of the album.
    pub result: Result<R128TrackResult, String>,
}

impl RgTrackMeasure {
    pub fn measured(id: impl Into<String>, result: R128TrackResult) -> Self {
        Self {
            id: id.into(),
            result: Ok(result),
        }
    }

    pub fn failed(id: impl Into<String>, error: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            result: Err(error.into()),
        }
    }

    /// The result when a gating block survived. Short or fully gated (silent) tracks contribute
    /// no block energies or peak to album pooling; they are still written as 0.00 dB / 0.000000,
    /// exactly like rsgain.
    fn loudness(&self) -> Option<&R128TrackResult> {
        self.result
            .as_ref()
            .ok()
            .filter(|result| result.integrated_lufs.is_finite())
    }
}

/// One measurement batch. In album mode the album gain is pooled from every successfully measured
/// track, independent of whether that track's tag write later succeeds.
#[derive(Debug, Clone)]
pub struct RgAlbumJob {
    pub tracks: Vec<RgTrackMeasure>,
    /// `true`: album mode (ADR 0003 R3/R4) — write the pooled album gain/peak next to the track
    /// tags. `false`: track-only mode (an `Unknown Album` track) — write and cache the track values
    /// only, leaving album tags already in the file untouched (rsgain's track mode).
    pub album_mode: bool,
}

impl Default for RgAlbumJob {
    fn default() -> Self {
        Self {
            tracks: Vec::new(),
            album_mode: true,
        }
    }
}

impl RgAlbumJob {
    /// An album job: every measured track pools its loudness into the album gain and peak.
    pub fn album(tracks: Vec<RgTrackMeasure>) -> Self {
        Self {
            tracks,
            album_mode: true,
        }
    }

    /// A track-only job (`Unknown Album`): only track tags are written and cached.
    pub fn track_only(tracks: Vec<RgTrackMeasure>) -> Self {
        Self {
            tracks,
            album_mode: false,
        }
    }
}

/// What happened to one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RgOutcome {
    /// The tags were written; the write-failed marker is cleared and the stamps refreshed when
    /// the new stamp is known.
    Written,
    /// The file could not be written; the new value stays cached with the write-failed marker.
    WriteFailed(String),
    /// An unattended scan met a file that needs a user-facing write grant.
    NeedsPermission,
    /// No tags were written and nothing is cached for this track: the decoder failed, or the
    /// track could not be resolved in the library.
    Skipped(String),
}

/// One file's outcome in an [`RgApplyReport`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgFileOutcome {
    pub id: String,
    pub outcome: RgOutcome,
}

/// Per-file outcomes plus their counts, and how many library rows the final save touched.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RgApplyReport {
    pub files: Vec<RgFileOutcome>,
    pub written: usize,
    pub write_failed: usize,
    pub needs_permission: usize,
    pub skipped: usize,
    /// Rows updated by the one atomic `library.json` save.
    pub tracks_updated: usize,
}

impl RgApplyReport {
    /// The outcome recorded for `id`, if the id was part of the jobs.
    pub fn outcome(&self, id: &str) -> Option<&RgOutcome> {
        self.files
            .iter()
            .find(|file| file.id == id)
            .map(|file| &file.outcome)
    }

    fn record(&mut self, id: String, outcome: RgOutcome) {
        match &outcome {
            RgOutcome::Written => self.written += 1,
            RgOutcome::WriteFailed(_) => self.write_failed += 1,
            RgOutcome::NeedsPermission => self.needs_permission += 1,
            RgOutcome::Skipped(_) => self.skipped += 1,
        }
        self.files.push(RgFileOutcome { id, outcome });
    }
}

/// Applies measured ReplayGain results to the files and to `library.json` (ADR 0003 R4).
///
/// Every mapped track is resolved through the library for its path and format. The file write
/// happens before the library save, so a failing library save still leaves the tags in place; the
/// next scan fills the cache from them. A track that is not in the library or failed to decode is
/// skipped; a decoded track without loudness (shorter than one 400 ms block, or fully gated) is a
/// normal track and gets track gain 0.00 dB / peak 0.000000. Each call is one [`LibraryStore`]
/// load and one atomic save under the write lock: pass the jobs that belong together (a scan
/// driver applies one album batch per call so a cancel keeps the earlier writes). A job with
/// `album_mode = false` writes only track tags and caches only track values, leaving album tags
/// already in the file untouched.
pub fn apply_replay_gain_results(
    jobs: &[RgAlbumJob],
    access: &dyn RgWriteAccess,
    attended: bool,
) -> Result<RgApplyReport, LibraryError> {
    let library = LibraryStore::load_raw()?;
    let mut by_id: HashMap<&str, &TrackDto> = HashMap::new();
    for album in library.values() {
        for track in album.tracks.iter().flatten() {
            // A job id is the stored Track id; accept its file path too, since the scanner uses
            // the path as the id on desktop and some callers build measures from paths.
            if let Some(id) = track.id.as_deref().filter(|id| !id.is_empty()) {
                by_id.entry(id).or_insert(track);
            }
            if let Some(path) = track.file_path.as_deref().filter(|path| !path.is_empty()) {
                by_id.entry(path).or_insert(track);
            }
        }
    }

    let mut report = RgApplyReport::default();
    let mut updates = Vec::new();
    let mut seen = HashSet::new();

    for job in jobs {
        let measured: Vec<&R128TrackResult> = job
            .tracks
            .iter()
            .filter_map(RgTrackMeasure::loudness)
            .collect();
        let album = job.album_mode.then(|| {
            if measured.is_empty() {
                // An all-silent album still gets album 0.0 dB / peak 0, like rsgain.
                (0.0, 0.0)
            } else {
                album_gain_with_clip_prevention(measured.iter().copied())
            }
        });

        for track in &job.tracks {
            if !seen.insert(track.id.as_str()) {
                report.record(
                    track.id.clone(),
                    RgOutcome::Skipped("duplicate track in the jobs".to_owned()),
                );
                continue;
            }
            let result = match &track.result {
                Ok(result) => result,
                Err(error) => {
                    report.record(
                        track.id.clone(),
                        RgOutcome::Skipped(format!("decode failed: {error}")),
                    );
                    continue;
                }
            };
            let Some(dto) = by_id.get(track.id.as_str()) else {
                report.record(
                    track.id.clone(),
                    RgOutcome::Skipped("track is not in the library".to_owned()),
                );
                continue;
            };
            let Some(path) = dto
                .file_path
                .as_deref()
                .filter(|path| !path.is_empty())
                .map(TrackLocator::path)
            else {
                report.record(
                    track.id.clone(),
                    RgOutcome::Skipped("track has no file path".to_owned()),
                );
                continue;
            };

            let tags = replay_gain_tags(result, album);
            let cached = cached_gain(&tags);
            let mut state = access.check(&track.id);
            if attended && state == RgAccess::NeedsPermission {
                state = access.check(&track.id);
            }
            match state {
                RgAccess::Writable => match write_tags(&track.id, dto, &path, access, &tags) {
                    Ok(stamp) => {
                        report.record(track.id.clone(), RgOutcome::Written);
                        updates.push(ReplayGainUpdate {
                            id: track.id.clone(),
                            replay_gain: cached,
                            kind: ReplayGainUpdateKind::Written { stamp },
                        });
                    }
                    Err(error) => {
                        report.record(track.id.clone(), RgOutcome::WriteFailed(error));
                        updates.push(ReplayGainUpdate {
                            id: track.id.clone(),
                            replay_gain: cached,
                            kind: ReplayGainUpdateKind::Failed,
                        });
                    }
                },
                RgAccess::NeedsPermission => {
                    report.record(track.id.clone(), RgOutcome::NeedsPermission);
                    updates.push(ReplayGainUpdate {
                        id: track.id.clone(),
                        replay_gain: cached,
                        kind: ReplayGainUpdateKind::Failed,
                    });
                }
                RgAccess::ReadOnly => {
                    report.record(
                        track.id.clone(),
                        RgOutcome::WriteFailed("the file is read-only".to_owned()),
                    );
                    updates.push(ReplayGainUpdate {
                        id: track.id.clone(),
                        replay_gain: cached,
                        kind: ReplayGainUpdateKind::Failed,
                    });
                }
            }
        }
    }

    report.tracks_updated = LibraryStore::apply_replay_gain_results(&updates)?;
    Ok(report)
}

/// The tags to write: the track gain with clip prevention against its own peak, and, for an album
/// job, the pooled album gain/peak. A decoded track with no loudness (shorter than 400 ms, or fully
/// gated) gets 0.00 dB / 0.000000, like rsgain; an all-silent album gets album 0.0 / peak 0. A
/// track-only job leaves the album sides `None`, which writes no album tag and keeps any existing
/// one (the writer only touches the sides an edit sets).
fn replay_gain_tags(result: &R128TrackResult, album: Option<(f32, f32)>) -> ReplayGainTags {
    let (track_gain, track_peak) = if result.integrated_lufs.is_finite() {
        (track_gain_with_clip_prevention(result), result.peak)
    } else {
        (0.0, 0.0)
    };
    let (album_gain_db, album_peak) = match album {
        Some((gain, peak)) => (Some(f64::from(gain)), Some(f64::from(peak))),
        None => (None, None),
    };
    ReplayGainTags {
        track_gain_db: Some(f64::from(track_gain)),
        track_peak: Some(f64::from(track_peak)),
        album_gain_db,
        album_peak,
    }
}

/// The library cache value for a written tag set.
fn cached_gain(tags: &ReplayGainTags) -> ReplayGain {
    ReplayGain {
        track_gain_db: tags.track_gain_db.map(|value| value as f32),
        track_peak: tags.track_peak.map(|value| value as f32),
        album_gain_db: tags.album_gain_db.map(|value| value as f32),
        album_peak: tags.album_peak.map(|value| value as f32),
    }
}

/// Writes through the fd backend when the gate supplies a descriptor (feature `fd-io`), else
/// through the path backend. Returns the `(mtime, size)` stamp to store after a successful write:
/// the fd backend reads the descriptor's own metadata (SAF logical ids have no real path), falling
/// back to the gate; the path backend asks the gate, whose default reads the real path.
fn write_tags(
    id: &str,
    dto: &TrackDto,
    path: &Path,
    access: &dyn RgWriteAccess,
    tags: &ReplayGainTags,
) -> Result<Option<(i64, i64)>, String> {
    let edit = TagEdit {
        replay_gain: Some(*tags),
        ..TagEdit::default()
    };
    #[cfg(feature = "fd-io")]
    if let Some(mut file) = access.open_rw(id) {
        let ext = format_ext(dto)
            .ok_or_else(|| "cannot determine the audio format for the fd backend".to_owned())?;
        TagWriter::write_fd(&mut file, &ext, &access.scratch_dir(), &edit)
            .map_err(|error| error.to_string())?;
        return Ok(file
            .metadata()
            .ok()
            .and_then(|meta| metadata_stamp(&meta))
            .or_else(|| access.stamp_after_write(id)));
    }
    #[cfg(not(feature = "fd-io"))]
    let _ = dto;
    TagWriter::write(path, &edit).map_err(|error| error.to_string())?;
    Ok(access.stamp_after_write(id))
}

/// `(mtime_ms, size)` from a written file's metadata.
#[cfg(feature = "fd-io")]
fn metadata_stamp(meta: &std::fs::Metadata) -> Option<(i64, i64)> {
    let modified = meta.modified().ok()?;
    let mtime_ms = modified.duration_since(UNIX_EPOCH).ok()?.as_millis() as i64;
    Some((mtime_ms, meta.len() as i64))
}

/// The container extension for the fd backend, from the file path or the stored play URI.
#[cfg(feature = "fd-io")]
fn format_ext(dto: &TrackDto) -> Option<String> {
    let ext = |value: &str| {
        Path::new(value)
            .extension()
            .and_then(|ext| ext.to_str())
            .filter(|ext| !ext.is_empty())
            .map(str::to_owned)
    };
    dto.file_path
        .as_deref()
        .and_then(ext)
        .or_else(|| dto.src.as_deref().and_then(ext))
}
