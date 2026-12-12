use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::UNIX_EPOCH;

use crate::library::{AlbumDto, LibraryError, LibraryStore};
use crate::paths::CoverPaths;

mod album_refresh;
mod cover_extract;
mod grouping;
mod metadata;
mod prune;
mod scan;
mod source;
#[cfg(test)]
mod equivalence_tests;
#[cfg(test)]
mod feed_tests;
#[cfg(test)]
mod tests;

pub use source::{
    DirectoryWalker, ExternalFeed, FeedRoot, Gone, KeyCase, RootEvidence, RootStatus, SAF_PREFIX,
    SafFile, Sources, TrackSource, UriOpener, Walk, WalkEntry, is_saf_path, known_volume_roots,
    remember_volume_roots, saf_logical_path,
};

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
    /// Tracks found missing this scan whose root was walked completely, so removing them was safe
    /// (ADR 0001 C2.4). They are removed when `PrunePolicy` is `Safe` or `ForceAll`.
    pub missing_tracks: usize,
    /// Tracks found missing this scan whose root is absent or looks unmounted: kept unless the user
    /// asks for an explicit `PrunePolicy::ForceAll` (owner decision 9: an ejected SD card never
    /// empties the library).
    pub suspect_tracks: usize,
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
    /// Removes safe-missing tracks only: their root was walked completely and the source confirms
    /// they are gone (ADR 0001 C2.5).
    Safe,
    /// Also removes suspect-missing tracks (an absent or unmounted root): the one-off "remove
    /// missing tracks anyway" action.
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
        let walker = DirectoryWalker::new(paths.to_vec());
        walker
            .walk(&|| false)
            .entries
            .into_iter()
            .map(|entry| PathBuf::from(entry.id))
            .collect()
    }

    /// Scans desktop/iOS folders. Kept as the 1.x entry point: it builds a [`DirectoryWalker`] and
    /// scans it.
    pub fn scan(
        input_paths: &[PathBuf],
        options: ScanOptions,
        cancel: Option<&AtomicBool>,
        progress: Option<&mut (dyn FnMut(ScanProgress) + Send)>,
    ) -> Result<ScanResult, LibraryError> {
        let _span = tracing::debug_span!("scanner_scan", roots = input_paths.len()).entered();
        let walker = DirectoryWalker::new(input_paths.to_vec());
        Self::scan_sources(&[&walker], options, cancel, progress)
    }

    /// Scans any combination of [`TrackSource`]s into the library (Android: folders + MediaStore +
    /// SAF trees). Sources are consulted in order; the first source that owns an ID answers its
    /// key, playback URI and I/O.
    pub fn scan_sources(
        sources: &[&dyn TrackSource],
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

        let cancelled = || cancel.is_some_and(|c| c.load(Ordering::Relaxed));
        let walks: Vec<Walk> = sources.iter().map(|source| source.walk(&cancelled)).collect();
        if cancelled() {
            return Ok(ScanResult {
                cancelled: true,
                ..ScanResult::default()
            });
        }

        let _guard = LibraryStore::write_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        scan_locked(sources, &walks, options, cancel, progress)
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
