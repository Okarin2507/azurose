//! Coarse DTOs crossing the uniffi boundary to the media service (WP6.2).
//!
//! These mirror the frb DTOs' *content* where the service needs it (snapshot scalars, paged
//! album/track rows, the settings the service applies itself) but are separate Rust types:
//! uniffi and frb each generate from their own metadata, so a shared type name across the two
//! systems would collide in the Kotlin bindings. The service-facing page rows are richer than
//! the Dart rows in one respect — [`TrackDetailU`] carries the playable URI and full cover
//! path, because a `MediaItem` for Android Auto needs both and the Dart grid needs neither.

use azurose_core::AppSettings;
use azurose_core::settings::{
    DEFAULT_USB_WARMUP_MS, KEY_SAF_TREES, KEY_USB_BIT_PERFECT, KEY_USB_DSD_MODE,
    KEY_USB_KEEP_ALIVE, KEY_USB_WARMUP_MS, KEY_USE_MEDIA_STORE, MAX_USB_WARMUP_MS,
    normalize_usb_dsd_mode,
};

use crate::api::engine::{BridgeError, BridgeErrorCode};

/// Why a uniffi engine call did not complete. Flat (one message per variant) like the legacy
/// Android errors Kotlin already catches; codes mirror the frb `BridgeErrorCode` set (§8).
#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum EngineErrorU {
    /// `engine_init` was not called (or did not adopt a backend) before this call.
    #[error("{0}")]
    NotInitialized(String),
    /// The engine coordinator stopped; a new `engine_init` cannot revive it in this process.
    #[error("{0}")]
    EngineClosed(String),
    /// The argument cannot be expressed as an engine command/query (bad sort key, NaN, …).
    #[error("{0}")]
    Invalid(String),
    /// None of the requested track ids exist in the library.
    #[error("{0}")]
    NothingToPlay(String),
    /// A query task failed or its runtime shut down mid-flight.
    #[error("{0}")]
    Query(String),
    /// Anything else; the message is for logs, never for control flow.
    #[error("{0}")]
    Internal(String),
}

impl EngineErrorU {
    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }

    pub(crate) fn query_failed() -> Self {
        Self::Query("the query task failed (see native-error.log)".to_owned())
    }
}

impl From<BridgeError> for EngineErrorU {
    fn from(err: BridgeError) -> Self {
        match err.code {
            BridgeErrorCode::NotInitialized => Self::NotInitialized(err.message),
            BridgeErrorCode::EngineClosed => Self::EngineClosed(err.message),
            BridgeErrorCode::InvalidArgument => Self::Invalid(err.message),
            BridgeErrorCode::NothingToPlay => Self::NothingToPlay(err.message),
            BridgeErrorCode::QueryFailed | BridgeErrorCode::QueryCancelled => {
                Self::Query(err.message)
            }
            BridgeErrorCode::LibraryUnavailable
            | BridgeErrorCode::OnlineFailed
            | BridgeErrorCode::FolderPickerUnavailable
            | BridgeErrorCode::YtmDisabled
            | BridgeErrorCode::YtmNotSignedIn
            | BridgeErrorCode::YtmAuthExpired
            | BridgeErrorCode::YtmOffline
            | BridgeErrorCode::YtmUnsupported
            | BridgeErrorCode::Internal => Self::Internal(err.message),
        }
    }
}

/// What `engine_init` produced: the same facts as the frb `BridgeInfo`, as plain strings so
/// the service never needs the Dart enum. `backend` is `"mpv"`, `"silent"` or `"foreign"`.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BridgeInfoU {
    pub app_dir: String,
    pub backend: String,
    pub reused: bool,
}

impl From<crate::api::engine::BridgeInfo> for BridgeInfoU {
    fn from(info: crate::api::engine::BridgeInfo) -> Self {
        Self {
            app_dir: info.app_dir,
            backend: match info.backend {
                crate::api::engine::BridgeBackend::Mpv => "mpv".to_owned(),
                crate::api::engine::BridgeBackend::Silent => "silent".to_owned(),
                crate::api::engine::BridgeBackend::Foreign => "foreign".to_owned(),
            },
            reused: info.reused,
        }
    }
}

