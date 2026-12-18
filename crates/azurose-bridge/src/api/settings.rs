//! The typed settings snapshot and save.
//!
//! The Flutter settings screens need the values, not a JSON blob. [`SettingsDto`] mirrors every
//! stable [`AppSettings`] field except the PEQ profiles and the `extra` map:
//!
//! * PEQ lives behind [`crate::api::peq`] and the audio commands, so editing a band cannot drop
//!   keys this build does not know about.
//! * `save_settings` sends the DTO fields on top of defaults; the engine keeps `extra` (a newer
//!   build's keys) and every PEQ profile from its live settings, so a save from this build can
//!   never drop them. The engine stays the single writer.
//!
//! Saving goes through `Command::Settings::Update`, so the `Settings::Saved` event (with the saved
//! values) reaches every listener.
//!
//! Reads go through the engine's [`Engine::settings`](azurose_engine::Engine::settings) query: the
//! coordinator answers with its authoritative in-memory settings, so a read is never stuck at the
//! last event this process happened to see (after a detach, a lag, or a save while no event
//! stream is attached). The query also carries the PEQ profiles and `extra` keys this DTO omits.
//!
//! Some fields are engine-owned and keep their live value on save, whatever the DTO carries:
//! `volume`, `audio_device`, `library_folders`, `eq_enabled`, `replay_gain`, `crossfade_seconds`,
//! the PEQ profiles, the recap markers and unknown keys. Change them with their own commands
//! (`set_volume`, the audio/PEQ commands) and read the `Settings::Saved` event afterwards.
//!
//! **Volume is not settings state.** The live volume is the snapshot's `audio.volume` and every
//! `Audio.VolumeChanged` event, because the engine also echoes hardware/system volume changes.
//! [`settings`] reports the last saved value the engine holds, which can lag the live volume.

use azurose_core::AppSettings;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::settings as settings_command;
use flutter_rust_bridge::frb;

use crate::api::engine::{BridgeError, engine, send_or_closed};

pub use azurose_core::settings::{
    ColorSchemePref, DirectVolumeBridge, DisplayBackend, GpuPreference,
};
pub use azurose_core::{YtmQuality, YtmVideoMaxHeight};

/// The persisted settings the UI reads and writes.
///
/// Field names follow `native-settings.json` (PascalCase on disk). `peq_profile`, `peq_profiles`
/// and unknown keys are deliberately absent; see the module docs.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsDto {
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
    pub eq_preset: String,
    pub eq_gains: Vec<f64>,
    pub watch_folders: bool,
    pub scan_on_startup: bool,
    pub auto_replay_gain: bool,
    pub listening_stats: bool,
    pub recap_popups: bool,
    pub recap_seen_month: String,
    pub recap_seen_year: i32,
    pub accent_from_cover: bool,
    pub color_scheme: ColorSchemePref,
    pub mini_x: Option<i32>,
    pub mini_y: Option<i32>,
    pub library_view: String,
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
    pub artist_deezer: bool,
    pub artist_netease: bool,
    pub artist_theaudiodb: bool,
    pub theaudiodb_key: String,
    pub artist_fanart: bool,
    pub fanart_key: String,
    pub artist_discogs: bool,
    pub lyrics_lrclib: bool,
    pub lyrics_netease: bool,
    pub lyrics_kugou: bool,
    pub lyrics_ovh: bool,
    pub ytm_enabled: bool,
    pub ytm_quality: YtmQuality,
    pub ytm_autoplay_radio: bool,
    pub ytm_discord_button: bool,
    pub ytm_connect_banner_dismissed: bool,
    pub ytm_video_autoplay: bool,
    pub ytm_video_max_height: YtmVideoMaxHeight,
    pub ytm_video_panel_hidden: bool,
    pub ytm_video_panel_hint_shown: bool,
}

