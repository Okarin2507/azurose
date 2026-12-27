//! The `PlaybackBackend` trait, its event sink and the optional video surface.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use super::event::BackendEvent;
use super::media::{DspChain, MediaItem};
use super::output::{OutputChange, OutputError, OutputInfo, OutputRequest, OutputStatus};
use super::{BackendCaps, CrossfadeSwap, FadeStep, VolumeApply};

/// The event channel a backend is started with.
///
/// The engine wraps its unbounded channel; the backend only needs `send`. A callback instead of a
/// concrete `tokio` sender keeps `azurose-core` free of a runtime dependency.
pub type BackendEventSink = Arc<dyn Fn(BackendEvent) + Send + Sync>;

/// A boxed backend future, so [`PlaybackBackend`] stays object-safe without a new dependency.
pub type BackendFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Outcome of [`VideoSurface::copy_rgba_frame`]: `None` when there is no showable frame,
/// `Some(Err(required))` when `dst` is smaller than `required` bytes (the caller resizes and
/// retries), or `Some(Ok((width, height, generation, written)))` after writing tightly packed
/// RGBA into `dst` (`written == width * height * 4`).
pub type CopyRgbaResult = Option<Result<(u32, u32, u64, usize), usize>>;

/// A decoded-video surface the UI may draw (P10). The backend keeps ownership of the frames;
/// hosts read them through the platform texture pipeline (Linux `FlPixelBufferTexture`, Android
/// `SurfaceProducer`). The default implementations are no-ops/empty so Android and other
/// non-software surfaces need not implement a CPU copy path.
pub trait VideoSurface: Send + Sync {
    /// Hides (`true`) or shows (`false`) the surface without stopping decoding.
    fn set_hidden(&self, hidden: bool);

    /// Logical size of the video surface in physical pixels, for the renderer's scaling.
    fn set_surface_size(&self, _width: u32, _height: u32) {}

    /// Monotonic frame generation; 0 means no showable frame yet.
    fn frame_generation(&self) -> u64 {
        0
    }

    /// Surface-independent picture aspect ratio (`width / height`, after any baked-in black-bar
    /// cropping), or `None` until the stream reports its dimensions. Keeping layout aspect
    /// decoupled from `set_surface_size` prevents a resize <-> rounding feedback loop.
    fn aspect(&self) -> Option<f32> {
        None
    }

    /// Copies the current frame as tightly packed RGBA (`width * height * 4`, alpha `0xFF`)
    /// directly into `dst`. Returns `None` when there is no visible frame (including
    /// hidden-time thumbnails), `Some(Err(required))` when `dst` is too small, and
    /// `Some(Ok((width, height, generation, written)))` on success.
    fn copy_rgba_frame(&self, dst: &mut [u8]) -> CopyRgbaResult {
        let _ = dst;
        None
    }

    /// Registers a push callback fired after a frame is published or visibility changes.
    /// Passing `None` clears it. Hosts without push support keep the default no-op.
    fn set_frame_callback(&self, _cb: Option<Arc<dyn Fn() + Send + Sync>>) {}
}

/// The audio backend contract.
///
/// Object-safe: the engine stores `Box<dyn PlaybackBackend>`. Methods that may wait on hardware
/// or the engine return a [`BackendFuture`] so the coordinator never blocks its runtime.
///
/// `Sync` is required because a host may hold `&Coordinator` across an `await` (the frozen
/// `handlers/integrations.rs` does); the backend itself is still used by one actor task only.
///
/// Events are **pushed**: after [`start`](PlaybackBackend::start) the backend forwards everything
/// it observes (main and spare streams, the PipeWire bridge, output status) through its
/// [`BackendEventSink`] as it happens. The engine never polls the backend for events; it only
/// calls [`tick`](PlaybackBackend::tick) for genuinely periodic work.
pub trait PlaybackBackend: Send + Sync {
    /// Static capabilities of this backend.
    fn caps(&self) -> BackendCaps;

    /// Starts the audio engine and from now on delivers events through `events`.
    fn start(&mut self, events: BackendEventSink);

    /// Whether the audio engine is currently running.
    fn is_running(&self) -> bool;

    /// Restarts the engine after [`BackendEvent::Exited`]; returns whether it is running again.
    fn ensure_running(&mut self) -> bool;

