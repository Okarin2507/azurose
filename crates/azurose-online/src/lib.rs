pub mod artwork_lookup;
pub mod discord_rpc;
mod innertube_http;
pub mod lyrics_lookup;
pub mod playlist_import;
#[cfg(feature = "ytm")]
pub mod ytm;

pub use artwork_lookup::{
    ArtworkProviders, normalize_ytm_artwork_url, validate_ytm_download_url,
};
pub use discord_rpc::{
    DiscordPlaybackStatus, DiscordPresence, DiscordRpcService, DiscordRpcStatus, PresenceSource,
    resolve_client_id,
};
pub use lyrics_lookup::{FetchLyricsError, LyricCandidate, LyricProviders, LyricQuery};
pub use playlist_import::{
    LocalTrackRef, MatchedRemoteTrack, PlaylistImportError, RemotePlaylist, RemotePlaylistSource,
    RemoteTrack, fetch_remote_playlist, match_remote_tracks, match_remote_tracks_many,
    parse_playlist_url,
};
