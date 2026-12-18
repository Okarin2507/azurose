use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::json_store::{LoadStatus, load_with_backup_locked, save_atomic_locked};
use crate::paths::CoverPaths;
use crate::peq::PeqProfile;
use crate::ytm_contract::{YtmQuality, YtmVideoMaxHeight};

static WRITE_LOCK: Mutex<()> = Mutex::new(());

/// Selectable crossfade durations in seconds (0 disables the crossfade). Both the settings
/// validation and every UI picker use this list; the engine normalizes any other stored value to
/// `0`.
pub const CROSSFADE_CHOICES: [i32; 7] = [0, 2, 4, 6, 8, 10, 12];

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
    /// PEQ on/off (desktop meaning; ADR 0001 C1). Android 1.0.1 used this key for its graphic EQ:
    /// such a value now turns on the PEQ with the default flat profile, which sounds the same.
    pub eq_enabled: bool,
    /// Android 1.0.1 graphic-EQ preset and gains (dB, `-12..=12`). Kept and sanitised; whether 2.0
    /// keeps a graphic EQ (with its own on/off key) is decided in UX_SPEC / P3.
    pub eq_preset: String,
    pub eq_gains: Vec<f64>,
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
    /// Automatically play a track's official music video in Fullscreen video mode (D-31).
    #[serde(default)]
    pub ytm_video_autoplay: bool,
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
            eq_preset: "FLAT".to_owned(),
            eq_gains: Vec::new(),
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
            ytm_video_autoplay: false,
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

/// `extra` keys the Android app keeps in `native-settings.json` (device-local: not taken from backups).
pub const KEY_SAF_TREES: &str = "AndroidSafTrees";
pub const KEY_USE_MEDIA_STORE: &str = "AndroidUseMediaStore";
/// Volume roots the last successful MediaStore query could see (device-local, ADR 0001 C2.6 /
/// owner decision 9: an ejected SD card must not empty the library). The WP2.5 backup layer must
/// treat it as device-local and never copy it from another device.
pub const KEY_KNOWN_VOLUME_ROOTS: &str = "AndroidKnownVolumeRoots";
pub const KEY_USB_BIT_PERFECT: &str = "AndroidUsbBitPerfect";
/// How DSD reaches a Direct USB DAC: `"auto"` (native, else PCM), `"native"`, `"dop"` or `"pcm"`.
pub const KEY_USB_DSD_MODE: &str = "AndroidUsbDsdMode";
/// Silence (ms) sent before a new USB stream's first audio so the DAC locks and unmutes.
pub const KEY_USB_WARMUP_MS: &str = "AndroidUsbWarmupMs";
/// Inaudible AudioTrack heartbeat that keeps OEM power managers from killing Direct USB playback.
pub const KEY_USB_KEEP_ALIVE: &str = "AndroidUsbKeepAlive";
/// Path roots learned from imported backups, used by the post-scan track-ID remap (Android key).
pub const KEY_BACKUP_SOURCE_ROOTS: &str = "AndroidBackupSourceRoots";

/// Prefix of the UI-state keys kept in `extra` (GAP-U1): recent searches, pane tab/open state,
/// per-tab view mode, window size, `ui.locale`, … UI state has no typed settings field, so it
/// rides the preserved `extra` map under this prefix. Every `ui.` key is device-local: the
/// backup layer strips it on export and ignores it on import (see `backup::device_local`).
pub const UI_STATE_PREFIX: &str = "ui.";

/// Whether `key` names a UI-state entry (a `ui.` prefix with a non-empty suffix).
pub fn is_ui_state_key(key: &str) -> bool {
    key.strip_prefix(UI_STATE_PREFIX).is_some_and(|rest| !rest.is_empty())
}
pub const DEFAULT_USB_WARMUP_MS: i32 = 300;
pub const MAX_USB_WARMUP_MS: i32 = 2000;

/// `"auto"`, `"native"`, `"dop"` or `"pcm"`; anything else is `"auto"`.
pub fn normalize_usb_dsd_mode(mode: &str) -> &'static str {
    match mode.trim().to_ascii_lowercase().as_str() {
        "native" => "native",
        "dop" => "dop",
        "pcm" => "pcm",
        _ => "auto",
    }
}

