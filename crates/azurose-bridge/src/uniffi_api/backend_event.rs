//! The flat backend-event record crossing from the foreign backend into the engine
//! (WP6.2), split from `backend_output` for size. See [`BackendEventU`] for the kind tags.

use azurose_core::backend::{BackendErrorKind, BackendEvent, OutputInfo};

use super::backend_output::{CrossfadeSwapU, OutputInfoU, OutputStatusU, StreamInfoU};

/// One backend→engine event, flat on purpose: the foreign side builds these on player
/// callback threads (ExoPlayer listeners), where one record with a `kind` tag is the cheapest
/// shape that cannot fail to construct. `kind` values (the `kind` constants in
/// `backend.rs`): `"position"`, `"duration"`, `"pause"`, `"file_loaded"`, `"buffering"`,
/// `"ended"`, `"advanced"`, `"exited"`, `"error"`, `"stream_info"`, `"status"`,
/// `"devices_changed"`, `"volume_changed"`, `"crossfade_completed"`, `"crossfade_failed"`.
/// Only the fields that kind needs are set; the rest stay empty.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct BackendEventU {
    pub kind: String,
    pub position_s: Option<f64>,
    pub duration_s: Option<f64>,
    pub paused: Option<bool>,
    pub buffering: Option<bool>,
    /// `advanced`/`error`: the item key the event is about.
    pub key: Option<String>,
    /// `error`/`crossfade_failed`: the human-readable reason.
    pub reason: Option<String>,
    /// `error`: `"playback"` or `"output"`.
    pub error_kind: Option<String>,
    /// `error`: programs holding the output card, when known.
    pub holders: Vec<String>,
    pub stream_info: Option<StreamInfoU>,
    pub status: Option<OutputStatusU>,
    pub devices: Vec<OutputInfoU>,
    pub volume: Option<f64>,
    pub muted: Option<bool>,
    pub swap: Option<CrossfadeSwapU>,
}

