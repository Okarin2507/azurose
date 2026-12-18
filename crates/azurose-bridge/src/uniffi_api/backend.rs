//! `MobilePlaybackBackend`: the `PlaybackBackend` contract as a uniffi foreign trait (WP6.2).
//!
//! The engine owns *what* plays; the foreign implementation (Kotlin Media3 on Android, Swift
//! AVAudioEngine on iOS) owns *how* it reaches the speakers. Rust wraps the foreign object in
//! [`ForeignBackend`], which implements `azurose_core::backend::PlaybackBackend` by forwarding
//! every call across uniffi and converting the payloads ([`super::backend_types`]).
//!
//! # Threading contract (implementers must read this)
//!
//! Calls arrive on engine runtime threads. The sync methods ([`MobilePlaybackBackend::load`],
//! `set_paused`, `seek`, …) must be quick and non-blocking — post to the player's own thread
//! (e.g. ExoPlayer's main looper) and return; they must never block waiting for the player,
//! and never call back into the engine synchronously (`snapshot`/page twins block on the
//! engine; from a backend callback that deadlocks the coordinator). The methods whose core
//! counterparts return futures (`select_output`, `outputs`, `status`, `wait_for_card_free`,
//! `begin_crossfade`, `tick`, `shutdown`) are invoked by the wrapper on a freshly spawned
//! thread, so they *may* block briefly (a handler round-trip, a hardware read), but the same
//! no-reentry rule applies and they should still finish in well under a second.
//!
//! Events flow the other way through the sink handed to
//! [`MobilePlaybackBackend::start`]: the foreign side calls
//! [`EngineBackendEventSink::on_event`] from its player listeners, and the wrapper forwards
//! to the engine's `BackendEventSink` unchanged.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use azurose_core::backend::{
    BackendCaps, BackendEventSink, BackendFuture, CrossfadeSwap, DspChain, FadeStep, MediaItem,
    OutputChange, OutputError, OutputInfo, OutputRequest, OutputStatus, PlaybackBackend,
    VideoSurface, VolumeApply,
};

use super::backend_event::BackendEventU;
use super::backend_output::{
    CrossfadeSwapU, FadeStepU, OutputChangeU, OutputErrorU, OutputInfoU, OutputRequestU,
    OutputStatusU, VolumeApplyU,
};
use super::backend_types::{BackendCapsU, DspChainU, MediaItemU};

/// The one failure shape for foreign calls whose core counterpart reports a plain reason
/// string (`begin_crossfade`): `Result<_, String>` is not a uniffi throw type.
#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum ForeignCallErrorU {
    #[error("{0}")]
    Failed(String),
}

/// The channel a started foreign backend pushes [`BackendEventU`]s to the engine through.
#[uniffi::export(with_foreign)]
pub trait EngineBackendEventSink: Send + Sync {
    fn on_event(&self, event: BackendEventU);
}

/// The sink half of [`ForeignBackend`]: converts the flat foreign record back to the core
/// event and hands it to the engine. An unknown kind (a foreign build ahead of this bridge)
/// is dropped with a trace line, never delivered as a wrong event.
struct BackendEventSinkImpl {
    sink: BackendEventSink,
}

impl EngineBackendEventSink for BackendEventSinkImpl {
    fn on_event(&self, event: BackendEventU) {
        let kind = event.kind.clone();
        match event.to_core() {
            // The engine sink is a channel send and must not panic; guard anyway so a
            // defect there cannot unwind across the uniffi callback into Kotlin.
            Some(core) => {
                let _ = guard_panic("backend event sink", || (self.sink)(core));
            }
            None => tracing::trace!(kind = %kind, "dropping unknown backend event kind"),
        }
    }
}

/// Runs a foreign call, converting a panic (a Kotlin throw crosses the callback boundary
/// as a Rust panic) into `None` with an error log. Without this, one throwing Kotlin
/// method would unwind out of the coordinator actor and kill the engine (review blocker).
pub(crate) fn guard_panic<T>(label: &str, f: impl FnOnce() -> T) -> Option<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(value) => Some(value),
        Err(panic) => {
            let message = panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                .unwrap_or_else(|| "unknown panic".to_owned());
            tracing::error!(label, message, "foreign call panicked; treating as failure");
            None
        }
    }
}

