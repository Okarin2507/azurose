//! Library scan, import and maintenance commands.

use std::path::PathBuf;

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
}
