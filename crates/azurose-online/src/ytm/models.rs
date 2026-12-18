use std::fmt;
use std::path::PathBuf;
use std::time::SystemTime;

use thiserror::Error;

pub use azurose_core::{YtmQuality, YtmVideoMaxHeight, is_valid_video_id};
pub use super::shared::YtmTrack;

/// Prefix of the RAM-only queue id of a YouTube Music track (`ytm:<video_id>`).
pub const YTM_ID_PREFIX: &str = "ytm:";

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

/// Validates a playlist / browse id (`[A-Za-z0-9_-]{8,128}`).
pub fn is_valid_list_id(id: &str) -> bool {
    (8..=128).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum YtmError {
    #[error("invalid YouTube video id")]
    InvalidVideoId,
    #[error("invalid or unsupported YouTube URL")]
    InvalidUrl,
    #[error("yt-dlp is not available: {0}")]
    ToolMissing(String),
    #[error("cancelled")]
    Cancelled,
    #[error("offline or network unreachable: {0}")]
    Offline(String),
    #[error("permanent YouTube playback error: {0}")]
    Permanent(String),
    #[error("temporary YouTube error: {0}")]
    Transient(String),
    #[error("YouTube authentication expired or rejected")]
    AuthExpired,
    #[error("failed to parse YouTube Music response: {0}")]
    Parse(String),
}

impl YtmError {
    pub const fn is_permanent(&self) -> bool {
        matches!(
            self,
            Self::InvalidVideoId | Self::InvalidUrl | Self::Permanent(_)
        )
    }

    pub const fn is_offline(&self) -> bool {
        matches!(self, Self::Offline(_))
    }

    pub const fn is_tool_missing(&self) -> bool {
        matches!(self, Self::ToolMissing(_))
    }

    pub const fn is_transient(&self) -> bool {
        matches!(self, Self::Transient(_))
    }

    pub const fn is_auth_expired(&self) -> bool {
        matches!(self, Self::AuthExpired)
    }
}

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

/// Parses a direct `music.youtube.com` / `youtube.com` / `youtu.be` URL into a validated video or playlist target.
pub fn parse_ytm_url(raw: &str) -> Result<YtmParsedUrl, YtmError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || !trimmed.bytes().all(|b| matches!(b, 0x21..=0x7e)) {
        return Err(YtmError::InvalidUrl);
    }
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .ok_or(YtmError::InvalidUrl)?;
    let (authority, path_and_query) = match rest.find(['/', '?', '#']) {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, ""),
    };
    if authority.is_empty() || authority.contains(['@', '\\', '%']) {
        return Err(YtmError::InvalidUrl);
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
        return Err(YtmError::InvalidUrl);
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
        let seg = path
            .trim_start_matches('/')
            .split('/')
            .next()
            .unwrap_or("");
        if is_valid_video_id(seg) {
            return Ok(YtmParsedUrl::Video {
                video_id: seg.to_owned(),
                list_id: query_list,
            });
        }
        return Err(YtmError::InvalidUrl);
    }

    if let Some(video_id) = query_video {
        return Ok(YtmParsedUrl::Video {
            video_id,
            list_id: query_list,
        });
    }

    if let Some(list_id) = query_list {
        return Ok(YtmParsedUrl::Playlist { list_id });
    }

    if let Some(browse_id) = path.strip_prefix("/browse/") {
        let id = browse_id.trim_matches('/');
        if is_valid_list_id(id) {
            return Ok(YtmParsedUrl::Playlist {
                list_id: id.to_owned(),
            });
        }
    }

    Err(YtmError::InvalidUrl)
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum YtmAuthStatus {
    #[default]
    Guest,
    SignedIn {
        account_hint: Option<String>,
        auth_epoch: u64,
    },
    NeedsReauth {
        reason: String,
        auth_epoch: u64,
    },
}

#[derive(Clone, PartialEq, Eq, Default)]
pub struct YtmAuthContext {
    pub cookies_file: Option<PathBuf>,
    pub cookie_header: Option<String>,
    pub sapisid: Option<String>,
    pub auth_user: Option<String>,
    pub account_hint: Option<String>,
    pub auth_epoch: u64,
}

impl fmt::Debug for YtmAuthContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("YtmAuthContext")
            .field("cookies_file", &self.cookies_file)
            .field(
                "cookie_header",
                &self.cookie_header.as_ref().map(|_| "<redacted>"),
            )
            .field("sapisid", &self.sapisid.as_ref().map(|_| "<redacted>"))
            .field("auth_user", &self.auth_user)
            .field("account_hint", &self.account_hint)
            .field("auth_epoch", &self.auth_epoch)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct YtmToolStatus {
    pub ytdlp_version: Option<String>,
    pub js_runtime: Option<String>,
}

impl YtmToolStatus {
    pub const fn is_ready(&self) -> bool {
        self.ytdlp_version.is_some() && self.js_runtime.is_some()
    }
}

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

#[derive(Debug, Clone, PartialEq)]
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

#[derive(Debug, Clone, PartialEq)]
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

#[derive(Debug, Clone, PartialEq)]
pub struct YtmRadioPage {
    pub tracks: Vec<YtmTrack>,
    pub lyrics_browse_id: Option<String>,
}


/// Timed lyrics as LRC text plus the provider label (e.g. "Musixmatch").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtmTimedLyrics {
    pub lrc: String,
    pub source: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedStream {
    pub video_id: String,
    pub url: String,
    pub format_id: String,
    pub acodec: String,
    pub abr_kbps: i32,
    pub asr_hz: i32,
    pub duration_s: Option<f64>,
    pub quality: YtmQuality,
    pub auth_epoch: u64,
    pub expires_at: SystemTime,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_ytm_url_accepts_watch_short_playlist_and_rejects_evil_hosts() {
        assert_eq!(
            parse_ytm_url("https://music.youtube.com/watch?v=dQw4w9WgXcQ&list=RDAMVMdQw4w9WgXcQ"),
            Ok(YtmParsedUrl::Video {
                video_id: "dQw4w9WgXcQ".to_owned(),
                list_id: Some("RDAMVMdQw4w9WgXcQ".to_owned()),
            })
        );
        assert_eq!(
            parse_ytm_url("https://youtu.be/dQw4w9WgXcQ"),
            Ok(YtmParsedUrl::Video {
                video_id: "dQw4w9WgXcQ".to_owned(),
                list_id: None,
            })
        );
        assert_eq!(
            parse_ytm_url("https://music.youtube.com/playlist?list=PL1234567890"),
            Ok(YtmParsedUrl::Playlist {
                list_id: "PL1234567890".to_owned(),
            })
        );
        assert!(parse_ytm_url("https://music.youtube.com.evil.com/watch?v=dQw4w9WgXcQ").is_err());
        assert!(parse_ytm_url("https://user@music.youtube.com/watch?v=dQw4w9WgXcQ").is_err());
        assert!(parse_ytm_url("file:///etc/passwd").is_err());
        assert!(parse_ytm_url("https://music.youtube.com/watch?v=short").is_err());
    }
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
