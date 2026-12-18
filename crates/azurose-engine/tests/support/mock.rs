#![allow(dead_code)]

//! Test utilities: a recording `PlaybackBackend` the engine tests drive without any audio.
//!
//! `MockBackend::new()` returns the backend and a [`MockHandle`] sharing its state: tests assert
//! the calls the engine made and push scripted [`BackendEvent`]s back.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use azurose_engine::backend::{
    BackendCaps, BackendErrorKind, BackendEvent, BackendEventSink, BackendFuture, BitPerfect,
    BitPerfectKind, BitPerfectStatus, CrossfadeMode, CrossfadeSwap, DsdMode, DspChain, FadeStep,
    MediaItem, OutputChange, OutputError, OutputId, OutputInfo, OutputMode, OutputRequest,
    OutputStatus, PeqStage, PlaybackBackend, StreamInfo, VolumeApply,
};

/// One call the engine made on the backend.
#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    Start,
    SelectOutput(OutputRequest),
    Outputs,
    Status,
    Load {
        item: MediaItem,
        start: Duration,
        autoplay: bool,
    },
    SetNext(Option<MediaItem>),
    SetPaused(bool),
    TogglePause,
    Seek(Duration),
    Stop,
    SetVolume(f64),
    SetMute(bool),
    SetDsp(DspChain),
    SetPollInterval(Duration),
    BeginCrossfade {
        item: MediaItem,
        dur: Duration,
    },
    StepCrossfade,
    CompleteCrossfade,
    CancelCrossfade {
        restore_vol: f64,
        muted: bool,
    },
    WaitForCardFree,
    Tick,
    Shutdown,
}

#[derive(Default)]
struct MockState {
    calls: Vec<Call>,
    sink: Option<BackendEventSink>,
    running: bool,
    caps: Option<BackendCaps>,
    output: OutputStatus,
    next_output: Option<Result<OutputChange, OutputError>>,
    card_free: Option<Result<(), Vec<String>>>,
    locked_volume: bool,
    crossfade_active: bool,
    next_key: Option<String>,
    fade_completes: bool,
    /// When set, `begin_crossfade` fails with this reason (a backend refusing the fade).
    crossfade_begin_error: Option<String>,
    emitted: Vec<BackendEvent>,
    /// Set by [`MockHandle::block_shutdown`]: the shutdown future reports entry here and waits for
    /// the release channel before completing, so a test can inspect what the engine persisted
    /// while the audio device is still held.
    shutdown_entered: Option<std::sync::mpsc::Sender<()>>,
    /// Awaited (not blocked on) by the shutdown future so the coordinator's signal arm stays
    /// pollable while a test holds the backend in shutdown.
    shutdown_release: Option<tokio::sync::oneshot::Receiver<()>>,
}

/// The recording backend. See the module docs.
pub struct MockBackend {
    state: Arc<Mutex<MockState>>,
}

/// The test side of a [`MockBackend`]: reads calls and emits scripted events.
#[derive(Clone)]
pub struct MockHandle {
    state: Arc<Mutex<MockState>>,
}

impl MockBackend {
    /// Builds the backend and its handle.
    pub fn new() -> (Self, MockHandle) {
        let state = Arc::new(Mutex::new(MockState {
            running: true,
            output: OutputStatus::default(),
            ..MockState::default()
        }));
        (
            Self {
                state: Arc::clone(&state),
            },
            MockHandle { state },
        )
    }

    fn with<R>(&self, f: impl FnOnce(&mut MockState) -> R) -> R {
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        f(&mut state)
    }
}

impl MockHandle {
    pub fn calls(&self) -> Vec<Call> {
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .calls
            .clone()
    }

    pub fn take_calls(&self) -> Vec<Call> {
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        std::mem::take(&mut state.calls)
    }

    pub fn clear_calls(&self) {
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .calls
            .clear();
    }

    /// Makes the next `shutdown` report that it was entered and then wait for the returned
    /// sender to be dropped or sent on. A test can inspect the persisted files while the audio
    /// device is still held.
    pub fn block_shutdown(
        &self,
    ) -> (
        std::sync::mpsc::Receiver<()>,
        tokio::sync::oneshot::Sender<()>,
    ) {
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = tokio::sync::oneshot::channel();
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        state.shutdown_entered = Some(entered_tx);
        state.shutdown_release = Some(release_rx);
        (entered_rx, release_tx)
    }