    /// Opens `request.id` in `request.mode`, keeping playback alive when `request.live`.
    fn select_output(
        &mut self,
        request: OutputRequest,
    ) -> BackendFuture<'_, Result<OutputChange, OutputError>>;

    /// The current output menu.
    fn outputs(&mut self) -> BackendFuture<'_, Vec<OutputInfo>>;

    /// Refreshes and returns the output/bit-perfect status.
    fn status(&mut self) -> BackendFuture<'_, OutputStatus>;

    /// A saved device string that is no longer offered, and what to use instead.
    fn saved_output_replacement(&self, saved: &str) -> Option<String>;

    /// Waits (bounded) until the Direct card is free, as a playback retry needs it open.
    ///
    /// `Err` carries the programs still holding the card, for the "card busy" notice. Backends
    /// without an exclusive output return `Ok`.
    fn wait_for_card_free(&mut self) -> BackendFuture<'_, Result<(), Vec<String>>> {
        Box::pin(async { Ok(()) })
    }

    /// Starts (or replaces) the current item.
    fn load(&mut self, item: MediaItem, start: Duration, autoplay: bool);

    /// Sets the gapless next slot (or clears it).
    fn set_next(&mut self, item: Option<MediaItem>);

    /// Whether the current item is a network stream (YTM premature-EOF handling).
    fn is_stream(&self) -> bool {
        false
    }

    fn set_paused(&mut self, paused: bool);

    /// Toggles pause; the resulting state is reported through [`BackendEvent::Pause`].
    fn toggle_pause(&mut self);

    fn seek(&mut self, pos: Duration);

    /// Stops playback but keeps the engine running.
    fn stop(&mut self);

    fn play(&mut self) {
        self.set_paused(false);
    }

    fn pause(&mut self) {
        self.set_paused(true);
    }

    /// Applies the app volume (0..=1) to the current output.
    fn set_volume(&mut self, linear: f64) -> VolumeApply;

    fn set_mute(&mut self, muted: bool);

    /// Applies the DSP chain (or removes it). Ignored on bit-perfect paths.
    fn set_dsp(&mut self, chain: DspChain);

    /// How often the backend polls its engine for position ticks.
    fn set_poll_interval(&mut self, interval: Duration);

    /// Starts the spare stream of an engine-side crossfade (`caps().crossfade == EngineSpare`).
    fn begin_crossfade(
        &mut self,
        next: MediaItem,
        dur: Duration,
    ) -> BackendFuture<'_, Result<(), String>>;

    /// Moves the equal-power curve one step forward and returns its progress.
    ///
    /// Only called for [`CrossfadeMode::EngineSpare`](super::CrossfadeMode::EngineSpare); a
    /// [`CrossfadeMode::BackendDriven`](super::CrossfadeMode::BackendDriven) backend reports the
    /// end of its own fade with [`BackendEvent::CrossfadeCompleted`].
    fn step_crossfade(&mut self, base_vol: f64) -> FadeStep;

    /// Promotes the spare stream once the fade completed.
    fn complete_crossfade(&mut self, base_vol: f64, muted: bool) -> Option<CrossfadeSwap>;

    /// Cancels an active fade and restores the main stream's volume.
    fn cancel_crossfade(&mut self, restore_vol: f64, muted: bool);

    /// Periodic housekeeping (external mixer changes, settled live-filter edits). Called from the
    /// engine's one-second tick.
    fn tick(&mut self) -> BackendFuture<'_, ()>;

    /// Releases the engine, the output hardware and any reservation. Idempotent.
    fn shutdown(&mut self) -> BackendFuture<'_, ()>;

    /// Whether the backend can draw decoded video (P10).
    fn supports_video(&self) -> bool {
        false
    }

    /// Turns video output on for the current item at most `max_height` tall.
    fn enable_video(&mut self, _max_height: u32) -> Result<Arc<dyn VideoSurface>, String> {
        Err("video is not supported by this backend".to_owned())
    }

    /// Turns video output off without touching audio playback.
    fn disable_video(&mut self) {}

    /// Caps the render height of the running video.
    fn set_video_max_height(&mut self, _max_height: u32) {}
}
