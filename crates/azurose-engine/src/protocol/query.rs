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

use super::types::{QueueRef, TrackRef};

pub use azurose_core::library_view::LibrarySort;
pub use azurose_core::listens::RecapSummary;

/// Most albums a search returns (Android 1.0.1 `MAX_ALBUM_HITS`).
pub const MAX_ALBUM_HITS: u32 = 60;
/// Most artists a search returns (Android 1.0.1 `MAX_ARTIST_HITS`).
pub const MAX_ARTIST_HITS: u32 = 60;
/// Most tracks a search returns (Android 1.0.1 `MAX_TRACK_HITS`).
pub const MAX_TRACK_HITS: u32 = 200;

/// Most rows any page returns, however large a `limit` a host passes (FFI guard).
pub const MAX_PAGE_LIMIT: u32 = 10_000;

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
    /// Stable key within the library (`library.json`'s album key, the album name).
    pub key: String,
    pub name: String,
    pub artist: String,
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
            key: album.name.clone(),
            name: album.name.clone(),
            artist: album.artist.clone(),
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
    /// Page key ([`azurose_core::library_view::artist_key`], case-folded).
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
    pub album: String,
    pub duration_s: f64,
    pub track_number: i32,
    pub disc_number: i32,
    /// Short codec label (`FLAC`, `MP3`, `DSD64`, …).
    pub codec: String,
    pub quality: String,
    pub sample_rate: i32,
    pub bits_per_sample: i32,
    pub channels: i32,
    pub cover_thumb: Option<String>,
}

impl TrackSummary {
    pub(crate) fn from_track(track: &Track) -> Self {
        let codec = track.short_codec();
        Self {
            key: track.id.clone(),
            title: track.title.clone(),
            artist: track.artist.clone(),
            album: track.album.clone(),
            duration_s: track.duration,
            track_number: track.track_number,
            disc_number: track.disc_number,
            quality: track_quality_label(track),
            codec,
            sample_rate: track.sample_rate,
            bits_per_sample: track.bits_per_sample,
            channels: track.channels,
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
    /// One album, keyed by [`AlbumSummary::key`].
    Album(String),
    /// The albums of one artist, keyed by [`ArtistSummary::key`] (folded with `artist_key`).
    Artist(String),
    /// A custom playlist, in its stored (drag) order.
    Playlist(i64),
    /// Liked Songs, in its stored order.
    Liked,
    /// A smart playlist, evaluated with the saved rules, sort and limit.
    SmartPlaylist(i64),
}

/// The album filter of [`Engine::albums_page`](crate::Engine::albums_page).
///
/// The frozen desktop library grid has no filter; this exists so an artist page can page that
/// artist's albums without a second query, and it defaults to every album.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AlbumFilter {
    /// Only albums whose album artist key ([`azurose_core::library_view::artist_key`]) matches.
    pub artist: Option<String>,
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
        }
    }
}

/// The playlists a search matched (small enough to return in full).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistHit {
    pub id: i64,
    pub name: String,
    /// A smart playlist (the entry is a saved rule set) instead of a custom one.
    pub smart: bool,
    /// Track count of a custom playlist; `None` for a smart playlist (its count needs a full
    /// evaluation and is not part of a keystroke query).
    pub track_count: Option<u32>,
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

/// Why a query failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryError {
    /// The engine stopped before the query was answered.
    Closed,
    /// The query task panicked or the runtime shut down mid-flight.
    Failed,
}

impl std::fmt::Display for QueryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Closed => f.write_str("the engine has stopped"),
            Self::Failed => f.write_str("the query task failed"),
        }
    }
}

impl std::error::Error for QueryError {}
