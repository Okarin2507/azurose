//! Playback boundary types: local library files versus streamed YouTube Music tracks.
//!
//! The queue, the tracker and the protocol all work on [`PlayableTrack`], so it lives in `core`
//! even though the YouTube Music stream bubble stays in `azurose-online` (feature `ytm`, off by
//! default). The types here are plain data: no network, no filesystem and no player.

use std::path::Path;
use std::sync::Arc;

use crate::models::Track;

/// Immutable metadata for a YouTube Music track in browse/search results or the playback queue.
///
/// Cover paths (`~/.azurose/ytm-art/<video_id>.jpg`) and resolved codec/bitrate info live outside
/// this struct so queue updates never trigger deep clones of `Arc<Vec<PlayableTrack>>`.
#[derive(Debug, Clone, PartialEq)]
pub struct YtmTrack {
    /// 11-char YouTube videoId (`[A-Za-z0-9_-]{11}`).
    pub video_id: String,
    /// Precomputed `"ytm:<video_id>"` RAM-only runtime key (never persisted to local stores).
    pub key: Arc<str>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    /// Validated HTTPS artwork URL (`yt3.googleusercontent.com` / `lh3.googleusercontent.com` /
    /// `yt3.ggpht.com` / `lh3.ggpht.com` / `i.ytimg.com`).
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
        let video_id = video_id.into();
        let key = Arc::<str>::from(format!("ytm:{video_id}"));
        Self {
            video_id,
            key,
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
}

/// Queue and Now-Playing boundary type separating local library files from streamed tracks.
#[derive(Debug, Clone)]
pub enum PlayableTrack {
    Local(Track),
    YouTubeMusic(YtmTrack),
}

impl From<Track> for PlayableTrack {
    fn from(track: Track) -> Self {
        Self::Local(track)
    }
}

impl PlayableTrack {
    pub fn title(&self) -> &str {
        match self {
            Self::Local(t) => &t.title,
            Self::YouTubeMusic(y) => &y.title,
        }
    }

    pub fn artist(&self) -> &str {
        match self {
            Self::Local(t) => &t.artist,
            Self::YouTubeMusic(y) => &y.artist,
        }
    }

    pub fn album(&self) -> &str {
        match self {
            Self::Local(t) => &t.album,
            Self::YouTubeMusic(y) => &y.album,
        }
    }

    pub fn duration(&self) -> f64 {
        match self {
            Self::Local(t) => t.duration,
            Self::YouTubeMusic(y) => y.duration,
        }
    }

    pub fn is_local(&self) -> bool {
        matches!(self, Self::Local(_))
    }

    pub fn is_ytm(&self) -> bool {
        matches!(self, Self::YouTubeMusic(_))
    }

    pub fn local_track(&self) -> Option<&Track> {
        match self {
            Self::Local(t) => Some(t),
            Self::YouTubeMusic(_) => None,
        }
    }

    pub fn local_id(&self) -> Option<&str> {
        self.local_track().map(|t| t.id.as_str())
    }

    pub fn ytm_track(&self) -> Option<&YtmTrack> {
        match self {
            Self::Local(_) => None,
            Self::YouTubeMusic(y) => Some(y),
        }
    }

    /// Zero-allocation runtime key (`Track.id` for local files, `"ytm:<video_id>"` for streams).
    pub fn runtime_key(&self) -> &str {
        match self {
            Self::Local(t) => &t.id,
            Self::YouTubeMusic(y) => &y.key,
        }
    }

    pub fn cover_paths(&self) -> (Option<&Path>, Option<&Path>) {
        match self {
            Self::Local(t) => (t.cover_thumb_path.as_deref(), t.cover_full_path.as_deref()),
            Self::YouTubeMusic(_) => (None, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ytm_track_precomputes_runtime_key_without_local_collision() {
        let yt = YtmTrack::new(
            "dQw4w9WgXcQ",
            "Song",
            "Artist",
            "Album",
            213.0,
            None,
            None,
            None,
            None,
        );
        assert_eq!(&*yt.key, "ytm:dQw4w9WgXcQ");
        let p = PlayableTrack::YouTubeMusic(yt);
        assert_eq!(p.runtime_key(), "ytm:dQw4w9WgXcQ");
        assert!(!p.is_local());
        assert!(p.is_ytm());
        assert!(p.local_id().is_none());
        assert_eq!(p.cover_paths(), (None, None));
    }
}
