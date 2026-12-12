use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::json_store::{LoadStatus, load_with_backup, save_atomic_locked};
use crate::paths::CoverPaths;
use crate::peq::PeqProfile;
use crate::ytm::{YtmQuality, YtmVideoMaxHeight};

static WRITE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GpuPreference {
    /// Lock to integrated GPU on hybrid laptops (keeps discrete GPU suspended, saves ~150 MB RAM).
    /// Settings that still say `auto` or `software` (both retired) load as this.
    #[default]
    Igpu,
    /// Prefer discrete/high-performance GPU when available.
    Dgpu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DisplayBackend {
    #[default]
    Auto,
    Wayland,
    X11,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DirectVolumeBridge {
    /// Expose a temporary PipeWire null-audio-sink while direct ALSA holds the DAC so system
    /// volume sliders (Noctalia, Waybar, GNOME/KDE, media keys) control the DAC's hardware mixer 2-way.
    #[default]
    VirtualSink,
    /// Only adjust ALSA hardware mixer via Azurose's own knob, MPRIS, and DAC buttons.
    HardwareOnly,
}

/// Dark or light color scheme preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ColorSchemePref {
    /// Follow the desktop's preference; dark when it has none.
    #[default]
    System,
    Dark,
    Light,
}

/// Persistent settings stored in `~/.azurose/native-settings.json` (PascalCase JSON keys).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct AppSettings {
    pub volume: f64,
    pub audio_device: String,
    pub library_sort: String,
    pub replay_gain: String,
    pub library_folders: Vec<String>,
    pub minimize_to_tray: Option<bool>,
    pub sidebar_visible: bool,
    pub show_titlebar: bool,
    pub crossfade_seconds: i32,
    pub eq_enabled: bool,
    pub peq_profile: PeqProfile,
    pub peq_profiles: Vec<PeqProfile>,
    pub watch_folders: bool,
    /// Full library scan on startup; manual RESCAN and the folder watcher stay available.
    pub scan_on_startup: bool,
    /// Automatically apply ReplayGain 2.0 tags via `rsgain` when tracks are added or updated.
    pub auto_replay_gain: bool,
    /// Record a local listening history; also shows the Stats tab and the recaps.
    pub listening_stats: bool,
    /// Show the monthly card / yearly story automatically when one is due.
    pub recap_popups: bool,
    /// `"YYYY-MM"` of the last monthly recap shown (empty when none yet).
    pub recap_seen_month: String,
    /// Year of the last yearly recap shown (0 when none yet).
    pub recap_seen_year: i32,
    pub accent_from_cover: bool,
    pub color_scheme: ColorSchemePref,
    pub mini_x: Option<i32>,
    pub mini_y: Option<i32>,
    pub library_view: String,

    // Cross-distro / Linux integration options (with safe defaults for all distros)
    pub gpu_preference: GpuPreference,
    pub display_backend: DisplayBackend,
    pub enable_animations: bool,
    pub direct_volume_bridge: DirectVolumeBridge,
    pub enable_tray: bool,
    pub enable_discord_rpc: bool,
    pub discord_client_id: String,
    pub discord_fetch_artwork: bool,
    pub artwork_itunes: bool,
    pub artwork_deezer: bool,
    pub artwork_musicbrainz: bool,
    pub artwork_discogs: bool,
    pub discogs_token: String,
    /// Artist pictures (Artists tab): which services are asked, and the free keys some need.
    pub artist_deezer: bool,
    pub artist_netease: bool,
    pub artist_theaudiodb: bool,
    /// The user's own TheAudioDB key; empty uses the free shared one.
    pub theaudiodb_key: String,
    /// fanart.tv: on by default; works with the build's project key, or the user's own.
    pub artist_fanart: bool,
    /// The user's personal fanart.tv key (optional when the build has a project key).
    pub fanart_key: String,
    /// Uses `discogs_token`.
    pub artist_discogs: bool,
    /// Online lyrics lookup providers (tag editor & batch fetcher).
    pub lyrics_lrclib: bool,
    pub lyrics_netease: bool,
    pub lyrics_kugou: bool,
    pub lyrics_ovh: bool,
    /// Opt-in YouTube Music integration (disabled by default).
    pub ytm_enabled: bool,
    pub ytm_quality: YtmQuality,
    pub ytm_autoplay_radio: bool,
    pub ytm_discord_button: bool,
    /// The Guest-mode "Connect with <browser>" banner on the YouTube Music tab was closed.
    pub ytm_connect_banner_dismissed: bool,
    /// Tallest music-video stream fetched for the Fullscreen video view.
    pub ytm_video_max_height: YtmVideoMaxHeight,
    /// Fullscreen music-video view without the lyrics / queue panel (larger video).
    pub ytm_video_panel_hidden: bool,
    /// The one-time "double-click / T hides the panel" tip was shown.
    pub ytm_video_panel_hint_shown: bool,

    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            volume: 0.5,
            audio_device: "auto".to_owned(),
            library_sort: "added_desc".to_owned(),
            replay_gain: "no".to_owned(),
            library_folders: Vec::new(),
            minimize_to_tray: None,
            sidebar_visible: true,
            show_titlebar: true,
            crossfade_seconds: 0,
            eq_enabled: false,
            peq_profile: PeqProfile::flat(),
            peq_profiles: Vec::new(),
            watch_folders: true,
            scan_on_startup: false,
            auto_replay_gain: false,
            listening_stats: true,
            recap_popups: true,
            recap_seen_month: String::new(),
            recap_seen_year: 0,
            accent_from_cover: true,
            color_scheme: ColorSchemePref::System,
            mini_x: None,
            mini_y: None,
            library_view: "albums".to_owned(),
            gpu_preference: GpuPreference::Igpu,
            display_backend: DisplayBackend::Auto,
            enable_animations: true,
            direct_volume_bridge: DirectVolumeBridge::VirtualSink,
            enable_tray: true,
            enable_discord_rpc: false,
            discord_client_id: String::new(),
            discord_fetch_artwork: true,
            artwork_itunes: true,
            artwork_deezer: true,
            artwork_musicbrainz: true,
            artwork_discogs: false,
            discogs_token: String::new(),
            artist_deezer: true,
            artist_netease: true,
            artist_theaudiodb: true,
            theaudiodb_key: String::new(),
            artist_fanart: true,
            fanart_key: String::new(),
            artist_discogs: false,
            lyrics_lrclib: true,
            lyrics_netease: true,
            lyrics_kugou: true,
            lyrics_ovh: true,
            ytm_enabled: false,
            ytm_quality: YtmQuality::High,
            ytm_autoplay_radio: true,
            ytm_discord_button: true,
            ytm_connect_banner_dismissed: false,
            ytm_video_max_height: YtmVideoMaxHeight::P1080,
            ytm_video_panel_hidden: false,
            ytm_video_panel_hint_shown: false,
            extra: Map::new(),
        }
    }
}

