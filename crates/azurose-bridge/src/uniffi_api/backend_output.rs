//! Output, status and backend-event payloads for the foreign backend (WP6.2), split from
//! `backend_types` (which owns caps/media/DSP) to keep both files inside the size rule.

use azurose_core::backend::{
    AudioFormatInfo, AudioPathInfo, BitPerfectKind, BitPerfectReason, BitPerfectStatus,
    CrossfadeSwap, FadeStep, OutputChange, OutputError, OutputId, OutputInfo, OutputMode,
    OutputRequest, OutputStatus, StreamInfo, VolumeApply,
};

/// An output switch requested by the engine. `id` is the settings string for the output
/// (`"auto"`, a shared-sink name, or a device id) and `mode` is `"shared"` or `"direct"`.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct OutputRequestU {
    pub id: String,
    pub mode: String,
    pub live: bool,
    pub playing: bool,
    pub volume: f64,
    pub muted: bool,
    pub follow_system_volume: bool,
}

impl From<&OutputRequest> for OutputRequestU {
    fn from(request: &OutputRequest) -> Self {
        Self {
            id: request.id.as_setting().to_owned(),
            mode: match request.mode {
                OutputMode::Shared => "shared".to_owned(),
                OutputMode::Direct => "direct".to_owned(),
            },
            live: request.live,
            playing: request.playing,
            volume: request.volume,
            muted: request.muted,
            follow_system_volume: request.follow_system_volume,
        }
    }
}

impl From<OutputRequestU> for OutputRequest {
    fn from(u: OutputRequestU) -> Self {
        Self {
            id: OutputId::from_setting(&u.id),
            mode: if u.mode == "direct" {
                OutputMode::Direct
            } else {
                OutputMode::Shared
            },
            live: u.live,
            playing: u.playing,
            volume: u.volume,
            muted: u.muted,
            follow_system_volume: u.follow_system_volume,
        }
    }
}

/// One entry of the output menu. `id` is the settings string (round-trips through
/// [`OutputRequestU::id`]).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct OutputInfoU {
    pub id: String,
    pub label: String,
    pub is_direct: bool,
}

impl From<OutputInfo> for OutputInfoU {
    fn from(info: OutputInfo) -> Self {
        // The core `OutputInfo::id` is already the settings string for the output.
        Self {
            id: info.id,
            label: info.label,
            is_direct: info.is_direct,
        }
    }
}

impl From<OutputInfoU> for OutputInfo {
    fn from(u: OutputInfoU) -> Self {
        Self {
            id: u.id,
            label: u.label,
            is_direct: u.is_direct,
        }
    }
}

/// Whether the app volume could be applied (`Locked` = mixerless Direct: samples stay 100%).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum VolumeApplyU {
    Applied,
    Locked,
}

impl From<VolumeApply> for VolumeApplyU {
    fn from(value: VolumeApply) -> Self {
        match value {
            VolumeApply::Applied => Self::Applied,
            VolumeApply::Locked => Self::Locked,
        }
    }
}

impl From<VolumeApplyU> for VolumeApply {
    fn from(u: VolumeApplyU) -> Self {
        match u {
            VolumeApplyU::Applied => VolumeApply::Applied,
            VolumeApplyU::Locked => VolumeApply::Locked,
        }
    }
}

/// A crossfade step's progress (engine-driven fades only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FadeStepU {
    Inactive,
    InProgress,
    Completed,
}

impl From<FadeStep> for FadeStepU {
    fn from(value: FadeStep) -> Self {
        match value {
            FadeStep::Inactive => Self::Inactive,
            FadeStep::InProgress => Self::InProgress,
            FadeStep::Completed => Self::Completed,
        }
    }
}

impl From<FadeStepU> for FadeStep {
    fn from(u: FadeStepU) -> Self {
        match u {
            FadeStepU::Inactive => FadeStep::Inactive,
            FadeStepU::InProgress => FadeStep::InProgress,
            FadeStepU::Completed => FadeStep::Completed,
        }
    }
}

/// Verdict on what reaches the sound card (`Unknown` before anything played).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BitPerfectKindU {
    Unknown,
    Perfect,
    Direct,
    NotPerfect,
    Inactive,
}

impl From<BitPerfectKind> for BitPerfectKindU {
    fn from(value: BitPerfectKind) -> Self {
        match value {
            BitPerfectKind::Unknown => Self::Unknown,
            BitPerfectKind::Perfect => Self::Perfect,
            BitPerfectKind::Direct => Self::Direct,
            BitPerfectKind::NotPerfect => Self::NotPerfect,
            BitPerfectKind::Inactive => Self::Inactive,
        }
    }
}