impl BackendEventU {
    /// An empty event of `kind` (foreign constructors start here and set their fields).
    pub fn new(kind: &str) -> Self {
        Self {
            kind: kind.to_owned(),
            position_s: None,
            duration_s: None,
            paused: None,
            buffering: None,
            key: None,
            reason: None,
            error_kind: None,
            holders: Vec::new(),
            stream_info: None,
            status: None,
            devices: Vec::new(),
            volume: None,
            muted: None,
            swap: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn from_core(event: &BackendEvent) -> Self {
        let mut u = Self::new(match event {
            BackendEvent::Position(_) => "position",
            BackendEvent::Duration(_) => "duration",
            BackendEvent::Pause(_) => "pause",
            BackendEvent::FileLoaded => "file_loaded",
            BackendEvent::Buffering(_) => "buffering",
            BackendEvent::Ended => "ended",
            BackendEvent::Advanced { .. } => "advanced",
            BackendEvent::Exited => "exited",
            BackendEvent::Error { .. } => "error",
            BackendEvent::StreamInfo(_) => "stream_info",
            BackendEvent::Status(_) => "status",
            BackendEvent::DevicesChanged(_) => "devices_changed",
            BackendEvent::VolumeChanged { .. } => "volume_changed",
            BackendEvent::CrossfadeCompleted(_) => "crossfade_completed",
            BackendEvent::CrossfadeFailed(_) => "crossfade_failed",
        });
        match event {
            BackendEvent::Position(s) => u.position_s = Some(*s),
            BackendEvent::Duration(s) => u.duration_s = Some(*s),
            BackendEvent::Pause(p) => u.paused = Some(*p),
            BackendEvent::Buffering(b) => u.buffering = Some(*b),
            BackendEvent::Advanced { key } => u.key = Some(key.clone()),
            BackendEvent::Error {
                key,
                reason,
                kind,
                holders,
            } => {
                u.key = Some(key.clone());
                u.reason = Some(reason.clone());
                u.error_kind = Some(match kind {
                    BackendErrorKind::Playback => "playback".to_owned(),
                    BackendErrorKind::Output => "output".to_owned(),
                });
                u.holders = holders.clone();
            }
            BackendEvent::StreamInfo(info) => {
                u.stream_info = Some(info.clone().into());
            }
            BackendEvent::Status(status) => {
                u.status = Some(status.clone().into());
            }
            BackendEvent::DevicesChanged(devices) => {
                u.devices = devices.iter().cloned().map(OutputInfoU::from).collect();
            }
            BackendEvent::VolumeChanged { volume, muted } => {
                u.volume = Some(*volume);
                u.muted = Some(*muted);
            }
            BackendEvent::CrossfadeCompleted(swap) => {
                u.swap = Some(swap.clone().into());
            }
            BackendEvent::CrossfadeFailed(reason) => {
                u.reason = Some(reason.clone());
            }
            BackendEvent::FileLoaded | BackendEvent::Ended | BackendEvent::Exited => {}
        }
        u
    }

    /// The core event, or `None` for an unknown `kind` (the sink drops it; a foreign build
    /// ahead of this bridge must not crash the engine with a newer tag).
    // Consuming by value is the point (fields move into the core event); the name follows
    // the crate's other `to_*` conversions.
    #[allow(clippy::wrong_self_convention)]
    pub(crate) fn to_core(self) -> Option<BackendEvent> {
        let event = match self.kind.as_str() {
            "position" => BackendEvent::Position(self.position_s.unwrap_or(0.0)),
            "duration" => BackendEvent::Duration(self.duration_s.unwrap_or(0.0)),
            "pause" => BackendEvent::Pause(self.paused.unwrap_or(false)),
            "file_loaded" => BackendEvent::FileLoaded,
            "buffering" => BackendEvent::Buffering(self.buffering.unwrap_or(false)),
            "ended" => BackendEvent::Ended,
            "advanced" => BackendEvent::Advanced {
                key: self.key.unwrap_or_default(),
            },
            "exited" => BackendEvent::Exited,
            "error" => BackendEvent::Error {
                key: self.key.unwrap_or_default(),
                reason: self.reason.unwrap_or_default(),
                kind: match self.error_kind.as_deref() {
                    Some("output") => BackendErrorKind::Output,
                    _ => BackendErrorKind::Playback,
                },
                holders: self.holders,
            },
            "stream_info" => BackendEvent::StreamInfo(self.stream_info?.into()),
            "status" => BackendEvent::Status(self.status?.into()),
            "devices_changed" => BackendEvent::DevicesChanged(
                self.devices.into_iter().map(OutputInfo::from).collect(),
            ),
            "volume_changed" => BackendEvent::VolumeChanged {
                volume: self.volume.unwrap_or(0.0),
                muted: self.muted.unwrap_or(false),
            },
            "crossfade_completed" => BackendEvent::CrossfadeCompleted(self.swap?.into()),
            "crossfade_failed" => BackendEvent::CrossfadeFailed(self.reason.unwrap_or_default()),
            _ => return None,
        };
        Some(event)
    }
}

#[cfg(test)]
mod tests {
    use super::BackendEventU;
    use azurose_core::backend::{BackendEvent, OutputStatus, StreamInfo};

    use super::*;

    #[test]
    fn backend_event_round_trips_every_kind() {
        let cases = [
            BackendEvent::Position(12.5),
            BackendEvent::Duration(30.0),
            BackendEvent::Pause(true),
            BackendEvent::FileLoaded,
            BackendEvent::Buffering(true),
            BackendEvent::Ended,
            BackendEvent::Advanced {
                key: "/m/a.flac".to_owned(),
            },
            BackendEvent::Exited,
            BackendEvent::Error {
                key: "/m/a.flac".to_owned(),
                reason: "decode failed".to_owned(),
                kind: BackendErrorKind::Output,
                holders: vec!["pipewire".to_owned()],
            },
            BackendEvent::StreamInfo(StreamInfo::default()),
            BackendEvent::Status(OutputStatus::default()),
            BackendEvent::DevicesChanged(vec![OutputInfo {
                id: "auto".to_owned(),
                label: "Default".to_owned(),
                is_direct: false,
            }]),
            BackendEvent::VolumeChanged {
                volume: 0.25,
                muted: true,
            },
            BackendEvent::CrossfadeFailed("spare died".to_owned()),
        ];
        for case in cases {
            let u = BackendEventU::from_core(&case);
            let kind = u.kind.clone();
            assert_eq!(u.to_core(), Some(case), "kind {kind} must round-trip");
        }
        // An unknown future kind is dropped, never a panic or a wrong event.
        assert_eq!(BackendEventU::new("from_the_future").to_core(), None);
        // A known kind with its payload missing is dropped too (stream_info/status/swap).
        assert_eq!(BackendEventU::new("status").to_core(), None);
    }
}