/// One playback-relevant slice of the engine snapshot, for the media session.
///
/// Deliberately narrower than the frb `SnapshotDto`: the service needs the current track
/// identity, transport state, shuffle/repeat and skip availability (which `AzurosePlayer`
/// reports to Media3 controllers), the volume, and library generation — nothing else.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SnapshotU {
    /// Sequence number of the last event folded into this snapshot.
    pub seq: u64,
    /// `TrackRef::key` of the current track (`Track.id`, or `ytm:<id>`), when one is loaded.
    pub current_key: Option<String>,
    pub current_title: String,
    pub playing: bool,
    pub position_s: f64,
    pub duration_s: f64,
    pub buffering: bool,
    pub shuffle: bool,
    /// `"off"`, `"all"` or `"one"` (the source-section repeat mode).
    pub repeat_mode: String,
    pub can_next: bool,
    pub can_previous: bool,
    /// Queue revision; changes whenever either section's contents change.
    pub queue_revision: u64,
    pub play_next_len: u32,
    pub play_next_pos: u32,
    pub volume: f64,
    pub muted: bool,
    pub is_direct: bool,
    /// `"unknown"`, `"perfect"`, `"direct"`, `"not_perfect"` or `"inactive"`.
    pub bit_perfect_kind: String,
    pub library_generation: u64,
    pub album_count: u32,
    pub track_count: u32,
}

impl SnapshotU {
    pub(crate) fn from_snapshot(snapshot: &azurose_engine::protocol::snapshot::Snapshot) -> Self {
        Self {
            seq: snapshot.seq,
            current_key: snapshot.playback.current.as_ref().map(|t| t.key.clone()),
            current_title: snapshot
                .playback
                .current
                .as_ref()
                .map_or_else(String::new, |t| t.title.clone()),
            playing: snapshot.playback.playing,
            position_s: snapshot.playback.position_s,
            duration_s: snapshot.playback.duration_s,
            buffering: snapshot.playback.buffering,
            shuffle: snapshot.queue.shuffle,
            repeat_mode: match snapshot.queue.repeat {
                azurose_engine::protocol::types::RepeatMode::Off => "off".to_owned(),
                azurose_engine::protocol::types::RepeatMode::All => "all".to_owned(),
                azurose_engine::protocol::types::RepeatMode::One => "one".to_owned(),
            },
            can_next: snapshot.queue.can_next,
            can_previous: snapshot.queue.can_previous,
            queue_revision: snapshot.queue.revision,
            play_next_len: snapshot.queue.play_next_len,
            play_next_pos: snapshot.queue.play_next_pos,
            volume: snapshot.audio.volume,
            muted: snapshot.audio.muted,
            is_direct: snapshot.audio.is_direct,
            bit_perfect_kind: match snapshot.audio.bit_perfect_kind {
                azurose_engine::protocol::types::BitPerfectKind::Unknown => "unknown".to_owned(),
                azurose_engine::protocol::types::BitPerfectKind::Perfect => "perfect".to_owned(),
                azurose_engine::protocol::types::BitPerfectKind::Direct => "direct".to_owned(),
                azurose_engine::protocol::types::BitPerfectKind::NotPerfect => {
                    "not_perfect".to_owned()
                }
                azurose_engine::protocol::types::BitPerfectKind::Inactive => "inactive".to_owned(),
            },
            library_generation: snapshot.library.generation,
            album_count: snapshot.library.album_count,
            track_count: snapshot.library.track_count,
        }
    }

    /// Whether the session-visible fields changed since `other`. Position ticks (which move
    /// `position_s`/`seq` only) are not a change: `events` uses this to avoid waking the
    /// Kotlin session player four times a second for nothing.
    pub(crate) fn same_session_state(&self, other: &Self) -> bool {
        self.current_key == other.current_key
            && self.playing == other.playing
            && self.buffering == other.buffering
            && self.shuffle == other.shuffle
            && self.repeat_mode == other.repeat_mode
            && self.can_next == other.can_next
            && self.can_previous == other.can_previous
            && self.queue_revision == other.queue_revision
            && self.volume == other.volume
            && self.muted == other.muted
            && self.is_direct == other.is_direct
            && self.library_generation == other.library_generation
    }
}