impl From<BitPerfectKindU> for BitPerfectKind {
    fn from(u: BitPerfectKindU) -> Self {
        match u {
            BitPerfectKindU::Unknown => BitPerfectKind::Unknown,
            BitPerfectKindU::Perfect => BitPerfectKind::Perfect,
            BitPerfectKindU::Direct => BitPerfectKind::Direct,
            BitPerfectKindU::NotPerfect => BitPerfectKind::NotPerfect,
            BitPerfectKindU::Inactive => BitPerfectKind::Inactive,
        }
    }
}

/// One coded reason the signal is not bit-perfect (GAP-E8), mirroring
/// `azurose_core::backend::BitPerfectReason` so the hosts never parse the English text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BitPerfectReasonU {
    /// A volume stage (software volume, mute, …) touched the samples.
    Volume,
    /// An equalizer / audio filter is in the chain.
    Equalizer,
    /// ReplayGain is applied.
    ReplayGain,
    /// The sample rate was converted (including a playback-speed change).
    Resampling,
    /// Channels were mixed or remapped.
    ChannelMixing,
    /// The source bit depth was reduced to fit the output format.
    BitDepthReduction,
    /// The source is lossy, so decoding alone means it cannot be bit-perfect.
    LossyCodec,
    /// Playback goes through a shared (system-mixed) output.
    SharedOutput,
    /// The direct hardware path is unavailable (not held, not opened).
    HardwareUnavailable,
    /// Anything else; the accompanying text carries the detail.
    Other,
}

impl From<BitPerfectReason> for BitPerfectReasonU {
    fn from(reason: BitPerfectReason) -> Self {
        match reason {
            BitPerfectReason::Volume => Self::Volume,
            BitPerfectReason::Equalizer => Self::Equalizer,
            BitPerfectReason::ReplayGain => Self::ReplayGain,
            BitPerfectReason::Resampling => Self::Resampling,
            BitPerfectReason::ChannelMixing => Self::ChannelMixing,
            BitPerfectReason::BitDepthReduction => Self::BitDepthReduction,
            BitPerfectReason::LossyCodec => Self::LossyCodec,
            BitPerfectReason::SharedOutput => Self::SharedOutput,
            BitPerfectReason::HardwareUnavailable => Self::HardwareUnavailable,
            BitPerfectReason::Other => Self::Other,
        }
    }
}

impl From<BitPerfectReasonU> for BitPerfectReason {
    fn from(u: BitPerfectReasonU) -> Self {
        match u {
            BitPerfectReasonU::Volume => Self::Volume,
            BitPerfectReasonU::Equalizer => Self::Equalizer,
            BitPerfectReasonU::ReplayGain => Self::ReplayGain,
            BitPerfectReasonU::Resampling => Self::Resampling,
            BitPerfectReasonU::ChannelMixing => Self::ChannelMixing,
            BitPerfectReasonU::BitDepthReduction => Self::BitDepthReduction,
            BitPerfectReasonU::LossyCodec => Self::LossyCodec,
            BitPerfectReasonU::SharedOutput => Self::SharedOutput,
            BitPerfectReasonU::HardwareUnavailable => Self::HardwareUnavailable,
            BitPerfectReasonU::Other => Self::Other,
        }
    }
}

/// One side of the audio path (empty format/0 rate when nothing is known).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AudioFormatInfoU {
    pub format: String,
    pub rate: i32,
    pub channels: i32,
}

impl From<AudioFormatInfo> for AudioFormatInfoU {
    fn from(f: AudioFormatInfo) -> Self {
        Self {
            format: f.format,
            rate: f.rate,
            channels: f.channels,
        }
    }
}

impl From<AudioFormatInfoU> for AudioFormatInfo {
    fn from(u: AudioFormatInfoU) -> Self {
        Self {
            format: u.format,
            rate: u.rate,
            channels: u.channels,
        }
    }
}

/// The audio path and what still alters the samples. `alteration` is `None` when nothing
/// alters them, else the reason (filter, volume, …) the output chip shows.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct StreamInfoU {
    pub input: Option<AudioFormatInfoU>,
    pub output: Option<AudioFormatInfoU>,
    pub alteration: Option<String>,
    /// Coded form of `alteration` (GAP-E8) so hosts need not parse the English text.
    pub bit_perfect_reasons: Vec<BitPerfectReasonU>,
}

