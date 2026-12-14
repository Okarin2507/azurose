//! Audio output, device and stream events.

use flutter_rust_bridge::frb;

use azurose_engine::protocol::event::audio as audio_events;

use crate::api::engine::{BitPerfectKind, BitPerfectReason};

pub use azurose_engine::protocol::types::{
    AudioFormat, AudioPath, DeviceOption, DirectStatus, StreamInfo,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AudioEventKind {
    #[default]
    VolumeChanged,
    DevicesUpdated,
    DirectStatus,
    StreamInfo,
    ReplayGainStatus,
    /// The selected output device disappeared mid-playback (GAP-E9).
    OutputDeviceLost,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioEvent {
    pub kind: AudioEventKind,
    pub volume: Option<VolumeDto>,
    pub devices: Option<Vec<DeviceOption>>,
    pub direct_status: Option<DirectStatus>,
    pub stream_info: Option<StreamInfo>,
    pub replay_gain_available: Option<bool>,
    /// `OutputDeviceLost`: the device that vanished.
    pub output_device_lost: Option<OutputDeviceLostDto>,
}

/// The selected output device that disappeared mid-playback (GAP-E9, UX_SPEC §8.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputDeviceLostDto {
    pub device_id: String,
    pub device_name: String,
}

impl AudioEvent {
    fn new(kind: AudioEventKind) -> Self {
        Self {
            kind,
            ..Self::default()
        }
    }
}

impl From<audio_events::Event> for AudioEvent {
    fn from(event: audio_events::Event) -> Self {
        use audio_events::Event as E;
        match event {
            E::VolumeChanged { volume, muted } => Self {
                volume: Some(VolumeDto { volume, muted }),
                ..Self::new(AudioEventKind::VolumeChanged)
            },
            E::DevicesUpdated(devices) => Self {
                devices: Some(devices),
                ..Self::new(AudioEventKind::DevicesUpdated)
            },
            E::DirectStatus(status) => Self {
                direct_status: Some(status),
                ..Self::new(AudioEventKind::DirectStatus)
            },
            E::StreamInfoUpdated(info) => Self {
                stream_info: Some(info),
                ..Self::new(AudioEventKind::StreamInfo)
            },
            E::ReplayGainStatus { available } => Self {
                replay_gain_available: Some(available),
                ..Self::new(AudioEventKind::ReplayGainStatus)
            },
            E::OutputDeviceLost {
                device_id,
                device_name,
            } => Self {
                output_device_lost: Some(OutputDeviceLostDto {
                    device_id,
                    device_name,
                }),
                ..Self::new(AudioEventKind::OutputDeviceLost)
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VolumeDto {
    pub volume: f64,
    pub muted: bool,
}

#[frb(mirror(DeviceOption))]
pub struct _DeviceOption {
    pub id: String,
    pub label: String,
    pub is_direct: bool,
}

#[frb(mirror(StreamInfo))]
pub struct _StreamInfo {
    pub key: String,
    pub codec: String,
    pub bitrate_kbps: i32,
    pub sample_rate: i32,
    pub bit_perfect_reasons: Vec<BitPerfectReason>,
}

#[frb(mirror(AudioFormat))]
pub struct _AudioFormat {
    pub format: String,
    pub rate: i32,
    pub channels: i32,
}

#[frb(mirror(AudioPath))]
pub struct _AudioPath {
    pub input: Option<AudioFormat>,
    pub output: Option<AudioFormat>,
}

#[frb(mirror(DirectStatus))]
pub struct _DirectStatus {
    pub audio_device: String,
    pub bit_perfect_status: String,
    pub bit_perfect_kind: BitPerfectKind,
    pub bit_perfect_reasons: Vec<BitPerfectReason>,
    pub direct_active: bool,
    pub direct_volume_hint: String,
    pub audio_path: AudioPath,
    pub pw_bridge_node_id: Option<u32>,
    pub direct_mixer_control: Option<String>,
}
