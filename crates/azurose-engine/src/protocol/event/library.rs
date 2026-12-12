//! Library, scan and cover-maintenance events.

use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum Event {
    /// The library was (re)loaded or changed. Contents are fetched through the paged queries
    /// (WP3.5); `generation` invalidates client caches.
    Changed {
        generation: u64,
        album_count: u32,
        track_count: u32,
        restored_from_backup: bool,
    },
    ScanProgress {
        phase: String,
        scanned: usize,
        total: usize,
    },
    /// A scan or ReplayGain pass finished; `cancelled` reports that it stopped early.
    ScanFinished {
        cancelled: bool,
    },
    MissingTracks {
        count: usize,
        roots: Vec<PathBuf>,
    },
    CoversInvalidated(Vec<PathBuf>),
    /// Resync covers finished: only images already loaded should reload pixels.
    CoversResynced(Vec<PathBuf>),
    AlbumsDeleteFinished,
}