impl From<StreamInfo> for StreamInfoU {
    fn from(info: StreamInfo) -> Self {
        Self {
            input: info.audio_path.input.map(AudioFormatInfoU::from),
            output: info.audio_path.output.map(AudioFormatInfoU::from),
            alteration: info.alteration,
            bit_perfect_reasons: info
                .bit_perfect_reasons
                .into_iter()
                .map(BitPerfectReasonU::from)
                .collect(),
        }
    }
}

impl From<StreamInfoU> for StreamInfo {
    fn from(u: StreamInfoU) -> Self {
        Self {
            audio_path: AudioPathInfo {
                input: u.input.map(AudioFormatInfo::from),
                output: u.output.map(AudioFormatInfo::from),
            },
            alteration: u.alteration,
            bit_perfect_reasons: u
                .bit_perfect_reasons
                .into_iter()
                .map(BitPerfectReason::from)
                .collect(),
        }
    }
}

/// Everything the output chip needs, produced by the backend.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct OutputStatusU {
    pub direct_active: bool,
    pub bit_perfect_kind: BitPerfectKindU,
    pub bit_perfect_text: String,
    /// Coded reasons the signal is not bit-perfect (GAP-E8); empty for `Perfect`/`Unknown`.
    pub bit_perfect_reasons: Vec<BitPerfectReasonU>,
    pub volume_hint: String,
    pub mixer_control: Option<String>,
    pub bridge_node_id: Option<u32>,
    pub input: Option<AudioFormatInfoU>,
    pub output: Option<AudioFormatInfoU>,
}

impl From<OutputStatus> for OutputStatusU {
    fn from(status: OutputStatus) -> Self {
        Self {
            direct_active: status.direct_active,
            bit_perfect_kind: status.bit_perfect.kind.into(),
            bit_perfect_text: status.bit_perfect.text,
            bit_perfect_reasons: status
                .bit_perfect
                .reasons
                .into_iter()
                .map(BitPerfectReasonU::from)
                .collect(),
            volume_hint: status.volume_hint,
            mixer_control: status.mixer_control,
            bridge_node_id: status.bridge_node_id,
            input: status.audio_path.input.map(AudioFormatInfoU::from),
            output: status.audio_path.output.map(AudioFormatInfoU::from),
        }
    }
}

impl From<OutputStatusU> for OutputStatus {
    fn from(u: OutputStatusU) -> Self {
        Self {
            direct_active: u.direct_active,
            bit_perfect: BitPerfectStatus {
                kind: u.bit_perfect_kind.into(),
                text: u.bit_perfect_text,
                reasons: u
                    .bit_perfect_reasons
                    .into_iter()
                    .map(BitPerfectReason::from)
                    .collect(),
            },
            volume_hint: u.volume_hint,
            mixer_control: u.mixer_control,
            bridge_node_id: u.bridge_node_id,
            audio_path: AudioPathInfo {
                input: u.input.map(AudioFormatInfo::from),
                output: u.output.map(AudioFormatInfo::from),
            },
        }
    }
}

/// The result of a successful output switch.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct OutputChangeU {
    pub status: OutputStatusU,
    /// The app volume changed while restaging (leaving Direct may lower it).
    pub volume: Option<f64>,
    pub muted: Option<bool>,
}

impl From<OutputChange> for OutputChangeU {
    fn from(change: OutputChange) -> Self {
        Self {
            status: change.status.into(),
            volume: change.volume,
            muted: change.muted,
        }
    }
}

impl From<OutputChangeU> for OutputChange {
    fn from(u: OutputChangeU) -> Self {
        Self {
            status: u.status.into(),
            volume: u.volume,
            muted: u.muted,
        }
    }
}

/// Why an output switch (or card-free wait) failed, as the foreign backend reports it.
///
/// The engine turns `Busy`'s holders into the "card busy: in use by X" notice, so the list
/// crosses structured, not baked into the message.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum OutputErrorU {
    /// The device id does not resolve to a card anymore.
    #[error("device not found")]
    UnknownDevice,
    /// Direct output is only offered for USB DACs.
    #[error("only USB DACs can be opened directly")]
    NotDirectCapable,
    /// Another program holds the card/device.
    #[error("the card is busy (in use by {})", holders.join(", "))]
    Busy { holders: Vec<String> },
    /// The device reservation was refused by `holder` (when it named one). The holder name
    /// crosses in the field; the display text stays generic.
    #[error("the card is in use by another program")]
    InUse { holder: Option<String> },
    /// The backend cannot open Direct output at all (platform, build, missing library).
    #[error("not supported: {0}")]
    Unsupported(String),
    /// Any other backend-level failure.
    #[error("{0}")]
    Backend(String),
}