/// The settings the media service applies without the UI (WP6.2 twin of the frb settings
/// read): the audio-affecting fields plus the Android device-local `extra` keys typed, so
/// the service never parses `native-settings.json` itself. `extra_json` carries the whole
/// unknown-key map for forward compatibility (a newer build's keys round-trip untouched).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SettingsU {
    pub volume: f64,
    pub audio_device: String,
    /// `"no"` / `"track"` / `"album"`.
    pub replay_gain: String,
    pub crossfade_seconds: i32,
    pub eq_enabled: bool,
    pub eq_preset: String,
    pub eq_gains: Vec<f64>,
    pub library_folders: Vec<String>,
    pub auto_replay_gain: bool,
    pub watch_folders: bool,
    pub scan_on_startup: bool,
    /// `AndroidUseMediaStore` (default true: MediaStore is the feed unless SAF trees say so).
    pub android_use_media_store: bool,
    /// `AndroidSafTrees` (each entry a SAF tree URI string).
    pub android_saf_trees: Vec<String>,
    /// `AndroidUsbBitPerfect`: prefer the Direct USB path when a DAC is connected.
    pub android_usb_bit_perfect: bool,
    /// `AndroidUsbDsdMode`, normalized: `"auto"`, `"native"`, `"dop"` or `"pcm"`.
    pub android_usb_dsd_mode: String,
    /// `AndroidUsbWarmupMs`, clamped to `0..=2000`.
    pub android_usb_warmup_ms: u32,
    /// `AndroidUsbKeepAlive` (the inaudible heartbeat against OEM power management).
    pub android_usb_keep_alive: bool,
    /// The device-local/unknown `extra` map as JSON (never written back from here).
    pub extra_json: String,
}

impl SettingsU {
    pub(crate) fn from_settings(settings: &AppSettings) -> Self {
        let extra_bool = |key: &str, default: bool| {
            settings
                .extra
                .get(key)
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(default)
        };
        let saf_trees = settings
            .extra
            .get(KEY_SAF_TREES)
            .and_then(serde_json::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let dsd_mode_raw = settings
            .extra
            .get(KEY_USB_DSD_MODE)
            .and_then(serde_json::Value::as_str)
            .unwrap_or("auto");
        let warmup = settings
            .extra
            .get(KEY_USB_WARMUP_MS)
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(i64::from(DEFAULT_USB_WARMUP_MS))
            .clamp(0, i64::from(MAX_USB_WARMUP_MS)) as u32;
        Self {
            volume: settings.volume,
            audio_device: settings.audio_device.clone(),
            replay_gain: settings.replay_gain.clone(),
            crossfade_seconds: settings.crossfade_seconds,
            eq_enabled: settings.eq_enabled,
            eq_preset: settings.eq_preset.clone(),
            eq_gains: settings.eq_gains.clone(),
            library_folders: settings.library_folders.clone(),
            auto_replay_gain: settings.auto_replay_gain,
            watch_folders: settings.watch_folders,
            scan_on_startup: settings.scan_on_startup,
            android_use_media_store: extra_bool(KEY_USE_MEDIA_STORE, true),
            android_saf_trees: saf_trees,
            android_usb_bit_perfect: extra_bool(KEY_USB_BIT_PERFECT, false),
            android_usb_dsd_mode: normalize_usb_dsd_mode(dsd_mode_raw).to_owned(),
            android_usb_warmup_ms: warmup,
            android_usb_keep_alive: extra_bool(KEY_USB_KEEP_ALIVE, false),
            extra_json: serde_json::to_string(&settings.extra).unwrap_or_else(|_| "{}".to_owned()),
        }
    }
}

/// A payload-free transport/library command for [`engine_send`](super::engine::engine_send).
/// Data-carrying commands have their own functions, exactly like the frb player surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum EngineCommandU {
    TogglePlayPause,
    Next,
    Previous,
    ToggleShuffle,
    CycleRepeat,
    ToggleMute,
    RefreshDevices,
    RescanLibrary,
    CancelScan,
}

