//! Paged library queries, filters, search and the album ReplayGain command.
//!
//! Every query runs its work on the engine's blocking pool, so the Dart UI thread never blocks.
//! Lists are paged (`offset`/`limit`, capped by the engine and again by the bridge at
//! [`MAX_PAGE_ROWS`]) and covers cross as file paths; no image bytes or whole-library payloads
//! ever travel over the bridge (§3.1, §8). Album, artist and track pages carry the UX-D10 text and
//! chip filters (GAP-Q1); `scan_replay_gain_album` is the only command here (GAP-E7).
//!
//! [`AlbumSummary::key`] is opaque: send it back unchanged to [`tracks_page`] or
//! [`play_album`](crate::api::player::play_album), and never rebuild it from the album name
//! (`Greatest Hits` is not unique).

use flutter_rust_bridge::frb;

use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::library;
use azurose_engine::protocol::query::TrackScope;

use crate::api::engine::{BridgeError, MAX_PAGE_ROWS, TrackRef};
use crate::api::player::{QueueRefDto, QueueSectionDto};

pub use azurose_core::library_view::LibrarySort;
pub use azurose_engine::protocol::query::{
    AlbumFilter, AlbumSummary, ArtistFilter, ArtistSummary, PlaylistHit, SearchResults,
    SearchTruncation, TrackFilter, TrackSummary,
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
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TrackScopeKind {
    #[default]
    All,
    Album,
    Artist,
    Playlist,
    Liked,
    SmartPlaylist,
    /// The filtered/sorted album grid (GAP-B1); needs `sort` and optionally `filter`.
    Albums,
    /// An explicit album selection in `keys` order.
    AlbumKeys,
}

/// A track scope: the kind plus the key, id or album list that kind needs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrackScopeDto {
    pub kind: TrackScopeKind,
    /// `Album` and `Artist` scopes: the opaque key from the matching summary row.
    pub key: Option<String>,
    /// `Playlist` and `SmartPlaylist` scopes.
    pub id: Option<i64>,
    /// `Albums` scope: the album-grid sort.
    pub sort: Option<LibrarySort>,
    /// `Albums` scope: the album-grid text/chip filter.
    pub filter: Option<AlbumFilter>,
    /// `AlbumKeys` scope: album keys in the caller's order.
    pub keys: Vec<String>,
}

impl TrackScopeDto {
    pub(crate) fn to_engine(&self) -> Result<TrackScope, BridgeError> {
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
            TrackScopeKind::Albums => TrackScope::Albums {
                sort: self
                    .sort
                    .ok_or_else(|| BridgeError::invalid("an albums scope needs its sort"))?,
                filter: self.filter.clone().unwrap_or_else(AlbumFilter::all),
            },
            TrackScopeKind::AlbumKeys => TrackScope::AlbumKeys(self.keys.clone()),
        })
    }
}

/// One page of the album grid, in `sort`, with the tab's text/chip filter (GAP-Q1).
pub async fn albums_page(
    sort: LibrarySort,
    filter: AlbumFilter,
    offset: u32,
    limit: u32,
) -> Result<AlbumPage, BridgeError> {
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

/// One page of the artist grid, with the tab's text filter.
pub async fn artists_page(
    sort: LibrarySort,
    filter: ArtistFilter,
    offset: u32,
    limit: u32,
) -> Result<ArtistPage, BridgeError> {
    let page = crate::api::engine::engine()?
        .artists_page(sort, filter, offset, limit.min(MAX_PAGE_ROWS))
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
    filter: TrackFilter,
    offset: u32,
    limit: u32,
) -> Result<TrackPage, BridgeError> {
    let page = crate::api::engine::engine()?
        .tracks_page(
            scope.to_engine()?,
            sort,
            filter,
            offset,
            limit.min(MAX_PAGE_ROWS),
        )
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

/// Scans one album's files for ReplayGain and writes the tags (GAP-E7).
///
/// Album-scoped ReplayGain uses the same in-process pipeline, progress events
/// (`Library::ScanProgress { phase: "replaygain" }`) and completion (`ScanFinished`) as the
/// library-wide scan; only the target album is measured and written.
pub fn scan_replay_gain_album(album_key: String) -> Result<(), BridgeError> {
    crate::api::engine::send_or_closed(
        &crate::api::engine::engine()?,
        Command::Library(library::Command::ScanReplayGainAlbum(album_key)),
    )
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
    /// The album's year (`0` when unknown).
    pub year: i32,
    /// The album's added time in Unix milliseconds.
    pub added_at: i64,
    pub cover_thumb: Option<String>,
}

#[frb(mirror(AlbumFilter))]
pub struct _AlbumFilter {
    /// The artist-detail scope: a case-folded artist key.
    pub artist: Option<String>,
    /// As-you-type text over the album name and album artist.
    pub text: Option<String>,
    /// The album contains a favorite track.
    pub favorites: bool,
    /// The album contains a lossless track above 16 bit or 48 kHz.
    pub hi_res: bool,
    /// The album contains a lossless track.
    pub lossless: bool,
    /// The album contains a DSD track.
    pub dsd: bool,
    /// The album was added within the last 30 days.
    pub recently_added: bool,
}

#[frb(mirror(ArtistFilter))]
pub struct _ArtistFilter {
    /// As-you-type text over the artist name.
    pub text: Option<String>,
}

#[frb(mirror(TrackFilter))]
pub struct _TrackFilter {
    /// As-you-type text over title, artist and album.
    pub text: Option<String>,
    /// The track is a favorite.
    pub favorites: bool,
    /// A lossless file above 16 bit or 48 kHz.
    pub hi_res: bool,
    /// A lossless file (FLAC, ALAC, WAV/PCM, AIFF, WV, APE).
    pub lossless: bool,
    /// A DSD file.
    pub dsd: bool,
    /// The album was added within the last 30 days.
    pub recently_added: bool,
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
