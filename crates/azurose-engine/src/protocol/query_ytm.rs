//! YouTube Music browse, search, library and detail query DTOs.
//!
//! These are plain protocol data shared with the bridge: the online crate's own models stay
//! behind the engine's `ytm` feature, while the query surface stays callable in every build (a
//! build without the feature answers [`YtmQueryError::Disabled`]).

use azurose_core::YtmTrack;

/// Which result group a YouTube Music search returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum YtmSearchFilter {
    #[default]
    Songs,
    Albums,
    Artists,
    Playlists,
}

/// One album card from a feed, search or artist page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtmAlbumCard {
    pub browse_id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<String>,
    pub artwork_url: Option<String>,
}

/// One artist card from a feed, search or library page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtmArtistCard {
    pub browse_id: String,
    pub name: String,
    pub subtitle: String,
    pub artwork_url: Option<String>,
}

/// One playlist card from a feed, search or library page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtmPlaylistCard {
    pub browse_id: String,
    pub title: String,
    pub subtitle: String,
    pub artwork_url: Option<String>,
}

/// One item of a Home / Explore shelf.
#[derive(Debug, Clone, PartialEq)]
pub enum YtmShelfItem {
    Track(YtmTrack),
    Album(YtmAlbumCard),
    Artist(YtmArtistCard),
    Playlist(YtmPlaylistCard),
}

/// One titled shelf of the Home or Explore feed.
#[derive(Debug, Clone, PartialEq)]
pub struct YtmShelf {
    pub title: String,
    pub items: Vec<YtmShelfItem>,
}

/// One page of the Home or Explore feed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct YtmFeed {
    pub shelves: Vec<YtmShelf>,
    pub continuation: Option<String>,
}

/// One page of search results for a filter.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct YtmSearchResults {
    pub tracks: Vec<YtmTrack>,
    pub albums: Vec<YtmAlbumCard>,
    pub artists: Vec<YtmArtistCard>,
    pub playlists: Vec<YtmPlaylistCard>,
    pub continuation: Option<String>,
}

/// One album or playlist detail page.
#[derive(Debug, Clone, PartialEq)]
pub struct YtmCollectionDetail {
    pub browse_id: String,
    pub title: String,
    pub subtitle: String,
    pub description: String,
    /// Artwork URL, never raw image bytes.
    pub thumbnail_url: Option<String>,
    pub year: Option<String>,
    pub is_album: bool,
    pub artist_browse_id: Option<String>,
    pub tracks: Vec<YtmTrack>,
    pub continuation: Option<String>,
}

/// One artist detail page.
#[derive(Debug, Clone, PartialEq)]
pub struct YtmArtistDetail {
    pub browse_id: String,
    pub name: String,
    pub description: String,
    pub subscribers: Option<String>,
    /// Artwork URL, never raw image bytes.
    pub thumbnail_url: Option<String>,
    pub songs: Vec<YtmTrack>,
    pub albums: Vec<YtmAlbumCard>,
    pub singles: Vec<YtmAlbumCard>,
}

/// The signed-in YouTube Music library landing page.
///
/// Until WP10.2c adds the `InnertubeClient` album/artist library parsers, `albums` and
/// `artists` are always populated as empty vectors.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct YtmLibrary {
    pub playlists: Vec<YtmPlaylistCard>,
    pub albums: Vec<YtmAlbumCard>,
    pub artists: Vec<YtmArtistCard>,
    pub liked_songs: Vec<YtmTrack>,
    pub liked_continuation: Option<String>,
}

/// Why a YouTube Music query or action failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum YtmQueryError {
    /// This build was compiled without the `ytm` feature.
    Disabled,
    /// The engine stopped before the query was answered.
    Closed,
    /// The query task failed or its runtime shut down mid-flight.
    Failed,
    /// The caller abandoned the query.
    Cancelled,
    /// The argument is invalid (a malformed video or browse id, start index past the end, ...).
    InvalidArgument(String),
    /// The action requires a signed-in YouTube Music account.
    NotSignedIn,
    /// The signed-in YouTube session was rejected; the engine has been told to expire it.
    AuthExpired,
    /// The network could not reach YouTube Music.
    Offline(String),
    /// YouTube rate-limited or temporarily failed the request.
    Transient(String),
    /// YouTube rejected the request permanently (private, unavailable, ...).
    Permanent(String),
    /// The response could not be parsed.
    Parse(String),
    /// The platform does not support this action (browser launch off Linux, ...).
    Unsupported,
}

impl std::fmt::Display for YtmQueryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Disabled => f.write_str("this build was compiled without YouTube Music support"),
            Self::Closed => f.write_str("the engine has stopped"),
            Self::Failed => f.write_str("the query task failed"),
            Self::Cancelled => f.write_str("the query was cancelled"),
            Self::InvalidArgument(message) => f.write_str(message),
            Self::NotSignedIn => f.write_str("sign in to YouTube Music first"),
            Self::AuthExpired => f.write_str("YouTube authentication expired or rejected"),
            Self::Offline(message) => write!(f, "offline or network unreachable: {message}"),
            Self::Transient(message) => write!(f, "temporary YouTube error: {message}"),
            Self::Permanent(message) => write!(f, "YouTube error: {message}"),
            Self::Parse(message) => write!(f, "failed to parse YouTube Music response: {message}"),
            Self::Unsupported => f.write_str("this action is not supported on this platform"),
        }
    }
}

impl std::error::Error for YtmQueryError {}
