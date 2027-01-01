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

use crate::api::engine::{ArtistPictureInfo, BridgeError, MAX_PAGE_ROWS, TrackRef, engine};
#[cfg(any(target_os = "linux", target_os = "windows"))]
use crate::api::engine::BridgeErrorCode;
use crate::api::player::{QueueRefDto, QueueSectionDto};

pub use azurose_core::library_view::LibrarySort;
pub use azurose_engine::protocol::query::{
    AlbumFilter, AlbumSummary, ArtistFilter, ArtistSummary, OnlineCoverCandidate, PlaylistHit,
    SearchResults, SearchTruncation, TrackFilter, TrackSummary,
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

/// Scans the whole library for ReplayGain and writes the tags (`Library::ScanReplayGain`):
/// the settings screen's "Scan ReplayGain now" action.
pub fn scan_replay_gain() -> Result<(), BridgeError> {
    crate::api::engine::send_or_closed(
        &crate::api::engine::engine()?,
        Command::Library(library::Command::ScanReplayGain),
    )
}

/// Stops a running ReplayGain scan (`Library::CancelReplayGain`).
pub fn cancel_replay_gain() -> Result<(), BridgeError> {
    crate::api::engine::send_or_closed(
        &crate::api::engine::engine()?,
        Command::Library(library::Command::CancelReplayGain),
    )
}

/// Drops every cached album cover and extracts them again (`Library::ResyncCovers`).
pub fn resync_covers() -> Result<(), BridgeError> {
    crate::api::engine::send_or_closed(
        &crate::api::engine::engine()?,
        Command::Library(library::Command::ResyncCovers),
    )
}

/// Adds `folders` to the configured library folders and starts a scan of all
/// of them (`Library::ScanFolders`, onboarding / "Add music").
///
/// An empty list is a no-op in the engine; the UI treats an empty picker
/// result as "cancelled" and does not call this at all.
pub fn scan_folders(folders: Vec<String>) -> Result<(), BridgeError> {
    crate::api::engine::send_or_closed(
        &crate::api::engine::engine()?,
        Command::Library(library::Command::ScanFolders(
            folders.into_iter().map(std::path::PathBuf::from).collect(),
        )),
    )
}

/// Adds audio files and scans them (`Library::ScanFiles`, the settings screen's "Add files").
pub fn scan_files(paths: Vec<String>) -> Result<(), BridgeError> {
    crate::api::engine::send_or_closed(
        &crate::api::engine::engine()?,
        Command::Library(library::Command::ScanFiles(
            paths.into_iter().map(std::path::PathBuf::from).collect(),
        )),
    )
}

/// Removes one library folder (`Library::RemoveFolder`).
pub fn remove_folder(path: String) -> Result<(), BridgeError> {
    crate::api::engine::send_or_closed(
        &crate::api::engine::engine()?,
        Command::Library(library::Command::RemoveFolder(path)),
    )
}

/// Opens the native music-folder picker and returns the chosen folder paths.
///
/// Linux uses the XDG Desktop Portal picker from `azurose-platform-linux`
/// (the same one the iced settings screen used); cancelling returns an empty
/// list. The platform classifies the failure by error type
/// (`FolderPickError::is_unavailable`): only a missing portal/service/
/// interface (or a build without portal support) maps to
/// [`crate::api::engine::BridgeErrorCode::FolderPickerUnavailable`]; every other failure —
/// notably a transient response — is `Internal`, so the UI keeps its retry.
/// Other platforms have no picker yet (Windows P8, mobile P6/P9) and
/// return an empty list, which the UI reads as "cancelled".
pub async fn pick_music_folders() -> Result<Vec<String>, BridgeError> {
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    {
        #[cfg(target_os = "linux")]
        let res = azurose_platform_linux::pick_music_folders().await;
        #[cfg(target_os = "windows")]
        let res = azurose_platform_windows::pick_music_folders().await;
        res.map(|paths| {
            paths
                .iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect()
        })
        .map_err(|error| {
            let code = if error.is_unavailable() {
                BridgeErrorCode::FolderPickerUnavailable
            } else {
                BridgeErrorCode::Internal
            };
            BridgeError::new(code, error.to_string())
        })
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Ok(Vec::new())
    }
}

/// Searches the enabled artwork providers for one album's covers (GAP-B2, the cover picker).
/// Candidates keep provider order; an empty list means every provider answered, none matched.
pub async fn search_online_album_covers(
    artist: String,
    album: String,
) -> Result<Vec<OnlineCoverCandidate>, BridgeError> {
    Ok(engine()?
        .search_online_album_covers(artist, album)
        .await?)
}

/// Sets the chosen online cover on one album (GAP-B2): the first URL that downloads a sane
/// image is stored by core and the library reloads (`Library::Changed` plus a notice).
pub fn set_album_cover_from_urls(album_key: String, urls: Vec<String>) -> Result<(), BridgeError> {
    crate::api::engine::send_or_closed(
        &crate::api::engine::engine()?,
        Command::Library(library::Command::SetAlbumCoverFromUrls { album_key, urls }),
    )
}

/// Sets one album's cover from a local image file (WP5.6 cover picker). Same sanity limits and
/// store path as a downloaded cover; the library reloads and a notice reports the result.
pub fn set_album_cover_from_file(
    album_key: String,
    image_path: String,
) -> Result<(), BridgeError> {
    crate::api::engine::send_or_closed(
        &crate::api::engine::engine()?,
        Command::Library(library::Command::SetAlbumCoverFromFile {
            album_key,
            image_path: std::path::PathBuf::from(image_path),
        }),
    )
}

/// Removes one album's cached cover so the file's own art takes over on the next rescan
/// (WP5.6 cover picker "Reset").
pub fn reset_album_cover(album_key: String) -> Result<(), BridgeError> {
    crate::api::engine::send_or_closed(
        &crate::api::engine::engine()?,
        Command::Library(library::Command::ResetAlbumCover { album_key }),
    )
}

/// The picture currently resolved for one artist (GAP-B3), custom before auto-fetched, or `None`
/// when the artist has none. The key is canonicalized with the 1.0 `artist_key` in the engine.
pub async fn artist_picture(artist_key: String) -> Result<Option<ArtistPictureInfo>, BridgeError> {
    Ok(engine()?.artist_picture(artist_key).await?)
}

/// Sets the user-customized artist picture from a local image file (GAP-B3). The outcome arrives
/// as `Library::ArtistPictureChanged` plus a notice.
pub fn change_artist_picture(artist_key: String, image_path: String) -> Result<(), BridgeError> {
    crate::api::engine::send_or_closed(
        &crate::api::engine::engine()?,
        Command::Library(library::Command::ChangeArtistPicture {
            artist_key,
            image_path: std::path::PathBuf::from(image_path),
        }),
    )
}

/// Removes the customized artist picture; the auto-fetched one takes over (GAP-B3).
pub fn reset_artist_picture(artist_key: String) -> Result<(), BridgeError> {
    crate::api::engine::send_or_closed(
        &crate::api::engine::engine()?,
        Command::Library(library::Command::ResetArtistPicture { artist_key }),
    )
}

/// Re-fetches one artist's picture online (GAP-B3): its cached miss is forgotten first, then
/// the auto-fetched picture is replaced when a service has one.
pub fn refresh_artist_picture(
    artist_key: String,
    artist_name: String,
) -> Result<(), BridgeError> {
    crate::api::engine::send_or_closed(
        &crate::api::engine::engine()?,
        Command::Library(library::Command::RefreshArtistPicture {
            artist_key,
            artist_name,
        }),
    )
}

/// Clears every auto-fetched artist picture and cached miss (the Settings action, GAP-B3);
/// customized pictures are preserved.
pub fn refresh_all_artist_pictures() -> Result<(), BridgeError> {
    crate::api::engine::send_or_closed(
        &crate::api::engine::engine()?,
        Command::Library(library::Command::RefreshAllArtistPictures),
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
    /// The album artist's single-artist page key; `None` for a collaboration credit.
    pub artist_key: Option<String>,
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
    /// The track artist's single-artist page key; `None` for a collaboration credit.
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

#[frb(mirror(OnlineCoverCandidate))]
pub struct _OnlineCoverCandidate {
    pub title: String,
    pub artist: String,
    /// Release year, when the service gives one.
    pub year: Option<String>,
    /// The picker's identity for this candidate and its small picture.
    pub thumb_url: String,
    /// The pictures to download, largest first (each one tried in turn).
    pub full_urls: Vec<String>,
    /// `iTunes`, `Deezer`, `MusicBrainz`, or `Discogs`.
    pub source: String,
    /// The match the single-cover resolver would pick on its own.
    pub best: bool,
}
