//! Paged queries and the small reads the [`Snapshot`](super::snapshot::Snapshot) leaves out.
//!
//! The snapshot carries scalars and identities only. Lists and collection payloads are fetched
//! with these query types (WP3.5), so a host never receives a 20 000-track collection as one event
//! payload and only ever holds the rows it renders.
//!
//! Every DTO here is plain data (no `Arc`, no player or platform handles) so the Flutter bridge
//! can expose it directly. [`Page::generation`] says which state a page was computed from:
//! [`LibraryMeta::generation`](super::snapshot::LibraryMeta::generation) for library pages and
//! [`QueueSnapshot::revision`](super::snapshot::QueueSnapshot::revision) for queue pages. A page
//! is always at least as new as the event that made the host ask for it.
//!
//! Caps follow Android 1.0.1 (`MAX_ALBUM_HITS`, `MAX_ARTIST_HITS`, `MAX_TRACK_HITS`); the
//! `truncated` flags say whether more hits exist than the cap returned.

use azurose_core::CollectionsData;
use azurose_core::Track;

use super::types::{QueueRef, SourceDescriptor, TrackRef};

pub use azurose_core::library_view::LibrarySort;
pub use azurose_core::listens::RecapSummary;

/// Most albums a search returns (Android 1.0.1 `MAX_ALBUM_HITS`).
pub const MAX_ALBUM_HITS: u32 = 60;
/// Most artists a search returns (Android 1.0.1 `MAX_ARTIST_HITS`).
pub const MAX_ARTIST_HITS: u32 = 60;
/// Most tracks a search returns (Android 1.0.1 `MAX_TRACK_HITS`).
pub const MAX_TRACK_HITS: u32 = 200;

/// Most rows any library page returns, however large a `limit` a host passes (FFI guard). Queue
/// pages have a lower cap, [`MAX_QUEUE_PAGE_LIMIT`].
pub const MAX_PAGE_LIMIT: u32 = 10_000;

/// Most rows one queue page returns. The queue can hold the whole source (thousands of tracks),
/// but a host only renders a screenful, so the actor clamps queue pages harder than library pages
/// to keep each reply small. `total` still reports the whole section.
pub const MAX_QUEUE_PAGE_LIMIT: u32 = 500;

/// The identity of one album within a library generation.
///
/// The album name alone is not unique: two artists can each release `Greatest Hits`, and several
/// albums can be tagged `Unknown Album`. The key separates the name from its album artist with
/// U+001F (unit separator), which cannot occur in a normal tag, so it is stable for as long as the
/// generation is and never collides across artists. It is the `TrackScope::Album` argument and the
/// [`AlbumSummary::key`] a host sends back.
pub(crate) fn album_key(name: &str, artist: &str) -> String {
    let mut key = String::with_capacity(name.len() + artist.len() + 1);
    key.push_str(name);
    key.push('\u{1f}');
    key.push_str(artist);
    key
}

/// One page of a list. No page returns more than [`MAX_PAGE_LIMIT`] rows, whatever `limit` is.
#[derive(Debug, Clone, PartialEq)]
pub struct Page<T> {
    pub items: Vec<T>,
    /// The offset that was requested (echoed, even past the end).
    pub offset: u32,
    /// How many rows the whole list (or scope) holds, before `offset`/`limit`.
    pub total: u32,
    /// The generation the page was computed from (library generation, queue revision, …).
    pub generation: u64,
}

impl<T> Page<T> {
    /// An empty page at `offset` with `total` rows and `generation`.
    pub fn empty(offset: u32, total: u32, generation: u64) -> Self {
        Self {
            items: Vec::new(),
            offset,
            total,
            generation,
        }
    }
}

