//! The external `rsgain` runner and batch planner (legacy desktop path, kept for WP2.7).
//!
//! The owner decided the runner stays until the ADR 0003 value comparison is accepted; the
//! in-process pipeline in [`super::apply`], fed by `decode::measure_file` on desktop (feature
//! `rg-scan`), is the replacement; the scan driver moves to the engine in P3.
//! The process-spawning parts are behind the `rsgain` feature; the batch planner and the
//! extension check are pure and stay available in every build.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[cfg(feature = "rsgain")]
use std::ffi::OsString;
#[cfg(feature = "rsgain")]
use std::process::{Command, Stdio};
#[cfg(feature = "rsgain")]
use std::sync::Mutex;
#[cfg(feature = "rsgain")]
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
#[cfg(feature = "rsgain")]
use std::time::{Duration, Instant};

#[cfg(feature = "rsgain")]
use rayon::prelude::*;
#[cfg(feature = "rsgain")]
use thiserror::Error;

#[cfg(feature = "rsgain")]
use crate::library::LibraryStore;
use crate::models::{Album, UNKNOWN_ALBUM};
#[cfg(feature = "rsgain")]
use crate::scanner::file_stamp;

#[cfg(feature = "rsgain")]
use super::tags::has_replaygain_tags;

/// File extensions supported by `rsgain custom` (excludes raw `.aac` and `.alac`, which `rsgain` rejects).
pub const RSGAIN_EXTENSIONS: &[&str] = &[
    "flac", "mp3", "wav", "ogg", "oga", "spx", "m4a", "mp4", "wma", "aiff", "aif", "snd", "opus",
    "mp2", "wv", "ape", "dsf", "tak", "mpc", "mka",
];

const MAX_BATCH_ARG_BYTES: usize = 1_000_000;
#[cfg(feature = "rsgain")]
const PROGRESS_INTERVAL: Duration = Duration::from_millis(120);

#[cfg(feature = "rsgain")]
#[derive(Debug, Error)]
pub enum ReplayGainError {
    #[error("rsgain binary not found in PATH")]
    NotInstalled,
    #[error("I/O error running rsgain: {0}")]
    Io(#[from] std::io::Error),
}

/// Returns whether `path` has an audio extension accepted by `rsgain`.
pub fn is_rsgain_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            RSGAIN_EXTENSIONS
                .iter()
                .any(|s| s.eq_ignore_ascii_case(ext))
        })
}

