//! Audio output, device and ReplayGain events.

use super::super::types::{DeviceOption, DirectStatus, StreamInfo};

#[derive(Debug, Clone)]
pub enum Event {
    VolumeChanged {
        volume: f64,
        muted: bool,
    },
    DevicesUpdated(Vec<DeviceOption>),
    /// Output chip data for the active audio path.
    DirectStatus(DirectStatus),
    StreamInfoUpdated(StreamInfo),
    /// ReplayGain availability. In-process `r128` is always available; the optional `rsgain`
    /// fallback may not be.
    ReplayGainStatus {
        available: bool,
    },
}
