//! Likes, playlists and smart-playlist commands.

use std::path::PathBuf;

use azurose_core::SmartPlaylistData;

#[derive(Debug, Clone)]
pub enum Command {
    ToggleLike(String),
    ToggleLikeTracks(Vec<String>),
    CreatePlaylist(String),
    CreatePlaylistWithTracks {
        name: String,
        track_ids: Vec<String>,
    },
    DeletePlaylist(i64),
    RenamePlaylist {
        id: i64,
        name: String,
    },
    AddTracksToPlaylist {
        playlist_id: i64,
        track_ids: Vec<String>,
    },
    TogglePlaylistTracks {
        playlist_id: i64,
        track_ids: Vec<String>,
    },
    RemoveTrackFromPlaylist {
        playlist_id: i64,
        track_id: String,
    },
    /// A track row was dragged on a playlist page: `track_ids` is the list as shown.
    SetPlaylistOrder {
        playlist_id: i64,
        track_ids: Vec<String>,
    },
    SetLikedOrder(Vec<String>),
    /// A track row was dragged on an album without track numbers.
    SetAlbumOrder {
        name: String,
        artist: String,
        track_ids: Vec<String>,
    },
    SetPlaylistCover {
        playlist_id: i64,
        image_path: PathBuf,
    },
    RemovePlaylistCover(i64),
    SaveSmartPlaylist(SmartPlaylistData),
    DeleteSmartPlaylist(i64),
}
