use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::UNIX_EPOCH;

use crate::library::{AlbumDto, LibraryError, LibraryStore};
use crate::paths::CoverPaths;

mod cover_extract;
mod discovery;
mod grouping;
mod metadata;
mod prune;
mod scan;
#[cfg(test)]
mod tests;

use discovery::walk_paths;
use scan::scan_locked;

#[cfg(feature = "dsd")]
pub const AUDIO_EXTENSIONS: &[&str] = &[
    "flac", "mp3", "wav", "aac", "ogg", "m4a", "wma", "aiff", "alac", "opus", "dsf", "dff",
];
#[cfg(not(feature = "dsd"))]
pub const AUDIO_EXTENSIONS: &[&str] = &[
    "flac", "mp3", "wav", "aac", "ogg", "m4a", "wma", "aiff", "alac", "opus",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanPhase {
    Discovering,
    Scanning,
    Covers,
}

impl ScanPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Discovering => "discovering",
            Self::Scanning => "scanning",
            Self::Covers => "covers",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ScanProgress {
    pub phase: ScanPhase,
    pub scanned: usize,
    pub total: usize,
    pub current_file: String,
}

#[derive(Debug, Clone, Default)]
pub struct ScanResult {
    pub added_tracks: usize,
    pub new_albums: usize,
    pub covers: usize,
    pub updated_tracks: usize,
    pub removed_tracks: usize,
    pub removed_albums: usize,
    pub missing_tracks: usize,
    pub merged_albums: usize,
    pub added_paths: Vec<PathBuf>,
    pub updated_paths: Vec<PathBuf>,
    /// The scan was cancelled. Cancelled before the tracks were applied nothing is saved; cancelled
    /// while fetching covers, the tracks already parsed are kept and the missing covers retry on
    /// the next scan.
    pub cancelled: bool,
}

impl ScanResult {
    pub fn changed(&self) -> bool {
        self.added_tracks > 0
            || self.covers > 0
            || self.updated_tracks > 0
            || self.removed_tracks > 0
            || self.removed_albums > 0
            || self.merged_albums > 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrunePolicy {
    #[default]
    Never,
    Safe,
    ForceAll,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ScanOptions {
    pub prune: PrunePolicy,
    pub max_threads: Option<usize>,
    pub force: bool,
    /// Re-extracts album covers during the scan without disturbing covers when extraction fails.
    pub resync_covers: bool,
}

pub struct Scanner;

impl Scanner {
    pub fn is_audio_file(path: &Path) -> bool {
        path.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| AUDIO_EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
    }

    pub fn discover(paths: &[PathBuf]) -> Vec<PathBuf> {
        walk_paths(paths).files
    }

    pub fn scan(
        input_paths: &[PathBuf],
        options: ScanOptions,
        cancel: Option<&AtomicBool>,
        mut progress: Option<&mut (dyn FnMut(ScanProgress) + Send)>,
    ) -> Result<ScanResult, LibraryError> {
        if let Some(cb) = progress.as_deref_mut() {
            cb(ScanProgress {
                phase: ScanPhase::Discovering,
                scanned: 0,
                total: 0,
                current_file: "Discovering files...".to_owned(),
            });
        }

        let _span = tracing::debug_span!("scanner_scan", roots = input_paths.len()).entered();
        let found = walk_paths(input_paths);
        let _guard = LibraryStore::write_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        scan_locked(&found, options, cancel, progress)
    }
}

/// On case-sensitive POSIX systems paths are keyed verbatim so distinct files differing only in
/// case do not collide and Unicode/ASCII folding never drifts.
#[inline]
pub(crate) fn path_key(s: &str) -> String {
    path_key_ref(s).into_owned()
}

/// Borrowed form of [`path_key`] for comparisons; no allocation on POSIX.
#[inline]
pub(crate) fn path_key_ref(s: &str) -> std::borrow::Cow<'_, str> {
    #[cfg(unix)]
    {
        std::borrow::Cow::Borrowed(s)
    }
    #[cfg(not(unix))]
    {
        std::borrow::Cow::Owned(s.to_lowercase())
    }
}

/// Whether `path` has the same key as an already-computed `key` (see [`path_key`]).
#[inline]
pub(super) fn path_key_eq(path: &str, key: &str) -> bool {
    #[cfg(unix)]
    {
        path == key
    }
    #[cfg(not(unix))]
    {
        path.to_lowercase() == key
    }
}

pub(crate) fn collect_album_cover_candidates(
    key: &str,
    album: &AlbumDto,
    out: &mut Vec<PathBuf>,
) {
    if let Some(p) = CoverPaths::to_local_path(album.cover_art.as_deref()) {
        out.push(p);
    }
    if let Some(p) = CoverPaths::to_local_path(album.cover_art_full.as_deref()) {
        out.push(p);
    }
    out.push(CoverPaths::thumb_path(key));
    out.push(CoverPaths::full_path(key));
}

pub(crate) fn file_stamp(path: &Path) -> Option<(i64, i64)> {
    let meta = fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    let ms = modified
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    Some((ms, meta.len() as i64))
}
