//! YouTube Music models shared by the parsers, the play queue and the FFI layer.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Prefix of the RAM-only queue id of a YouTube Music track (`ytm:<video_id>`).
pub const YTM_ID_PREFIX: &str = "ytm:";

/// Audio quality preference for YouTube Music playback (`YtmQuality` setting, kebab-case).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum YtmQuality {
    /// Opus <= 80 kbps (itag 249/250) or the lowest https audio stream.
    Low,
    /// Opus <= 160 kbps / AAC 128 kbps (itag 251/140).
    Normal,
    /// Highest available audio stream (Premium 256 kbps when signed in, else Opus ~128-160 kbps).
    #[default]
    High,
}

impl YtmQuality {
    pub const ALL: [Self; 3] = [Self::Low, Self::Normal, Self::High];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Normal => "Normal",
            Self::High => "High",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Low => "Data saver (~48–70 kbps Opus)",
            Self::Normal => "Standard (~128–160 kbps Opus/AAC)",
            Self::High => "Highest available (up to 256 kbps with Premium)",
        }
    }
}

impl fmt::Display for YtmQuality {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Tallest music-video stream fetched for the Now Playing video view (`YtmVideoMaxHeight`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum YtmVideoMaxHeight {
    #[serde(rename = "480p")]
    P480,
    #[serde(rename = "720p")]
    P720,
    #[default]
    #[serde(rename = "1080p")]
    P1080,
}

impl YtmVideoMaxHeight {
    pub const ALL: [Self; 3] = [Self::P480, Self::P720, Self::P1080];

    pub const fn height(self) -> u32 {
        match self {
            Self::P480 => 480,
            Self::P720 => 720,
            Self::P1080 => 1080,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::P480 => "480p",
            Self::P720 => "720p",
            Self::P1080 => "1080p",
        }
    }
}

impl fmt::Display for YtmVideoMaxHeight {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Validates a YouTube 11-character video id (`[A-Za-z0-9_-]{11}`).
pub fn is_valid_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Validates a playlist / browse id (`[A-Za-z0-9_-]{8,128}`).
pub fn is_valid_list_id(id: &str) -> bool {
    (8..=128).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The RAM-only queue id of a video (`ytm:<video_id>`).
pub fn ytm_track_id(video_id: &str) -> String {
    format!("{YTM_ID_PREFIX}{video_id}")
}

/// The video id inside a `ytm:<video_id>` queue id.
pub fn video_id_of(track_id: &str) -> Option<&str> {
    track_id
        .strip_prefix(YTM_ID_PREFIX)
        .filter(|v| is_valid_video_id(v))
}

/// Metadata of a YouTube Music track in browse/search results or the play queue.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct YtmTrack {
    /// 11-char YouTube video id.
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Seconds; 0 when unknown.
    pub duration: f64,
    /// Validated HTTPS artwork URL (`*.googleusercontent.com`, `*.ggpht.com`, `i.ytimg.com`).
    pub artwork_url: Option<String>,
    pub artist_browse_id: Option<String>,
    pub album_browse_id: Option<String>,
    pub playlist_id: Option<String>,
}

impl YtmTrack {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        video_id: impl Into<String>,
        title: impl Into<String>,
        artist: impl Into<String>,
        album: impl Into<String>,
        duration: f64,
        artwork_url: Option<String>,
        artist_browse_id: Option<String>,
        album_browse_id: Option<String>,
        playlist_id: Option<String>,
    ) -> Self {
        Self {
            video_id: video_id.into(),
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            duration: if duration.is_finite() && duration > 0.0 {
                duration
            } else {
                0.0
            },
            artwork_url,
            artist_browse_id,
            album_browse_id,
            playlist_id,
        }
    }

    /// `ytm:<video_id>`.
    pub fn queue_id(&self) -> String {
        ytm_track_id(&self.video_id)
    }
}

/// A parsed `music.youtube.com` / `youtube.com` / `youtu.be` link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum YtmParsedUrl {
    Video {
        video_id: String,
        list_id: Option<String>,
    },
    Playlist {
        list_id: String,
    },
}

/// Parses a direct YouTube (Music) URL into a validated video or playlist target.
pub fn parse_ytm_url(raw: &str) -> Option<YtmParsedUrl> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || !trimmed.bytes().all(|b| matches!(b, 0x21..=0x7e)) {
        return None;
    }
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))?;
    let (authority, path_and_query) = match rest.find(['/', '?', '#']) {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, ""),
    };
    if authority.is_empty() || authority.contains(['@', '\\', '%']) {
        return None;
    }
    let host = authority
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(
        host.as_str(),
        "music.youtube.com" | "www.youtube.com" | "youtube.com" | "m.youtube.com" | "youtu.be"
    ) {
        return None;
    }

    let without_frag = path_and_query.split('#').next().unwrap_or("");
    let (path, query) = without_frag.split_once('?').unwrap_or((without_frag, ""));

    let mut query_video = None;
    let mut query_list = None;
    for pair in query.split('&') {
        if let Some(v) = pair.strip_prefix("v=")
            && is_valid_video_id(v)
        {
            query_video = Some(v.to_owned());
        } else if let Some(l) = pair.strip_prefix("list=")
            && is_valid_list_id(l)
        {
            query_list = Some(l.to_owned());
        }
    }

    if host == "youtu.be" {
        let seg = path.trim_start_matches('/').split('/').next().unwrap_or("");
        return is_valid_video_id(seg).then(|| YtmParsedUrl::Video {
            video_id: seg.to_owned(),
            list_id: query_list,
        });
    }
    if let Some(video_id) = query_video {
        return Some(YtmParsedUrl::Video {
            video_id,
            list_id: query_list,
        });
    }
    if let Some(list_id) = query_list {
        return Some(YtmParsedUrl::Playlist { list_id });
    }
    if let Some(browse_id) = path.strip_prefix("/browse/") {
        let id = browse_id.trim_matches('/');
        if is_valid_list_id(id) {
            return Some(YtmParsedUrl::Playlist {
                list_id: id.to_owned(),
            });
        }
    }
    None
}