impl From<OutputError> for OutputErrorU {
    fn from(err: OutputError) -> Self {
        match err {
            OutputError::UnknownDevice => Self::UnknownDevice,
            OutputError::NotDirectCapable => Self::NotDirectCapable,
            OutputError::Busy { holders } => Self::Busy { holders },
            OutputError::InUse { holder } => Self::InUse { holder },
            OutputError::Unsupported(why) => Self::Unsupported(why.to_owned()),
            OutputError::Backend(msg) => Self::Backend(msg),
        }
    }
}

impl From<OutputErrorU> for OutputError {
    fn from(u: OutputErrorU) -> Self {
        match u {
            OutputErrorU::UnknownDevice => Self::UnknownDevice,
            OutputErrorU::NotDirectCapable => Self::NotDirectCapable,
            OutputErrorU::Busy { holders } => Self::Busy { holders },
            OutputErrorU::InUse { holder } => Self::InUse { holder },
            OutputErrorU::Unsupported(why) => {
                // `OutputError::Unsupported` carries a `&'static str`; the foreign message is
                // dynamic, so it rides the generic backend arm instead (same notice text).
                Self::Backend(format!("not supported: {why}"))
            }
            OutputErrorU::Backend(msg) => Self::Backend(msg),
        }
    }
}

/// What the promoted spare stream reports when an engine-driven fade reaches 1.0.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CrossfadeSwapU {
    pub key: String,
    pub position_s: Option<f64>,
    pub duration_s: Option<f64>,
    pub stream: StreamInfoU,
}

impl From<CrossfadeSwap> for CrossfadeSwapU {
    fn from(swap: CrossfadeSwap) -> Self {
        Self {
            key: swap.key,
            position_s: swap.position_s,
            duration_s: swap.duration_s,
            stream: swap.stream.into(),
        }
    }
}

impl From<CrossfadeSwapU> for CrossfadeSwap {
    fn from(u: CrossfadeSwapU) -> Self {
        Self {
            key: u.key,
            position_s: u.position_s,
            duration_s: u.duration_s,
            stream: u.stream.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_request_uses_the_settings_string() {
        let request = OutputRequest {
            id: OutputId::from_setting("alsa/hw:CARD=DAC,DEV=0"),
            mode: OutputMode::Direct,
            live: true,
            playing: true,
            volume: 0.8,
            muted: false,
            follow_system_volume: true,
        };
        let u = OutputRequestU::from(&request);
        assert_eq!(u.id, "alsa/hw:CARD=DAC,DEV=0");
        assert_eq!(u.mode, "direct");
        assert_eq!(OutputRequest::from(u), request);
    }

    #[test]
    fn bit_perfect_reasons_round_trip_through_status_and_stream_info() {
        let reasons = vec![
            BitPerfectReason::Volume,
            BitPerfectReason::Equalizer,
            BitPerfectReason::ReplayGain,
            BitPerfectReason::Resampling,
            BitPerfectReason::ChannelMixing,
            BitPerfectReason::BitDepthReduction,
            BitPerfectReason::LossyCodec,
            BitPerfectReason::SharedOutput,
            BitPerfectReason::HardwareUnavailable,
            BitPerfectReason::Other,
        ];
        let status = OutputStatus {
            direct_active: true,
            bit_perfect: BitPerfectStatus::with_reasons(
                BitPerfectKind::Direct,
                "USB DAC (direct)",
                reasons.clone(),
            ),
            volume_hint: "Samples stay at 100%".to_owned(),
            mixer_control: None,
            bridge_node_id: None,
            audio_path: AudioPathInfo::default(),
        };
        let status_u = OutputStatusU::from(status.clone());
        assert_eq!(
            status_u.bit_perfect_reasons,
            reasons
                .iter()
                .copied()
                .map(BitPerfectReasonU::from)
                .collect::<Vec<_>>()
        );
        assert_eq!(OutputStatus::from(status_u), status);

        let stream = StreamInfo {
            audio_path: AudioPathInfo::default(),
            alteration: Some("ReplayGain".to_owned()),
            bit_perfect_reasons: vec![BitPerfectReason::ReplayGain],
        };
        let stream_u = StreamInfoU::from(stream.clone());
        assert_eq!(
            stream_u.bit_perfect_reasons,
            vec![BitPerfectReasonU::ReplayGain]
        );
        assert_eq!(StreamInfo::from(stream_u), stream);
    }
}
