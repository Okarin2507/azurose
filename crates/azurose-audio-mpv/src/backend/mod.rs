//! `MpvBackend`: libmpv plus Direct ALSA behind the engine's [`PlaybackBackend`] contract.
//!
//! Everything hardware- and libmpv-specific that the engine used to drive directly lives here:
//!
//! * the main [`MpvEngine`] and its event stream,
//! * the spare-instance crossfade manager ([`crossfade`]), moved out of
//!   `azurose-engine/src/crossfade/manager.rs`,
//! * Direct ALSA: card reservation, the hardware mixer, the PipeWire volume bridge and the
//!   bit-perfect verdict ([`direct`]),
//! * output enumeration, the PEQ/ReplayGain stages and volume/mute staging.
//!
//! The backend owns a worker thread ([`worker`]): it awaits the mpv and bridge channels and
//! **pushes** every event into the sink the engine installed at `start`. The engine never polls.
//! It keeps the decisions: which item plays, when a crossfade starts, which duplicate samples are
//! dropped from the menu. The backend executes them and reports back.

mod crossfade;
#[cfg(target_os = "linux")]
mod devices;
#[cfg(target_os = "windows")]
#[path = "devices_windows.rs"]
mod devices;
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
#[path = "devices_stub.rs"]
mod devices;
#[cfg(target_os = "linux")]
mod direct;
#[cfg(target_os = "windows")]
#[path = "direct_windows/mod.rs"]
mod direct;
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
#[path = "direct_stub.rs"]
mod direct;
mod events;
mod stage;
#[cfg(test)]
mod tests;
#[cfg(any(target_os = "windows", test))]
mod wasapi;
mod worker;
mod worker_guard;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use azurose_core::backend::{
    BackendCaps, BackendEventSink, BackendFuture, BitPerfect, CrossfadeMode, CrossfadeSwap, DsdMode,
    DspChain, FadeStep, MediaItem, OutputChange, OutputError, OutputInfo, OutputRequest,
    OutputStatus, PeqStage, PlaybackBackend, VideoSurface, VolumeApply,
};
use tokio::sync::{mpsc, oneshot};

use worker::{BackendWorker, Command};

/// How long the worker runtime may take to drain abandoned blocking tasks after the loop ends.
const WORKER_RUNTIME_SHUTDOWN: Duration = Duration::from_secs(1);
/// How long `Drop` waits for the worker thread before detaching it.
const BACKEND_JOIN_TIMEOUT: Duration = Duration::from_secs(2);

/// The mpv audio path: one worker thread, one event sink, no polling.
pub struct MpvBackend {
    commands: mpsc::UnboundedSender<Command>,
    running: Arc<AtomicBool>,
    current_is_http: Arc<AtomicBool>,
    video_supported: Arc<AtomicBool>,
    /// Set once the worker answered `Shutdown`; `Drop` then only reaps the thread.
    shutdown_done: Arc<AtomicBool>,
    /// Joined when the handle drops so the worker thread does not outlive the backend.
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Default for MpvBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl MpvBackend {
    /// Builds the backend with no engine running yet; the host calls
    /// [`PlaybackBackend::start`] and then [`PlaybackBackend::select_output`].
    pub fn new() -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        let (commands, command_rx) = mpsc::unbounded_channel();
        let running = Arc::new(AtomicBool::new(false));
        let current_is_http = Arc::new(AtomicBool::new(false));
        let video_supported = Arc::new(AtomicBool::new(false));
        let worker = BackendWorker::new(
            crate::mpv_engine::MpvEngine::new(tx),
            rx,
            commands.clone(),
            command_rx,
            Arc::clone(&running),
            Arc::clone(&current_is_http),
            Arc::clone(&video_supported),
        );
        let thread = std::thread::Builder::new()
            .name("azurose-backend".to_owned())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("create the backend runtime");
                // Catch a worker panic so the runtime's blocking tasks are still bounded:
                // dropping a runtime waits for `spawn_blocking` tasks without a limit.
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    runtime.block_on(worker.run());
                }));
                // The loop is over, but a `spawn_blocking` task (a tag read, a mixer poll) may
                // still be running. Bound the drain so an abandoned task cannot keep the
                // worker thread, and a host's join, alive.
                runtime.shutdown_timeout(WORKER_RUNTIME_SHUTDOWN);
                if let Err(payload) = result {
                    std::panic::resume_unwind(payload);
                }
            })
            .expect("spawn the backend thread");
        Self {
            commands,
            running,
            current_is_http,
            video_supported,
            shutdown_done: Arc::new(AtomicBool::new(false)),
            thread: Some(thread),
        }
    }
}