/// Supported `LibrarySort` keys, including ascending played/plays variants used by the sub-bar
/// order toggle. `library_sort` stays an opaque string so any of these round-trips unchanged.
pub const LIBRARY_SORT_KEYS: [&str; 12] = [
    "added_desc",
    "added_asc",
    "name_asc",
    "name_desc",
    "artist_asc",
    "artist_desc",
    "year_desc",
    "year_asc",
    "played_desc",
    "played_asc",
    "plays_desc",
    "plays_asc",
];

/// Maps a stored sort key to one of [`LIBRARY_SORT_KEYS`]: the old Rust `title_asc` reads as
/// `name_asc`, anything unknown as the default `added_desc`.
pub fn canonical_library_sort(key: &str) -> &'static str {
    if key == "title_asc" {
        return "name_asc";
    }
    LIBRARY_SORT_KEYS
        .iter()
        .copied()
        .find(|k| *k == key)
        .unwrap_or("added_desc")
}

impl AppSettings {
    /// Parses settings JSON. A field whose value does not fit (an unknown enum value written by
    /// another version, a wrong type) falls back to its default instead of failing the whole file.
    /// Returns `None` only when the text is not a JSON object.
    pub fn parse_lenient(text: &str) -> Option<Self> {
        let mut parsed = if let Ok(p) = serde_json::from_str::<Self>(text) {
            p
        } else {
            let Ok(Value::Object(input)) = serde_json::from_str::<Value>(text) else {
                return None;
            };
            let Ok(Value::Object(mut merged)) = serde_json::to_value(Self::default()) else {
                return None;
            };
            for (key, val) in input {
                // Test each key against a single-entry object in O(1) instead of cloning `merged` O(K^2).
                let mut probe = Map::with_capacity(1);
                probe.insert(key.clone(), val.clone());
                if serde_json::from_value::<Self>(Value::Object(probe)).is_ok() {
                    merged.insert(key, val);
                }
            }
            serde_json::from_value::<Self>(Value::Object(merged)).ok()?
        };
        parsed.peq_profile = parsed.peq_profile.sanitized();
        parsed.peq_profiles = parsed
            .peq_profiles
            .into_iter()
            .map(|p| p.sanitized())
            .collect();
        Some(parsed)
    }

