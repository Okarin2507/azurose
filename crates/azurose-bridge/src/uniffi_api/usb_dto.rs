//! UniFFI DTOs and errors for the userspace UAC1/UAC2 USB audio driver (`azurose-usb`),
//! split from the legacy Android `usb_audio.rs` (WP6.1 classification: uniffi, WP6.2 port).
//! Android-only: the `azurose-usb` dependency is gated to `target_os = "android"` in
//! `crates/azurose-bridge`, and this module (with `usb.rs`) compiles only there.

use azurose_usb::descriptors::UacVersion;
use azurose_usb::format::{DsdTransport, InputPcmFormat};
use azurose_usb::timing::UsbSpeed;
use azurose_usb::{
    ActiveStreamInfo, HardwareVolumeState, StreamHealth, UsbAudioError, UsbDeviceCapabilities,
    inspect_interfaces_with_config,
};

#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum UsbDriverError {
    #[error("{0}")]
    Failed(String),
    #[error("{0}")]
    UnsupportedRate(String),
    #[error("{0}")]
    Disconnected(String),
}

/// Name of the error Kotlin sees from the USB driver.
pub type UsbAudioFfiError = UsbDriverError;

impl From<UsbAudioError> for UsbDriverError {
    fn from(e: UsbAudioError) -> Self {
        match e {
            UsbAudioError::UnsupportedSampleRate { .. }
            | UsbAudioError::SampleRateRejected { .. }
            | UsbAudioError::UnsupportedDsd { .. } => Self::UnsupportedRate(e.to_string()),
            UsbAudioError::Disconnected => Self::Disconnected(e.to_string()),
            other => Self::Failed(other.to_string()),
        }
    }
}

/// PCM sample layout delivered from Media3 / ExoPlayer into the USB driver.
#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum UsbPcmEncoding {
    Pcm16Le,
    Pcm24Le,
    Pcm24Be,
    Pcm32Le,
    Pcm32Be,
    PcmFloat32Le,
}

impl From<UsbPcmEncoding> for InputPcmFormat {
    fn from(e: UsbPcmEncoding) -> Self {
        match e {
            UsbPcmEncoding::Pcm16Le => Self::Pcm16Le,
            UsbPcmEncoding::Pcm24Le => Self::Pcm24Le,
            UsbPcmEncoding::Pcm24Be => Self::Pcm24Be,
            UsbPcmEncoding::Pcm32Le => Self::Pcm32Le,
            UsbPcmEncoding::Pcm32Be => Self::Pcm32Be,
            UsbPcmEncoding::PcmFloat32Le => Self::PcmFloat32Le,
        }
    }
}

/// How DSD reaches the DAC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum UsbDsdTransport {
    /// Native DSD on a UAC2 `RAW_DATA` alternate setting.
    Native,
    /// DSD over PCM (DoP v1.1) on a 24/32-bit PCM alternate setting.
    Dop,
}

impl From<UsbDsdTransport> for DsdTransport {
    fn from(t: UsbDsdTransport) -> Self {
        match t {
            UsbDsdTransport::Native => Self::Native,
            UsbDsdTransport::Dop => Self::Dop,
        }
    }
}