impl SettingsDto {
    pub(crate) fn from_settings(settings: &AppSettings) -> Self {
        Self {
            volume: settings.volume,
            audio_device: settings.audio_device.clone(),
            library_sort: settings.library_sort.clone(),
            replay_gain: settings.replay_gain.clone(),
            library_folders: settings.library_folders.clone(),
            minimize_to_tray: settings.minimize_to_tray,
            sidebar_visible: settings.sidebar_visible,
            show_titlebar: settings.show_titlebar,
            crossfade_seconds: settings.crossfade_seconds,
            eq_enabled: settings.eq_enabled,
            eq_preset: settings.eq_preset.clone(),
            eq_gains: settings.eq_gains.clone(),
            watch_folders: settings.watch_folders,
            scan_on_startup: settings.scan_on_startup,
            auto_replay_gain: settings.auto_replay_gain,
            listening_stats: settings.listening_stats,
            recap_popups: settings.recap_popups,
            recap_seen_month: settings.recap_seen_month.clone(),
            recap_seen_year: settings.recap_seen_year,
            accent_from_cover: settings.accent_from_cover,
            color_scheme: settings.color_scheme,
            mini_x: settings.mini_x,
            mini_y: settings.mini_y,
            library_view: settings.library_view.clone(),
            gpu_preference: settings.gpu_preference,
            display_backend: settings.display_backend,
            enable_animations: settings.enable_animations,
            direct_volume_bridge: settings.direct_volume_bridge,
            enable_tray: settings.enable_tray,
            enable_discord_rpc: settings.enable_discord_rpc,
            discord_client_id: settings.discord_client_id.clone(),
            discord_fetch_artwork: settings.discord_fetch_artwork,
            artwork_itunes: settings.artwork_itunes,
            artwork_deezer: settings.artwork_deezer,
            artwork_musicbrainz: settings.artwork_musicbrainz,
            artwork_discogs: settings.artwork_discogs,
            discogs_token: settings.discogs_token.clone(),
            artist_deezer: settings.artist_deezer,
            artist_netease: settings.artist_netease,
            artist_theaudiodb: settings.artist_theaudiodb,
            theaudiodb_key: settings.theaudiodb_key.clone(),
            artist_fanart: settings.artist_fanart,
            fanart_key: settings.fanart_key.clone(),
            artist_discogs: settings.artist_discogs,
            lyrics_lrclib: settings.lyrics_lrclib,
            lyrics_netease: settings.lyrics_netease,
            lyrics_kugou: settings.lyrics_kugou,
            lyrics_ovh: settings.lyrics_ovh,
            ytm_enabled: settings.ytm_enabled,
            ytm_quality: settings.ytm_quality,
            ytm_autoplay_radio: settings.ytm_autoplay_radio,
            ytm_discord_button: settings.ytm_discord_button,
            ytm_connect_banner_dismissed: settings.ytm_connect_banner_dismissed,
            ytm_video_autoplay: settings.ytm_video_autoplay,
            ytm_video_max_height: settings.ytm_video_max_height,
            ytm_video_panel_hidden: settings.ytm_video_panel_hidden,
            ytm_video_panel_hint_shown: settings.ytm_video_panel_hint_shown,
        }
    }

    /// Writes the DTO fields into `settings`, leaving PEQ and `extra` untouched.
    fn apply_to(&self, settings: &mut AppSettings) {
        settings.volume = self.volume;
        settings.audio_device = self.audio_device.clone();
        settings.library_sort = self.library_sort.clone();
        settings.replay_gain = self.replay_gain.clone();
        settings.library_folders = self.library_folders.clone();
        settings.minimize_to_tray = self.minimize_to_tray;
        settings.sidebar_visible = self.sidebar_visible;
        settings.show_titlebar = self.show_titlebar;
        settings.crossfade_seconds = self.crossfade_seconds;
        settings.eq_enabled = self.eq_enabled;
        settings.eq_preset = self.eq_preset.clone();
        settings.eq_gains = self.eq_gains.clone();
        settings.watch_folders = self.watch_folders;
        settings.scan_on_startup = self.scan_on_startup;
        settings.auto_replay_gain = self.auto_replay_gain;
        settings.listening_stats = self.listening_stats;
        settings.recap_popups = self.recap_popups;
        settings.recap_seen_month = self.recap_seen_month.clone();
        settings.recap_seen_year = self.recap_seen_year;
        settings.accent_from_cover = self.accent_from_cover;
        settings.color_scheme = self.color_scheme;
        settings.mini_x = self.mini_x;
        settings.mini_y = self.mini_y;
        settings.library_view = self.library_view.clone();
        settings.gpu_preference = self.gpu_preference;
        settings.display_backend = self.display_backend;
        settings.enable_animations = self.enable_animations;
        settings.direct_volume_bridge = self.direct_volume_bridge;
        settings.enable_tray = self.enable_tray;
        settings.enable_discord_rpc = self.enable_discord_rpc;
        settings.discord_client_id = self.discord_client_id.clone();
        settings.discord_fetch_artwork = self.discord_fetch_artwork;
        settings.artwork_itunes = self.artwork_itunes;
        settings.artwork_deezer = self.artwork_deezer;
        settings.artwork_musicbrainz = self.artwork_musicbrainz;
        settings.artwork_discogs = self.artwork_discogs;
        settings.discogs_token = self.discogs_token.clone();
        settings.artist_deezer = self.artist_deezer;
        settings.artist_netease = self.artist_netease;
        settings.artist_theaudiodb = self.artist_theaudiodb;
        settings.theaudiodb_key = self.theaudiodb_key.clone();
        settings.artist_fanart = self.artist_fanart;
        settings.fanart_key = self.fanart_key.clone();
        settings.artist_discogs = self.artist_discogs;
        settings.lyrics_lrclib = self.lyrics_lrclib;
        settings.lyrics_netease = self.lyrics_netease;
        settings.lyrics_kugou = self.lyrics_kugou;
        settings.lyrics_ovh = self.lyrics_ovh;
        settings.ytm_enabled = self.ytm_enabled;
        settings.ytm_quality = self.ytm_quality;
        settings.ytm_autoplay_radio = self.ytm_autoplay_radio;
        settings.ytm_discord_button = self.ytm_discord_button;
        settings.ytm_connect_banner_dismissed = self.ytm_connect_banner_dismissed;
        settings.ytm_video_autoplay = self.ytm_video_autoplay;
        settings.ytm_video_max_height = self.ytm_video_max_height;
        settings.ytm_video_panel_hidden = self.ytm_video_panel_hidden;
        settings.ytm_video_panel_hint_shown = self.ytm_video_panel_hint_shown;
    }
}

