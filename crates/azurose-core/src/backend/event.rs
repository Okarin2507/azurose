//! Everything a running backend reports to the engine.

use super::output::{OutputInfo, OutputStatus, StreamInfo};

/// A crossfade step's progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeStep {
    Inactive,
    InProgress,
    Completed,
}

/// What the promoted spare stream reports when the fade reaches 1.0.
#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadeSwap {
    /// The runtime key of the item that is now the main stream.
    pub key: String,
    pub position_s: Option<f64>,
    pub duration_s: Option<f64>,
    pub stream: StreamInfo,
}

/// Which failure a [`BackendEvent::Error`] reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendErrorKind {
    /// The file/stream could not be decoded or opened.
    Playback,
    /// The audio *output* could not be opened (the device, not the file).
    Output,
}

/// Everything a backend pushes to the engine after `start`.
#[derive(Debug, Clone, PartialEq)]
pub enum BackendEvent {
    /// Playback position in seconds.
    Position(f64),
    /// Duration of the loaded item in seconds.
    Duration(f64),
    /// The engine pause state changed.
    Pause(bool),
    /// A file/stream finished loading.
    FileLoaded,
    /// The stream is buffering (YTM).
    Buffering(bool),
    /// The current item reached its end.
    Ended,
    /// A gapless advance into the item the engine handed as next.
    Advanced { key: String },
    /// The audio engine exited unexpectedly.
    Exited,
    /// Playback or output failure. `holders` names the programs holding the output card when the
    /// backend could read them (empty otherwise), so the engine can show "card busy: in use by X".
    Error {
        key: String,
        reason: String,
        kind: BackendErrorKind,
        holders: Vec<String>,
    },
    /// The audio path or the "what alters the samples" verdict changed.
    StreamInfo(StreamInfo),
    /// The output/bit-perfect status changed.
    Status(OutputStatus),
    /// The output menu changed.
    DevicesChanged(Vec<OutputInfo>),
    /// The app volume/mute changed outside the engine (system volume, mixer, media keys).
    VolumeChanged { volume: f64, muted: bool },
    /// A [`CrossfadeMode::BackendDriven`](super::CrossfadeMode::BackendDriven) backend finished
    /// its own fade; the payload is the promoted item.
    CrossfadeCompleted(CrossfadeSwap),
    /// The spare crossfade stream failed; the engine falls back to gapless.
    CrossfadeFailed(String),
}
