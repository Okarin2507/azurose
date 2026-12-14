//! Library scan, import and maintenance commands.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use azurose_core::scanner::{ExternalFeed, UriOpener};

/// A replacement platform feed snapshot (Android MediaStore/SAF, WP6.4). The feed carries
/// its opener, so the payload is wrapped: `dyn UriOpener` has no `Debug`.
#[derive(Clone)]
pub struct ExternalFeedUpdate(pub ExternalFeed);

impl fmt::Debug for ExternalFeedUpdate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ExternalFeedUpdate")
            .field(&format_args!("{} file(s)", self.0.files().len()))
            .finish()
    }
}

/// A replacement SAF/MediaStore opener (WP6.4), for when only the opener changes (or is
/// registered before any feed snapshot exists).
pub struct UriOpenerUpdate(pub Arc<dyn UriOpener>);

impl Clone for UriOpenerUpdate {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl fmt::Debug for UriOpenerUpdate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("UriOpenerUpdate").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone)]
pub enum Command {
    DeleteAlbums(Vec<(String, String)>),
    ScanFolders(Vec<PathBuf>),
    ScanFiles(Vec<PathBuf>),
    ImportPaths(Vec<PathBuf>),
    RemoveFolder(String),
    /// Rescans every library root without dropping anything; missing files are reported.
    Rescan,
    /// Drop every cached album cover and extract them again from the files.
    ResyncCovers,
    /// Scan the current library in process and write ReplayGain 2.0 tags.
    ScanReplayGain,
    CancelReplayGain,
    /// User confirmed `MissingTracks`: scan `roots` and drop missing tracks.
    PruneMissing {
        roots: Vec<PathBuf>,
    },
    /// Stop the running library scan (Android parity; desktop had no cancel).
    CancelScan,
    /// Replace the platform feed the next scans use (Android MediaStore/SAF, WP6.4).
    SetExternalFeed(ExternalFeedUpdate),
    /// Replace only the SAF/MediaStore opener (WP6.4 registration orderings).
    SetUriOpener(UriOpenerUpdate),
    /// Apply loudness measured by the platform decoder (Android MediaCodec → R128, WP6.4):
    /// the engine writes the tags (path or fd backend) and caches them, like its own scan.
    ApplyReplayGain(Vec<azurose_core::RgAlbumJob>),
}