/// The engine's live settings, as the settings screens read them.
///
/// The values come from the coordinator itself, not from a bridge-side cache or a re-read of
/// `native-settings.json`: a save is visible as soon as the actor applied it, even when no event
/// stream is attached, and the copy is never one revision behind an announced `Settings::Saved`.
///
/// **Volume is not authoritative here** — read the snapshot's `audio.volume` and fold
/// `Audio.VolumeChanged`; hardware/system volume changes update those long before a settings save.
pub async fn settings() -> Result<SettingsDto, BridgeError> {
    let settings = current_settings().await?;
    Ok(SettingsDto::from_settings(&settings))
}

/// The engine's live settings for the bridge's own reads (colour preferences, PEQ state).
pub(crate) async fn current_settings() -> Result<AppSettings, BridgeError> {
    let engine = engine()?;
    Ok(engine.settings().await?)
}

/// Saves `settings` through the engine.
///
/// The DTO carries no PEQ profiles and no unknown keys: the engine keeps both from its live
/// settings (`apply_updated_settings`), exactly like the fields it owns outright. Nothing is
/// re-read from disk here, so a missing or damaged `native-settings.json` cannot erase them.
pub fn save_settings(settings: SettingsDto) -> Result<(), BridgeError> {
    let engine = engine()?;
    // The engine compares fields it owns (volume, audio device, PEQ, `extra`, markers) against
    // its live settings and keeps those; the rest comes from the DTO.
    let mut next = AppSettings::default();
    settings.apply_to(&mut next);
    send_or_closed(
        &engine,
        Command::Settings(settings_command::Command::Update(Box::new(next))),
    )
}


/// One UI-state entry (GAP-U1): a `ui.`-prefixed key and its value as JSON text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiStateEntryDto {
    pub key: String,
    /// The stored value serialised as JSON (a JSON string keeps its quotes).
    pub value_json: String,
}

/// One UI-state patch entry (GAP-U1): `value_json: None` deletes the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiStatePatchDto {
    pub key: String,
    pub value_json: Option<String>,
}

/// The UI-state entries (GAP-U1) as the engine holds them, sorted by key.
///
/// Values are JSON text: decode once here instead of mirroring `serde_json::Value` over FFI.
pub async fn ui_state() -> Result<Vec<UiStateEntryDto>, BridgeError> {
    let entries = engine()?.ui_state().await?;
    Ok(entries
        .into_iter()
        .map(|(key, value_json)| UiStateEntryDto { key, value_json })
        .collect())
}

/// Patches UI state (GAP-U1) through the engine: `Some(json)` stores, `None` deletes.
///
/// Every key must start with `ui.` and every value must be valid JSON; the whole patch is
/// rejected with `InvalidArgument` before anything is sent when one entry is not.
pub fn set_ui_state(patch: Vec<UiStatePatchDto>) -> Result<(), BridgeError> {
    for entry in &patch {
        if !azurose_core::settings::is_ui_state_key(&entry.key) {
            return Err(BridgeError::invalid(format!(
                "UI state key {:?} must start with \"ui.\" and name a value",
                entry.key
            )));
        }
        if let Some(json) = &entry.value_json
            && serde_json::from_str::<serde_json::Value>(json).is_err()
        {
            return Err(BridgeError::invalid(format!(
                "UI state value for {:?} is not valid JSON",
                entry.key
            )));
        }
    }
    let engine = engine()?;
    let wire: Vec<(String, Option<String>)> = patch
        .into_iter()
        .map(|entry| (entry.key, entry.value_json))
        .collect();
    send_or_closed(
        &engine,
        Command::Settings(settings_command::Command::UpdateUiState(wire)),
    )
}

// ---------------------------------------------------------------------------------------------
// Mirrored settings enums
// ---------------------------------------------------------------------------------------------

#[frb(mirror(ColorSchemePref))]
pub enum _ColorSchemePref {
    System,
    Dark,
    Light,
}

#[frb(mirror(GpuPreference))]
pub enum _GpuPreference {
    Igpu,
    Dgpu,
}

#[frb(mirror(DisplayBackend))]
pub enum _DisplayBackend {
    Auto,
    Wayland,
    X11,
}

#[frb(mirror(DirectVolumeBridge))]
pub enum _DirectVolumeBridge {
    VirtualSink,
    HardwareOnly,
}

#[frb(mirror(YtmQuality))]
pub enum _YtmQuality {
    Low,
    Normal,
    High,
}

#[frb(mirror(YtmVideoMaxHeight))]
pub enum _YtmVideoMaxHeight {
    P480,
    P720,
    P1080,
}