    pub fn file_path() -> PathBuf {
        CoverPaths::app_dir().join("native-settings.json")
    }

    pub fn backup_path() -> PathBuf {
        CoverPaths::app_dir().join("native-settings.json.bak")
    }

    pub fn corrupt_path() -> PathBuf {
        CoverPaths::app_dir().join("native-settings.json.corrupt")
    }

    pub fn load() -> Self {
        match load_with_backup(
            &Self::file_path(),
            &Self::backup_path(),
            &Self::corrupt_path(),
            |bytes| {
                std::str::from_utf8(bytes)
                    .ok()
                    .and_then(Self::parse_lenient)
            },
        ) {
            LoadStatus::Ok(parsed) | LoadStatus::Restored(parsed) => parsed,
            LoadStatus::Missing | LoadStatus::Corrupt => Self::default(),
        }
    }

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_vec_pretty(self) {
            let _ = save_atomic_locked(
                &WRITE_LOCK,
                &Self::file_path(),
                Some(&Self::backup_path()),
                &json,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_partial_settings_with_new_defaults() {
        let json = r#"{
            "Volume": 0.6,
            "AudioDevice": "alsa/hw:CARD=Pro,DEV=0",
            "LibrarySort": "added_desc",
            "MinimizeToTray": false
        }"#;
        let s: AppSettings = serde_json::from_str(json).unwrap();
        let def = AppSettings::default();
        assert_eq!(s.volume, 0.6);
        assert_eq!(s.audio_device, "alsa/hw:CARD=Pro,DEV=0");
        assert_eq!(s.minimize_to_tray, Some(false));
        assert!(s.show_titlebar);
        assert_eq!(s.gpu_preference, def.gpu_preference);
        assert_eq!(s.direct_volume_bridge, def.direct_volume_bridge);
        assert_eq!(s.enable_animations, def.enable_animations);
        assert_eq!(s.enable_discord_rpc, def.enable_discord_rpc);
        assert!(!s.scan_on_startup);
        assert!(!s.auto_replay_gain);
        assert!(s.listening_stats);
        assert!(s.recap_popups);
        assert!(s.recap_seen_month.is_empty());
        assert_eq!(s.recap_seen_year, 0);
    }

    #[test]
    fn color_scheme_round_trips_and_falls_back_on_invalid() {
        let old = AppSettings::parse_lenient(r#"{"Volume":0.4}"#).unwrap();
        assert_eq!(old.color_scheme, ColorSchemePref::System);

        let set = AppSettings {
            color_scheme: ColorSchemePref::Light,
            ..AppSettings::default()
        };
        let json = serde_json::to_string(&set).unwrap();
        assert!(json.contains(r#""ColorScheme":"light""#));
        let back = AppSettings::parse_lenient(&json).unwrap();
        assert_eq!(back.color_scheme, ColorSchemePref::Light);

        let odd = AppSettings::parse_lenient(r#"{"ColorScheme":"sepia","Volume":0.4}"#).unwrap();
        assert_eq!(odd.color_scheme, ColorSchemePref::System);
        assert_eq!(odd.volume, 0.4);
    }

    #[test]
    fn one_bad_field_falls_back_without_resetting_the_rest() {
        let json = r#"{
            "Volume": 0.3,
            "GpuPreference": "quantum",
            "EnableAnimations": "nope",
            "ArtworkDeezer": "yes",
            "CrossfadeSeconds": "six",
            "LibraryFolders": ["/music"],
            "LibrarySort": "played_desc",
            "SomethingNew": {"a": 1}
        }"#;
        let s = AppSettings::parse_lenient(json).expect("lenient parse");
        assert_eq!(s.volume, 0.3);
        assert_eq!(s.gpu_preference, GpuPreference::Igpu);
        assert!(s.enable_animations);
        assert!(s.artwork_deezer);
        assert_eq!(s.crossfade_seconds, 0);
        assert_eq!(s.library_folders, vec!["/music".to_owned()]);
        assert_eq!(s.library_sort, "played_desc");
        assert!(s.extra.contains_key("SomethingNew"));
        assert!(AppSettings::parse_lenient("not json").is_none());
        assert!(AppSettings::parse_lenient("[1, 2]").is_none());
    }

    #[test]
    fn library_sort_keys_roundtrip_unchanged() {
        assert_eq!(canonical_library_sort("title_asc"), "name_asc");
        assert_eq!(canonical_library_sort("name_asc"), "name_asc");
        assert_eq!(canonical_library_sort("played_desc"), "played_desc");
        assert_eq!(canonical_library_sort("bogus"), "added_desc");
        let s = AppSettings::parse_lenient(r#"{"LibrarySort":"played_desc"}"#).unwrap();
        assert_eq!(s.library_sort, "played_desc");
    }

    #[test]
    fn roundtrips_custom_linux_options() {
        let s = AppSettings {
            show_titlebar: false,
            auto_replay_gain: true,
            listening_stats: false,
            recap_popups: false,
            recap_seen_month: "2026-11".to_owned(),
            recap_seen_year: 2025,
            gpu_preference: GpuPreference::Dgpu,
            display_backend: DisplayBackend::Wayland,
            enable_animations: false,
            direct_volume_bridge: DirectVolumeBridge::HardwareOnly,
            enable_tray: false,
            enable_discord_rpc: true,
            discord_client_id: "123456789012345678".to_owned(),
            discord_fetch_artwork: false,
            artwork_itunes: false,
            artwork_deezer: true,
            artwork_musicbrainz: false,
            artwork_discogs: true,
            discogs_token: "pat_test_123".to_owned(),
            artist_netease: false,
            fanart_key: "abc".to_owned(),
            artist_discogs: true,
            lyrics_lrclib: true,
            lyrics_netease: false,
            lyrics_kugou: false,
            lyrics_ovh: true,
            ..Default::default()
        };

        let raw = serde_json::to_string_pretty(&s).unwrap();
        let back: AppSettings = serde_json::from_str(&raw).unwrap();
        assert!(!back.show_titlebar);
        assert!(back.auto_replay_gain);
        assert!(!back.listening_stats);
        assert!(!back.recap_popups);
        assert_eq!(back.recap_seen_month, "2026-11");
        assert_eq!(back.recap_seen_year, 2025);
        assert_eq!(back.gpu_preference, GpuPreference::Dgpu);
        assert_eq!(back.display_backend, DisplayBackend::Wayland);
        assert!(!back.enable_animations);
        assert_eq!(back.direct_volume_bridge, DirectVolumeBridge::HardwareOnly);
        assert!(!back.enable_tray);
        assert!(back.enable_discord_rpc);
        assert_eq!(back.discord_client_id, "123456789012345678");
        assert!(!back.discord_fetch_artwork);
        assert!(!back.artwork_itunes);
        assert!(back.artwork_deezer);
        assert!(!back.artwork_musicbrainz);
        assert!(back.artwork_discogs);
        assert_eq!(back.discogs_token, "pat_test_123");
        assert!(back.artist_deezer && !back.artist_netease && back.artist_discogs);
        assert_eq!(back.fanart_key, "abc");
        assert!(
            back.lyrics_lrclib && !back.lyrics_netease && !back.lyrics_kugou && back.lyrics_ovh
        );
        assert!(raw.contains("\"ArtistNetease\": false") && raw.contains("\"FanartKey\""));
        assert!(raw.contains("\"LyricsNetease\": false") && raw.contains("\"LyricsKugou\": false"));
    }

    #[test]
    fn ytm_settings_roundtrip_and_lenient_fallback() {
        let def = AppSettings::default();
        assert!(!def.ytm_enabled);
        assert_eq!(def.ytm_quality, YtmQuality::High);
        assert!(def.ytm_autoplay_radio);
        assert!(def.ytm_discord_button);

        let custom = AppSettings {
            ytm_enabled: true,
            ytm_quality: YtmQuality::Normal,
            ytm_autoplay_radio: false,
            ytm_discord_button: false,
            ..Default::default()
        };
        let json = serde_json::to_string(&custom).unwrap();
        assert!(json.contains(r#""YtmEnabled":true"#));
        assert!(json.contains(r#""YtmQuality":"normal""#));
        assert!(json.contains(r#""YtmAutoplayRadio":false"#));
        assert!(json.contains(r#""YtmDiscordButton":false"#));

        let back = AppSettings::parse_lenient(&json).unwrap();
        assert!(back.ytm_enabled);
        assert_eq!(back.ytm_quality, YtmQuality::Normal);
        assert!(!back.ytm_autoplay_radio);
        assert!(!back.ytm_discord_button);

        let bad = AppSettings::parse_lenient(
            r#"{"YtmEnabled":"yes","YtmQuality":"lossless","YtmAutoplayRadio":false}"#,
        )
        .unwrap();
        assert!(!bad.ytm_enabled);
        assert_eq!(bad.ytm_quality, YtmQuality::High);
        assert!(!bad.ytm_autoplay_radio);
    }

    #[test]
    fn ytm_video_settings_default_roundtrip_and_fallback() {
        let def = AppSettings::default();
        assert_eq!(def.ytm_video_max_height, YtmVideoMaxHeight::P1080);
        assert!(!def.ytm_connect_banner_dismissed);
        assert!(!def.ytm_video_panel_hidden);

        let custom = AppSettings {
            ytm_video_max_height: YtmVideoMaxHeight::P720,
            ytm_connect_banner_dismissed: true,
            ytm_video_panel_hidden: true,
            ..Default::default()
        };
        let json = serde_json::to_string(&custom).unwrap();
        assert!(json.contains(r#""YtmVideoPanelHidden":true"#));
        assert!(json.contains(r#""YtmVideoMaxHeight":"720p""#));
        assert!(json.contains(r#""YtmConnectBannerDismissed":true"#));
        let back = AppSettings::parse_lenient(&json).unwrap();
        assert_eq!(back.ytm_video_max_height, YtmVideoMaxHeight::P720);
        assert!(back.ytm_connect_banner_dismissed);

        let bad = AppSettings::parse_lenient(r#"{"YtmVideoMaxHeight":"4k"}"#).unwrap();
        assert_eq!(bad.ytm_video_max_height, YtmVideoMaxHeight::P1080);
    }
}
