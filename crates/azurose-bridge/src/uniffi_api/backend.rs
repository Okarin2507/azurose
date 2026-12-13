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
    VolumeApply,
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
            Some(core) => (self.sink)(core),
            None => tracing::trace!(kind = %kind, "dropping unknown backend event kind"),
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
    /// Whether the backend can draw decoded video (P10; false until then).
    fn supports_video(&self) -> bool;
}

/// Unit for foreign methods that succeed with no payload (`Result<UnitU, _>` reads better in
/// Kotlin than a record with no fields).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct UnitU {}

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
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(backend))) {
                Ok(value) => Some(value),
                Err(panic) => {
                    let message = panic
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                        .unwrap_or_else(|| "unknown panic".to_owned());
                    tracing::error!(
                        message,
                        "foreign backend call panicked; treating as failure"
                    );
                    None
                }
            }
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
        BackendCaps::from(self.inner.caps())
    }

    fn start(&mut self, events: BackendEventSink) {
        set_active_sink(Arc::clone(&events));
        self.inner
            .start(Arc::new(BackendEventSinkImpl { sink: events }));
    }

    fn is_running(&self) -> bool {
        self.inner.is_running()
    }

    fn ensure_running(&mut self) -> bool {
        self.inner.ensure_running()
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
        self.inner.saved_output_replacement(saved.to_owned())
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
        self.inner
            .load(MediaItemU::from(&item), duration_ms_u64(start), autoplay);
    }

    fn set_next(&mut self, item: Option<MediaItem>) {
        self.inner.set_next(item.as_ref().map(MediaItemU::from));
    }

    fn is_stream(&self) -> bool {
        self.inner.is_stream()
    }

    fn set_paused(&mut self, paused: bool) {
        self.inner.set_paused(paused);
    }

    fn toggle_pause(&mut self) {
        self.inner.toggle_pause();
    }

    fn seek(&mut self, pos: Duration) {
        self.inner.seek(duration_ms_u64(pos));
    }

    fn stop(&mut self) {
        self.inner.stop();
    }

    fn set_volume(&mut self, linear: f64) -> VolumeApply {
        VolumeApply::from(self.inner.set_volume(linear))
    }

    fn set_mute(&mut self, muted: bool) {
        self.inner.set_mute(muted);
    }

    fn set_dsp(&mut self, chain: DspChain) {
        self.inner.set_dsp(DspChainU::from(&chain));
    }

    fn set_poll_interval(&mut self, interval: Duration) {
        self.inner.set_poll_interval(duration_ms_u64(interval));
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
        FadeStep::from(self.inner.step_crossfade(base_vol))
    }

    fn complete_crossfade(&mut self, base_vol: f64, muted: bool) -> Option<CrossfadeSwap> {
        self.inner
            .complete_crossfade(base_vol, muted)
            .map(CrossfadeSwap::from)
    }

    fn cancel_crossfade(&mut self, restore_vol: f64, muted: bool) {
        self.inner.cancel_crossfade(restore_vol, muted);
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
        self.inner.supports_video()
    }
    // `enable_video` keeps the core default (`Err`): caps().video is false until P10, and a
    // foreign backend that one day flips it must also grow a surface channel — WP10's design.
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
mod tests {
    use super::*;
    use crate::uniffi_api::backend_event::BackendEventU;
    use azurose_core::backend::BackendEvent;
    use std::sync::Mutex as StdMutex;

    /// A foreign backend implemented in Rust: proves the trait is implementable and drivable
    /// from the wrapper without a JVM (the identity test in `tests/uniffi.rs` uses the same
    /// shape against the real engine).
    struct MockBackend {
        events: StdMutex<Vec<String>>,
        paused: StdMutex<bool>,
    }

    impl MockBackend {
        fn new() -> Self {
            Self {
                events: StdMutex::new(Vec::new()),
                paused: StdMutex::new(false),
            }
        }
    }