    /// Pushes a scripted event to the engine through the sink it installed at `start`.
    pub fn emit(&self, event: BackendEvent) {
        let sink = {
            let state = self.state.lock().unwrap_or_else(|p| p.into_inner());
            state.sink.clone()
        };
        if let Some(sink) = sink {
            sink(event);
        } else {
            // The coordinator installs the sink during startup; wait briefly instead of panicking
            // in a timing-sensitive test.
            for _ in 0..200 {
                std::thread::sleep(Duration::from_millis(5));
                let sink = self
                    .state
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .sink
                    .clone();
                if let Some(sink) = sink {
                    sink(event);
                    return;
                }
            }
            panic!("the engine never started the mock backend");
        }
    }

    pub fn emitted(&self) -> Vec<BackendEvent> {
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .emitted
            .clone()
    }

    pub fn set_caps(&self, caps: BackendCaps) {
        self.state.lock().unwrap_or_else(|p| p.into_inner()).caps = Some(caps);
    }

    pub fn set_output_status(&self, status: OutputStatus) {
        self.state.lock().unwrap_or_else(|p| p.into_inner()).output = status;
    }

    pub fn set_next_output(&self, next: Result<OutputChange, OutputError>) {
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .next_output = Some(next);
    }

    /// The answer `wait_for_card_free` gives (default: free).
    pub fn set_card_free(&self, free: Result<(), Vec<String>>) {
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .card_free = Some(free);
    }

    pub fn set_locked_volume(&self, locked: bool) {
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .locked_volume = locked;
    }

    pub fn set_crossfade_completes(&self, completes: bool) {
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .fade_completes = completes;
    }

    /// Makes the next `begin_crossfade` calls fail with `reason` (the backend not fading).
    pub fn set_crossfade_begin_error(&self, reason: Option<&str>) {
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .crossfade_begin_error = reason.map(str::to_owned);
    }

    pub fn is_crossfading(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .crossfade_active
    }
}

impl PlaybackBackend for MockBackend {
    fn caps(&self) -> BackendCaps {
        self.with(|state| {
            state.caps.unwrap_or(BackendCaps {
                bit_perfect: BitPerfect::Verified,
                gapless: true,
                crossfade: CrossfadeMode::EngineSpare,
                peq_stage: PeqStage::Backend,
                dsd: DsdMode::None,
                hw_volume: false,
                video: false,
            })
        })
    }

    fn start(&mut self, events: BackendEventSink) {
        self.with(|state| {
            state.sink = Some(events);
            state.running = true;
            state.calls.push(Call::Start);
        });
    }

    fn is_running(&self) -> bool {
        self.with(|state| state.running)
    }

    fn ensure_running(&mut self) -> bool {
        self.with(|state| {
            state.running = true;
        });
        true
    }

