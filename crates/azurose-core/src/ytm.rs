use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::Track;
use crate::covers::{CoverError, ImageLimits, encode_capped_jpeg, sha256_hex_prefix};
use crate::paths::CoverPaths;

pub const YTM_ART_EDGE: u32 = 512;
pub const YTM_ART_MAX_CACHE_BYTES: u64 = 28 * 1024 * 1024;
static YTM_ART_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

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
            Self::Local(t) => (
                t.cover_thumb_path.as_deref(),
                t.cover_full_path.as_deref(),
            ),
            Self::YouTubeMusic(_) => (None, None),
        }
    }
}

/// Browsers whose cookies `yt-dlp --cookies-from-browser` can read on Linux. Vendor channels
/// (Beta, Dev, ...) share the vendor's `yt-dlp` name and therefore its keyring item; Firefox
/// forks are read through `firefox:<profile root>`.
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

pub fn ytm_card_art_path(card_key: &str) -> PathBuf {
    CoverPaths::ytm_art_dir().join(format!("card_{}.jpg", sha256_hex_prefix(card_key.as_bytes())))
}

pub fn ytm_art_dest_path(key: &str, is_video_id: bool) -> Option<PathBuf> {
    if is_video_id {
        is_valid_video_id(key).then(|| CoverPaths::ytm_art_path(key))
    } else if !key.trim().is_empty() {
        Some(ytm_card_art_path(key))
    } else {
        None
    }
}

pub fn resolve_ytm_art_path(key: &str, is_video_id: bool) -> Option<PathBuf> {
    let path = ytm_art_dest_path(key, is_video_id)?;
    if path.is_file() {
        // Touch mtime on hit so `prune_ytm_art_lru` evicts least-recently-used thumbnails.
        let _ = fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .and_then(|f| f.set_modified(SystemTime::now()));
        Some(path)
    } else {
        None
    }
}

fn square_center(img: image::DynamicImage) -> image::DynamicImage {
    let (w, h) = (img.width(), img.height());
    let side = w.min(h);
    if w == h || side == 0 {
        return img;
    }
    let x = (w - side) / 2;
    let y = (h - side) / 2;
    img.crop_imm(x, y, side, side)
}

/// Evicts oldest `.jpg` files in `dir` when total size exceeds `max_bytes`, keeping `keep`.
pub fn prune_ytm_art_lru(dir: &Path, max_bytes: u64, keep: Option<&Path>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
    let mut total: u64 = 0;
    for entry in rd.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("jpg") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let size = meta.len();
        total = total.saturating_add(size);
        let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        entries.push((path, size, mtime));
    }
    if total <= max_bytes {
        return;
    }
    entries.sort_by_key(|(_, _, mtime)| *mtime);
    for (path, size, _) in entries {
        if total <= max_bytes {
            break;
        }
        if keep.is_some_and(|k| k == path) {
            continue;
        }
        if fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(size);
        }
    }
}

/// Decodes `bytes`, center-crops square <= 512 px JPEG atomically into `ytm-art/`, and runs LRU eviction.
pub fn save_ytm_art(key: &str, is_video_id: bool, bytes: &[u8]) -> Result<PathBuf, CoverError> {
    let dest = ytm_art_dest_path(key, is_video_id).ok_or(CoverError::UnsupportedFormat)?;
    if !ImageLimits::is_sane_bytes(bytes) {
        return Err(CoverError::InsaneImage);
    }
    let img = image::load_from_memory(bytes).map_err(|e| CoverError::Image(e.to_string()))?;
    let jpeg = encode_capped_jpeg(&square_center(img), YTM_ART_EDGE, 88)?;
    let dir = CoverPaths::ytm_art_dir();
    fs::create_dir_all(&dir)?;
    let tmp = dir.join(format!(
        ".ytm_tmp.{}.{}",
        std::process::id(),
        YTM_ART_TMP_SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    if let Err(e) = fs::write(&tmp, &jpeg).and_then(|()| fs::rename(&tmp, &dest)) {
        let _ = fs::remove_file(&tmp);
        return Err(e.into());
    }
    prune_ytm_art_lru(&dir, YTM_ART_MAX_CACHE_BYTES, Some(&dest));
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn prune_ytm_art_lru_removes_oldest_and_keeps_active_file() {
        let dir = std::env::temp_dir().join(format!("az-ytm-lru-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let old = dir.join("old12345678.jpg");
        let newer = dir.join("new12345678.jpg");
        fs::write(&old, vec![1u8; 60]).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(15));
        fs::write(&newer, vec![2u8; 60]).unwrap();

        prune_ytm_art_lru(&dir, 70, Some(&old));
        // `old` was explicitly kept, so `newer` is evicted instead to drop under cap.
        assert!(old.exists());
        assert!(!newer.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
