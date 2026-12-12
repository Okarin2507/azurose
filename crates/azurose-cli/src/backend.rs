//! A deterministic, hardware-free `PlaybackBackend` for `--backend silent`.
//!
//! `SilentBackend` in `azurose-core` accepts every call and reports nothing, so the engine never
//! sees a track end. Integration tests need a backend that advances a virtual playhead: this one
//! reports `Duration`, streams `Position` at the engine's poll interval, and pushes `Ended` when
//! the current track reaches its duration. It owns one thread and never opens a device.
//!
//! Track durations come from the library: the CLI fills [`SimBackend::durations`] before it sends
//! `PlaySource`, keyed by the runtime key the engine hands back in `MediaItem`. Unknown keys fall
//! back to [`FALLBACK_DURATION_S`].

use std::collections::HashMap;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use azurose_engine::backend::{
    BackendCaps, BackendEvent, BackendEventSink, BackendFuture, BitPerfectKind, BitPerfectStatus,
    CrossfadeSwap, DspChain, FadeStep, MediaItem, OutputChange, OutputError, OutputInfo,
    OutputRequest, OutputStatus, PlaybackBackend, VolumeApply,
};

/// How long a track the CLI does not know plays before `Ended`.
const FALLBACK_DURATION_S: f64 = 10.0;
/// How often the worker wakes to advance the virtual playhead.
const TICK: Duration = Duration::from_millis(10);
const MIN_POLL: Duration = Duration::from_millis(20);
const MAX_POLL: Duration = Duration::from_secs(1);

/// Track durations keyed by runtime key, shared with the CLI.
pub(crate) type DurationTable = Arc<Mutex<HashMap<String, f64>>>;

enum SimCommand {
    Start(BackendEventSink),
    Load {
        key: String,
        start: f64,
        autoplay: bool,
    },
    Paused(bool),
    Toggle,
    Seek(f64),
    Stop,
    Poll(Duration),
    Shutdown,
}

struct Worker {
    sink: Option<BackendEventSink>,
    position: f64,
    duration: f64,
    playing: bool,
    poll: Duration,
    since_emit: Duration,
    last_tick: Instant,
}

impl Worker {
    fn new() -> Self {
        Self {
            sink: None,
            position: 0.0,
            duration: 0.0,
            playing: false,
            poll: Duration::from_millis(250),
            since_emit: Duration::ZERO,
            last_tick: Instant::now(),
        }
    }

    fn emit(&self, event: BackendEvent) {
        if let Some(sink) = &self.sink {
            sink(event);
        }
    }

    fn load(&mut self, start: f64, autoplay: bool, duration: f64) {
        self.duration = duration.max(0.05);
        self.position = start.clamp(0.0, self.duration);
        self.playing = autoplay;
        self.since_emit = self.poll;
        self.last_tick = Instant::now();
        self.emit(BackendEvent::Duration(self.duration));
        self.emit(BackendEvent::FileLoaded);
        self.emit(BackendEvent::Position(self.position));
        if !autoplay {
            self.emit(BackendEvent::Pause(true));
        }
    }

    fn advance(&mut self) {
        let now = Instant::now();
        let elapsed = now.saturating_duration_since(self.last_tick);
        self.last_tick = now;
        if !self.playing {
            return;
        }
        self.position += elapsed.as_secs_f64();
        self.since_emit += elapsed;
        if self.position >= self.duration {
            self.position = self.duration;
            self.playing = false;
            self.emit(BackendEvent::Position(self.position));
            self.emit(BackendEvent::Ended);
            return;
        }
        if self.since_emit >= self.poll {
            self.since_emit = Duration::ZERO;
            self.emit(BackendEvent::Position(self.position));
        }
    }
}

/// The silent backend: see the module docs.
pub(crate) struct SimBackend {
    tx: Option<Sender<SimCommand>>,
    thread: Option<JoinHandle<()>>,
    durations: DurationTable,
    output_status: OutputStatus,
}

