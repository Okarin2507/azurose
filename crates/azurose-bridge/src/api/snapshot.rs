//! The attach snapshot DTOs: what a fresh UI applies before it folds in sequenced events.
//!
//! Split out of `engine.rs` (§3.8 file size); [`crate::api::engine::snapshot`] and the attach
//! stream's first item both carry a [`SnapshotDto`].

use azurose_engine::protocol::snapshot::{
    AudioSnapshot, LibraryMeta, PlaybackSnapshot, QueueSnapshot, Snapshot,
};

use crate::api::engine::{
    BitPerfectKind, BitPerfectReason, DeviceOption, DirectStatus, PlaybackTickMode, RepeatMode,
    SourceSummary, TrackRef,
};
use crate::api::event::{AccentDto, PaletteDto, PowerTierDto, StreamInfo, YtmVideoState};
use crate::api::player::QueueRefDto;

/// The attach state: everything a fresh UI needs, with `seq`.
///
/// `seq` is the last event the snapshot folded in; events delivered after it have a higher one.
/// The snapshot also carries the last platform/audio values the engine announced (devices, Direct
/// status, stream info, colour scheme, tray, cover palette, power tier), so a late attach starts
/// with a complete UI instead of waiting for sporadic events.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotDto {
    pub seq: u64,
    pub playback: PlaybackStateDto,
    pub queue: QueueStateDto,
    pub audio: AudioStateDto,
    /// Library counts and generation.
    pub library_meta: LibraryMetaDto,
    /// Incremented with every `Settings::Saved`; refetch settings when it changes.
    pub settings_generation: u64,
    /// Incremented with every `Collections::Updated`; refetch with `collections`.
    pub collections_generation: u64,
    /// Incremented with every `Collections::StatsUpdated`; refetch with `stats`.
    pub stats_generation: u64,
    pub tick_mode: PlaybackTickMode,
    /// The last output device list (empty until the backend reports one).
    pub devices: Vec<DeviceOption>,
    /// The output chip data of the current audio path.
    pub direct_status: DirectStatus,
    /// The last YouTube Music stream info, when one was announced.
    pub stream_info: Option<StreamInfo>,
    /// The desktop colour-scheme preference: `true` = dark. `None` before the platform reports.
    pub system_dark: Option<bool>,
    /// Tray availability; `None` before the platform reports.
    pub tray_available: Option<bool>,
    /// The last cover palette (and the queue entry it belongs to).
    pub accent: Option<AccentDto>,
    /// The announced power tier; `None` until the platform reports one.
    pub power: Option<PowerTierDto>,
    /// Whether this build includes YouTube Music support.
    pub ytm_compiled: bool,
    /// The current YouTube Music sign-in state.
    pub ytm_auth: YtmAuthStateDto,
    /// The track key (`ytm:<video_id>`) currently resolving a stream, if any.
    pub ytm_resolving: Option<String>,
    /// The current music-video state of the playing YouTube Music track.
    pub ytm_video: YtmVideoState,
}

/// The YouTube Music authentication state a fresh UI starts from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtmAuthStateDto {
    pub signed_in: bool,
    pub account_name: Option<String>,
    pub needs_reauth: Option<String>,
    pub auth_importing: bool,
    pub auth_epoch: u64,
}

impl SnapshotDto {
    pub(crate) fn from_engine(snapshot: &Snapshot) -> Self {
        Self {
            seq: snapshot.seq,
            playback: PlaybackStateDto::from_engine(snapshot.playback.clone()),
            queue: QueueStateDto::from_engine(snapshot.queue.clone()),
            audio: AudioStateDto::from_engine(snapshot.audio.clone()),
            library_meta: LibraryMetaDto::from_engine(snapshot.library.clone()),
            settings_generation: snapshot.settings_generation,
            collections_generation: snapshot.collections_generation,
            stats_generation: snapshot.stats_generation,
            tick_mode: snapshot.tick_mode,
            devices: snapshot.devices.clone(),
            direct_status: snapshot.direct_status.clone(),
            stream_info: snapshot.stream_info.clone(),
            system_dark: snapshot.system_dark,
            tray_available: snapshot.tray_available,
            accent: snapshot.accent.as_ref().map(|accent| AccentDto {
                palette: accent.palette.map(PaletteDto::from),
                track_id: accent.track_id.clone(),
            }),
            power: snapshot.power.map(|power| PowerTierDto {
                profile: power.profile,
                tier: power.tier,
            }),
            ytm_compiled: snapshot.ytm_compiled,
            ytm_auth: YtmAuthStateDto {
                signed_in: snapshot.ytm_auth.signed_in,
                account_name: snapshot.ytm_auth.account_name.clone(),
                needs_reauth: snapshot.ytm_auth.needs_reauth.clone(),
                auth_importing: snapshot.ytm_auth_importing,
                auth_epoch: snapshot.ytm_auth.auth_epoch,
            },
            ytm_resolving: snapshot.ytm_resolving.clone(),
            ytm_video: snapshot.ytm_video.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackStateDto {
    pub current: Option<TrackRef>,
    pub origin: Option<QueueRefDto>,
    pub playing: bool,
    pub position_s: f64,
    pub duration_s: f64,
    pub buffering: bool,
}

impl PlaybackStateDto {
    fn from_engine(state: PlaybackSnapshot) -> Self {
        Self {
            current: state.current,
            origin: state.origin.map(QueueRefDto::from_engine),
            playing: state.playing,
            position_s: state.position_s,
            duration_s: state.duration_s,
            buffering: state.buffering,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QueueStateDto {
    pub revision: u64,
    pub play_next_len: u32,
    pub play_next_pos: u32,
    pub source: SourceSummary,
    /// First upcoming source index (see engine `QueueSnapshot`).
    pub upcoming_source_start: u32,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub current: Option<QueueRefDto>,
    pub can_next: bool,
    pub can_previous: bool,
}

impl QueueStateDto {
    fn from_engine(state: QueueSnapshot) -> Self {
        Self {
            revision: state.revision,
            play_next_len: state.play_next_len,
            play_next_pos: state.play_next_pos,
            source: state.source,
            upcoming_source_start: state.upcoming_source_start,
            shuffle: state.shuffle,
            repeat: state.repeat,
            current: state.current.map(QueueRefDto::from_engine),
            can_next: state.can_next,
            can_previous: state.can_previous,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioStateDto {
    pub volume: f64,
    pub muted: bool,
    pub output_id: Option<String>,
    pub output_label: Option<String>,
    pub is_direct: bool,
    pub bit_perfect_kind: BitPerfectKind,
    /// Coded not-bit-perfect reasons (GAP-E8) for the current stream.
    pub bit_perfect_reasons: Vec<BitPerfectReason>,
}

impl AudioStateDto {
    fn from_engine(state: AudioSnapshot) -> Self {
        Self {
            volume: state.volume,
            muted: state.muted,
            output_id: state.output_id,
            output_label: state.output_label,
            is_direct: state.is_direct,
            bit_perfect_kind: state.bit_perfect_kind,
            bit_perfect_reasons: state.bit_perfect_reasons,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryMetaDto {
    pub generation: u64,
    pub album_count: u32,
    pub track_count: u32,
    /// Configured library folders; zero means no library source (first run).
    pub library_folder_count: u32,
    pub restored_from_backup: bool,
}

impl LibraryMetaDto {
    fn from_engine(meta: LibraryMeta) -> Self {
        Self {
            generation: meta.generation,
            album_count: meta.album_count,
            track_count: meta.track_count,
            library_folder_count: meta.library_folder_count,
            restored_from_backup: meta.restored_from_backup,
        }
    }
}
