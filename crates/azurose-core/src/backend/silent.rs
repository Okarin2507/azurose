//! A backend with no hardware, for hosts and tests that only need the engine.

use std::time::Duration;

use super::{
    BackendCaps, BackendEventSink, BackendFuture, CrossfadeSwap, DspChain, FadeStep, MediaItem,
    OutputChange, OutputError, OutputInfo, OutputRequest, OutputStatus, PlaybackBackend, VolumeApply,
};

/// A backend that accepts every call and never plays anything.
///
/// It exists so `EngineOptions` can stay a plain struct: hosts that only parse or query the
/// library can start the engine without audio. Sound-playing hosts pass the real backend.
pub struct SilentBackend;

impl SilentBackend {
    pub fn new() -> Self {
        Self
    }
}

impl Default for SilentBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl PlaybackBackend for SilentBackend {
    fn caps(&self) -> BackendCaps {
        BackendCaps::SILENT
    }

    fn start(&mut self, _events: BackendEventSink) {}

    fn is_running(&self) -> bool {
        true
    }

    fn ensure_running(&mut self) -> bool {
        true
    }

    fn select_output(
        &mut self,
        _request: OutputRequest,
    ) -> BackendFuture<'_, Result<OutputChange, OutputError>> {
        Box::pin(async {
            Ok(OutputChange {
                status: OutputStatus::default(),
                volume: None,
                muted: None,
            })
        })
    }

    fn outputs(&mut self) -> BackendFuture<'_, Vec<OutputInfo>> {
        Box::pin(async { Vec::new() })
    }

    fn status(&mut self) -> BackendFuture<'_, OutputStatus> {
        Box::pin(async { OutputStatus::default() })
    }

    fn saved_output_replacement(&self, _saved: &str) -> Option<String> {
        None
    }

    fn load(&mut self, _item: MediaItem, _start: Duration, _autoplay: bool) {}

    fn set_next(&mut self, _item: Option<MediaItem>) {}

    fn set_paused(&mut self, _paused: bool) {}

    fn toggle_pause(&mut self) {}

    fn seek(&mut self, _pos: Duration) {}

    fn stop(&mut self) {}

    fn set_volume(&mut self, _linear: f64) -> VolumeApply {
        VolumeApply::Applied
    }

    fn set_mute(&mut self, _muted: bool) {}

    fn set_dsp(&mut self, _chain: DspChain) {}

    fn set_poll_interval(&mut self, _interval: Duration) {}

    fn begin_crossfade(
        &mut self,
        _next: MediaItem,
        _dur: Duration,
    ) -> BackendFuture<'_, Result<(), String>> {
        Box::pin(async { Err("crossfade is not supported by the silent backend".to_owned()) })
    }

    fn step_crossfade(&mut self, _base_vol: f64) -> FadeStep {
        FadeStep::Inactive
    }

    fn complete_crossfade(&mut self, _base_vol: f64, _muted: bool) -> Option<CrossfadeSwap> {
        None
    }

    fn cancel_crossfade(&mut self, _restore_vol: f64, _muted: bool) {}

    fn tick(&mut self) -> BackendFuture<'_, ()> {
        Box::pin(async {})
    }

    fn shutdown(&mut self) -> BackendFuture<'_, ()> {
        Box::pin(async {})
    }
}