    fn select_output(
        &mut self,
        request: OutputRequest,
    ) -> BackendFuture<'_, Result<OutputChange, OutputError>> {
        let response = self.with(|state| {
            state.calls.push(Call::SelectOutput(request.clone()));
            state.next_output.clone().unwrap_or_else(|| {
                Ok(OutputChange {
                    status: state.output.clone(),
                    volume: None,
                    muted: None,
                })
            })
        });
        Box::pin(async move { response })
    }

    fn outputs(&mut self) -> BackendFuture<'_, Vec<OutputInfo>> {
        self.with(|state| state.calls.push(Call::Outputs));
        Box::pin(async { vec![output_info()] })
    }

    fn status(&mut self) -> BackendFuture<'_, OutputStatus> {
        let status = self.with(|state| {
            state.calls.push(Call::Status);
            state.output.clone()
        });
        Box::pin(async move { status })
    }

    fn saved_output_replacement(&self, _saved: &str) -> Option<String> {
        None
    }

    fn wait_for_card_free(&mut self) -> BackendFuture<'_, Result<(), Vec<String>>> {
        let response = self.with(|state| {
            state.calls.push(Call::WaitForCardFree);
            state.card_free.clone().unwrap_or(Ok(()))
        });
        Box::pin(async move { response })
    }

    fn load(&mut self, item: MediaItem, start: Duration, autoplay: bool) {
        self.with(|state| {
            state.calls.push(Call::Load {
                item,
                start,
                autoplay,
            });
        });
    }

    fn set_next(&mut self, item: Option<MediaItem>) {
        self.with(|state| {
            state.next_key = item.as_ref().map(|i| i.key.clone());
            state.calls.push(Call::SetNext(item));
        });
    }

    fn is_stream(&self) -> bool {
        false
    }

    fn set_paused(&mut self, paused: bool) {
        self.with(|state| state.calls.push(Call::SetPaused(paused)));
    }

    fn toggle_pause(&mut self) {
        self.with(|state| state.calls.push(Call::TogglePause));
    }

    fn seek(&mut self, pos: Duration) {
        self.with(|state| state.calls.push(Call::Seek(pos)));
    }

    fn stop(&mut self) {
        self.with(|state| state.calls.push(Call::Stop));
    }

    fn set_volume(&mut self, linear: f64) -> VolumeApply {
        self.with(|state| {
            state.calls.push(Call::SetVolume(linear));
            if state.locked_volume {
                VolumeApply::Locked
            } else {
                VolumeApply::Applied
            }
        })
    }

    fn set_mute(&mut self, muted: bool) {
        self.with(|state| state.calls.push(Call::SetMute(muted)));
    }

    fn set_dsp(&mut self, chain: DspChain) {
        self.with(|state| state.calls.push(Call::SetDsp(chain)));
    }

    fn set_poll_interval(&mut self, interval: Duration) {
        self.with(|state| state.calls.push(Call::SetPollInterval(interval)));
    }

    fn begin_crossfade(
        &mut self,
        next: MediaItem,
        dur: Duration,
    ) -> BackendFuture<'_, Result<(), String>> {
        let key = next.key.clone();
        let failure = self.with(|state| {
            state.calls.push(Call::BeginCrossfade { item: next, dur });
            if state.crossfade_begin_error.is_none() {
                state.crossfade_active = true;
                state.next_key = Some(key);
            }
            state.crossfade_begin_error.clone()
        });
        Box::pin(async move {
            match failure {
                Some(reason) => Err(reason),
                None => Ok(()),
            }
        })
    }

    fn step_crossfade(&mut self, _base_vol: f64) -> FadeStep {
        let (completes, active) = self.with(|state| {
            state.calls.push(Call::StepCrossfade);
            (state.fade_completes, state.crossfade_active)
        });
        if !active {
            FadeStep::Inactive
        } else if completes {
            FadeStep::Completed
        } else {
            FadeStep::InProgress
        }
    }

    fn complete_crossfade(&mut self, _base_vol: f64, _muted: bool) -> Option<CrossfadeSwap> {
        self.with(|state| {
            state.calls.push(Call::CompleteCrossfade);
            state.crossfade_active = false;
            let key = state.next_key.clone()?;
            Some(CrossfadeSwap {
                key,
                position_s: Some(0.0),
                duration_s: None,
                stream: StreamInfo::default(),
            })
        })
    }

    fn cancel_crossfade(&mut self, restore_vol: f64, muted: bool) {
        self.with(|state| {
            state
                .calls
                .push(Call::CancelCrossfade { restore_vol, muted });
            state.crossfade_active = false;
        });
    }

    fn tick(&mut self) -> BackendFuture<'_, ()> {
        self.with(|state| state.calls.push(Call::Tick));
        Box::pin(async {})
    }

    fn shutdown(&mut self) -> BackendFuture<'_, ()> {
        let gate = self.with(|state| {
            state.calls.push(Call::Shutdown);
            state.running = false;
            state
                .shutdown_entered
                .take()
                .zip(state.shutdown_release.take())
        });
        Box::pin(async move {
            if let Some((entered, release)) = gate {
                let _ = entered.send(());
                let _ = release.await;
            }
        })
    }
}

fn output_info() -> OutputInfo {
    OutputInfo {
        id: "auto".to_owned(),
        label: "System Default".to_owned(),
        is_direct: false,
    }
}

/// A Direct output status the tests can push or return from `select_output`.
pub fn direct_status() -> OutputStatus {
    OutputStatus {
        direct_active: true,
        bit_perfect: BitPerfectStatus::new(BitPerfectKind::Perfect, "Bit-perfect"),
        volume_hint: "Volume sets the card's own PCM control".to_owned(),
        mixer_control: Some("PCM".to_owned()),
        bridge_node_id: None,
        audio_path: Default::default(),
    }
}

/// An output request for `id` with the test defaults.
pub fn output_request(id: OutputId) -> OutputRequest {
    OutputRequest {
        mode: if id.is_direct() {
            OutputMode::Direct
        } else {
            OutputMode::Shared
        },
        id,
        live: true,
        playing: false,
        volume: 0.5,
        muted: false,
        follow_system_volume: false,
    }
}

/// A backend error the tests can return from `select_output` or emit as an event.
pub fn playback_error(key: &str, reason: &str) -> BackendEvent {
    BackendEvent::Error {
        key: key.to_owned(),
        reason: reason.to_owned(),
        kind: BackendErrorKind::Playback,
        holders: Vec::new(),
    }
}

/// An output failure carrying the programs that hold the Direct card.
pub fn output_error(key: &str, reason: &str, holders: &[&str]) -> BackendEvent {
    BackendEvent::Error {
        key: key.to_owned(),
        reason: reason.to_owned(),
        kind: BackendErrorKind::Output,
        holders: holders.iter().map(|h| (*h).to_owned()).collect(),
    }
}
