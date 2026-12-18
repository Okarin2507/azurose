//! Flat YouTube Music DTOs and pure conversions from engine protocol types.
//!
//! Split from [`super`] to keep the FRB surface file inside the §3.8 size limit.

use std::path::PathBuf;

use azurose_core::{BrowserInstall, YtmBrowser, YtmBrowserSource, YtmTrack, is_valid_video_id};
use azurose_engine::protocol::query_ytm as engine_ytm;

use crate::api::engine::BridgeError;

/// Detected importable desktop browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtmBrowserSourceDto {
    /// Stable browser id (`brave`, `chrome`, `firefox`, ...); pass it back to import.
    pub id: String,
    pub label: String,
    /// `native`, `flatpak` or `snap`.
    pub install: String,
    pub profile_root: Option<String>,
}

/// One YouTube Music track.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct YtmTrackDto {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_s: f64,
    pub artwork_url: Option<String>,
    pub artist_browse_id: Option<String>,
    pub album_browse_id: Option<String>,
    pub playlist_id: Option<String>,
}

impl YtmTrackDto {
    pub(crate) fn from_core(track: &YtmTrack) -> Self {
        Self {
            video_id: track.video_id.clone(),
            title: track.title.clone(),
            artist: track.artist.clone(),
            album: track.album.clone(),
            duration_s: track.duration,
            artwork_url: track.artwork_url.clone(),
            artist_browse_id: track.artist_browse_id.clone(),
            album_browse_id: track.album_browse_id.clone(),
            playlist_id: track.playlist_id.clone(),
        }
    }

