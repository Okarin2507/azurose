//! Paged library queries and search.
//!
//! Every function is async and runs its work on the engine's blocking pool, so the Dart UI thread
//! never blocks. Lists are paged (`offset`/`limit`, capped by the engine and again by the bridge
//! at [`MAX_PAGE_ROWS`]) and covers cross as file paths; no image bytes or whole-library payloads
//! ever travel over the bridge (§3.1, §8).
//!
//! [`AlbumSummary::key`] is opaque: send it back unchanged to [`tracks_page`] or
//! [`play_album`](crate::api::player::play_album), and never rebuild it from the album name
//! (`Greatest Hits` is not unique).

use flutter_rust_bridge::frb;

use azurose_engine::protocol::query::{AlbumFilter, TrackScope};

use crate::api::engine::{BridgeError, MAX_PAGE_ROWS, TrackRef};
use crate::api::player::{QueueRefDto, QueueSectionDto};

pub use azurose_core::library_view::LibrarySort;
pub use azurose_engine::protocol::query::{
    AlbumSummary, ArtistSummary, PlaylistHit, SearchResults, SearchTruncation, TrackSummary,
};

/// One page of the album grid.
#[derive(Debug, Clone, PartialEq)]
pub struct AlbumPage {
    pub items: Vec<AlbumSummary>,
    pub offset: u32,
    /// Rows in the whole list (or filter), before `offset`/`limit`.
    pub total: u32,
    /// Library generation this page was computed from.
    pub generation: u64,
}

/// One page of the artist grid.
#[derive(Debug, Clone, PartialEq)]
pub struct ArtistPage {
    pub items: Vec<ArtistSummary>,
    pub offset: u32,
    pub total: u32,
    pub generation: u64,
}

/// One page of a track list.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackPage {
    pub items: Vec<TrackSummary>,
    pub offset: u32,
    pub total: u32,
    pub generation: u64,
}

/// One queue row: its section/index plus the track.
#[derive(Debug, Clone, PartialEq)]
pub struct QueueItemDto {
    pub position: QueueRefDto,
    pub track: TrackRef,
}

/// One page of a queue section.
#[derive(Debug, Clone, PartialEq)]
pub struct QueuePage {
    pub items: Vec<QueueItemDto>,
    pub offset: u32,
    pub total: u32,
    /// Queue revision this page was computed from.
    pub generation: u64,
}

/// Which tracks [`tracks_page`] covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackScopeKind {
    All,
    Album,
    Artist,
    Playlist,
    Liked,
    SmartPlaylist,
}

/// A track scope: the kind plus the key or id that kind needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackScopeDto {
    pub kind: TrackScopeKind,
    /// `Album` and `Artist` scopes: the opaque key from the matching summary row.
    pub key: Option<String>,
    /// `Playlist` and `SmartPlaylist` scopes.
    pub id: Option<i64>,
}

impl TrackScopeDto {
    fn to_engine(&self) -> Result<TrackScope, BridgeError> {
        Ok(match self.kind {
            TrackScopeKind::All => TrackScope::All,
            TrackScopeKind::Liked => TrackScope::Liked,
            TrackScopeKind::Album => TrackScope::Album(
                self.key
                    .clone()
                    .ok_or_else(|| BridgeError::invalid("an album scope needs its key"))?,
            ),
            TrackScopeKind::Artist => TrackScope::Artist(
                self.key
                    .clone()
                    .ok_or_else(|| BridgeError::invalid("an artist scope needs its key"))?,
            ),
            TrackScopeKind::Playlist => TrackScope::Playlist(
                self.id
                    .ok_or_else(|| BridgeError::invalid("a playlist scope needs its id"))?,
            ),
            TrackScopeKind::SmartPlaylist => TrackScope::SmartPlaylist(
                self.id
                    .ok_or_else(|| BridgeError::invalid("a smart playlist scope needs its id"))?,
            ),
        })
    }
}

/// One page of the album grid, optionally restricted to one artist key, in `sort`.
pub async fn albums_page(
    sort: LibrarySort,
    artist_key: Option<String>,
    offset: u32,
    limit: u32,
) -> Result<AlbumPage, BridgeError> {
    let filter = match artist_key {
        Some(key) => AlbumFilter::artist(key),
        None => AlbumFilter::all(),
    };
    let page = crate::api::engine::engine()?
        .albums_page(sort, filter, offset, limit.min(MAX_PAGE_ROWS))
        .await?;
    Ok(AlbumPage {
        items: page.items,
        offset: page.offset,
        total: page.total,
        generation: page.generation,
    })
}