/// Strips ANSI CSI escape sequences so CLI errors/versions display cleanly in UI toasts and tooltips.
#[cfg(feature = "rsgain")]
pub(crate) fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for esc in chars.by_ref() {
                if ('@'..='~').contains(&esc) {
                    break;
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// Normalizes `rsgain --version` output into a short label such as `"rsgain 3.8"`.
#[cfg(feature = "rsgain")]
pub fn parse_rsgain_version(raw: &str) -> String {
    let cleaned = strip_ansi(raw);
    let Some(line) = cleaned.lines().map(str::trim).find(|l| !l.is_empty()) else {
        return "rsgain".to_owned();
    };
    let mut parts = line.split_whitespace();
    let Some(name) = parts.next() else {
        return "rsgain".to_owned();
    };
    if name.eq_ignore_ascii_case("rsgain")
        && let Some(ver) = parts.next()
        && ver.chars().next().is_some_and(|c| c.is_ascii_digit())
    {
        return format!("rsgain {ver}");
    }
    "rsgain".to_owned()
}

/// Probes whether `rsgain` is installed on `PATH`, returning a short version label when available.
#[cfg(feature = "rsgain")]
pub fn probe_rsgain() -> Option<String> {
    probe_rsgain_cmd("rsgain")
}

/// Probes a specific `rsgain`-compatible binary name/path, returning its version label if runnable.
#[cfg(feature = "rsgain")]
pub fn probe_rsgain_cmd(bin: &str) -> Option<String> {
    let out = Command::new(bin)
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let raw = if stdout.trim().is_empty() {
        String::from_utf8_lossy(&out.stderr)
    } else {
        stdout
    };
    Some(parse_rsgain_version(&raw))
}

/// Fast conservative check for existing ReplayGain tags using `lofty`.
///
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayGainBatch {
    pub files: Vec<PathBuf>,
    pub album_mode: bool,
}

/// Planned ReplayGain work split into immediately runnable batches, deferred active tracks, and skipped counts.
#[derive(Debug, Clone, Default)]
pub struct ReplayGainPlan {
    pub batches: Vec<ReplayGainBatch>,
    pub deferred_paths: Vec<PathBuf>,
    pub unsupported_tracks: usize,
}

impl ReplayGainPlan {
    /// Total number of tracks scheduled across all runnable batches.
    pub fn total_tracks(&self) -> usize {
        self.batches.iter().map(|b| b.files.len()).sum()
    }

    /// Set of all file paths included in runnable batches (used for watcher suppression).
    pub fn all_batch_paths(&self) -> HashSet<PathBuf> {
        let mut set = HashSet::with_capacity(self.total_tracks());
        for batch in &self.batches {
            set.extend(batch.files.iter().cloned());
        }
        set
    }
}

/// Groups library albums into `rsgain custom` batches.
///
/// Real albums are always processed together with album gain (`album_mode = true`), even when
/// `target_paths` names only newly added tracks in that album, so album loudness stays consistent.
/// Tracks under `Unknown Album` are scanned individually with track gain only (`album_mode = false`).
/// Any album/loose track colliding with `active_playback_paths` is placed in `deferred_paths`.
pub fn plan_replaygain_batches(
    albums: &[Album],
    target_paths: Option<&HashSet<PathBuf>>,
    active_playback_paths: &HashSet<PathBuf>,
) -> ReplayGainPlan {
    let mut plan = ReplayGainPlan::default();
    let mut deferred_seen = HashSet::new();

    for album in albums {
        let is_unknown = album.name == UNKNOWN_ALBUM;
        if let Some(targets) = target_paths
            && !is_unknown
            && !album
                .tracks
                .iter()
                .any(|t| targets.contains(Path::new(&t.file_path)))
        {
            continue;
        }

        let mut seen = HashSet::with_capacity(album.tracks.len());
        let mut supported = Vec::with_capacity(album.tracks.len());
        for track in &album.tracks {
            let p = PathBuf::from(&track.file_path);
            if is_unknown
                && let Some(targets) = target_paths
                && !targets.contains(&p)
            {
                continue;
            }
            if !seen.insert(p.clone()) {
                continue;
            }
            if is_rsgain_supported(&p) {
                supported.push(p);
            } else {
                plan.unsupported_tracks += 1;
            }
        }

        if supported.is_empty() {
            continue;
        }

        if is_unknown {
            for p in supported {
                if active_playback_paths.contains(&p) {
                    if deferred_seen.insert(p.clone()) {
                        plan.deferred_paths.push(p);
                    }
                } else {
                    plan.batches.push(ReplayGainBatch {
                        files: vec![p],
                        album_mode: false,
                    });
                }
            }
        } else if supported.iter().any(|p| active_playback_paths.contains(p)) {
            for p in supported {
                if deferred_seen.insert(p.clone()) {
                    plan.deferred_paths.push(p);
                }
            }
        } else {
            let mut chunk = Vec::new();
            let mut bytes = 0usize;
            for p in supported {
                let path_bytes = p.as_os_str().len() + 1;
                if !chunk.is_empty() && bytes + path_bytes > MAX_BATCH_ARG_BYTES {
                    plan.batches.push(ReplayGainBatch {
                        files: std::mem::take(&mut chunk),
                        album_mode: true,
                    });
                    bytes = 0;
                }
                bytes += path_bytes;
                chunk.push(p);
            }
            if !chunk.is_empty() {
                plan.batches.push(ReplayGainBatch {
                    files: chunk,
                    album_mode: true,
                });
            }
        }
    }

    plan
}

/// Builds `rsgain custom` arguments matching `rsgain easy`'s default preset (`-18 LUFS`, `-c p`, `-s i`).
#[cfg(feature = "rsgain")]
pub(crate) fn build_rsgain_args(batch: &ReplayGainBatch, skip_existing: bool) -> Vec<OsString> {
    let mut args = Vec::with_capacity(batch.files.len() + 8);
    args.push(OsString::from("custom"));
    if batch.album_mode {
        args.push(OsString::from("-a"));
    }
    args.push(OsString::from("-s"));
    args.push(OsString::from("i"));
    args.push(OsString::from("-c"));
    args.push(OsString::from("p"));
    if skip_existing {
        args.push(OsString::from("-S"));
    }
    args.push(OsString::from("--"));
    for file in &batch.files {
        args.push(file.as_os_str().to_os_string());
    }
    args
}

#[cfg(feature = "rsgain")]
#[derive(Debug, Clone, Default)]
pub struct ReplayGainOptions {
    pub max_threads: Option<usize>,
    pub skip_existing: bool,
    pub binary: Option<String>,
    pub report_skips_as_progress: bool,
}

#[cfg(feature = "rsgain")]
#[derive(Debug, Clone, Copy)]
pub struct ReplayGainProgress {
    pub completed: usize,
    pub total: usize,
    pub tagging_started: bool,
}

#[cfg(feature = "rsgain")]
#[derive(Debug, Clone, Default)]
pub struct ReplayGainResult {
    pub tagged_tracks: usize,
    pub skipped_tracks: usize,
    pub failed_tracks: usize,
    pub modified_paths: Vec<PathBuf>,
    pub errors: Vec<String>,
    pub cancelled: bool,
}

#[cfg(feature = "rsgain")]
#[derive(Default)]
struct BatchOutcome {
    tagged: usize,
    skipped: usize,
    failed: usize,
    modified_paths: Vec<PathBuf>,
    errors: Vec<String>,
}

#[cfg(feature = "rsgain")]
fn first_error_line(out: &std::process::Output) -> String {
    let stderr = strip_ansi(&String::from_utf8_lossy(&out.stderr));
    let stdout = strip_ansi(&String::from_utf8_lossy(&out.stdout));
    let line = stderr
        .lines()
        .chain(stdout.lines())
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("rsgain exited with {}", out.status));
    let mut trimmed: String = line.chars().take(140).collect();
    if line.chars().count() > 140 {
        trimmed.push_str("...");
    }
    trimmed
}

#[cfg(feature = "rsgain")]
fn execute_batch(
    bin: &str,
    batch: &ReplayGainBatch,
    skip_existing: bool,
    on_invoke: &dyn Fn(),
) -> BatchOutcome {
    let existing: Vec<PathBuf> = batch
        .files
        .iter()
        .filter(|p| p.is_file())
        .cloned()
        .collect();
    if existing.is_empty() {
        return BatchOutcome::default();
    }

    if skip_existing
        && existing
            .iter()
            .all(|p| has_replaygain_tags(p, batch.album_mode))
    {
        return BatchOutcome {
            skipped: existing.len(),
            ..Default::default()
        };
    }

    on_invoke();

    let pre_stamps: Vec<Option<(i64, i64)>> = existing.iter().map(|p| file_stamp(p)).collect();
    let exec_batch = ReplayGainBatch {
        files: existing,
        album_mode: batch.album_mode,
    };
    let args = build_rsgain_args(&exec_batch, skip_existing);
    match Command::new(bin).args(&args).stdin(Stdio::null()).output() {
        Ok(out) => {
            let mut modified_paths = Vec::new();
            for (path, pre) in exec_batch.files.iter().zip(pre_stamps.iter()) {
                if file_stamp(path) != *pre {
                    modified_paths.push(path.clone());
                }
            }
            if out.status.success() {
                let stdout = String::from_utf8_lossy(&out.stdout);
                if !modified_paths.is_empty() || stdout.contains("Gain:") {
                    BatchOutcome {
                        tagged: exec_batch.files.len(),
                        modified_paths,
                        ..Default::default()
                    }
                } else {
                    BatchOutcome {
                        skipped: exec_batch.files.len(),
                        modified_paths,
                        ..Default::default()
                    }
                }
            } else {
                BatchOutcome {
                    failed: exec_batch.files.len(),
                    modified_paths,
                    errors: vec![first_error_line(&out)],
                    ..Default::default()
                }
            }
        }
        Err(err) => BatchOutcome {
            failed: exec_batch.files.len(),
            errors: vec![err.to_string()],
            ..Default::default()
        },
    }
}

/// Runs `rsgain` across `batches` in a bounded worker pool and syncs modified `(mtime, size)` stamps
/// back into `library.json`.
#[cfg(feature = "rsgain")]
pub fn run_replaygain_scan(
    batches: &[ReplayGainBatch],
    options: &ReplayGainOptions,
    cancel: Option<&AtomicBool>,
    progress: Option<&mut (dyn FnMut(ReplayGainProgress) + Send)>,
) -> Result<ReplayGainResult, ReplayGainError> {
    let bin = options.binary.as_deref().unwrap_or("rsgain");
    if probe_rsgain_cmd(bin).is_none() {
        return Err(ReplayGainError::NotInstalled);
    }

    let total: usize = batches.iter().map(|b| b.files.len()).sum();
    if total == 0 {
        return Ok(ReplayGainResult::default());
    }

    let threads = options
        .max_threads
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
                .min(4)
        })
        .max(1);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(std::io::Error::other)?;

    let done = AtomicUsize::new(0);
    let tagging_started = AtomicBool::new(false);
    let cancelled = AtomicBool::new(false);
    let last_emit = Mutex::new(Instant::now() - PROGRESS_INTERVAL);
    let cb_lock = progress.map(Mutex::new);

    let emit_progress = |force: bool, started_now: bool| {
        let Some(ref lock) = cb_lock else {
            return;
        };
        if !force
            && let Ok(t) = last_emit.try_lock()
            && t.elapsed() < PROGRESS_INTERVAL
        {
            return;
        }
        if let Ok(mut t) = last_emit.lock() {
            *t = Instant::now();
        }
        if let Ok(mut cb) = lock.lock() {
            cb(ReplayGainProgress {
                completed: done.load(Ordering::Acquire).min(total),
                total,
                tagging_started: started_now,
            });
        }
    };

    let outcomes: Vec<BatchOutcome> = pool.install(|| {
        batches
            .par_iter()
            .map(|batch| {
                if cancel.is_some_and(|c| c.load(Ordering::Acquire)) {
                    cancelled.store(true, Ordering::Release);
                    return BatchOutcome::default();
                }

                let outcome = execute_batch(bin, batch, options.skip_existing, &|| {
                    let first_start = !tagging_started.swap(true, Ordering::AcqRel);
                    emit_progress(first_start, true);
                });

                let completed =
                    done.fetch_add(batch.files.len(), Ordering::AcqRel) + batch.files.len();
                let started_now = tagging_started.load(Ordering::Acquire);
                if options.report_skips_as_progress || started_now {
                    emit_progress(completed >= total, started_now);
                }
                outcome
            })
            .collect()
    });

    let mut result = ReplayGainResult {
        cancelled: cancelled.load(Ordering::Acquire)
            || cancel.is_some_and(|c| c.load(Ordering::Acquire)),
        ..Default::default()
    };
    let mut mod_seen = HashSet::new();
    for o in outcomes {
        result.tagged_tracks += o.tagged;
        result.skipped_tracks += o.skipped;
        result.failed_tracks += o.failed;
        for p in o.modified_paths {
            if mod_seen.insert(p.clone()) {
                result.modified_paths.push(p);
            }
        }
        result.errors.extend(o.errors);
    }

    if !result.modified_paths.is_empty()
        && let Err(err) = LibraryStore::refresh_file_stamps(&result.modified_paths)
    {
        tracing::warn!(error = %err, "Refreshing library stamps after ReplayGain failed");
    }

    Ok(result)
}
