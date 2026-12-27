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
    /// Automatically apply ReplayGain 2.0 tags in process when tracks are added or updated.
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
#[path = "settings_tests.rs"]
mod tests;