impl Drop for MpvBackend {
    fn drop(&mut self) {
        let Some(thread) = self.thread.take() else {
            return;
        };
        // A clean `shutdown()` already stopped the worker; do not run the teardown twice.
        if !self.shutdown_done.load(Ordering::Acquire) {
            let _ = self.commands.send(Command::Shutdown(oneshot_sender()));
        }
        // Never join unbounded: `Drop` may run on a tokio worker thread, and a stuck libmpv
        // or ALSA call must not wedge it. The worker thread is detached after the bound.
        join_bounded(thread, BACKEND_JOIN_TIMEOUT);
    }
}

/// Joins `thread`, but gives up after `timeout` and detaches it (a helper thread keeps
/// waiting on the join so nothing is blocked).
fn join_bounded(thread: std::thread::JoinHandle<()>, timeout: Duration) {
    if thread.is_finished() {
        let _ = thread.join();
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("azurose-backend-join".to_owned())
        .spawn(move || {
            let _ = thread.join();
            let _ = tx.send(());
        });
    if spawned.is_err() {
        // No helper thread could be spawned; dropping the handle detaches the worker.
        return;
    }
    let _ = rx.recv_timeout(timeout);
}

/// A reply nobody waits for (drop at shutdown).
fn oneshot_sender() -> oneshot::Sender<()> {
    let (tx, _rx) = oneshot::channel();
    tx
}

impl PlaybackBackend for MpvBackend {
    fn caps(&self) -> BackendCaps {
        BackendCaps {
            bit_perfect: if cfg!(target_os = "linux") {
                BitPerfect::Verified
            } else if cfg!(target_os = "windows") {
                BitPerfect::Unverified
            } else {
                BitPerfect::Unsupported
            },
            gapless: true,
            crossfade: CrossfadeMode::EngineSpare,
            peq_stage: PeqStage::Backend,
            dsd: DsdMode::None,
            hw_volume: cfg!(any(target_os = "linux", target_os = "windows")),
            video: true,
        }
    }

    fn start(&mut self, events: BackendEventSink) {
        let _ = self.commands.send(Command::Start(events));
    }

    fn is_running(&self) -> bool {
        self.running.load(Ordering::Acquire)
    }

    fn ensure_running(&mut self) -> bool {
        let (tx, rx) = std::sync::mpsc::sync_channel(0);
        if self.commands.send(Command::EnsureRunning(tx)).is_err() {
            return false;
        }
        rx.recv().unwrap_or(false)
    }

    fn select_output(
        &mut self,
        request: OutputRequest,
    ) -> BackendFuture<'_, Result<OutputChange, OutputError>> {
        let (tx, rx) = oneshot::channel();
        let _ = self.commands.send(Command::SelectOutput(request, tx));
        Box::pin(async move {
            rx.await.unwrap_or(Err(OutputError::Backend(
                "the audio backend is not running".to_owned(),
            )))
        })
    }

    fn outputs(&mut self) -> BackendFuture<'_, Vec<OutputInfo>> {
        let (tx, rx) = oneshot::channel();
        let _ = self.commands.send(Command::Outputs(tx));
        Box::pin(async move { rx.await.unwrap_or_default() })
    }

    fn status(&mut self) -> BackendFuture<'_, OutputStatus> {
        let (tx, rx) = oneshot::channel();
        let _ = self.commands.send(Command::Status(tx));
        Box::pin(async move { rx.await.unwrap_or_default() })
    }

    fn saved_output_replacement(&self, saved: &str) -> Option<String> {
        direct::saved_device_replacement(saved)
    }

    fn wait_for_card_free(&mut self) -> BackendFuture<'_, Result<(), Vec<String>>> {
        let (tx, rx) = oneshot::channel();
        let _ = self.commands.send(Command::WaitForCardFree(tx));
        Box::pin(async move { rx.await.unwrap_or(Ok(())) })
    }

    fn load(&mut self, item: MediaItem, start: Duration, autoplay: bool) {
        let _ = self.commands.send(Command::Load(item, start, autoplay));
    }

    fn set_next(&mut self, item: Option<MediaItem>) {
        let _ = self.commands.send(Command::SetNext(item));
    }

    fn is_stream(&self) -> bool {
        self.current_is_http.load(Ordering::Acquire)
    }

    fn set_paused(&mut self, paused: bool) {
        let _ = self.commands.send(Command::SetPaused(paused));
    }

    fn toggle_pause(&mut self) {
        let _ = self.commands.send(Command::TogglePause);
    }

    fn seek(&mut self, pos: Duration) {
        let _ = self.commands.send(Command::Seek(pos));
    }

    fn stop(&mut self) {
        let _ = self.commands.send(Command::Stop);
    }

    fn set_volume(&mut self, linear: f64) -> VolumeApply {
        let (tx, rx) = std::sync::mpsc::sync_channel(0);
        if self.commands.send(Command::SetVolume(linear, tx)).is_err() {
            return VolumeApply::Applied;
        }
        rx.recv().unwrap_or(VolumeApply::Applied)
    }

    fn set_mute(&mut self, muted: bool) {
        let _ = self.commands.send(Command::SetMute(muted));
    }

    fn set_dsp(&mut self, chain: DspChain) {
        let _ = self.commands.send(Command::SetDsp(chain));
    }

    fn set_poll_interval(&mut self, interval: Duration) {
        let _ = self.commands.send(Command::SetPollInterval(interval));
    }

    fn begin_crossfade(
        &mut self,
        next: MediaItem,
        dur: Duration,
    ) -> BackendFuture<'_, Result<(), String>> {
        let (tx, rx) = oneshot::channel();
        let _ = self.commands.send(Command::BeginCrossfade(next, dur, tx));
        Box::pin(async move {
            rx.await
                .unwrap_or_else(|_| Err("the audio backend is not running".to_owned()))
        })
    }

    fn step_crossfade(&mut self, base_vol: f64) -> FadeStep {
        let (tx, rx) = std::sync::mpsc::sync_channel(0);
        if self
            .commands
            .send(Command::StepCrossfade(base_vol, tx))
            .is_err()
        {
            return FadeStep::Inactive;
        }
        rx.recv().unwrap_or(FadeStep::Inactive)
    }

    fn complete_crossfade(&mut self, base_vol: f64, muted: bool) -> Option<CrossfadeSwap> {
        let (tx, rx) = std::sync::mpsc::sync_channel(0);
        if self
            .commands
            .send(Command::CompleteCrossfade(base_vol, muted, tx))
            .is_err()
        {
            return None;
        }
        rx.recv().unwrap_or(None)
    }

    fn cancel_crossfade(&mut self, restore_vol: f64, muted: bool) {
        let _ = self
            .commands
            .send(Command::CancelCrossfade(restore_vol, muted));
    }

    fn tick(&mut self) -> BackendFuture<'_, ()> {
        let (tx, rx) = oneshot::channel();
        let _ = self.commands.send(Command::Tick(tx));
        Box::pin(async move {
            let _ = rx.await;
        })
    }

    fn shutdown(&mut self) -> BackendFuture<'_, ()> {
        let commands = self.commands.clone();
        let shutdown_done = Arc::clone(&self.shutdown_done);
        Box::pin(async move {
            if shutdown_done.load(Ordering::Acquire) {
                return;
            }
            let (tx, rx) = oneshot::channel();
            // Send even when `running` is false: an `Exited` or a failed start must still
            // release the Direct card and tear the bridge down.
            if commands.send(Command::Shutdown(tx)).is_ok() {
                let _ = rx.await;
                shutdown_done.store(true, Ordering::Release);
            }
        })
    }

    fn supports_video(&self) -> bool {
        self.video_supported.load(Ordering::Acquire)
    }

    fn enable_video(&mut self, max_height: u32) -> Result<Arc<dyn VideoSurface>, String> {
        let (tx, rx) = std::sync::mpsc::sync_channel(0);
        let _ = self.commands.send(Command::EnableVideo(max_height, tx));
        rx.recv()
            .unwrap_or_else(|_| Err("the audio backend is not running".to_owned()))
    }

    fn disable_video(&mut self) {
        let _ = self.commands.send(Command::DisableVideo);
    }

    fn set_video_max_height(&mut self, max_height: u32) {
        let _ = self.commands.send(Command::SetVideoMaxHeight(max_height));
    }
}

fn peq_specs(bands: &[azurose_core::backend::PeqBandSpec]) -> Vec<crate::mpv_engine::PeqFilterSpec> {
    bands
        .iter()
        .map(|b| crate::mpv_engine::PeqFilterSpec {
            enabled: b.enabled,
            kind: match b.filter_type {
                azurose_core::PeqFilterType::Pk => crate::mpv_engine::PeqFilterKind::Pk,
                azurose_core::PeqFilterType::Lsq => crate::mpv_engine::PeqFilterKind::Lsq,
                azurose_core::PeqFilterType::Hsq => crate::mpv_engine::PeqFilterKind::Hsq,
                azurose_core::PeqFilterType::Lp => crate::mpv_engine::PeqFilterKind::Lp,
                azurose_core::PeqFilterType::Hp => crate::mpv_engine::PeqFilterKind::Hp,
            },
            freq: b.freq,
            gain: b.gain,
            q: b.q,
        })
        .collect()
}