impl From<DsdTransport> for UsbDsdTransport {
    fn from(t: DsdTransport) -> Self {
        match t {
            DsdTransport::Native => Self::Native,
            DsdTransport::Dop => Self::Dop,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct UsbHardwareVolumeDto {
    pub user_db: f32,
    pub replay_gain_db: f32,
    pub current_db: f32,
    pub normalized: f32,
}

impl From<HardwareVolumeState> for UsbHardwareVolumeDto {
    fn from(v: HardwareVolumeState) -> Self {
        Self {
            user_db: v.user_db,
            replay_gain_db: v.replay_gain_db,
            current_db: v.current_db,
            normalized: v.normalized,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct UsbCapabilitiesDto {
    /// `"UAC1"` or `"UAC2"`.
    pub uac_version: String,
    /// `"FS"`, `"HS"`, or `"SS"`.
    pub usb_speed: String,
    pub supported_rates: Vec<u32>,
    pub supported_bit_depths: Vec<u8>,
    pub has_async_feedback: bool,
    pub hardware_volume: Option<UsbHardwareVolumeDto>,
    /// The DAC exposes native DSD (`RAW_DATA`) alternate settings.
    pub native_dsd: bool,
}

impl From<UsbDeviceCapabilities> for UsbCapabilitiesDto {
    fn from(c: UsbDeviceCapabilities) -> Self {
        Self {
            uac_version: match c.uac_version {
                UacVersion::Uac1 => "UAC1".to_owned(),
                UacVersion::Uac2 => "UAC2".to_owned(),
            },
            usb_speed: match c.speed {
                UsbSpeed::Full => "FS".to_owned(),
                UsbSpeed::High => "HS".to_owned(),
                UsbSpeed::Super => "SS".to_owned(),
            },
            supported_rates: c.supported_rates,
            supported_bit_depths: c.supported_bit_depths,
            has_async_feedback: c.has_async_feedback,
            hardware_volume: c.hardware_volume.map(UsbHardwareVolumeDto::from),
            native_dsd: c.native_dsd,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct UsbStreamSpecDto {
    pub uac_version: String,
    pub sample_rate: u32,
    pub bit_resolution: u8,
    pub subslot_bytes: u8,
    pub channels: u8,
    /// `"ASYNC"`, `"ADAPTIVE"`, `"SYNC"`, or `"ISO"`.
    pub sync_mode: String,
    pub has_feedback: bool,
    /// DSD 1-bit rate per channel when the stream carries DSD (`sample_rate` is then the wire
    /// frame rate), 0 for PCM.
    pub dsd_rate: u32,
    /// How the DSD travels (null for PCM).
    pub dsd_transport: Option<UsbDsdTransport>,
}

impl From<ActiveStreamInfo> for UsbStreamSpecDto {
    fn from(s: ActiveStreamInfo) -> Self {
        Self {
            uac_version: match s.uac_version {
                UacVersion::Uac1 => "UAC1".to_owned(),
                UacVersion::Uac2 => "UAC2".to_owned(),
            },
            sample_rate: s.sample_rate,
            bit_resolution: s.bit_resolution,
            subslot_bytes: s.subslot_bytes,
            channels: s.channels,
            sync_mode: s.sync_type.label().to_owned(),
            has_feedback: s.has_feedback,
            dsd_rate: s.dsd.map_or(0, |d| d.dsd_rate),
            dsd_transport: s.dsd.map(|d| d.transport.into()),
        }
    }
}

/// Dropout diagnostics of the active stream (see [`StreamHealth`]). Counters survive pause and
/// seek but restart from zero whenever the stream is reconfigured (new rate / format).
#[derive(Debug, Clone, uniffi::Record)]
pub struct UsbStreamHealthDto {
    /// Id of the stream these counters belong to; a new id means they restarted from zero.
    pub stream_id: u64,
    /// Bus time held by the full USB URB queue (µs).
    pub queue_depth_us: u64,
    /// Bus went silent because the iso thread was scheduled too late (CPU / power management).
    pub bus_gaps: u64,
    /// Ring ran short while the iso thread was on time (decoder fell behind).
    pub ring_underruns: u64,
    /// Smallest bus time still queued when the iso thread woke (µs); null until measured.
    pub min_headroom_us: Option<u64>,
    /// Longest interval between two wakeups of the iso thread (µs).
    pub max_wake_interval_us: u64,
    /// URB submissions the kernel rejected (each dropped that URB's audio).
    pub submit_failures: u64,
    /// Whether the iso thread got its audio priority; null before it first ran.
    pub priority_elevated: Option<bool>,
    /// The iso thread runs real-time (`SCHED_FIFO`).
    pub realtime: bool,
    /// Nice value of the iso thread (0 when unknown or real-time).
    pub nice: i32,
    /// Async feedback locked onto the DAC clock (false: acquiring, null: no feedback endpoint).
    pub feedback_locked: Option<bool>,
    /// DAC clock deviation from nominal measured through feedback (ppm).
    pub clock_drift_ppm: i32,
    /// Warm-up silence is being sent ahead of the audio (DAC locking / unmuting).
    pub warming_up: bool,
    /// Paused with the DAC kept fed with silence, for an instant resume.
    pub standby: bool,
}

impl From<StreamHealth> for UsbStreamHealthDto {
    fn from(h: StreamHealth) -> Self {
        Self {
            stream_id: h.stream_id,
            queue_depth_us: h.queue_depth_us,
            bus_gaps: h.bus_gaps,
            ring_underruns: h.ring_underruns,
            min_headroom_us: h.min_headroom_us,
            max_wake_interval_us: h.max_wake_interval_us,
            submit_failures: h.submit_failures,
            priority_elevated: h.priority_elevated,
            realtime: h.realtime,
            nice: h.nice,
            feedback_locked: h.feedback_locked,
            clock_drift_ppm: h.clock_drift_ppm,
            warming_up: h.warming_up,
            standby: h.standby,
        }
    }
}

/// Parses raw USB descriptors and returns the interface numbers (`AC` + `AS OUT`) that Android
/// should exclusively claim with `UsbDeviceConnection.claimInterface(iface, true)`.
#[uniffi::export]
pub fn usb_inspect_interfaces(
    raw_descriptors: Vec<u8>,
    preferred_config: Option<u8>,
) -> Result<Vec<u8>, UsbDriverError> {
    Ok(inspect_interfaces_with_config(
        &raw_descriptors,
        preferred_config,
    )?)
}