    pub(super) fn into_core(self) -> Result<YtmTrack, BridgeError> {
        if !is_valid_video_id(&self.video_id) {
            return Err(BridgeError::invalid("invalid YouTube video id"));
        }
        Ok(YtmTrack::new(
            self.video_id,
            self.title,
            self.artist,
            self.album,
            self.duration_s,
            self.artwork_url,
            self.artist_browse_id,
            self.album_browse_id,
            self.playlist_id,
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtmAlbumCardDto {
    pub browse_id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<String>,
    pub artwork_url: Option<String>,
}

impl From<engine_ytm::YtmAlbumCard> for YtmAlbumCardDto {
    fn from(card: engine_ytm::YtmAlbumCard) -> Self {
        Self {
            browse_id: card.browse_id,
            title: card.title,
            artist: card.artist,
            year: card.year,
            artwork_url: card.artwork_url,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtmArtistCardDto {
    pub browse_id: String,
    pub name: String,
    pub subtitle: String,
    pub artwork_url: Option<String>,
}

impl From<engine_ytm::YtmArtistCard> for YtmArtistCardDto {
    fn from(card: engine_ytm::YtmArtistCard) -> Self {
        Self {
            browse_id: card.browse_id,
            name: card.name,
            subtitle: card.subtitle,
            artwork_url: card.artwork_url,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtmPlaylistCardDto {
    pub browse_id: String,
    pub title: String,
    pub subtitle: String,
    pub artwork_url: Option<String>,
}

impl From<engine_ytm::YtmPlaylistCard> for YtmPlaylistCardDto {
    fn from(card: engine_ytm::YtmPlaylistCard) -> Self {
        Self {
            browse_id: card.browse_id,
            title: card.title,
            subtitle: card.subtitle,
            artwork_url: card.artwork_url,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YtmShelfItemKind {
    Track,
    Album,
    Artist,
    Playlist,
}

/// One shelf item; `kind` says which optional payload is set.
#[derive(Debug, Clone, PartialEq)]
pub struct YtmShelfItemDto {
    pub kind: YtmShelfItemKind,
    pub track: Option<YtmTrackDto>,
    pub album: Option<YtmAlbumCardDto>,
    pub artist: Option<YtmArtistCardDto>,
    pub playlist: Option<YtmPlaylistCardDto>,
}

impl From<engine_ytm::YtmShelfItem> for YtmShelfItemDto {
    fn from(item: engine_ytm::YtmShelfItem) -> Self {
        let mut dto = Self {
            kind: YtmShelfItemKind::Track,
            track: None,
            album: None,
            artist: None,
            playlist: None,
        };
        match item {
            engine_ytm::YtmShelfItem::Track(track) => {
                dto.kind = YtmShelfItemKind::Track;
                dto.track = Some(YtmTrackDto::from_core(&track));
            }
            engine_ytm::YtmShelfItem::Album(album) => {
                dto.kind = YtmShelfItemKind::Album;
                dto.album = Some(album.into());
            }
            engine_ytm::YtmShelfItem::Artist(artist) => {
                dto.kind = YtmShelfItemKind::Artist;
                dto.artist = Some(artist.into());
            }
            engine_ytm::YtmShelfItem::Playlist(playlist) => {
                dto.kind = YtmShelfItemKind::Playlist;
                dto.playlist = Some(playlist.into());
            }
        }
        dto
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct YtmShelfDto {
    pub title: String,
    pub items: Vec<YtmShelfItemDto>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct YtmFeedDto {
    pub shelves: Vec<YtmShelfDto>,
    pub continuation: Option<String>,
}

impl From<engine_ytm::YtmFeed> for YtmFeedDto {
    fn from(feed: engine_ytm::YtmFeed) -> Self {
        Self {
            shelves: feed
                .shelves
                .into_iter()
                .map(|shelf| YtmShelfDto {
                    title: shelf.title,
                    items: shelf.items.into_iter().map(Into::into).collect(),
                })
                .collect(),
            continuation: feed.continuation,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YtmSearchFilter {
    Songs,
    Albums,
    Artists,
    Playlists,
}

impl From<YtmSearchFilter> for engine_ytm::YtmSearchFilter {
    fn from(filter: YtmSearchFilter) -> Self {
        match filter {
            YtmSearchFilter::Songs => Self::Songs,
            YtmSearchFilter::Albums => Self::Albums,
            YtmSearchFilter::Artists => Self::Artists,
            YtmSearchFilter::Playlists => Self::Playlists,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct YtmSearchResultsDto {
    pub tracks: Vec<YtmTrackDto>,
    pub albums: Vec<YtmAlbumCardDto>,
    pub artists: Vec<YtmArtistCardDto>,
    pub playlists: Vec<YtmPlaylistCardDto>,
    pub continuation: Option<String>,
}

impl From<engine_ytm::YtmSearchResults> for YtmSearchResultsDto {
    fn from(results: engine_ytm::YtmSearchResults) -> Self {
        Self {
            tracks: results
                .tracks
                .iter()
                .map(YtmTrackDto::from_core)
                .collect(),
            albums: results.albums.into_iter().map(Into::into).collect(),
            artists: results.artists.into_iter().map(Into::into).collect(),
            playlists: results.playlists.into_iter().map(Into::into).collect(),
            continuation: results.continuation,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct YtmCollectionDetailDto {
    pub browse_id: String,
    pub title: String,
    pub subtitle: String,
    pub description: String,
    pub thumbnail_url: Option<String>,
    pub year: Option<String>,
    pub is_album: bool,
    pub artist_browse_id: Option<String>,
    pub tracks: Vec<YtmTrackDto>,
    pub continuation: Option<String>,
}

impl From<engine_ytm::YtmCollectionDetail> for YtmCollectionDetailDto {
    fn from(detail: engine_ytm::YtmCollectionDetail) -> Self {
        Self {
            browse_id: detail.browse_id,
            title: detail.title,
            subtitle: detail.subtitle,
            description: detail.description,
            thumbnail_url: detail.thumbnail_url,
            year: detail.year,
            is_album: detail.is_album,
            artist_browse_id: detail.artist_browse_id,
            tracks: detail
                .tracks
                .iter()
                .map(YtmTrackDto::from_core)
                .collect(),
            continuation: detail.continuation,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct YtmArtistDetailDto {
    pub browse_id: String,
    pub name: String,
    pub description: String,
    pub subscribers: Option<String>,
    pub thumbnail_url: Option<String>,
    pub songs: Vec<YtmTrackDto>,
    pub albums: Vec<YtmAlbumCardDto>,
    pub singles: Vec<YtmAlbumCardDto>,
}

impl From<engine_ytm::YtmArtistDetail> for YtmArtistDetailDto {
    fn from(detail: engine_ytm::YtmArtistDetail) -> Self {
        Self {
            browse_id: detail.browse_id,
            name: detail.name,
            description: detail.description,
            subscribers: detail.subscribers,
            thumbnail_url: detail.thumbnail_url,
            songs: detail
                .songs
                .iter()
                .map(YtmTrackDto::from_core)
                .collect(),
            albums: detail.albums.into_iter().map(Into::into).collect(),
            singles: detail.singles.into_iter().map(Into::into).collect(),
        }
    }
}

/// The signed-in YouTube Music library: playlists, saved albums/artists and liked songs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct YtmLibraryDto {
    pub playlists: Vec<YtmPlaylistCardDto>,
    pub albums: Vec<YtmAlbumCardDto>,
    pub artists: Vec<YtmArtistCardDto>,
    pub liked_songs: Vec<YtmTrackDto>,
    pub liked_continuation: Option<String>,
}

impl From<engine_ytm::YtmLibrary> for YtmLibraryDto {
    fn from(library: engine_ytm::YtmLibrary) -> Self {
        Self {
            playlists: library.playlists.into_iter().map(Into::into).collect(),
            albums: library.albums.into_iter().map(Into::into).collect(),
            artists: library.artists.into_iter().map(Into::into).collect(),
            liked_songs: library
                .liked_songs
                .iter()
                .map(YtmTrackDto::from_core)
                .collect(),
            liked_continuation: library.liked_continuation,
        }
    }
}

fn browser_slug(browser: YtmBrowser) -> &'static str {
    match browser {
        YtmBrowser::Brave => "brave",
        YtmBrowser::BraveOrigin => "brave_origin",
        YtmBrowser::BraveBeta => "brave_beta",
        YtmBrowser::BraveNightly => "brave_nightly",
        YtmBrowser::Chrome => "chrome",
        YtmBrowser::ChromeBeta => "chrome_beta",
        YtmBrowser::ChromeDev => "chrome_dev",
        YtmBrowser::ChromeCanary => "chrome_canary",
        YtmBrowser::Chromium => "chromium",
        YtmBrowser::Edge => "edge",
        YtmBrowser::EdgeBeta => "edge_beta",
        YtmBrowser::EdgeDev => "edge_dev",
        YtmBrowser::Opera => "opera",
        YtmBrowser::OperaBeta => "opera_beta",
        YtmBrowser::OperaDeveloper => "opera_developer",
        YtmBrowser::Vivaldi => "vivaldi",
        YtmBrowser::VivaldiSnapshot => "vivaldi_snapshot",
        YtmBrowser::Whale => "whale",
        YtmBrowser::Firefox => "firefox",
        YtmBrowser::Zen => "zen",
        YtmBrowser::LibreWolf => "librewolf",
        YtmBrowser::Floorp => "floorp",
        YtmBrowser::Waterfox => "waterfox",
    }
}

fn browser_from_slug(id: &str) -> Option<YtmBrowser> {
    YtmBrowser::ALL
        .into_iter()
        .find(|browser| browser_slug(*browser) == id)
}

fn install_slug(install: &BrowserInstall) -> &'static str {
    match install {
        BrowserInstall::Native => "native",
        BrowserInstall::Flatpak => "flatpak",
        BrowserInstall::Snap => "snap",
    }
}

fn install_from_slug(install: &str) -> Option<BrowserInstall> {
    match install {
        "native" => Some(BrowserInstall::Native),
        "flatpak" => Some(BrowserInstall::Flatpak),
        "snap" => Some(BrowserInstall::Snap),
        _ => None,
    }
}

impl From<&YtmBrowserSource> for YtmBrowserSourceDto {
    fn from(source: &YtmBrowserSource) -> Self {
        Self {
            id: browser_slug(source.browser).to_owned(),
            label: source.label(),
            install: install_slug(&source.install).to_owned(),
            profile_root: source
                .profile_root
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned()),
        }
    }
}

impl YtmBrowserSourceDto {
    pub(super) fn into_core(self) -> Result<YtmBrowserSource, BridgeError> {
        let browser = browser_from_slug(&self.id)
            .ok_or_else(|| BridgeError::invalid(format!("unknown browser id {:?}", self.id)))?;
        let install = install_from_slug(&self.install).ok_or_else(|| {
            BridgeError::invalid(format!("unknown browser install {:?}", self.install))
        })?;
        Ok(YtmBrowserSource {
            browser,
            install,
            profile_root: self.profile_root.map(PathBuf::from),
        })
    }
}
