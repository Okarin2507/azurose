//! Output ids, requests and the status the backend reports back.

use super::{DIRECT_OUTPUT_PREFIX, USB_DIRECT_OUTPUT_ID, WASAPI_EXCLUSIVE_OUTPUT_PREFIX};

/// The selected output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputId {
    /// The system default sink (`auto`).
    SystemDefault,
    /// A shared sink name (`pipewire/…`, `pulse/…`, an OS device id).
    Named(String),
    /// A Direct ALSA `hw:` PCM, opened exclusively (desktop).
    DirectAlsa(String),
    /// A backend-declared direct device opened exclusively/bit-perfectly (Android `usb-direct`).
    /// The engine gates crossfade and DSP on [`Self::is_direct`] for either direct variant; only
    /// the backend that declared the id opens it (the desktop backend reports `Direct` ids it
    /// does not own as unsupported).
    Direct(String),
}

impl OutputId {
    /// Parses the `audio_device` setting the engine stores.
    pub fn from_setting(device: &str) -> Self {
        if device.is_empty() || device == "auto" {
            Self::SystemDefault
        } else if device.starts_with(DIRECT_OUTPUT_PREFIX) {
            Self::DirectAlsa(device.to_owned())
        } else if device == USB_DIRECT_OUTPUT_ID
            || device.starts_with(WASAPI_EXCLUSIVE_OUTPUT_PREFIX)
        {
            Self::Direct(device.to_owned())
        } else {
            Self::Named(device.to_owned())
        }
    }

    /// The `audio_device` setting string for this id (round-trips [`Self::from_setting`]).
    pub fn as_setting(&self) -> &str {
        match self {
            Self::SystemDefault => "auto",
            Self::Named(name) | Self::DirectAlsa(name) | Self::Direct(name) => name,
        }
    }

    pub fn is_direct(&self) -> bool {
        matches!(self, Self::DirectAlsa(_) | Self::Direct(_))
    }
}

/// How the backend should open the output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputMode {
    /// Through the system mixer (shared sink).
    Shared,
    /// Exclusive and bit-perfect; no DSP, no software volume.
    Direct,
}

/// An output switch requested by the engine.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputRequest {
    pub id: OutputId,
    pub mode: OutputMode,
    /// Keep the current playback alive across the switch (pause/unpause around it).
    pub live: bool,
    /// The engine believes a track is playing; used with `live`.
    pub playing: bool,
    /// The app volume (0..=1) to stage on the new output.
    pub volume: f64,
    pub muted: bool,
    /// Keep the system volume/media keys following the app volume while Direct: the backend
    /// exposes the PipeWire bridge sink (desktop mpv). Backend-specific; a backend without a
    /// system volume stage ignores it.
    pub follow_system_volume: bool,
}

/// One entry of the output menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputInfo {
    pub id: String,
    pub label: String,
    pub is_direct: bool,
}

/// One side of the audio path.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormatInfo {
    pub format: String,
    pub rate: i32,
    pub channels: i32,
}

/// The input and output formats of the active path.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioPathInfo {
    pub input: Option<AudioFormatInfo>,
    pub output: Option<AudioFormatInfo>,
}

/// Verdict on what reaches the sound card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BitPerfectKind {
    /// Nothing to judge yet.
    #[default]
    Unknown,
    Perfect,
    /// Lossy source decoded straight to the card: direct, but not bit-perfect.
    Direct,
    NotPerfect,
    /// A direct device is configured but the card is not held (shared playback).
    Inactive,
}

/// One coded reason the signal is not bit-perfect (GAP-E8).
///
/// The UI localizes these instead of parsing the English `text` the chip also carries, so the
/// variants are stable across releases. `Other` covers alteration steps a backend cannot yet
/// classify (its text still says what happened).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BitPerfectReason {
    /// A volume stage (software volume, mute, …) touched the samples.
    Volume,
    /// An equalizer / audio filter (`af`) is in the chain.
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

/// A bit-perfect verdict with the text the output chip shows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BitPerfectStatus {
    pub kind: BitPerfectKind,
    pub text: String,
    /// Coded reasons the signal is not bit-perfect (GAP-E8); empty for `Perfect`/`Unknown`.
    pub reasons: Vec<BitPerfectReason>,
}

impl BitPerfectStatus {
    pub fn new(kind: BitPerfectKind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
            reasons: Vec::new(),
        }
    }

    pub fn with_reasons(
        kind: BitPerfectKind,
        text: impl Into<String>,
        reasons: Vec<BitPerfectReason>,
    ) -> Self {
        Self {
            kind,
            text: text.into(),
            reasons,
        }
    }
}

/// The audio path and what still alters the samples (Direct mode introspection).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StreamInfo {
    pub audio_path: AudioPathInfo,
    /// `None` when nothing alters the samples; otherwise the reason (filter, volume, …).
    pub alteration: Option<String>,
    /// Coded form of `alteration` (GAP-E8) so hosts need not parse the English text.
    pub bit_perfect_reasons: Vec<BitPerfectReason>,
}

/// Everything the output chip needs, produced by the backend.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OutputStatus {
    /// The Direct card is held exclusively right now.
    pub direct_active: bool,
    pub bit_perfect: BitPerfectStatus,
    /// Explanation of how the volume reaches the DAC in the current mode.
    pub volume_hint: String,
    pub mixer_control: Option<String>,
    pub bridge_node_id: Option<u32>,
    pub audio_path: AudioPathInfo,
}

/// The result of a successful output switch.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputChange {
    pub status: OutputStatus,
    /// The app volume changed while restaging (leaving Direct may lower it).
    pub volume: Option<f64>,
    pub muted: Option<bool>,
}

/// Why an output switch failed. The engine turns these into notices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputError {
    /// The device id does not resolve to a card anymore.
    UnknownDevice,
    /// Direct output is only offered for USB DACs.
    NotDirectCapable,
    /// Another program holds the card.
    Busy { holders: Vec<String> },
    /// The device reservation was refused.
    InUse { holder: Option<String> },
    /// The backend cannot open Direct output at all (platform, build, missing library).
    Unsupported(&'static str),
    /// Any other backend-level failure.
    Backend(String),
}

impl std::fmt::Display for OutputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownDevice => f.write_str("device not found"),
            Self::NotDirectCapable => f.write_str("only USB DACs can be opened directly"),
            Self::Busy { holders } if holders.is_empty() => f.write_str("the card is busy"),
            Self::Busy { holders } => {
                write!(f, "the card is busy (in use by {})", holders.join(", "))
            }
            Self::InUse {
                holder: Some(holder),
            } => write!(f, "the card is in use by {holder}"),
            Self::InUse { holder: None } => f.write_str("the card is in use by another program"),
            Self::Unsupported(why) => write!(f, "not supported: {why}"),
            Self::Backend(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for OutputError {}

/// Whether the app volume could be applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeApply {
    Applied,
    /// A mixerless Direct card: the samples stay at 100% and the volume is not applied.
    Locked,
}