/// Equalizer gains are decibels in `-12..=12`; a non-finite value (which serializes as `null` and
/// breaks the next strict parse) becomes 0 dB.
pub fn sanitize_eq_gains(gains: impl IntoIterator<Item = f64>) -> Vec<f64> {
    gains
        .into_iter()
        .map(|g| {
            if g.is_finite() {
                g.clamp(-12.0, 12.0)
            } else {
                0.0
            }
        })
        .collect()
}

/// `"track"` / `"album"`; anything else is `"no"`.
pub fn normalize_replay_gain(mode: &str) -> &'static str {
    match mode {
        "track" => "track",
        "album" => "album",
        _ => "no",
    }
}

/// `"albums"` / `"artists"`; anything else is `"albums"`.
pub fn normalize_library_view(view: &str) -> &'static str {
    if view == "artists" {
        "artists"
    } else {
        "albums"
    }
}

/// Android 1.0.1 PEQ keys (ADR 0001 C1): ignored on load and never written back.
pub const ANDROID_PEQ_KEYS: [&str; 5] = [
    "PeqEnabled",
    "PeqPreampDb",
    "PeqAutoPreamp",
    "PeqActiveProfile",
    "PeqBands",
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
        Self::parse_reporting(text).map(|(parsed, _)| parsed)
    }

    /// [`Self::parse_lenient`] plus a note of the Android 1.0.1 PEQ data it dropped (ADR 0001 C1):
    /// Android-only PEQ keys are removed and Android-shaped profiles discarded.
    pub(crate) fn parse_reporting(text: &str) -> Option<(Self, Option<String>)> {
        let mut parsed = match serde_json::from_str::<Self>(text) {
            Ok(p) => p,
            Err(_) => Self::parse_per_key(text)?,
        };
        let dropped_keys: Vec<&str> = ANDROID_PEQ_KEYS
            .into_iter()
            .filter(|key| parsed.extra.remove(*key).is_some())
            .collect();
        let android_profiles = parsed
            .peq_profiles
            .iter()
            .filter(|p| p.is_android_shaped())
            .count()
            + usize::from(parsed.peq_profile.is_android_shaped());
        parsed.peq_profiles = crate::peq::sanitize_peq_profiles(&parsed.peq_profiles);
        parsed.peq_profile = if parsed.peq_profile.is_android_shaped() {
            PeqProfile::flat()
        } else {
            parsed.peq_profile.sanitized()
        };
        parsed.eq_gains = sanitize_eq_gains(parsed.eq_gains.iter().copied());
        let note = (!dropped_keys.is_empty() || android_profiles > 0).then(|| {
            format!(
                "ignored Android 1.0.1 PEQ data: keys {dropped_keys:?}, {android_profiles} profile(s)"
            )
        });
        Some((parsed, note))
    }

    /// Lenient fallback: a key whose value does not fit falls back to its default. Every field
    /// is independent and unknown keys land in `extra`, so each key is judged alone in a probe
    /// object (the container `default` fills in the rest). O(K) overall, no value is cloned.
    fn parse_per_key(text: &str) -> Option<Self> {
        let Ok(Value::Object(input)) = serde_json::from_str::<Value>(text) else {
            return None;
        };
        let Ok(Value::Object(mut merged)) = serde_json::to_value(Self::default()) else {
            return None;
        };
        let mut probe = Value::Object(Map::new());
        for (key, val) in input {
            let Value::Object(slot) = &mut probe else {
                return None;
            };
            slot.insert(key.clone(), val);
            let fits = Self::deserialize(&probe).is_ok();
            let Value::Object(slot) = &mut probe else {
                return None;
            };
            let Some(val) = slot.remove(&key) else {
                continue;
            };
            if fits {
                merged.insert(key, val);
            }
        }
        serde_json::from_value(Value::Object(merged)).ok()
    }

    /// The UI-state entries (GAP-U1) as `(key, value)` pairs sorted by key, ready to serialize.
    pub fn ui_state_entries(&self) -> Vec<(String, Value)> {
        let mut entries: Vec<(String, Value)> = self
            .extra
            .iter()
            .filter(|(key, _)| is_ui_state_key(key))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        entries
    }

    /// Applies a UI-state patch (GAP-U1): `Some(value)` stores it, `None` deletes the key.
    ///
    /// Every key must be a UI-state key ([`is_ui_state_key`]); the whole patch is rejected
    /// without touching `extra` when one key is not, so a caller can never mutate typed
    /// settings or another platform's `extra` keys through this path. Returns the rejected key
    /// on failure.
    pub fn apply_ui_state_patch(
        &mut self,
        patch: &[(String, Option<Value>)],
    ) -> Result<(), String> {
        if let Some((key, _)) = patch.iter().find(|(key, _)| !is_ui_state_key(key)) {
            return Err(format!(
                "UI state key {key:?} must start with {UI_STATE_PREFIX:?} and name a value"
            ));
        }
        for (key, value) in patch {
            match value {
                Some(value) => {
                    self.extra.insert(key.clone(), value.clone());
                }
                None => {
                    self.extra.remove(key);
                }
            }
        }
        Ok(())
    }

    /// Parses a UI-state patch whose values arrive as JSON text (the engine/bridge wire form):
    /// entries with a non-`ui.` key or invalid JSON are dropped, `None` (delete) is kept.
    pub fn parse_ui_state_patch(
        patch: &[(String, Option<String>)],
    ) -> Vec<(String, Option<Value>)> {
        patch
            .iter()
            .filter(|(key, _)| is_ui_state_key(key))
            .filter_map(|(key, value_json)| match value_json {
                Some(text) => serde_json::from_str::<Value>(text)
                    .ok()
                    .map(|value| (key.clone(), Some(value))),
                None => Some((key.clone(), None)),
            })
            .collect()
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
        match load_with_backup_locked(
            &Self::file_path(),
            &Self::backup_path(),
            &Self::corrupt_path(),
            &WRITE_LOCK,
            |bytes| {
                std::str::from_utf8(bytes)
                    .ok()
                    .and_then(Self::parse_reporting)
            },
        ) {
            LoadStatus::Ok((parsed, note)) | LoadStatus::Restored((parsed, note)) => {
                // Once per process: `load` does not rewrite the file, so the dropped keys stay
                // until the next save.
                static REPORTED: std::sync::atomic::AtomicBool =
                    std::sync::atomic::AtomicBool::new(false);
                if let Some(note) = note
                    && !REPORTED.swap(true, std::sync::atomic::Ordering::Relaxed)
                {
                    crate::error_log::write("settings", &note);
                }
                parsed
            }
            LoadStatus::Missing | LoadStatus::Corrupt => Self::default(),
        }
    }

    /// Saves and logs a failure to `native-error.log` instead of returning it.
    pub fn save(&self) {
        if let Err(e) = self.try_save() {
            crate::error_log::write(
                "settings",
                &format!("could not save native-settings.json: {e}"),
            );
        }
    }

    pub fn try_save(&self) -> std::io::Result<()> {
        let json = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        save_atomic_locked(
            &WRITE_LOCK,
            &Self::file_path(),
            Some(&Self::backup_path()),
            &json,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TestEnv;
    use std::fs;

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

    #[test]
    fn ytm_video_autoplay_defaults_false_for_existing_settings_and_round_trips() {
        let def = AppSettings::default();
        assert!(!def.ytm_video_autoplay);
        // An existing native-settings.json without the field upgrades with autoplay off.
        let upgraded =
            AppSettings::parse_lenient(r#"{"YtmEnabled":true,"Volume":0.4}"#).unwrap();
        assert!(upgraded.ytm_enabled);
        assert!(!upgraded.ytm_video_autoplay);

        let custom = AppSettings {
            ytm_video_autoplay: true,
            ..Default::default()
        };
        let json = serde_json::to_string(&custom).unwrap();
        assert!(json.contains(r#""YtmVideoAutoplay":true"#));
        let back = AppSettings::parse_lenient(&json).unwrap();
        assert!(back.ytm_video_autoplay);

        let bad = AppSettings::parse_lenient(r#"{"YtmVideoAutoplay":"yes"}"#).unwrap();
        assert!(!bad.ytm_video_autoplay);
        assert!(!bad.extra.contains_key("YtmVideoAutoplay"));
    }

    #[test]
    fn unknown_extra_keys_from_older_configs_round_trip_untouched() {
        let parsed = AppSettings::parse_lenient(
            r#"{"UiTheme":"legacy-dark","ColorScheme":"light","Volume":0.5}"#,
        )
        .unwrap();
        assert_eq!(parsed.color_scheme, ColorSchemePref::Light);
        assert_eq!(
            parsed.extra.get("UiTheme"),
            Some(&Value::String("legacy-dark".to_owned()))
        );
        let reserialized = serde_json::to_string(&parsed).unwrap();
        assert!(reserialized.contains(r#""UiTheme":"legacy-dark""#));
        assert!(reserialized.contains(r#""ColorScheme":"light""#));
    }

    #[test]
    fn artist_picture_settings_round_trip_with_pascal_case_keys() {
        let set = AppSettings {
            artist_netease: false,
            theaudiodb_key: "adb123".to_owned(),
            fanart_key: "fan456".to_owned(),
            artist_discogs: true,
            discogs_token: "pat_test_123".to_owned(),
            ..AppSettings::default()
        };
        let raw = serde_json::to_string_pretty(&set).unwrap();
        assert!(raw.contains("\"ArtistNetease\": false"));
        assert!(raw.contains("\"TheaudiodbKey\": \"adb123\""));
        assert!(raw.contains("\"FanartKey\": \"fan456\""));
        assert!(raw.contains("\"ArtistDiscogs\": true"));
        assert!(raw.contains("\"DiscogsToken\": \"pat_test_123\""));
        let back = AppSettings::parse_lenient(&raw).unwrap();
        assert!(back.artist_deezer && !back.artist_netease && back.artist_theaudiodb);
        assert!(back.artist_fanart && back.artist_discogs);
        assert_eq!(back.theaudiodb_key, "adb123");
        assert_eq!(back.fanart_key, "fan456");
        assert_eq!(back.discogs_token, "pat_test_123");
    }

    #[test]
    fn lenient_parse_with_many_keys_keeps_valid_fields() {
        // One wrongly typed known field + 1_000 unknown keys.
        let mut obj = serde_json::Map::new();
        for i in 0..1_000 {
            obj.insert(
                format!("Unknown{i}"),
                serde_json::json!({"n": i, "pad": "x".repeat(20)}),
            );
        }
        obj.insert("Volume".to_owned(), serde_json::json!("loud"));
        obj.insert("LibrarySort".to_owned(), serde_json::json!("plays_desc"));
        obj.insert("EqGains".to_owned(), serde_json::json!([1.5, "bad"]));
        let text = serde_json::to_string(&obj).unwrap();
        let s = AppSettings::parse_lenient(&text).expect("lenient");
        assert_eq!(s.volume, 0.5, "the bad field falls back to its default");
        assert_eq!(s.library_sort, "plays_desc");
        assert!(
            s.eq_gains.is_empty(),
            "a field with a bad element is dropped as a whole"
        );
        assert_eq!(s.extra.len(), 1_000);
    }

    #[test]
    fn lyrics_provider_settings_round_trip_with_pascal_case_keys() {
        let defaults = AppSettings::default();
        assert!(
            defaults.lyrics_lrclib
                && defaults.lyrics_netease
                && defaults.lyrics_kugou
                && defaults.lyrics_ovh
        );
        let set = AppSettings {
            lyrics_netease: false,
            lyrics_kugou: false,
            ..AppSettings::default()
        };
        let raw = serde_json::to_string_pretty(&set).unwrap();
        for (key, value) in [
            ("LyricsLrclib", "true"),
            ("LyricsNetease", "false"),
            ("LyricsKugou", "false"),
            ("LyricsOvh", "true"),
        ] {
            assert!(raw.contains(&format!("\"{key}\": {value}")), "{key}: {raw}");
        }
        let back = AppSettings::parse_lenient(&raw).unwrap();
        assert!(back.lyrics_lrclib && !back.lyrics_netease);
        assert!(!back.lyrics_kugou && back.lyrics_ovh);
        // An older file without the keys uses the defaults.
        let old = AppSettings::parse_lenient(r#"{"Volume":0.4}"#).unwrap();
        assert!(old.lyrics_lrclib && old.lyrics_netease && old.lyrics_kugou && old.lyrics_ovh);
    }

    #[test]
    fn lenient_parse_keeps_valid_fields_in_any_key_order() {
        let a = AppSettings::parse_lenient(
            r#"{"CrossfadeSeconds":"x","SomethingNew":1,"Volume":0.9,"EqEnabled":true,"MiniX":"no"}"#,
        )
        .unwrap();
        let b = AppSettings::parse_lenient(
            r#"{"MiniX":"no","EqEnabled":true,"Volume":0.9,"SomethingNew":1,"CrossfadeSeconds":"x"}"#,
        )
        .unwrap();
        for s in [a, b] {
            assert_eq!(
                (s.volume, s.eq_enabled, s.crossfade_seconds),
                (0.9, true, 0)
            );
            // `MiniX` is typed on the merged struct: a bad value falls back to `None` instead of
            // becoming an extra key (the Android struct kept it untyped).
            assert!(s.mini_x.is_none());
            assert_eq!(s.extra.get("SomethingNew"), Some(&Value::from(1)));
        }
    }

    #[test]
    fn listening_history_settings_default_on_and_round_trip_with_linux_keys() {
        let s = AppSettings::parse_lenient(r#"{"Volume":0.4}"#).unwrap();
        assert!(s.listening_stats && s.recap_popups);
        assert!(s.recap_seen_month.is_empty());
        assert_eq!(s.recap_seen_year, 0);

        let s = AppSettings {
            listening_stats: false,
            recap_popups: false,
            recap_seen_month: "2026-11".to_owned(),
            recap_seen_year: 2025,
            ..Default::default()
        };
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["ListeningStats"], false);
        assert_eq!(v["RecapPopups"], false);
        assert_eq!(v["RecapSeenMonth"], "2026-11");
        assert_eq!(v["RecapSeenYear"], 2025);
        let back: AppSettings = serde_json::from_value(v).unwrap();
        assert!(!back.listening_stats && !back.recap_popups);
        assert_eq!(
            (back.recap_seen_month.as_str(), back.recap_seen_year),
            ("2026-11", 2025)
        );
        assert!(
            !back.extra.contains_key("ListeningStats"),
            "typed, not an extra key"
        );
    }

    #[test]
    fn settings_sanitizers() {
        assert_eq!(
            sanitize_eq_gains([f64::NAN, f64::INFINITY, -99.0, 5.5, 99.0]),
            vec![0.0, 0.0, -12.0, 5.5, 12.0]
        );
        assert_eq!(normalize_replay_gain("track"), "track");
        assert_eq!(normalize_replay_gain("album"), "album");
        assert_eq!(normalize_replay_gain("TRACK"), "no");
        assert_eq!(normalize_library_view("artists"), "artists");
        assert_eq!(normalize_library_view("grid"), "albums");
    }

    #[test]
    fn damaged_settings_are_recovered_from_backup_and_save_keeps_a_backup() {
        let _env = TestEnv::new("settings-recover");
        let mut s = AppSettings {
            volume: 0.2,
            ..Default::default()
        };
        s.try_save().unwrap();
        s.volume = 0.7;
        s.try_save().unwrap();
        fs::write(AppSettings::file_path(), "{ broken").unwrap();
        assert_eq!(
            AppSettings::load().volume,
            0.2,
            "the backup is the previous save"
        );
        assert!(AppSettings::corrupt_path().exists());
        assert_eq!(
            AppSettings::load().volume,
            0.2,
            "and it was put back as the live file"
        );
        // A missing live file (not just a damaged one) also recovers from the backup.
        fs::remove_file(AppSettings::file_path()).unwrap();
        assert_eq!(
            AppSettings::load().volume,
            0.2,
            "the missing file is restored"
        );
        assert!(AppSettings::file_path().exists());
        fs::remove_file(AppSettings::backup_path()).unwrap();
        fs::write(AppSettings::file_path(), "[]").unwrap();
        assert_eq!(AppSettings::load().volume, 0.5, "nothing usable: defaults");
    }

    /// Android 1.0.1 settings file: its five flat PEQ keys and Android-shaped profile are dropped
    /// (ADR 0001 C1), while the volume/EQ keys it shares with the desktop still load and sanitise.
    const ANDROID_PEQ_SETTINGS: &str = r#"{
        "Volume": 0.8,
        "EqEnabled": true,
        "EqPreset": "BASS",
        "EqGains": [3, 99, -99],
        "PeqEnabled": true,
        "PeqPreampDb": -4.5,
        "PeqAutoPreamp": false,
        "PeqActiveProfile": "HD600",
        "PeqBands": [
            {"Enabled": true, "FilterType": "LSQ", "Freq": 105.0, "Gain": 4.5, "Q": 0.71}
        ],
        "PeqProfiles": [
            {
                "Name": "A",
                "PreampDb": -3,
                "Bands": [{"FreqHz": 100, "GainDb": 3, "Q": 1, "Type": "Pk"}]
            }
        ]
    }"#;

    #[test]
    fn android_peq_keys_are_dropped_and_other_keys_survive() {
        let s = AppSettings::parse_lenient(ANDROID_PEQ_SETTINGS).expect("lenient parse");
        for key in ANDROID_PEQ_KEYS {
            assert!(!s.extra.contains_key(key), "extra still has {key}");
        }
        assert!(
            s.peq_profiles.is_empty(),
            "the Android-shaped profile is dropped"
        );
        assert_eq!(s.peq_profile, PeqProfile::flat());
        assert_eq!(s.volume, 0.8);
        assert!(s.eq_enabled);
        assert_eq!(s.eq_preset, "BASS");
        assert_eq!(s.eq_gains, vec![3.0, 12.0, -12.0]);

        let json = serde_json::to_string(&s).unwrap();
        for key in ANDROID_PEQ_KEYS {
            assert!(
                !json.contains(&format!("\"{key}\"")),
                "{key} was written back: {json}"
            );
        }
    }

    #[test]
    fn ui_state_patch_validates_prefix_and_deletes() {
        assert!(is_ui_state_key("ui.locale"));
        assert!(!is_ui_state_key("ui."));
        assert!(!is_ui_state_key("Volume"));
        assert!(!is_ui_state_key("ui"));

        let mut settings = AppSettings::default();
        settings
            .apply_ui_state_patch(&[
                ("ui.locale".to_owned(), Some(Value::from("vi"))),
                ("ui.recent".to_owned(), Some(serde_json::json!(["a", "b"]))),
            ])
            .unwrap();
        assert_eq!(
            settings.ui_state_entries(),
            vec![
                ("ui.locale".to_owned(), Value::from("vi")),
                (
                    "ui.recent".to_owned(),
                    serde_json::json!(["a", "b"])
                ),
            ]
        );

        // One bad key rejects the whole patch without touching extra.
        let rejected = settings.apply_ui_state_patch(&[
            ("ui.locale".to_owned(), Some(Value::from("en"))),
            ("AudioDevice".to_owned(), Some(Value::from("hw:evil"))),
        ]);
        assert!(rejected.is_err());
        assert_eq!(settings.extra.get("ui.locale"), Some(&Value::from("vi")));
        assert!(!settings.extra.contains_key("AudioDevice"));

        // None deletes; deleting an absent key is a no-op.
        settings
            .apply_ui_state_patch(&[
                ("ui.locale".to_owned(), None),
                ("ui.missing".to_owned(), None),
            ])
            .unwrap();
        assert!(!settings.extra.contains_key("ui.locale"));

        // The JSON-text wire form drops invalid JSON and non-ui keys.
        let parsed = AppSettings::parse_ui_state_patch(&[
            ("ui.locale".to_owned(), Some("\"en\"".to_owned())),
            ("ui.broken".to_owned(), Some("nope".to_owned())),
            ("Volume".to_owned(), Some("0.9".to_owned())),
            ("ui.recent".to_owned(), None),
        ]);
        assert_eq!(
            parsed,
            vec![
                ("ui.locale".to_owned(), Some(Value::from("en"))),
                ("ui.recent".to_owned(), None),
            ]
        );
    }

    #[test]
    fn android_peq_drop_is_reported_in_the_error_log_on_load() {
        let env = TestEnv::new("settings-peq-log");
        fs::write(AppSettings::file_path(), ANDROID_PEQ_SETTINGS).unwrap();
        assert_eq!(AppSettings::load().volume, 0.8);
        let log = fs::read_to_string(env.app_dir.join("native-error.log")).unwrap();
        let notes = log
            .lines()
            .filter(|line| line.contains("[settings] ignored Android 1.0.1 PEQ data"))
            .count();
        assert_eq!(notes, 1, "{log}");
    }
}
