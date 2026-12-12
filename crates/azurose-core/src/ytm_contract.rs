//! YouTube Music contract types that the settings store and cache paths need in every build.
//!
//! The YTM code bubble itself lives in the `azurose-online` crate behind its `ytm` feature (off
//! until P10). These two enums are on-disk settings values (`YtmQuality`, `YtmVideoMaxHeight`) and
//! `is_valid_video_id` guards cache paths, so they stay available without the feature: an
//! unfeatured build must still load, sanitize and save `native-settings.json` unchanged.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Audio quality preference for YouTube Music playback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum YtmQuality {
    /// Opus <= 80 kbps (itag 249/250) or lowest https audio stream.
    Low,
    /// Opus <= 160 kbps / AAC 128 kbps (itag 251/140).
    Normal,
    /// Highest available https audio stream (Premium 256 kbps when signed in, else Opus ~128-160 kbps).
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

/// Tallest music-video stream fetched for the Fullscreen video view.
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

#[cfg(test)]
mod tests {
    use super::is_valid_video_id;

    #[test]
    fn validates_youtube_video_ids() {
        assert!(is_valid_video_id("dQw4w9WgXcQ"));
        assert!(is_valid_video_id("a_B-1234567"));
        assert!(!is_valid_video_id(""));
        assert!(!is_valid_video_id("short"));
        assert!(!is_valid_video_id("waytoolong12"));
        assert!(!is_valid_video_id("bad/char123"));
        assert!(!is_valid_video_id("bad?char123"));
    }
}