/// One album row of a library page. Carries what the grid shows plus its cover paths.
#[derive(Debug, Clone, PartialEq)]
pub struct AlbumSummary {
    /// Identity within the library generation: album name + U+001F + album artist (unique per artist).
    pub key: String,
    pub name: String,
    pub artist: String,
    /// Single-artist page key for `artist`; `None` for a collaboration credit.
    pub artist_key: Option<String>,
    pub year: i32,
    pub added_at: i64,
    pub track_count: u32,
    pub duration_s: f64,
    pub cover_thumb: Option<String>,
    pub cover_full: Option<String>,
    /// `FLAC / 24BIT / 96KHZ`, `MIXED / …`; `None` for an album with no tracks.
    pub quality: Option<String>,
}

impl AlbumSummary {
    pub(crate) fn from_album(album: &azurose_core::Album) -> Self {
        Self {
            key: album_key(&album.name, &album.artist),
            name: album.name.clone(),
            artist: album.artist.clone(),
            artist_key: azurose_core::library_view::single_artist_key(&album.artist),
            year: album.year,
            added_at: album.added_at,
            track_count: album.tracks.len() as u32,
            duration_s: album.tracks.iter().map(|t| t.duration).sum(),
            cover_thumb: album
                .cover_thumb_path
                .as_deref()
                .map(|p| p.to_string_lossy().into_owned()),
            cover_full: album
                .cover_full_path
                .as_deref()
                .map(|p| p.to_string_lossy().into_owned()),
            quality: Track::album_quality_label_iter(&album.tracks),
        }
    }
}

/// One artist row of a library page, grouped from the album artists like the artist grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtistSummary {
    /// Page key ([`azurose_core::library_view::artist_key`], 1.0 lowercase identity).
    pub key: String,
    pub name: String,
    pub album_count: u32,
    pub track_count: u32,
    pub newest_added_at: i64,
}

impl ArtistSummary {
    pub(crate) fn from_summary(artist: &azurose_core::ArtistSummary) -> Self {
        Self {
            key: azurose_core::library_view::artist_key(&artist.name),
            name: artist.name.clone(),
            album_count: artist.album_indices.len() as u32,
            track_count: artist.track_count as u32,
            newest_added_at: artist.newest_added_at,
        }
    }
}

/// One track row of a library page: what the list shows, plus its cover and quality badge.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackSummary {
    /// `Track.id` (equal to [`TrackRef::key`]).
    pub key: String,
    pub title: String,
    pub artist: String,
    /// Single-artist page key for `artist`; `None` for a collaboration credit.
    pub artist_key: Option<String>,
    pub album: String,
    pub duration_s: f64,
    pub track_number: i32,
    pub disc_number: i32,
    pub codec: String,
    pub quality: String,
    pub sample_rate: i32,
    pub bits_per_sample: i32,
    pub channels: i32,
    /// The album's year / added time (`0` when unknown); the scanner stores both on the album.
    pub year: i32,
    pub added_at: i64,
    pub cover_thumb: Option<String>,
}

impl TrackSummary {
    pub(crate) fn from_track(track: &Track, album: &azurose_core::Album) -> Self {
        let codec = track.short_codec();
        Self {
            key: track.id.clone(),
            title: track.title.clone(),
            artist: track.artist.clone(),
            artist_key: azurose_core::library_view::single_artist_key(&track.artist),
            album: track.album.clone(),
            duration_s: track.duration,
            track_number: track.track_number,
            disc_number: track.disc_number,
            quality: track_quality_label(track),
            codec,
            sample_rate: track.sample_rate,
            bits_per_sample: track.bits_per_sample,
            channels: track.channels,
            year: album.year,
            added_at: album.added_at,
            cover_thumb: track
                .cover_thumb_path
                .as_deref()
                .map(|p| p.to_string_lossy().into_owned()),
        }
    }
}

/// A single track's quality line (`FLAC / 24BIT / 96KHZ`), independent of its album.
pub(crate) fn track_quality_label(track: &Track) -> String {
    Track::album_quality_label_iter(std::iter::once(track)).unwrap_or_else(|| track.short_codec())
}