impl EngineCommandU {
    pub(crate) fn to_frb(self) -> crate::api::player::EngineCommand {
        use crate::api::player::EngineCommand;
        match self {
            Self::TogglePlayPause => EngineCommand::TogglePlayPause,
            Self::Next => EngineCommand::Next,
            Self::Previous => EngineCommand::Previous,
            Self::ToggleShuffle => EngineCommand::ToggleShuffle,
            Self::CycleRepeat => EngineCommand::CycleRepeat,
            Self::ToggleMute => EngineCommand::ToggleMute,
            Self::RefreshDevices => EngineCommand::RefreshDevices,
            Self::RescanLibrary => EngineCommand::RescanLibrary,
            Self::CancelScan => EngineCommand::CancelScan,
        }
    }
}

/// How often the engine emits position ticks (mirrors the frb `PlaybackTickMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum TickModeU {
    Active,
    Unfocused,
    Paused,
}

impl TickModeU {
    pub(crate) fn to_frb(self) -> azurose_engine::protocol::types::PlaybackTickMode {
        use azurose_engine::protocol::types::PlaybackTickMode;
        match self {
            Self::Active => PlaybackTickMode::Active,
            Self::Unfocused => PlaybackTickMode::Unfocused,
            Self::Paused => PlaybackTickMode::Paused,
        }
    }
}

/// Which queue section a row index belongs to (mirrors the frb `QueueSectionDto`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum QueueSectionU {
    PlayNext,
    Source,
}

impl QueueSectionU {
    pub(crate) fn to_frb(self) -> crate::api::player::QueueSectionDto {
        match self {
            Self::PlayNext => crate::api::player::QueueSectionDto::PlayNext,
            Self::Source => crate::api::player::QueueSectionDto::Source,
        }
    }
}

/// Which part of the queue [`clear_queue`](super::engine::engine_clear_queue) empties.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum QueueScopeU {
    All,
    PlayNext,
    Source,
    /// Everything that has not played yet; the current track keeps playing.
    Upcoming,
}

impl QueueScopeU {
    pub(crate) fn to_frb(self) -> azurose_engine::protocol::types::QueueScope {
        use azurose_engine::protocol::types::QueueScope;
        match self {
            Self::All => QueueScope::All,
            Self::PlayNext => QueueScope::PlayNext,
            Self::Source => QueueScope::Source,
            Self::Upcoming => QueueScope::Upcoming,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_read_the_android_extra_keys_typed() {
        let mut settings = AppSettings::default();
        settings.extra.insert(
            KEY_USB_BIT_PERFECT.to_owned(),
            serde_json::Value::Bool(true),
        );
        settings.extra.insert(
            KEY_USB_DSD_MODE.to_owned(),
            serde_json::Value::String("DOP".to_owned()),
        );
        settings
            .extra
            .insert(KEY_USB_WARMUP_MS.to_owned(), serde_json::json!(99_999));
        settings.extra.insert(
            KEY_SAF_TREES.to_owned(),
            serde_json::json!(["content://tree/a", 7, "content://tree/b"]),
        );
        settings
            .extra
            .insert("FutureKey".to_owned(), serde_json::json!({"nested": true}));
        let u = SettingsU::from_settings(&settings);
        assert!(u.android_usb_bit_perfect);
        assert_eq!(u.android_usb_dsd_mode, "dop");
        assert_eq!(
            u.android_usb_warmup_ms, 2_000,
            "warmup clamps to the core maximum"
        );
        assert_eq!(
            u.android_saf_trees,
            ["content://tree/a", "content://tree/b"],
            "non-string tree entries are dropped, order kept"
        );
        assert!(u.android_use_media_store, "MediaStore defaults on");
        assert!(
            u.extra_json.contains("FutureKey"),
            "unknown keys round-trip as JSON"
        );
    }
}
