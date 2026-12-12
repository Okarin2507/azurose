//! Playlist and collection import/export commands.

use std::path::PathBuf;

use super::super::types::PlaylistExportTarget;

#[derive(Debug, Clone)]
pub enum Command {
    ExportPlaylistM3u8 {
        target: PlaylistExportTarget,
        dest: PathBuf,
    },
    ExportPlaylistZip {
        playlist_id: i64,
        dest: PathBuf,
    },
    ExportCollectionsZip {
        dest: PathBuf,
    },
    ImportPlaylistM3u {
        path: PathBuf,
    },
    ImportCollectionsZip {
        path: PathBuf,
        replace: bool,
    },
}
