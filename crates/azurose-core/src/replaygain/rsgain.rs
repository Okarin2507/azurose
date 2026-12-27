//! ReplayGain batch planner and supported-extension check.
//!
//! Groups library albums into whole-album batches (or per-track batches for `Unknown Album`)
//! and defers any album/track colliding with active playback paths.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::models::{Album, UNKNOWN_ALBUM};

/// Audio file extensions supported by ReplayGain scanning (excludes raw `.aac` and `.alac`).
pub const RSGAIN_EXTENSIONS: &[&str] = &[
    "flac", "mp3", "wav", "ogg", "oga", "spx", "m4a", "mp4", "wma", "aiff", "aif", "snd", "opus",
    "mp2", "wv", "ape", "dsf", "tak", "mpc", "mka",
];

const MAX_BATCH_ARG_BYTES: usize = 1_000_000;

/// Returns whether `path` has an audio extension supported by ReplayGain scanning.
pub fn is_rsgain_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            RSGAIN_EXTENSIONS
                .iter()
                .any(|s| s.eq_ignore_ascii_case(ext))
        })
}

/// One ReplayGain scan batch (an album chunk with `album_mode = true`, or a single loose track).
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

/// Groups library albums into ReplayGain scan batches.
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
