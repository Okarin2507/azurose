//! Audio output, device and ReplayGain events.

use super::super::types::{DeviceOption, DirectStatus, StreamInfo};

#[derive(Debug, Clone)]
pub enum Event {
    VolumeChanged {
        volume: f64,
        muted: bool,
    },
    DevicesUpdated(Vec<DeviceOption>),
    /// The selected output device disappeared while it was active (GAP-E9, UX_SPEC §8.1).
    ///
    /// Emitted in addition to `DevicesUpdated` (whose new list no longer contains the device)
    /// and a coded `Engine::Notice`, so the UI renders the output-lost state deterministically
    /// instead of inferring it. The selection is not silently changed; the user picks another.
    OutputDeviceLost {
        device_id: String,
        device_name: String,
    },
    /// Output chip data for the active audio path.
    DirectStatus(DirectStatus),
    StreamInfoUpdated(StreamInfo),
    /// ReplayGain availability. In-process `r128` is always available; the optional `rsgain`
    /// fallback may not be.
    ReplayGainStatus {
        available: bool,
    },
}
