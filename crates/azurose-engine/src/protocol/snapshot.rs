//! The engine state snapshot used by the attach protocol.
//!
//! A client subscribes to `Event`s, calls `Snapshot`, applies it and drops buffered events with
//! `seq <= snapshot.seq`. The snapshot is built by the coordinator actor itself, so `seq` is the
//! last event emitted before the snapshot and every field is the state that event described.
//!
//! The snapshot holds scalars and identities only: queue lists, library contents, collections,
//! stats, settings structs and recaps are fetched with the paged queries (WP3.5,
//! [`crate::protocol::query`]).
//!
//! It also carries the last platform/audio state the actor announced (devices, Direct status,
//! stream info, system colour scheme, tray availability, cover accent and power tier), so a host
//! that attaches late does not have to wait for the next occurrence of a sporadic event.

use azurose_core::CoverPalette;

use super::types::{
    BitPerfectKind, BitPerfectReason, DeviceOption, DirectStatus, PlaybackTickMode, PowerProfile,
    QueueRef, RenderTier, RepeatMode, SourceDescriptor, StreamInfo, TrackRef, YtmAuthUiState,
    YtmVideoState,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    /// Sequence number of the last event folded into this snapshot.
    pub seq: u64,
    pub playback: PlaybackSnapshot,
    pub queue: QueueSnapshot,
    pub audio: AudioSnapshot,
    pub library: LibraryMeta,
    /// Incremented with every `Settings::Saved` event.
    pub settings_generation: u64,
    /// Incremented with every `Collections::Updated` event; fetch the data with the
    /// [`collections`](crate::Engine::collections) query.
    pub collections_generation: u64,
    /// Incremented with every `Collections::StatsUpdated` event; fetch the data with the
    /// [`stats`](crate::Engine::stats) query.
    pub stats_generation: u64,
    pub tick_mode: PlaybackTickMode,
    /// The last `Audio::DevicesUpdated` list (empty until the backend reports one).
    pub devices: Vec<DeviceOption>,
    /// The output chip data of the current audio path. Always computable from the settings and
    /// the backend's last `OutputStatus`, so a late attach sees it before the next status event.
    pub direct_status: DirectStatus,
    /// The last `Audio::StreamInfoUpdated` (YouTube Music streams; `None` when nothing played).
    pub stream_info: Option<StreamInfo>,
    /// The last `Platform::SystemColorScheme` (`true` = the desktop prefers dark).
    pub system_dark: Option<bool>,
    /// The last `Platform::TrayAvailable`; `None` until the platform reports one.
    pub tray_available: Option<bool>,
    /// The last `Transport::AccentPaletteChanged`, so a fresh UI can build its seed.
    pub accent: Option<AccentSnapshot>,
    /// The last `Platform::PowerTierChanged`, once a tier was announced.
    pub power: Option<PowerTierSnapshot>,
    /// Whether this build includes YouTube Music support.
    pub ytm_compiled: bool,
    /// The current YouTube Music sign-in state.
    pub ytm_auth: YtmAuthUiState,
    /// A cookie import is running.
    pub ytm_auth_importing: bool,
    /// The track key (`ytm:<video_id>`) currently resolving a stream, if any.
    pub ytm_resolving: Option<String>,
    /// The current music-video state of the playing YouTube Music track.
    pub ytm_video: YtmVideoState,
}

/// The last cover palette the engine announced.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AccentSnapshot {
    /// `None` when the cover has no usable palette (or accent-from-cover is off).
    pub palette: Option<CoverPalette>,
    /// The queue entry the palette belongs to, so a late attach can drop a stale result.
    pub track_id: Option<String>,
}

/// The last announced power tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerTierSnapshot {
    pub profile: PowerProfile,
    pub tier: RenderTier,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlaybackSnapshot {
    /// Identity of the current track.
    pub current: Option<TrackRef>,
    /// Where that track sits in the queue; `None` when nothing is current.
    pub origin: Option<QueueRef>,
    pub playing: bool,
    pub position_s: f64,
    pub duration_s: f64,
    pub buffering: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct QueueSnapshot {
    pub revision: u64,
    pub play_next_len: u32,
    /// How many user "Play next" items have played.
    pub play_next_pos: u32,
    pub source: SourceSummary,
    /// First upcoming source index ("Next from …" listing start): the user
    /// section's boundary while a user track plays, `source.cursor + 1` while
    /// a source track plays, and 0 while nothing plays; clamped to
    /// `source.len` (WP5.4 review).
    pub upcoming_source_start: u32,
    pub shuffle: bool,
    /// Applies to the source section only (Repeat One loops the current track of either section).
    pub repeat: RepeatMode,
    /// The current track's position, same as `PlaybackSnapshot::origin`.
    pub current: Option<QueueRef>,
    pub can_next: bool,
    pub can_previous: bool,
}

/// The playback source: kind/title/key, its play-order length and its cursor.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SourceSummary {
    pub descriptor: SourceDescriptor,
    pub len: u32,
    pub cursor: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct AudioSnapshot {
    pub volume: f64,
    pub muted: bool,
    pub output_id: Option<String>,
    pub output_label: Option<String>,
    /// The direct (bit-perfect) path is active.
    pub is_direct: bool,
    pub bit_perfect_kind: BitPerfectKind,
    /// Coded not-bit-perfect reasons (GAP-E8) for the current stream.
    pub bit_perfect_reasons: Vec<BitPerfectReason>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryMeta {
    pub generation: u64,
    pub album_count: u32,
    pub track_count: u32,
    /// Configured library folders (`settings.library_folders`, non-empty entries).
    ///
    /// Zero means no library source exists yet (a fresh install); a UI uses it
    /// with `track_count` for first-run detection, so an upgraded install with
    /// folders but an empty library is never mistaken for a first run.
    pub library_folder_count: u32,
    pub restored_from_backup: bool,
}