/// Which tracks a page covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackScope {
    /// The whole library, in the requested sort.
    All,
    /// One album, keyed by [`AlbumSummary::key`] (name + U+001F + album artist).
    Album(String),
    /// The albums of one artist, keyed by [`ArtistSummary::key`] (1.0 identity key).
    Artist(String),
    /// A custom playlist, in its stored (drag) order.
    Playlist(i64),
    /// Favorites, in their stored order.
    Liked,
    /// A smart playlist, evaluated with the saved rules, sort and limit.
    SmartPlaylist(i64),
    /// The filtered/sorted album grid the Albums tab currently shows (GAP-B1):
    /// every track of every matching album, each album in stored disc/track order.
    Albums {
        sort: LibrarySort,
        filter: AlbumFilter,
    },
    /// An explicit album selection, in the caller's order; each album in stored disc/track order.
    AlbumKeys(Vec<String>),
}

/// A resolved track scope: its playback source descriptor and every track, in play order.
///
/// The bridge builds playback/queue commands from this, so only a key or an id ever crosses the
/// FFI (GAP-B1).
#[derive(Debug, Clone)]
pub struct ResolvedScope {
    pub source: SourceDescriptor,
    pub tracks: Vec<azurose_core::PlayableTrack>,
}

/// The text and chip filter of the album grid (GAP-Q1, UX-D10).
///
/// Text and every selected chip combine with AND. `artist` is the artist-detail scope and is
/// independent of the chips.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AlbumFilter {
    /// Only albums whose album artist key ([`azurose_core::library_view::artist_key`]) matches.
    pub artist: Option<String>,
    /// As-you-type text over the album name and album artist (case- and diacritic-insensitive,
    /// every whitespace-separated word must match; see [`azurose_core::library_view::fold`]).
    pub text: Option<String>,
    /// The album contains a favorite track.
    pub favorites: bool,
    /// The album contains a lossless track with bit depth > 16 or sample rate > 48 kHz.
    pub hi_res: bool,
    /// The album contains a lossless track (FLAC, ALAC, WAV/PCM, AIFF, WV, APE).
    pub lossless: bool,
    /// The album contains a DSD track.
    pub dsd: bool,
    /// The album was added within the last 30 days.
    pub recently_added: bool,
}

impl AlbumFilter {
    /// Every album.
    pub fn all() -> Self {
        Self::default()
    }

    /// One artist's albums, from a case-folded artist key.
    pub fn artist(key: impl Into<String>) -> Self {
        Self {
            artist: Some(key.into()),
            ..Self::default()
        }
    }

    /// Whether any chip is selected.
    pub fn chips_active(&self) -> bool {
        self.favorites || self.hi_res || self.lossless || self.dsd || self.recently_added
    }

    /// Whether the filter can reject any row (an artist scope alone is applied by the page).
    pub fn is_active(&self) -> bool {
        self.text.as_deref().is_some_and(|text| !text.trim().is_empty()) || self.chips_active()
    }
}

/// The text filter of the artist grid (the artist tab has no chips).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ArtistFilter {
    /// As-you-type text over the artist name.
    pub text: Option<String>,
}

impl ArtistFilter {
    /// Every artist.
    pub fn all() -> Self {
        Self::default()
    }

    /// Whether a text query is present.
    pub fn is_active(&self) -> bool {
        self.text.as_deref().is_some_and(|text| !text.trim().is_empty())
    }
}

/// The text and chip filter of the tracks list (GAP-Q1, UX-D10).
///
/// Text matches the track title, artist and album name with word-AND semantics. Every selected
/// chip also has to match (chips combine with AND, exactly like the album tab).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrackFilter {
    /// As-you-type text over title, artist and album.
    pub text: Option<String>,
    /// The track is a favorite.
    pub favorites: bool,
    /// A lossless file with bit depth > 16 or sample rate > 48 kHz.
    pub hi_res: bool,
    /// A lossless file (FLAC, ALAC, WAV/PCM, AIFF, WV, APE).
    pub lossless: bool,
    /// A DSD file.
    pub dsd: bool,
    /// The album was added within the last 30 days.
    pub recently_added: bool,
}

impl TrackFilter {
    /// Every track.
    pub fn all() -> Self {
        Self::default()
    }