/// Search result category; each maps to the Innertube `params` filter blob.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum YtmSearchFilter {
    #[default]
    Songs,
    Albums,
    Artists,
    Playlists,
}

impl YtmSearchFilter {
    pub const ALL: [Self; 4] = [Self::Songs, Self::Albums, Self::Artists, Self::Playlists];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Songs => "Songs",
            Self::Albums => "Albums",
            Self::Artists => "Artists",
            Self::Playlists => "Playlists",
        }
    }

    pub const fn innertube_params(self) -> &'static str {
        match self {
            Self::Songs => "EgWKAQIIAWoKEAMQBBAJEAoQBQ==",
            Self::Albums => "EgWKAQIYAWoKEAMQBBAJEAoQBQ==",
            Self::Artists => "EgWKAQIgAWoKEAMQBBAJEAoQBQ==",
            Self::Playlists => "EgeKAQQoAEABagoQAyAESAlQCigF",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtmAlbumCard {
    pub browse_id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<String>,
    pub artwork_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtmArtistCard {
    pub browse_id: String,
    pub name: String,
    pub subtitle: String,
    pub artwork_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtmPlaylistCard {
    pub browse_id: String,
    pub title: String,
    pub subtitle: String,
    pub artwork_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum YtmShelfItem {
    Track(YtmTrack),
    Album(YtmAlbumCard),
    Artist(YtmArtistCard),
    Playlist(YtmPlaylistCard),
}

#[derive(Debug, Clone, PartialEq)]
pub struct YtmShelf {
    pub title: String,
    pub items: Vec<YtmShelfItem>,
}

/// Home or Explore feed (one page of shelves).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct YtmHomeFeed {
    pub shelves: Vec<YtmShelf>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct YtmSearchResults {
    pub tracks: Vec<YtmTrack>,
    pub albums: Vec<YtmAlbumCard>,
    pub artists: Vec<YtmArtistCard>,
    pub playlists: Vec<YtmPlaylistCard>,
    pub continuation: Option<String>,
}

/// An album or playlist page (first page or a continuation page).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct YtmCollectionDetail {
    pub browse_id: String,
    pub title: String,
    pub subtitle: String,
    pub description: String,
    pub artwork_url: Option<String>,
    pub is_album: bool,
    pub artist_browse_id: Option<String>,
    pub tracks: Vec<YtmTrack>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct YtmArtistDetail {
    pub browse_id: String,
    pub name: String,
    pub description: String,
    pub subscribers: Option<String>,
    pub artwork_url: Option<String>,
    pub top_songs: Vec<YtmTrack>,
    pub albums: Vec<YtmAlbumCard>,
    pub singles: Vec<YtmAlbumCard>,
}

/// `next` endpoint answer: the radio / up-next tracks and the lyrics tab's browse id.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct YtmRadioPage {
    pub tracks: Vec<YtmTrack>,
    pub lyrics_browse_id: Option<String>,
}

/// Timed lyrics as LRC text plus the provider label (e.g. "Musixmatch"), as on desktop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtmTimedLyrics {
    pub lrc: String,
    pub source: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_ids_and_queue_ids() {
        assert!(is_valid_video_id("dQw4w9WgXcQ"));
        assert!(!is_valid_video_id("dQw4w9WgXc"));
        assert!(!is_valid_video_id("dQw4w9WgXc!"));
        assert_eq!(ytm_track_id("dQw4w9WgXcQ"), "ytm:dQw4w9WgXcQ");
        assert_eq!(video_id_of("ytm:dQw4w9WgXcQ"), Some("dQw4w9WgXcQ"));
        assert_eq!(video_id_of("/music/a.flac"), None);
        assert_eq!(video_id_of("ytm:../../etc"), None);
    }

    #[test]
    fn parse_ytm_url_accepts_watch_short_playlist_and_rejects_evil_hosts() {
        assert_eq!(
            parse_ytm_url("https://music.youtube.com/watch?v=dQw4w9WgXcQ&list=RDAMVMdQw4w9WgXcQ"),
            Some(YtmParsedUrl::Video {
                video_id: "dQw4w9WgXcQ".to_owned(),
                list_id: Some("RDAMVMdQw4w9WgXcQ".to_owned()),
            })
        );
        assert_eq!(
            parse_ytm_url("https://youtu.be/dQw4w9WgXcQ"),
            Some(YtmParsedUrl::Video {
                video_id: "dQw4w9WgXcQ".to_owned(),
                list_id: None
            })
        );
        assert_eq!(
            parse_ytm_url("https://music.youtube.com/playlist?list=PL1234567890"),
            Some(YtmParsedUrl::Playlist {
                list_id: "PL1234567890".to_owned()
            })
        );
        assert!(parse_ytm_url("https://music.youtube.com.evil.com/watch?v=dQw4w9WgXcQ").is_none());
        assert!(parse_ytm_url("https://user@music.youtube.com/watch?v=dQw4w9WgXcQ").is_none());
        assert!(parse_ytm_url("file:///etc/passwd").is_none());
        assert!(parse_ytm_url("https://music.youtube.com/watch?v=short").is_none());
    }

    #[test]
    fn quality_and_video_height_serde_match_desktop() {
        assert_eq!(
            serde_json::to_string(&YtmQuality::Normal).unwrap(),
            r#""normal""#
        );
        assert_eq!(
            serde_json::to_string(&YtmVideoMaxHeight::P720).unwrap(),
            r#""720p""#
        );
        assert_eq!(
            serde_json::from_str::<YtmQuality>(r#""low""#).unwrap(),
            YtmQuality::Low
        );
    }
}
