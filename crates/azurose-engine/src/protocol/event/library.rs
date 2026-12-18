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
        /// Configured library folders (see `LibraryMeta::library_folder_count`).
        library_folder_count: u32,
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
    /// A manual scan left tracks that a `PruneMissing { roots }` confirmation would remove:
    /// `count` is the safe-missing count on desktop and the suspect count on a feed host
    /// (where `roots` also carries every feed volume root).
    MissingTracks {
        count: usize,
        roots: Vec<PathBuf>,
    },
    CoversInvalidated(Vec<PathBuf>),
    /// Resync covers finished: only images already loaded should reload pixels.
    CoversResynced(Vec<PathBuf>),
    AlbumsDeleteFinished,
    /// An artist picture changed (GAP-B3): `path` is the newly resolved picture (custom first,
    /// then auto), or `None` when the artist now has none. `artist_key` is the canonical 1.0 key.
    ArtistPictureChanged {
        artist_key: String,
        path: Option<PathBuf>,
        custom: bool,
    },
}