    impl MobilePlaybackBackend for MockBackend {
        fn caps(&self) -> BackendCapsU {
            minimal_caps()
        }
        fn start(&self, sink: Arc<dyn EngineBackendEventSink>) {
            let mut e = BackendEventU::new("pause");
            e.paused = Some(false);
            sink.on_event(e);
            self.events.lock().unwrap().push("start".to_owned());
        }
        fn is_running(&self) -> bool {
            true
        }
        fn ensure_running(&self) -> bool {
            true
        }
        fn select_output(&self, _request: OutputRequestU) -> Result<OutputChangeU, OutputErrorU> {
            Err(OutputErrorU::Busy {
                holders: vec!["other-app".to_owned()],
            })
        }
        fn outputs(&self) -> Vec<OutputInfoU> {
            Vec::new()
        }
        fn status(&self) -> OutputStatusU {
            OutputStatusU {
                direct_active: false,
                bit_perfect_kind: super::super::backend_output::BitPerfectKindU::Unknown,
                bit_perfect_text: String::new(),
                volume_hint: String::new(),
                mixer_control: None,
                bridge_node_id: None,
                input: None,
                output: None,
            }
        }
        fn saved_output_replacement(&self, _saved: String) -> Option<String> {
            None
        }
        fn wait_for_card_free(&self) -> Result<UnitU, OutputErrorU> {
            Err(OutputErrorU::Busy {
                holders: vec!["other-app".to_owned()],
            })
        }
        fn load(&self, item: MediaItemU, _start_ms: u64, _autoplay: bool) {
            self.events
                .lock()
                .unwrap()
                .push(format!("load:{}", item.key));
        }
        fn set_next(&self, _item: Option<MediaItemU>) {}
        fn is_stream(&self) -> bool {
            false
        }
        fn set_paused(&self, paused: bool) {
            *self.paused.lock().unwrap() = paused;
        }
        fn toggle_pause(&self) {}
        fn seek(&self, _position_ms: u64) {}
        fn stop(&self) {}
        fn set_volume(&self, _linear: f64) -> VolumeApplyU {
            VolumeApplyU::Applied
        }
        fn set_mute(&self, _muted: bool) {}
        fn set_dsp(&self, _chain: DspChainU) {}
        fn set_poll_interval(&self, _interval_ms: u64) {}
        fn begin_crossfade(&self, _next: MediaItemU, _duration_ms: u64) -> Result<UnitU, ForeignCallErrorU> {
            Ok(UnitU {})
        }
        fn step_crossfade(&self, _base_vol: f64) -> FadeStepU {
            FadeStepU::Inactive
        }
        fn complete_crossfade(&self, _base_vol: f64, _muted: bool) -> Option<CrossfadeSwapU> {
            None
        }
        fn cancel_crossfade(&self, _restore_vol: f64, _muted: bool) {}
        fn tick(&self) {}
        fn shutdown(&self) {}
        fn supports_video(&self) -> bool {
            false
        }
    }

    #[test]
    fn wrapper_forwards_calls_and_events() {
        use azurose_core::backend::MediaItem as CoreItem;
        let mock = Arc::new(MockBackend::new());
        let mut backend = ForeignBackend::new(mock.clone());
        let seen = Arc::new(StdMutex::new(Vec::new()));
        let seen2 = Arc::clone(&seen);
        backend.start(Arc::new(move |event: BackendEvent| {
            seen2.lock().unwrap().push(format!("{event:?}"));
        }));
        assert_eq!(mock.events.lock().unwrap().as_slice(), ["start"]);
        assert_eq!(
            seen.lock().unwrap().len(),
            1,
            "start pushed one event to the engine"
        );
        assert!(seen.lock().unwrap()[0].contains("Pause(false)"));

        backend.load(
            CoreItem::local("/m/a.flac", "/m/a.flac"),
            Duration::from_millis(250),
            true,
        );
        assert_eq!(
            mock.events.lock().unwrap().last().map(String::as_str),
            Some("load:/m/a.flac")
        );
        backend.set_paused(true);
        assert!(*mock.paused.lock().unwrap());

        // The async surface rejects with the structured busy holders intact.
        let result = futures_block_on(backend.select_output(OutputRequest {
            id: azurose_core::backend::OutputId::SystemDefault,
            mode: azurose_core::backend::OutputMode::Shared,
            live: false,
            playing: false,
            volume: 1.0,
            muted: false,
            follow_system_volume: false,
        }));
        assert_eq!(
            result.unwrap_err(),
            OutputError::Busy {
                holders: vec!["other-app".to_owned()]
            }
        );
    }

    fn futures_block_on<F: std::future::Future>(future: F) -> F::Output {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("test runtime");
        runtime.block_on(future)
    }
}
