//! The audio-backend contract and its data types (`azurose_core::backend`).
//!
//! The engine depends on this module only; `azurose-audio-mpv` implements the trait for the
//! desktop, and the Android/iOS backends implement it behind uniffi in P6/P9.

pub use azurose_core::backend::{
    AudioFormatInfo, AudioPathInfo, BackendCaps, BackendErrorKind, BackendEvent, BackendEventSink,
    BackendFuture, BitPerfect, BitPerfectKind, BitPerfectReason, BitPerfectStatus, CrossfadeMode,
    CrossfadeSwap,
    DIRECT_OUTPUT_PREFIX, DsdMode, DspChain, FadeStep, MediaItem, MediaSource, OutputChange,
    OutputError, OutputId, OutputInfo, OutputMode, OutputRequest, OutputStatus, PeqBandSpec,
    PeqChain, PeqStage, PlaybackBackend, ReplayGainMode, SilentBackend, StreamInfo,
    USB_DIRECT_OUTPUT_ID, VideoSurface, VolumeApply, equal_power_gains,
};
