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
    /// Scan one album in process and write ReplayGain 2.0 tags (GAP-E7). The key is the opaque
    /// [`AlbumSummary::key`](crate::protocol::query::AlbumSummary::key) (`name + U+001F + artist`).
    ScanReplayGainAlbum(String),
    CancelReplayGain,
    /// User confirmed `MissingTracks`: scan `roots` and drop missing tracks.
    PruneMissing {
        roots: Vec<PathBuf>,
    },
    /// Stop the running library scan (Android parity; desktop had no cancel).
    CancelScan,
    /// Sets one album's cover from the online candidate URLs the cover picker chose (GAP-B2):
    /// the first URL that downloads a sane image wins; core decodes and stores it and the library
    /// reloads. `album_key` is the opaque [`AlbumSummary::key`](crate::protocol::query::AlbumSummary::key).
    SetAlbumCoverFromUrls {
        album_key: String,
        urls: Vec<String>,
    },
    /// Sets one album's cover from a local image file (WP5.6 cover picker): core decodes,
    /// sanity-checks and stores it, and the library reloads. `album_key` is the opaque
    /// [`AlbumSummary::key`](crate::protocol::query::AlbumSummary::key).
    SetAlbumCoverFromFile {
        album_key: String,
        image_path: PathBuf,
    },
    /// Removes one album's cached cover so the scanner's extracted art takes over again
    /// (WP5.6 "Reset cover").
    ResetAlbumCover {
        album_key: String,
    },
    /// Sets the user-customized artist picture from a local image file (GAP-B3). The key is
    /// canonicalized with the 1.0 `artist_key` before any path is derived.
    ChangeArtistPicture {
        artist_key: String,
        image_path: PathBuf,
    },
    /// Removes the user-customized artist picture; the auto-fetched one (if any) takes over
    /// (GAP-B3).
    ResetArtistPicture {
        artist_key: String,
    },
    /// Re-fetches one artist's picture online (GAP-B3): the cached miss for the artist is
    /// forgotten first, then the auto-fetched picture is replaced when a service has one. A
    /// customized picture still wins. `artist_name` is the display name to search with (the key
    /// when empty).
    RefreshArtistPicture {
        artist_key: String,
        artist_name: String,
    },
    /// Clears every auto-fetched artist picture and cached miss so artists are looked up again
    /// (the Settings action, GAP-B3); customized pictures are preserved.
    RefreshAllArtistPictures,
}
