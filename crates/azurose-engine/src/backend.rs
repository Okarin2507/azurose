//! The audio-backend contract and its data types (`azurose_core::backend`).
//!
//! The engine depends on this module only; `azurose-audio-mpv` implements the trait for the
//! desktop, and the Android/iOS backends implement it behind uniffi in P6/P9.

use std::time::Duration;

pub use azurose_core::backend::{
    AudioFormatInfo, AudioPathInfo, BackendCaps, BackendErrorKind, BackendEvent, BackendEventSink,
    BackendFuture, BitPerfect, BitPerfectKind, BitPerfectStatus, CrossfadeMode, CrossfadeSwap,
    DIRECT_OUTPUT_PREFIX, DsdMode, DspChain, FadeStep, MediaItem, MediaSource, OutputChange,
    OutputError, OutputId, OutputInfo, OutputMode, OutputRequest, OutputStatus, PeqBandSpec,
    PeqChain, PeqStage, PlaybackBackend, ReplayGainMode, StreamInfo, VideoSurface, VolumeApply,
    equal_power_gains,
};

/// The engine's handle to the audio backend.
///
/// It forwards the whole [`PlaybackBackend`] contract and adds the two method names the frozen
/// `handlers/integrations.rs` call sites (WP3.4) still use: `stop_playback` and `set_paused`.
pub(crate) struct Player {
    backend: Box<dyn PlaybackBackend>,
}

impl Player {
    pub(crate) fn new(backend: Box<dyn PlaybackBackend>) -> Self {
        Self { backend }
    }

    pub(crate) fn stop_playback(&mut self) {
        self.backend.stop();
    }

    pub(crate) fn set_paused(&mut self, paused: bool) {
        self.backend.set_paused(paused);
    }
}

impl PlaybackBackend for Player {
    fn caps(&self) -> BackendCaps {
        self.backend.caps()
    }

    fn start(&mut self, events: BackendEventSink) {
        self.backend.start(events);
    }

    fn is_running(&self) -> bool {
        self.backend.is_running()
    }

    fn ensure_running(&mut self) -> bool {
        self.backend.ensure_running()
    }

    fn select_output(
        &mut self,
        request: OutputRequest,
    ) -> BackendFuture<'_, Result<OutputChange, OutputError>> {
        self.backend.select_output(request)
    }

    fn outputs(&mut self) -> BackendFuture<'_, Vec<OutputInfo>> {
        self.backend.outputs()
    }

    fn status(&mut self) -> BackendFuture<'_, OutputStatus> {
        self.backend.status()
    }

    fn saved_output_replacement(&self, saved: &str) -> Option<String> {
        self.backend.saved_output_replacement(saved)
    }

    fn load(&mut self, item: MediaItem, start: Duration, autoplay: bool) {
        self.backend.load(item, start, autoplay);
    }

    fn set_next(&mut self, item: Option<MediaItem>) {
        self.backend.set_next(item);
    }

    fn is_stream(&self) -> bool {
        self.backend.is_stream()
    }

    fn set_paused(&mut self, paused: bool) {
        self.backend.set_paused(paused);
    }

    fn toggle_pause(&mut self) {
        self.backend.toggle_pause();
    }

    fn seek(&mut self, pos: Duration) {
        self.backend.seek(pos);
    }

    fn stop(&mut self) {
        self.backend.stop();
    }

    fn set_volume(&mut self, linear: f64) -> VolumeApply {
        self.backend.set_volume(linear)
    }

    fn set_mute(&mut self, muted: bool) {
        self.backend.set_mute(muted);
    }

    fn set_dsp(&mut self, chain: DspChain) {
        self.backend.set_dsp(chain);
    }

    fn set_poll_interval(&mut self, interval: Duration) {
        self.backend.set_poll_interval(interval);
    }

    fn begin_crossfade(
        &mut self,
        next: MediaItem,
        dur: Duration,
    ) -> BackendFuture<'_, Result<(), String>> {
        self.backend.begin_crossfade(next, dur)
    }

    fn step_crossfade(&mut self, base_vol: f64) -> FadeStep {
        self.backend.step_crossfade(base_vol)
    }

    fn complete_crossfade(&mut self, base_vol: f64, muted: bool) -> Option<CrossfadeSwap> {
        self.backend.complete_crossfade(base_vol, muted)
    }

    fn cancel_crossfade(&self, restore_vol: f64, muted: bool) {
        self.backend.cancel_crossfade(restore_vol, muted);
    }

    fn poll_events(&mut self) {
        self.backend.poll_events();
    }

    fn tick(&mut self) -> BackendFuture<'_, ()> {
        self.backend.tick()
    }

    fn shutdown(&mut self) -> BackendFuture<'_, ()> {
        self.backend.shutdown()
    }

    fn supports_video(&self) -> bool {
        self.backend.supports_video()
    }

    fn enable_video(
        &mut self,
        max_height: u32,
    ) -> Result<std::sync::Arc<dyn VideoSurface>, String> {
        self.backend.enable_video(max_height)
    }

    fn disable_video(&mut self) {
        self.backend.disable_video();
    }

    fn set_video_max_height(&mut self, max_height: u32) {
        self.backend.set_video_max_height(max_height);
    }
}

/// The backend with no hardware, used when a host does not pass one (tests, headless parsing).
pub mod silent {
    use std::time::Duration;

    use super::{
        BackendCaps, BackendEventSink, BackendFuture, DspChain, MediaItem, OutputChange,
        OutputError, OutputInfo, OutputRequest, OutputStatus, PlaybackBackend, VolumeApply,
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

        fn step_crossfade(&mut self, _base_vol: f64) -> super::FadeStep {
            super::FadeStep::Inactive
        }

        fn complete_crossfade(
            &mut self,
            _base_vol: f64,
            _muted: bool,
        ) -> Option<super::CrossfadeSwap> {
            None
        }

        fn cancel_crossfade(&self, _restore_vol: f64, _muted: bool) {}

        fn tick(&mut self) -> BackendFuture<'_, ()> {
            Box::pin(async {})
        }

        fn shutdown(&mut self) -> BackendFuture<'_, ()> {
            Box::pin(async {})
        }
    }
}
