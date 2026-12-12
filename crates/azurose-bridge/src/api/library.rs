//! Paged library queries, search, collections, stats and the recap read.
//!
//! Every function is async and runs its work on the engine's blocking pool, so the Dart UI thread
//! never blocks. Lists are paged (`offset`/`limit`, capped by the engine) and covers cross as file
//! paths; no image bytes or whole-library payloads ever travel over the bridge (§3.1, §8).
//!
//! [`AlbumSummary::key`] is opaque: send it back unchanged to [`tracks_page`] or `play_album`, and
//! never rebuild it from the album name (`Greatest Hits` is not unique).

use std::collections::HashMap;

use azurose_core::{Album, PlayableTrack};
use flutter_rust_bridge::frb;

use azurose_engine::protocol::query::{AlbumFilter, TrackScope};

use crate::api::engine::{self as engine_api, BridgeError, QueueRefDto, QueueSectionDto, TrackRef};

pub use azurose_core::library_view::LibrarySort;
pub use azurose_core::listens::recap::{Bucket, Persona, RankedAlbum, RankedArtist, RankedTrack};
pub use azurose_core::listens::{Listen, ListenSource};
pub use azurose_engine::protocol::query::{
    AlbumSummary, ArtistSummary, PlaylistHit, SearchResults, SearchTruncation, StatsSnapshot,
    TrackPlayStat, TrackSummary,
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
    let page = engine_api::engine()?
        .albums_page(sort, filter, offset, limit)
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
    let page = engine_api::engine()?
        .artists_page(sort, offset, limit)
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
    let page = engine_api::engine()?
        .tracks_page(scope.to_engine()?, sort, offset, limit)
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
    Ok(engine_api::engine()?.search(query).await?)
}