    /// Whether any chip is selected.
    pub fn chips_active(&self) -> bool {
        self.favorites || self.hi_res || self.lossless || self.dsd || self.recently_added
    }

    /// Whether the filter can reject any row.
    pub fn is_active(&self) -> bool {
        self.text.as_deref().is_some_and(|text| !text.trim().is_empty()) || self.chips_active()
    }
}

/// The playlists a search matched (small enough to return in full).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistHit {
    pub id: i64,
    pub name: String,
    /// A smart playlist (the entry is a saved rule set) instead of a custom one.
    pub smart: bool,
    /// Track count of a custom playlist, counting only ids still present in the library; `None`
    /// for a smart playlist (its count needs a full evaluation and is not part of a keystroke
    /// query).
    pub track_count: Option<u32>,
    /// The custom playlist's own cover as a local path, when it has one (Android showed it in the
    /// search results). `None` for a smart playlist and for a playlist without a cover.
    pub cover_path: Option<String>,
}

/// Search hits, capped like Android 1.0.1.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SearchResults {
    pub albums: Vec<AlbumSummary>,
    pub artists: Vec<ArtistSummary>,
    pub tracks: Vec<TrackSummary>,
    /// Custom and smart playlists whose name contains the query (uncapped: the list is small).
    pub playlists: Vec<PlaylistHit>,
    /// Whether a group held more hits than its cap returned.
    pub truncated: SearchTruncation,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SearchTruncation {
    pub albums: bool,
    pub artists: bool,
    pub tracks: bool,
}

/// Which queue section a page reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueSection {
    /// The user "Play next" section.
    PlayNext,
    /// The playback source (album, playlist, artist, search, radio).
    Source,
}

/// One queue row: its position in the whole queue plus the track.
#[derive(Debug, Clone, PartialEq)]
pub struct QueueItem {
    pub position: QueueRef,
    pub track: TrackRef,
}

/// The collections, fetched on demand instead of pushed as an event payload.
#[derive(Debug, Clone)]
pub struct CollectionsSnapshot {
    pub generation: u64,
    pub data: CollectionsData,
}

/// One track's play counters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackPlayStat {
    pub track_id: String,
    pub plays: u32,
    pub last_played_ms: i64,
}

/// The play stats, fetched on demand instead of pushed as an event payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatsSnapshot {
    pub generation: u64,
    /// Rows in track-id order, so a host gets a stable list without a hash map.
    pub rows: Vec<TrackPlayStat>,
}

/// One online lyrics search (GAP-B2): the metadata a picker shows and may edit before searching.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OnlineLyricsQuery {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_s: Option<f64>,
}

/// One online lyrics candidate the lyric picker offers (GAP-B2).
///
/// `text` is the candidate's best text (synced LRC when it has one, else plain lyrics), trimmed;
/// it is what [`ApplyLyrics`](super::command::lyrics::Command::ApplyLyrics) saves. `synced` says
/// the text carries timestamps. `best` marks the top candidate of its provider.
#[derive(Debug, Clone, PartialEq)]
pub struct OnlineLyricCandidate {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_s: Option<f64>,
    pub text: Option<String>,
    pub synced: bool,
    pub instrumental: bool,
    /// Provider label (`LRCLIB`, `NetEase`, `KuGou`, `Lyrics.ovh`).
    pub source: String,
    pub best: bool,
}

/// One online cover candidate the album cover picker offers (GAP-B2).
///
/// `thumb_url` is the picker's identity and its small picture; `full_urls` are tried in order
/// when the chosen cover is set on the album.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnlineCoverCandidate {
    pub title: String,
    pub artist: String,
    /// Release year, when the service gives one.
    pub year: Option<String>,
    pub thumb_url: String,
    /// The pictures to embed/download, largest first (each one tried in turn).
    pub full_urls: Vec<String>,
    /// `iTunes`, `Deezer`, `MusicBrainz`, or `Discogs`.
    pub source: String,
    /// The match the single-cover resolver would pick on its own.
    pub best: bool,
}

