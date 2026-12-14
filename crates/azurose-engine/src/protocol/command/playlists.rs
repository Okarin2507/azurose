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
    /// Creates the playlist a link-import preview matched (GAP-B4): `track_ids` are the preview's
    /// local matches, in playlist order. Emits `Collections::Updated` like every collections edit.
    CreatePlaylistFromLinkImport {
        name: String,
        track_ids: Vec<String>,
    },
}