impl SimBackend {
    pub(crate) fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let durations = Arc::new(Mutex::new(HashMap::new()));
        let worker_durations = Arc::clone(&durations);
        let thread = std::thread::Builder::new()
            .name("azurose-cli-sim".to_owned())
            .spawn(move || run_worker(rx, Worker::new(), worker_durations))
            .expect("spawn the silent backend thread");
        Self {
            tx: Some(tx),
            thread: Some(thread),
            durations,
            output_status: OutputStatus::default(),
        }
    }

    /// The key → duration table the engine's `MediaItem::key` values resolve against.
    pub(crate) fn durations(&self) -> DurationTable {
        Arc::clone(&self.durations)
    }

    fn send(&self, command: SimCommand) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(command);
        }
    }

    fn stop_worker(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(SimCommand::Shutdown);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Default for SimBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for SimBackend {
    fn drop(&mut self) {
        self.stop_worker();
    }
}

fn run_worker(rx: mpsc::Receiver<SimCommand>, mut worker: Worker, durations: DurationTable) {
    loop {
        match rx.recv_timeout(TICK) {
            Ok(SimCommand::Start(sink)) => worker.sink = Some(sink),
            Ok(SimCommand::Load {
                key,
                start,
                autoplay,
            }) => {
                let duration = durations
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .get(&key)
                    .copied()
                    .unwrap_or(FALLBACK_DURATION_S);
                worker.load(start, autoplay, duration);
            }
            Ok(SimCommand::Paused(paused)) => {
                worker.playing = !paused;
                worker.since_emit = worker.poll;
                worker.last_tick = Instant::now();
                worker.emit(BackendEvent::Pause(paused));
            }
            Ok(SimCommand::Toggle) => {
                let paused = worker.playing;
                worker.playing = !paused;
                worker.since_emit = worker.poll;
                worker.last_tick = Instant::now();
                worker.emit(BackendEvent::Pause(paused));
            }
            Ok(SimCommand::Seek(pos)) => {
                worker.position = if worker.duration > 0.0 {
                    pos.clamp(0.0, worker.duration)
                } else {
                    pos.max(0.0)
                };
                worker.since_emit = worker.poll;
                worker.last_tick = Instant::now();
            }
            Ok(SimCommand::Stop) => {
                worker.playing = false;
                worker.position = 0.0;
                worker.emit(BackendEvent::Pause(true));
            }
            Ok(SimCommand::Poll(interval)) => {
                worker.poll = interval.clamp(MIN_POLL, MAX_POLL);
            }
            Ok(SimCommand::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
        worker.advance();
    }
}

/// Durations are installed by the CLI in the shared table before `PlaySource`; the worker reads
/// the table at `Load` time and copies the value, so the lock is never held across a callback.
impl PlaybackBackend for SimBackend {
    fn caps(&self) -> BackendCaps {
        BackendCaps::SILENT
    }

    fn start(&mut self, events: BackendEventSink) {
        self.send(SimCommand::Start(events));
    }

    fn is_running(&self) -> bool {
        true
    }

    fn ensure_running(&mut self) -> bool {
        true
    }

    /// Simulated output switching.
    ///
    /// * an id containing `fail` fails the switch, so the engine reports an output notice and the
    ///   CLI can exit 1 (`--device fail-me`);
    /// * a Direct id (`alsa/hw:...`) reports `direct_active: true`;
    /// * a Direct id containing `inactive` still succeeds but reports `direct_active: false`, the
    ///   "Direct did not become active" path the CLI must turn into exit 1.
    fn select_output(
        &mut self,
        request: OutputRequest,
    ) -> BackendFuture<'_, Result<OutputChange, OutputError>> {
        let id = request.id.as_setting().to_owned();
        if id.contains("fail") {
            return Box::pin(async move {
                Err(OutputError::Backend(format!(
                    "simulated output failure for {id}"
                )))
            });
        }
        let direct = request.id.is_direct();
        let active = direct && !id.contains("inactive");
        let bit_perfect = if active {
            BitPerfectStatus::new(BitPerfectKind::Perfect, "simulated Direct output")
        } else if direct {
            BitPerfectStatus::new(BitPerfectKind::Inactive, "simulated Direct card not held")
        } else {
            BitPerfectStatus::default()
        };
        self.output_status = OutputStatus {
            direct_active: active,
            bit_perfect,
            volume_hint: "simulated output".to_owned(),
            ..OutputStatus::default()
        };
        let status = self.output_status.clone();
        Box::pin(async move {
            Ok(OutputChange {
                status,
                volume: None,
                muted: None,
            })
        })
    }

    fn outputs(&mut self) -> BackendFuture<'_, Vec<OutputInfo>> {
        Box::pin(async { Vec::new() })
    }

    fn status(&mut self) -> BackendFuture<'_, OutputStatus> {
        Box::pin(async move { self.output_status.clone() })
    }

    fn saved_output_replacement(&self, _saved: &str) -> Option<String> {
        None
    }

    fn load(&mut self, item: MediaItem, start: Duration, autoplay: bool) {
        self.send(SimCommand::Load {
            key: item.key,
            start: start.as_secs_f64(),
            autoplay,
        });
    }

    fn set_next(&mut self, _item: Option<MediaItem>) {}

    fn set_paused(&mut self, paused: bool) {
        self.send(SimCommand::Paused(paused));
    }

    fn toggle_pause(&mut self) {
        self.send(SimCommand::Toggle);
    }

    fn seek(&mut self, pos: Duration) {
        self.send(SimCommand::Seek(pos.as_secs_f64()));
    }

    fn stop(&mut self) {
        self.send(SimCommand::Stop);
    }

    fn set_volume(&mut self, _linear: f64) -> VolumeApply {
        VolumeApply::Applied
    }

    fn set_mute(&mut self, _muted: bool) {}

    fn set_dsp(&mut self, _chain: DspChain) {}

    fn set_poll_interval(&mut self, interval: Duration) {
        self.send(SimCommand::Poll(interval));
    }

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
        Box::pin(async {
            self.stop_worker();
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    use azurose_engine::backend::{OutputId, OutputMode};

    fn request(id: OutputId) -> OutputRequest {
        OutputRequest {
            id,
            mode: OutputMode::Shared,
            live: false,
            playing: false,
            volume: 0.5,
            muted: false,
            follow_system_volume: false,
        }
    }

    #[tokio::test]
    async fn output_switch_simulates_shared_direct_inactive_and_failure() {
        let mut backend = SimBackend::new();
        let shared = backend
            .select_output(request(OutputId::Named("pipewire/sim".to_owned())))
            .await
            .expect("shared output");
        assert!(!shared.status.direct_active);

        let direct = backend
            .select_output(request(OutputId::DirectAlsa("alsa/hw:sim".to_owned())))
            .await
            .expect("direct output");
        assert!(direct.status.direct_active);

        let inactive = backend
            .select_output(request(OutputId::DirectAlsa("alsa/hw:inactive".to_owned())))
            .await
            .expect("inactive direct output");
        assert!(!inactive.status.direct_active);
        assert_eq!(inactive.status.bit_perfect.kind, BitPerfectKind::Inactive);

        let failed = backend
            .select_output(request(OutputId::Named("fail-me".to_owned())))
            .await;
        assert!(failed.is_err(), "an id containing `fail` must fail");
    }

    #[test]
    fn toggle_pause_flips_state_and_emits_pause() {
        let mut backend = SimBackend::new();
        let (tx, rx) = mpsc::channel();
        backend.start(Arc::new(move |event| {
            let _ = tx.send(event);
        }));
        backend.load(
            MediaItem::local("key", std::path::PathBuf::from("/tmp/sim.wav")),
            Duration::ZERO,
            true,
        );
        backend.toggle_pause();
        assert_eq!(next_pause(&rx), Some(true));
        backend.toggle_pause();
        assert_eq!(next_pause(&rx), Some(false));
    }

    fn next_pause(rx: &mpsc::Receiver<BackendEvent>) -> Option<bool> {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(BackendEvent::Pause(paused)) => return Some(paused),
                Ok(_) => {}
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return None,
            }
        }
        None
    }
}