/// Why an online lookup (lyrics or covers, GAP-B2) failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnlineLookupError {
    /// No title (lyrics) or no usable artist/album (covers) to look up.
    InvalidQuery,
    /// Every provider for this lookup is disabled in settings.
    Disabled,
    /// The lookup was cancelled before an answer arrived.
    Cancelled,
    /// Every reached provider answered and none had a match.
    NotFound,
    /// A provider rate-limited or is cooling down.
    RateLimited,
    /// The network could not reach the providers.
    Network,
}

impl std::fmt::Display for OnlineLookupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidQuery => "A title (or an artist and album) is required for this lookup.",
            Self::Disabled => "No online providers are enabled for this lookup.",
            Self::Cancelled => "The lookup was cancelled.",
            Self::NotFound => "No matching result found online.",
            Self::RateLimited => "An online provider is rate-limited; try again shortly.",
            Self::Network => "Network error while looking online.",
        })
    }
}

impl std::error::Error for OnlineLookupError {}

/// Where a playlist link import (GAP-B4) fetched its playlist from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkImportSource {
    Spotify,
    YouTubeMusic,
}

impl LinkImportSource {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Spotify => "Spotify",
            Self::YouTubeMusic => "YouTube Music",
        }
    }
}

/// One remote track matched to a local library track (GAP-B4 preview).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchedRemoteTrack {
    pub remote_title: String,
    pub remote_artist: String,
    /// `Track.id` of the local match: what the create command stores.
    pub local_track_id: String,
    pub local_title: String,
    pub local_artist: String,
}

/// One remote track with no local match (GAP-B4 preview).
#[derive(Debug, Clone, PartialEq)]
pub struct UnmatchedRemoteTrack {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_s: Option<f64>,
}

/// The structured result of fetching and matching one playlist link (GAP-B4): the preview a
/// dialog shows before it creates the playlist from [`MatchedRemoteTrack::local_track_id`]s.
#[derive(Debug, Clone, PartialEq)]
pub struct RemotePlaylistPreview {
    pub source: LinkImportSource,
    /// The remote playlist's own name (the create dialog's default).
    pub name: String,
    pub matched: Vec<MatchedRemoteTrack>,
    pub unmatched: Vec<UnmatchedRemoteTrack>,
}

impl RemotePlaylistPreview {
    pub fn matched_count(&self) -> usize { self.matched.len() }

    pub fn unmatched_count(&self) -> usize { self.unmatched.len() }
}

/// Why fetching a playlist link (GAP-B4) failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistLinkImportError {
    /// Not a public Spotify or YouTube / YouTube Music playlist URL.
    InvalidUrl,
    /// The playlist was not found or is private.
    NotFoundOrPrivate,
    /// The playlist has no tracks.
    EmptyPlaylist,
    /// The network could not reach the service.
    Network,
    /// The service answered with a body that could not be parsed.
    Parse,
}

impl std::fmt::Display for PlaylistLinkImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidUrl => "Paste a public Spotify or YouTube Music playlist URL.",
            Self::NotFoundOrPrivate => {
                "Playlist not found or is private. Make sure it is set to Public."
            }
            Self::EmptyPlaylist => "No tracks were found in this playlist.",
            Self::Network => "Network error while fetching the playlist.",
            Self::Parse => "Could not parse the playlist response.",
        })
    }
}

impl std::error::Error for PlaylistLinkImportError {}

/// Why a query failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryError {
    /// The engine stopped before the query was answered.
    Closed,
    /// The query task panicked or the runtime shut down mid-flight.
    Failed,
    /// The caller dropped the query future, so the page was not computed. Only a host that
    /// abandons a page it asked for (typically after a newer event) can see this.
    Cancelled,
}

impl std::fmt::Display for QueryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Closed => f.write_str("the engine has stopped"),
            Self::Failed => f.write_str("the query task failed"),
            Self::Cancelled => f.write_str("the query was cancelled"),
        }
    }
}

impl std::error::Error for QueryError {}