/// The running foreign backend's event sink, for the top-level
/// [`engine_backend_event`](super::engine::engine_backend_event) convenience entry point.
/// Set by [`ForeignBackend::start`]; a replaced backend overwrites it.
static ACTIVE_SINK: OnceLock<Mutex<Option<BackendEventSink>>> = OnceLock::new();

fn active_sink_slot() -> &'static Mutex<Option<BackendEventSink>> {
    ACTIVE_SINK.get_or_init(|| Mutex::new(None))
}

pub(crate) fn set_active_sink(sink: BackendEventSink) {
    *active_sink_slot()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(sink);
}

pub(crate) fn active_sink() -> Option<BackendEventSink> {
    active_sink_slot()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

/// The audio backend contract on the foreign side (see the module docs for threading).
///
/// Method-for-method mirror of `PlaybackBackend`, with durations as milliseconds and the
/// payloads from [`super::backend_types`]. `play`/`pause` are spelled out through
/// `set_paused` (the core trait's defaults do the same).
#[uniffi::export(with_foreign)]
pub trait MobilePlaybackBackend: Send + Sync {
    /// Static capabilities (see [`BackendCapsU`]).
    fn caps(&self) -> BackendCapsU;
    /// Starts the audio engine; deliver every later change through `sink`.
    fn start(&self, sink: Arc<dyn EngineBackendEventSink>);
    fn is_running(&self) -> bool;
    /// Restarts after an unexpected exit; returns whether it is running again.
    fn ensure_running(&self) -> bool;
    /// Opens `request.id` in `request.mode`, keeping playback alive when `request.live`.
    fn select_output(&self, request: OutputRequestU) -> Result<OutputChangeU, OutputErrorU>;
    /// The current output menu.
    fn outputs(&self) -> Vec<OutputInfoU>;
    /// Refreshes and returns the output/bit-perfect status.
    fn status(&self) -> OutputStatusU;
    /// A saved device string that is no longer offered, and what to use instead.
    fn saved_output_replacement(&self, saved: String) -> Option<String>;
    /// Waits (bounded) until the direct device is free. `Err(Busy{holders})` names the
    /// programs still holding it.
    fn wait_for_card_free(&self) -> Result<UnitU, OutputErrorU>;
    /// Starts (or replaces) the current item at `start_ms`, playing when `autoplay`.
    fn load(&self, item: MediaItemU, start_ms: u64, autoplay: bool);
    /// Sets the gapless next slot (or clears it with null).
    fn set_next(&self, item: Option<MediaItemU>);
    /// Whether the current item is a network stream.
    fn is_stream(&self) -> bool;
    fn set_paused(&self, paused: bool);
    fn toggle_pause(&self);
    fn seek(&self, position_ms: u64);
    /// Stops playback but keeps the engine running.
    fn stop(&self);
    /// Applies the app volume (`0.0..=1.0`) to the current output.
    fn set_volume(&self, linear: f64) -> VolumeApplyU;
    fn set_mute(&self, muted: bool);
    /// Applies the DSP chain (or removes it). Ignored on bit-perfect paths.
    fn set_dsp(&self, chain: DspChainU);
    /// How often the backend polls its engine for position ticks.
    fn set_poll_interval(&self, interval_ms: u64);
    /// Starts the spare stream of an engine-side crossfade (`EngineSpare` caps only).
    fn begin_crossfade(
        &self,
        next: MediaItemU,
        duration_ms: u64,
    ) -> Result<UnitU, ForeignCallErrorU>;
    /// Moves an engine-driven fade one step and returns its progress.
    fn step_crossfade(&self, base_vol: f64) -> FadeStepU;
    /// Promotes the spare stream once the fade completed.
    fn complete_crossfade(&self, base_vol: f64, muted: bool) -> Option<CrossfadeSwapU>;
    /// Cancels an active fade and restores the main stream's volume.
    fn cancel_crossfade(&self, restore_vol: f64, muted: bool);
    /// Periodic housekeeping (external mixer changes, settled DSP edits).
    fn tick(&self);
    /// Releases the engine and the output hardware. Idempotent.
    fn shutdown(&self);
    /// Whether the backend can draw decoded video (P10).
    fn supports_video(&self) -> bool;
    /// Enables video output for the current stream at most `max_height` tall. Returns whether
    /// the platform video surface is ready to accept frames.
    fn enable_video(&self, max_height: u32) -> Result<bool, ForeignCallErrorU>;
    /// Disables video output without touching audio playback.
    fn disable_video(&self);
}

/// Unit for foreign methods that succeed with no payload (`Result<UnitU, _>` reads better in
/// Kotlin than a record with no fields).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct UnitU {}

/// The lightweight surface handle returned to the engine when the foreign backend enables
/// video: on Android/iOS the platform player renders straight into its own `SurfaceProducer`/
/// layer, so the engine's CPU frame-read methods are deliberately no-ops.
struct ForeignVideoSurface;

impl VideoSurface for ForeignVideoSurface {
    fn set_hidden(&self, _hidden: bool) {}
}

/// [`ForeignBackend`] in a box: what the registry and `EngineOptions` hold.
pub(crate) type BoxedBackend = Box<dyn PlaybackBackend>;

/// The `PlaybackBackend` the engine drives on Android/iOS: a thin forwarding wrapper around
/// the foreign object. Construction never touches the foreign side (no calls during
/// `engine_init`), so a not-yet-started player is fine.
pub struct ForeignBackend {
    inner: Arc<dyn MobilePlaybackBackend>,
}

impl ForeignBackend {
    pub(crate) fn new(inner: Arc<dyn MobilePlaybackBackend>) -> Self {
        Self { inner }
    }

    /// Runs a synchronous foreign call under the panic guard (see [`guard_panic`]).
    /// Every sync `PlaybackBackend` method goes through here: a Kotlin throw in e.g.
    /// `load` must degrade to that method's safe default, never unwind the coordinator.
    fn guard_sync<T>(
        &self,
        label: &str,
        f: impl FnOnce(&dyn MobilePlaybackBackend) -> T,
    ) -> Option<T> {
        let inner = &self.inner;
        guard_panic(label, || f(&**inner))
    }

    /// Runs `f` (a potentially blocking foreign call) on its own thread and awaits the
    /// result, so the coordinator's worker is never the thread parked in Kotlin/Java code.
    /// Output switches and status reads are rare; a thread each is the right price.
    ///
    /// `None` means the foreign call panicked (a Kotlin throw crosses the callback boundary
    /// as a Rust panic) or the thread could not be created: the panic is caught here, logged,
    /// and turned into `None` so each caller maps it to its own failure value instead of
    /// losing the coordinator task.
    async fn call_on_thread<T, F>(&self, f: F) -> Option<T>
    where
        T: Send + 'static,
        F: FnOnce(&dyn MobilePlaybackBackend) -> T + Send + 'static,
    {
        fn run<T, F>(backend: &dyn MobilePlaybackBackend, f: F) -> Option<T>
        where
            F: FnOnce(&dyn MobilePlaybackBackend) -> T,
        {
            guard_panic("foreign backend call (thread)", || f(backend))
        }
        let inner = Arc::clone(&self.inner);
        let (tx, rx) = tokio::sync::oneshot::channel();
        let spawned = std::thread::Builder::new()
            .name("azurose-backend-call".to_owned())
            .spawn(move || {
                let _ = tx.send(run(&*inner, f));
            });
        if spawned.is_err() {
            // Thread creation failed (resource exhaustion): the closure moved into the
            // failed spawn, so report failure (None) instead of running inline on the
            // coordinator's worker.
            tracing::error!("could not spawn backend call thread; treating as failure");
            return None;
        }
        rx.await.unwrap_or(None)
    }
}

impl PlaybackBackend for ForeignBackend {
    fn caps(&self) -> BackendCaps {
        self.guard_sync("caps", |backend| BackendCaps::from(backend.caps()))
            .unwrap_or(BackendCaps::SILENT)
    }

    fn start(&mut self, events: BackendEventSink) {
        let sink_obj: Arc<dyn EngineBackendEventSink> = Arc::new(BackendEventSinkImpl {
            sink: Arc::clone(&events),
        });
        if self
            .guard_sync("start", move |backend| backend.start(sink_obj))
            .is_some()
        {
            set_active_sink(events);
        }
    }

    fn is_running(&self) -> bool {
        self.guard_sync("is_running", |backend| backend.is_running())
            .unwrap_or(false)
    }

    fn ensure_running(&mut self) -> bool {
        self.guard_sync("ensure_running", |backend| backend.ensure_running())
            .unwrap_or(false)
    }

    fn select_output(
        &mut self,
        request: OutputRequest,
    ) -> BackendFuture<'_, Result<OutputChange, OutputError>> {
        let request = OutputRequestU::from(&request);
        Box::pin(async move {
            self.call_on_thread(move |backend| {
                backend
                    .select_output(request)
                    .map(OutputChange::from)
                    .map_err(OutputError::from)
            })
            .await
            .unwrap_or_else(|| Err(foreign_call_failed()))
        })
    }

    fn outputs(&mut self) -> BackendFuture<'_, Vec<OutputInfo>> {
        Box::pin(async move {
            self.call_on_thread(|backend| {
                backend
                    .outputs()
                    .into_iter()
                    .map(OutputInfo::from)
                    .collect::<Vec<OutputInfo>>()
            })
            .await
            .unwrap_or_default()
        })
    }

    fn status(&mut self) -> BackendFuture<'_, OutputStatus> {
        Box::pin(async move {
            self.call_on_thread(|backend| OutputStatus::from(backend.status()))
                .await
                .unwrap_or_default()
        })
    }

    fn saved_output_replacement(&self, saved: &str) -> Option<String> {
        let saved = saved.to_owned();
        self.guard_sync("saved_output_replacement", |backend| {
            backend.saved_output_replacement(saved)
        })
        .flatten()
    }

    fn wait_for_card_free(&mut self) -> BackendFuture<'_, Result<(), Vec<String>>> {
        Box::pin(async move {
            self.call_on_thread(|backend| backend.wait_for_card_free())
                .await
                .unwrap_or_else(|| Err(OutputErrorU::Backend(FOREIGN_CALL_FAILED.to_owned())))
                .map(|_| ())
                .map_err(|err| match err {
                    OutputErrorU::Busy { holders } => holders,
                    other => vec![other.to_string()],
                })
        })
    }

    fn load(&mut self, item: MediaItem, start: Duration, autoplay: bool) {
        let item = MediaItemU::from(&item);
        let start_ms = duration_ms_u64(start);
        let _ = self.guard_sync("load", move |backend| {
            backend.load(item, start_ms, autoplay)
        });
    }

    fn set_next(&mut self, item: Option<MediaItem>) {
        let item = item.as_ref().map(MediaItemU::from);
        let _ = self.guard_sync("set_next", move |backend| backend.set_next(item));
    }

    fn is_stream(&self) -> bool {
        self.guard_sync("is_stream", |backend| backend.is_stream())
            .unwrap_or(false)
    }

    fn set_paused(&mut self, paused: bool) {
        let _ = self.guard_sync("set_paused", move |backend| backend.set_paused(paused));
    }

    fn toggle_pause(&mut self) {
        let _ = self.guard_sync("toggle_pause", |backend| backend.toggle_pause());
    }

    fn seek(&mut self, pos: Duration) {
        let pos_ms = duration_ms_u64(pos);
        let _ = self.guard_sync("seek", move |backend| backend.seek(pos_ms));
    }

    fn stop(&mut self) {
        let _ = self.guard_sync("stop", |backend| backend.stop());
    }

    fn set_volume(&mut self, linear: f64) -> VolumeApply {
        // Locked on failure: reporting Applied for a volume that never landed would lie
        // to the engine's volume bookkeeping.
        self.guard_sync("set_volume", move |backend| {
            VolumeApply::from(backend.set_volume(linear))
        })
        .unwrap_or(VolumeApply::Locked)
    }

    fn set_mute(&mut self, muted: bool) {
        let _ = self.guard_sync("set_mute", move |backend| backend.set_mute(muted));
    }

    fn set_dsp(&mut self, chain: DspChain) {
        let chain = DspChainU::from(&chain);
        let _ = self.guard_sync("set_dsp", move |backend| backend.set_dsp(chain));
    }

    fn set_poll_interval(&mut self, interval: Duration) {
        let interval_ms = duration_ms_u64(interval);
        let _ = self.guard_sync("set_poll_interval", move |backend| {
            backend.set_poll_interval(interval_ms)
        });
    }

    fn begin_crossfade(
        &mut self,
        next: MediaItem,
        dur: Duration,
    ) -> BackendFuture<'_, Result<(), String>> {
        let next = MediaItemU::from(&next);
        let dur_ms = duration_ms_u64(dur);
        Box::pin(async move {
            self.call_on_thread(move |backend| {
                backend
                    .begin_crossfade(next, dur_ms)
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            })
            .await
            .unwrap_or_else(|| Err(FOREIGN_CALL_FAILED.to_owned()))
        })
    }

    fn step_crossfade(&mut self, base_vol: f64) -> FadeStep {
        self.guard_sync("step_crossfade", move |backend| {
            FadeStep::from(backend.step_crossfade(base_vol))
        })
        .unwrap_or(FadeStep::Inactive)
    }

    fn complete_crossfade(&mut self, base_vol: f64, muted: bool) -> Option<CrossfadeSwap> {
        self.guard_sync("complete_crossfade", move |backend| {
            backend.complete_crossfade(base_vol, muted)
        })
        .flatten()
        .map(CrossfadeSwap::from)
    }

    fn cancel_crossfade(&mut self, restore_vol: f64, muted: bool) {
        let _ = self.guard_sync("cancel_crossfade", move |backend| {
            backend.cancel_crossfade(restore_vol, muted)
        });
    }

    fn tick(&mut self) -> BackendFuture<'_, ()> {
        Box::pin(async move {
            let _ = self.call_on_thread(|backend| backend.tick()).await;
        })
    }

    fn shutdown(&mut self) -> BackendFuture<'_, ()> {
        Box::pin(async move {
            let _ = self.call_on_thread(|backend| backend.shutdown()).await;
        })
    }

    fn supports_video(&self) -> bool {
        self.guard_sync("supports_video", |backend| backend.supports_video())
            .unwrap_or(false)
    }

    fn enable_video(&mut self, max_height: u32) -> Result<Arc<dyn VideoSurface>, String> {
        let result = self.guard_sync("enable_video", |backend| backend.enable_video(max_height));
        match result {
            Some(Ok(true)) => Ok(Arc::new(ForeignVideoSurface)),
            Some(Ok(false)) => Err("video output is not available".to_owned()),
            Some(Err(err)) => Err(err.to_string()),
            None => Err(FOREIGN_CALL_FAILED.to_owned()),
        }
    }

    fn disable_video(&mut self) {
        let _ = self.guard_sync("disable_video", |backend| backend.disable_video());
    }
}

/// Message for a foreign call that panicked before returning (see `call_on_thread`).
const FOREIGN_CALL_FAILED: &str = "the foreign backend call failed";

fn foreign_call_failed() -> OutputError {
    OutputError::Backend(FOREIGN_CALL_FAILED.to_owned())
}

fn duration_ms_u64(duration: Duration) -> u64 {
    // Saturating: a Duration past u64 milliseconds is a bug upstream, not a playback position.
    duration.as_millis().min(u128::from(u64::MAX)) as u64
}

/// The caps a foreign backend reports before its player exists (tests, early registration):
/// no gapless, no DSP, DSD decoded by the backend itself.
#[cfg(test)]
pub(crate) fn minimal_caps() -> BackendCapsU {
    BackendCapsU {
        bit_perfect: super::backend_types::BitPerfectU::Unsupported,
        gapless: false,
        crossfade: super::backend_types::CrossfadeModeU::None,
        peq_stage: super::backend_types::PeqStageU::None,
        dsd: super::backend_types::DsdModeU::PcmConvert,
        hw_volume: false,
        video: false,
    }
}

#[cfg(test)]
#[path = "backend_tests.rs"]
mod tests;
