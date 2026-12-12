//! YouTube Music contract types that the settings store, the playback protocol and cache paths
//! need in every build.
//!
//! The YTM code bubble itself lives in the `azurose-online` crate behind its `ytm` feature (off
//! until P10). The settings values (`YtmQuality`, `YtmVideoMaxHeight`), `is_valid_video_id` and
//! the browser cookie-import descriptors are plain data used by the engine protocol, so they stay
//! available without the feature: an unfeatured build must still load, sanitize and save
//! `native-settings.json` unchanged and keep a stable command surface.

use std::fmt;
use std::path::PathBuf;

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

/// Browsers whose cookies `yt-dlp --cookies-from-browser` can read on Linux. Vendor channels
/// (Beta, Dev, ...) share the vendor's `yt-dlp` name and therefore its keyring item; Firefox
/// forks are read through `firefox:<profile root>`.
///
/// Cookie import is a YouTube Music concern, but the browser list is plain contract data used by
/// the engine protocol in every build, so it lives here rather than behind `azurose-online`'s
/// `ytm` feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum YtmBrowser {
    Brave,
    BraveOrigin,
    BraveBeta,
    BraveNightly,
    Chrome,
    ChromeBeta,
    ChromeDev,
    ChromeCanary,
    Chromium,
    Edge,
    EdgeBeta,
    EdgeDev,
    Opera,
    OperaBeta,
    OperaDeveloper,
    Vivaldi,
    VivaldiSnapshot,
    Whale,
    Firefox,
    Zen,
    LibreWolf,
    Floorp,
    Waterfox,
}

impl YtmBrowser {
    pub const ALL: [YtmBrowser; 23] = [
        YtmBrowser::Brave,
        YtmBrowser::BraveOrigin,
        YtmBrowser::BraveBeta,
        YtmBrowser::BraveNightly,
        YtmBrowser::Chrome,
        YtmBrowser::ChromeBeta,
        YtmBrowser::ChromeDev,
        YtmBrowser::ChromeCanary,
        YtmBrowser::Chromium,
        YtmBrowser::Edge,
        YtmBrowser::EdgeBeta,
        YtmBrowser::EdgeDev,
        YtmBrowser::Opera,
        YtmBrowser::OperaBeta,
        YtmBrowser::OperaDeveloper,
        YtmBrowser::Vivaldi,
        YtmBrowser::VivaldiSnapshot,
        YtmBrowser::Whale,
        YtmBrowser::Firefox,
        YtmBrowser::Zen,
        YtmBrowser::LibreWolf,
        YtmBrowser::Floorp,
        YtmBrowser::Waterfox,
    ];

    /// The `BROWSER` name `yt-dlp` expects.
    pub fn ytdlp_name(self) -> &'static str {
        match self {
            YtmBrowser::Brave => "brave",
            YtmBrowser::BraveOrigin => "brave",
            YtmBrowser::BraveBeta => "brave",
            YtmBrowser::BraveNightly => "brave",
            YtmBrowser::Chrome => "chrome",
            YtmBrowser::ChromeBeta => "chrome",
            YtmBrowser::ChromeDev => "chrome",
            YtmBrowser::ChromeCanary => "chrome",
            YtmBrowser::Chromium => "chromium",
            YtmBrowser::Edge => "edge",
            YtmBrowser::EdgeBeta => "edge",
            YtmBrowser::EdgeDev => "edge",
            YtmBrowser::Opera => "opera",
            YtmBrowser::OperaBeta => "opera",
            YtmBrowser::OperaDeveloper => "opera",
            YtmBrowser::Vivaldi => "vivaldi",
            YtmBrowser::VivaldiSnapshot => "vivaldi",
            YtmBrowser::Whale => "whale",
            YtmBrowser::Firefox => "firefox",
            YtmBrowser::Zen => "firefox",
            YtmBrowser::LibreWolf => "firefox",
            YtmBrowser::Floorp => "firefox",
            YtmBrowser::Waterfox => "firefox",
        }
    }

    /// Chromium-based: cookies may be encrypted with a key kept in the desktop keyring.
    /// Firefox and its forks store cookies unencrypted.
    pub fn is_chromium_based(self) -> bool {
        !matches!(
            self,
            YtmBrowser::Firefox
                | YtmBrowser::Zen
                | YtmBrowser::LibreWolf
                | YtmBrowser::Floorp
                | YtmBrowser::Waterfox
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            YtmBrowser::Brave => "Brave",
            YtmBrowser::BraveOrigin => "Brave Origin",
            YtmBrowser::BraveBeta => "Brave Beta",
            YtmBrowser::BraveNightly => "Brave Nightly",
            YtmBrowser::Chrome => "Chrome",
            YtmBrowser::ChromeBeta => "Chrome Beta",
            YtmBrowser::ChromeDev => "Chrome Dev",
            YtmBrowser::ChromeCanary => "Chrome Canary",
            YtmBrowser::Chromium => "Chromium",
            YtmBrowser::Edge => "Edge",
            YtmBrowser::EdgeBeta => "Edge Beta",
            YtmBrowser::EdgeDev => "Edge Dev",
            YtmBrowser::Opera => "Opera",
            YtmBrowser::OperaBeta => "Opera Beta",
            YtmBrowser::OperaDeveloper => "Opera Developer",
            YtmBrowser::Vivaldi => "Vivaldi",
            YtmBrowser::VivaldiSnapshot => "Vivaldi Snapshot",
            YtmBrowser::Whale => "Whale",
            YtmBrowser::Firefox => "Firefox",
            YtmBrowser::Zen => "Zen",
            YtmBrowser::LibreWolf => "LibreWolf",
            YtmBrowser::Floorp => "Floorp",
            YtmBrowser::Waterfox => "Waterfox",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BrowserInstall {
    Native,
    Flatpak,
    Snap,
}

/// One importable browser profile location.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct YtmBrowserSource {
    pub browser: YtmBrowser,
    pub install: BrowserInstall,
    /// Profile root handed to `yt-dlp` as `BROWSER:PATH`; it searches it for the newest
    /// cookie database. Detection always sets it; `None` is only valid for browsers whose
    /// default folder `yt-dlp` knows.
    pub profile_root: Option<PathBuf>,
}

impl YtmBrowserSource {
    pub fn native(browser: YtmBrowser) -> Self {
        Self {
            browser,
            install: BrowserInstall::Native,
            profile_root: None,
        }
    }

    /// Display label such as `Brave` or `Firefox (Flatpak)`.
    pub fn label(&self) -> String {
        match self.install {
            BrowserInstall::Native => self.browser.label().to_owned(),
            BrowserInstall::Flatpak => format!("{} (Flatpak)", self.browser.label()),
            BrowserInstall::Snap => format!("{} (Snap)", self.browser.label()),
        }
    }
}

/// Browsers found on this machine; `default_index` points into `sources`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BrowserDetection {
    pub sources: Vec<YtmBrowserSource>,
    pub default_index: Option<usize>,
}

impl BrowserDetection {
    /// The source to offer first: the default browser, else the first one found.
    pub fn preferred(&self) -> Option<&YtmBrowserSource> {
        self.default_index
            .and_then(|i| self.sources.get(i))
            .or_else(|| self.sources.first())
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