/// One page of the artist grid.
pub async fn artists_page(
    sort: LibrarySort,
    offset: u32,
    limit: u32,
) -> Result<ArtistPage, BridgeError> {
    let page = crate::api::engine::engine()?
        .artists_page(sort, offset, limit.min(MAX_PAGE_ROWS))
        .await?;
    Ok(ArtistPage {
        items: page.items,
        offset: page.offset,
        total: page.total,
        generation: page.generation,
    })
}

/// One page of a track list.
pub async fn tracks_page(
    scope: TrackScopeDto,
    sort: LibrarySort,
    offset: u32,
    limit: u32,
) -> Result<TrackPage, BridgeError> {
    let page = crate::api::engine::engine()?
        .tracks_page(scope.to_engine()?, sort, offset, limit.min(MAX_PAGE_ROWS))
        .await?;
    Ok(TrackPage {
        items: page.items,
        offset: page.offset,
        total: page.total,
        generation: page.generation,
    })
}

/// Capped album/artist/track hits plus matching playlists.
pub async fn search(query: String) -> Result<SearchResults, BridgeError> {
    Ok(crate::api::engine::engine()?.search(query).await?)
}

/// One page of a queue section (at most 500 rows; `total` still counts the whole section).
pub async fn queue_page(
    section: QueueSectionDto,
    offset: u32,
    limit: u32,
) -> Result<QueuePage, BridgeError> {
    let page = crate::api::engine::engine()?
        .queue_page(section.to_engine(), offset, limit.min(MAX_PAGE_ROWS))
        .await?;
    Ok(QueuePage {
        items: page
            .items
            .into_iter()
            .map(|item| QueueItemDto {
                position: QueueRefDto::from_engine(item.position),
                track: item.track,
            })
            .collect(),
        offset: page.offset,
        total: page.total,
        generation: page.generation,
    })
}

// ---------------------------------------------------------------------------------------------
// Mirrored engine / core types
// ---------------------------------------------------------------------------------------------

#[frb(mirror(LibrarySort))]
pub enum _LibrarySort {
    AddedDesc,
    AddedAsc,
    NameAsc,
    NameDesc,
    ArtistAsc,
    ArtistDesc,
    YearDesc,
    YearAsc,
    PlayedDesc,
    PlayedAsc,
    PlaysDesc,
    PlaysAsc,
}

#[frb(mirror(AlbumSummary))]
pub struct _AlbumSummary {
    /// Opaque identity within the library generation; send it back unchanged.
    pub key: String,
    pub name: String,
    pub artist: String,
    pub year: i32,
    pub added_at: i64,
    pub track_count: u32,
    pub duration_s: f64,
    pub cover_thumb: Option<String>,
    pub cover_full: Option<String>,
    pub quality: Option<String>,
}

#[frb(mirror(ArtistSummary))]
pub struct _ArtistSummary {
    pub key: String,
    pub name: String,
    pub album_count: u32,
    pub track_count: u32,
    pub newest_added_at: i64,
}

#[frb(mirror(TrackSummary))]
pub struct _TrackSummary {
    /// `Track.id` (the absolute file path for local files); pass it to the play/queue commands.
    pub key: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_s: f64,
    pub track_number: i32,
    pub disc_number: i32,
    pub codec: String,
    pub quality: String,
    pub sample_rate: i32,
    pub bits_per_sample: i32,
    pub channels: i32,
    pub cover_thumb: Option<String>,
}

#[frb(mirror(PlaylistHit))]
pub struct _PlaylistHit {
    pub id: i64,
    pub name: String,
    pub smart: bool,
    pub track_count: Option<u32>,
    /// The playlist's own cover as a local path, when it has one.
    pub cover_path: Option<String>,
}

#[frb(mirror(SearchTruncation))]
pub struct _SearchTruncation {
    pub albums: bool,
    pub artists: bool,
    pub tracks: bool,
}

#[frb(mirror(SearchResults))]
pub struct _SearchResults {
    pub albums: Vec<AlbumSummary>,
    pub artists: Vec<ArtistSummary>,
    pub tracks: Vec<TrackSummary>,
    pub playlists: Vec<PlaylistHit>,
    pub truncated: SearchTruncation,
}