/// One page of a queue section (at most 500 rows; `total` still counts the whole section).
pub async fn queue_page(
    section: QueueSectionDto,
    offset: u32,
    limit: u32,
) -> Result<QueuePage, BridgeError> {
    let page = engine_api::engine()?
        .queue_page(section.to_engine(), offset, limit)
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

/// All custom playlists, smart playlists and the liked list, plus the generation.
///
/// Unknown JSON keys are not exposed: the UI reads collections but never writes them back
/// wholesale, so a save cannot drop a newer build's data.
pub async fn collections() -> Result<CollectionsSnapshotDto, BridgeError> {
    let snapshot = engine_api::engine()?.collections().await?;
    Ok(CollectionsSnapshotDto {
        generation: snapshot.generation,
        data: CollectionsDataDto {
            liked: snapshot.data.liked,
            playlists: snapshot
                .data
                .playlists
                .into_iter()
                .map(|playlist| PlaylistDataDto {
                    id: playlist.id,
                    name: playlist.name,
                    cover_art: playlist.cover_art,
                    track_ids: playlist.track_ids,
                })
                .collect(),
            smart: snapshot.data.smart.map(|smart| {
                smart
                    .into_iter()
                    .map(|playlist| SmartPlaylistDataDto {
                        id: playlist.id,
                        name: playlist.name,
                        match_all: playlist.match_all,
                        rules: playlist
                            .rules
                            .into_iter()
                            .map(|rule| SmartRuleDto {
                                field: rule.field,
                                op: rule.op,
                                value: rule.value,
                            })
                            .collect(),
                        sort: playlist.sort,
                        limit: playlist.limit,
                    })
                    .collect()
            }),
            imported_from: snapshot.data.imported_from,
        },
    })
}

/// Play counters as a stable, track-id-ordered list, plus the generation.
pub async fn stats() -> Result<StatsSnapshot, BridgeError> {
    Ok(engine_api::engine()?.stats().await?)
}

/// The summary of a `compute_recap` request once `RecapReady` arrived; `None` before that.
pub async fn recap(request: u64) -> Result<Option<RecapSummaryDto>, BridgeError> {
    let summary = engine_api::engine()?.recap(request).await?;
    Ok(summary.map(RecapSummaryDto::from_engine))
}

// ---------------------------------------------------------------------------------------------
// Track resolution for playback commands
// ---------------------------------------------------------------------------------------------

/// Resolves track ids to playable tracks in the given order, skipping ids that no longer exist.
pub(crate) fn playable_tracks(track_keys: &[String]) -> Result<Vec<PlayableTrack>, BridgeError> {
    if track_keys.is_empty() {
        return Err(BridgeError::nothing_to_play());
    }
    let albums = engine_api::load_library()?;
    let index: HashMap<&str, &azurose_core::Track> = albums
        .iter()
        .flat_map(|album| album.tracks.iter())
        .map(|track| (track.id.as_str(), track))
        .collect();
    let tracks: Vec<PlayableTrack> = track_keys
        .iter()
        .filter_map(|key| index.get(key.as_str()))
        .map(|track| PlayableTrack::Local((*track).clone()))
        .collect();
    if tracks.is_empty() {
        return Err(BridgeError::nothing_to_play());
    }
    Ok(tracks)
}

/// Resolves an album key to its display title and tracks in stored order.
pub(crate) fn album_tracks(key: &str) -> Result<(String, Vec<PlayableTrack>), BridgeError> {
    let (name, artist) = key
        .split_once('\u{1f}')
        .ok_or_else(|| BridgeError::invalid("the album key is not an engine album key"))?;
    let albums: Vec<Album> = engine_api::load_library()?;
    let album = albums
        .into_iter()
        .find(|album| album.name == name && album.artist == artist)
        .ok_or_else(BridgeError::nothing_to_play)?;
    let title = album.name.clone();
    let tracks = album.tracks.into_iter().map(PlayableTrack::Local).collect();
    Ok((title, tracks))
}

// ---------------------------------------------------------------------------------------------
// Collections DTOs
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct CollectionsSnapshotDto {
    pub generation: u64,
    pub data: CollectionsDataDto,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CollectionsDataDto {
    pub liked: Vec<String>,
    pub playlists: Vec<PlaylistDataDto>,
    /// `None` when the file predates smart playlists.
    pub smart: Option<Vec<SmartPlaylistDataDto>>,
    pub imported_from: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistDataDto {
    pub id: i64,
    pub name: String,
    pub cover_art: Option<String>,
    pub track_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmartPlaylistDataDto {
    pub id: i64,
    pub name: String,
    pub match_all: bool,
    pub rules: Vec<SmartRuleDto>,
    pub sort: String,
    pub limit: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmartRuleDto {
    pub field: String,
    pub op: String,
    pub value: String,
}

// ---------------------------------------------------------------------------------------------
// Recap DTOs
// ---------------------------------------------------------------------------------------------

/// A recap period. `kind` decides which of `year` / `month` matter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecapPeriodKind {
    Month,
    Year,
    ThisWeek,
    Last4Weeks,
    Last6Months,
    Lifetime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecapPeriodDto {
    pub kind: RecapPeriodKind,
    pub year: i32,
    /// `1..=12`, only for `Month`.
    pub month: u32,
}

impl From<azurose_core::listens::RecapPeriod> for RecapPeriodDto {
    fn from(period: azurose_core::listens::RecapPeriod) -> Self {
        use azurose_core::listens::RecapPeriod as P;
        match period {
            P::Month { year, month } => Self {
                kind: RecapPeriodKind::Month,
                year,
                month,
            },
            P::Year(year) => Self {
                kind: RecapPeriodKind::Year,
                year,
                month: 0,
            },
            P::ThisWeek => Self {
                kind: RecapPeriodKind::ThisWeek,
                year: 0,
                month: 0,
            },
            P::Last4Weeks => Self {
                kind: RecapPeriodKind::Last4Weeks,
                year: 0,
                month: 0,
            },
            P::Last6Months => Self {
                kind: RecapPeriodKind::Last6Months,
                year: 0,
                month: 0,
            },
            P::Lifetime => Self {
                kind: RecapPeriodKind::Lifetime,
                year: 0,
                month: 0,
            },
        }
    }
}

/// One month of the "top tracks per month" chart.
#[derive(Debug, Clone, PartialEq)]
pub struct RecapMonthDto {
    /// 1..=12.
    pub month: u32,
    pub track: RankedTrack,
}

/// One listen source and how many listens came from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecapSourceDto {
    pub source: ListenSource,
    pub listens: u32,
}

/// The recap summary, with arrays instead of fixed-size tuples for easy Dart use.
#[derive(Debug, Clone, PartialEq)]
pub struct RecapSummaryDto {
    pub period: Option<RecapPeriodDto>,
    pub from_ms: i64,
    pub to_ms: i64,
    pub listens: u32,
    pub total_ms: u64,
    pub distinct_tracks: u32,
    pub distinct_artists: u32,
    pub distinct_albums: u32,
    pub top_tracks: Vec<RankedTrack>,
    pub top_artists: Vec<RankedArtist>,
    pub top_albums: Vec<RankedAlbum>,
    /// Milliseconds per local hour of day (24 entries).
    pub hours: Vec<u64>,
    /// Milliseconds per weekday, Monday first (7 entries).
    pub weekdays: Vec<u64>,
    pub buckets: Vec<Bucket>,
    pub busiest_day: Option<Bucket>,
    pub active_days: u32,
    pub longest_streak_days: u32,
    pub new_artists: u32,
    pub first_listen: Option<RankedTrack>,
    pub first_listen_ts: Option<i64>,
    pub monthly_top: Vec<RecapMonthDto>,
    pub prev_total_ms: Option<u64>,
    pub persona: Persona,
    pub sources: Vec<RecapSourceDto>,
    pub recent: Vec<Listen>,
}

impl RecapSummaryDto {
    fn from_engine(summary: azurose_core::listens::RecapSummary) -> Self {
        Self {
            period: summary.period.map(RecapPeriodDto::from),
            from_ms: summary.from_ms,
            to_ms: summary.to_ms,
            listens: summary.listens,
            total_ms: summary.total_ms,
            distinct_tracks: summary.distinct_tracks,
            distinct_artists: summary.distinct_artists,
            distinct_albums: summary.distinct_albums,
            top_tracks: summary.top_tracks,
            top_artists: summary.top_artists,
            top_albums: summary.top_albums,
            hours: summary.hours.to_vec(),
            weekdays: summary.weekdays.to_vec(),
            buckets: summary.buckets,
            busiest_day: summary.busiest_day,
            active_days: summary.active_days,
            longest_streak_days: summary.longest_streak_days,
            new_artists: summary.new_artists,
            first_listen: summary.first_listen,
            first_listen_ts: summary.first_listen_ts,
            monthly_top: summary
                .monthly_top
                .into_iter()
                .map(|(month, track)| RecapMonthDto { month, track })
                .collect(),
            prev_total_ms: summary.prev_total_ms,
            persona: summary.persona,
            sources: summary
                .sources
                .into_iter()
                .map(|(source, listens)| RecapSourceDto { source, listens })
                .collect(),
            recent: summary.recent,
        }
    }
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

#[frb(mirror(TrackPlayStat))]
pub struct _TrackPlayStat {
    pub track_id: String,
    pub plays: u32,
    pub last_played_ms: i64,
}

#[frb(mirror(StatsSnapshot))]
pub struct _StatsSnapshot {
    pub generation: u64,
    pub rows: Vec<TrackPlayStat>,
}

#[frb(mirror(RankedTrack))]
pub struct _RankedTrack {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub id: Option<String>,
    pub plays: u32,
    pub ms: u64,
}

#[frb(mirror(RankedArtist))]
pub struct _RankedArtist {
    pub name: String,
    pub plays: u32,
    pub ms: u64,
    pub sample_id: Option<String>,
    pub sample_title: String,
    pub sample_album: String,
}

#[frb(mirror(RankedAlbum))]
pub struct _RankedAlbum {
    pub title: String,
    pub artist: String,
    pub id: Option<String>,
    pub plays: u32,
    pub ms: u64,
}

#[frb(mirror(Bucket))]
pub struct _Bucket {
    pub start_ms: i64,
    pub ms: u64,
    pub plays: u32,
}

#[frb(mirror(Persona))]
pub enum _Persona {
    NightOwl,
    EarlyBird,
    Loyalist,
    Explorer,
    Marathoner,
    Eclectic,
}

#[frb(mirror(ListenSource))]
pub enum _ListenSource {
    Local,
    Spotify,
    AppleMusic,
    LastFm,
    ListenBrainz,
    YouTubeMusic,
}

#[frb(mirror(Listen))]
pub struct _Listen {
    pub ts: i64,
    pub ms: u32,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub dur: u32,
    pub id: Option<String>,
    pub vid: Option<String>,
    pub src: ListenSource,
}
