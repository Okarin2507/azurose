//! The backend worker: one thread owns libmpv, Direct ALSA, the bridge and the spare stream.
//!
//! The engine-facing [`super::MpvBackend`] is only a command sender; every event the worker
//! observes (main/spare mpv, the PipeWire bridge, output status) is pushed through the
//! [`BackendEventSink`] as it happens. That is the WP3.3 push model: the coordinator `select!`
//! never polls for backend events.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use azurose_core::backend::{
    BackendErrorKind, BackendEvent, BackendEventSink, CrossfadeSwap, DspChain, FadeStep, MediaItem,
    OutputChange, OutputError, OutputInfo, OutputMode, OutputRequest, OutputStatus, VideoSurface,
    VolumeApply,
};
use azurose_core::replaygain::ReplayGainTags;
use tokio::sync::{mpsc, oneshot};
use tracing::info;

use super::crossfade::CrossfadeRuntime;
use super::direct::{self, DirectOutput};
use super::stage::target;
use super::worker_guard::bridge_rx_after_enter;
use crate::mpv_engine::{AudioPath, EngineEvent, MpvEngine};

/// How long mpv and the spare may take to shut down before the hardware release runs anyway.
pub(super) const AUDIO_SHUTDOWN: Duration = Duration::from_millis(1500);
/// Bound for releasing the Direct card/reservation and the bridge at shutdown.
const DIRECT_SHUTDOWN: Duration = Duration::from_secs(5);

/// One call from the engine to the worker.
pub(super) enum Command {
    Start(BackendEventSink),
    SelectOutput(
        OutputRequest,
        oneshot::Sender<Result<OutputChange, OutputError>>,
    ),
    Outputs(oneshot::Sender<Vec<OutputInfo>>),
    Status(oneshot::Sender<OutputStatus>),
    Load(MediaItem, Duration, bool),
    SetNext(Option<MediaItem>),
    SetPaused(bool),
    TogglePause,
    Seek(Duration),
    Stop,
    SetVolume(f64, std::sync::mpsc::SyncSender<VolumeApply>),
    SetMute(bool),
    SetDsp(DspChain),
    SetPollInterval(Duration),
    EnsureRunning(std::sync::mpsc::SyncSender<bool>),
    BeginCrossfade(MediaItem, Duration, oneshot::Sender<Result<(), String>>),
    StepCrossfade(f64, std::sync::mpsc::SyncSender<FadeStep>),
    CompleteCrossfade(f64, bool, std::sync::mpsc::SyncSender<Option<CrossfadeSwap>>),
    CancelCrossfade(f64, bool),
    WaitForCardFree(oneshot::Sender<Result<(), Vec<String>>>),
    Tick(oneshot::Sender<()>),
    EnableVideo(
        u32,
        std::sync::mpsc::SyncSender<Result<Arc<dyn VideoSurface>, String>>,
    ),
    DisableVideo,
    SetVideoMaxHeight(u32),
    Shutdown(oneshot::Sender<()>),
    /// A ReplayGain tag read finished off-thread.
    ItemGain { key: String, tags: ReplayGainTags },
    /// A `/proc` card-holder scan finished off-thread; report the output failure now.
    OutputFailure {
        key: String,
        reason: String,
        holders: Vec<String>,
    },
}

/// The worker's mutable state. Single-threaded: the worker thread owns it outright.
pub(super) struct BackendWorker {
    pub(super) engine: MpvEngine,
    pub(super) main_rx: Option<mpsc::UnboundedReceiver<EngineEvent>>,
    pub(super) spare_rx: Option<mpsc::UnboundedReceiver<EngineEvent>>,
    pub(super) bridge_rx: Option<direct::BridgeRx>,
    pub(super) events: Option<BackendEventSink>,
    /// Effective output setting (`"auto"`, `"pipewire/…"`, `"alsa/hw:…"`).
    pub(super) device: String,
    pub(super) mode: OutputMode,
    pub(super) volume: f64,
    pub(super) muted: bool,
    pub(super) dsp: DspChain,
    pub(super) poll_interval: Duration,
    pub(super) current: Option<MediaItem>,
    pub(super) next: Option<MediaItem>,
    pub(super) dsp_settle_at: Option<Instant>,
    pub(super) crossfade: CrossfadeRuntime,
    pub(super) direct: DirectOutput,
    pub(super) audio_path: AudioPath,
    pub(super) recovered_pinned: bool,
    pub(super) running: Arc<AtomicBool>,
    pub(super) current_is_http: Arc<AtomicBool>,
    pub(super) video_supported: Arc<AtomicBool>,
    pub(super) commands: mpsc::UnboundedSender<Command>,
    pub(super) command_rx: mpsc::UnboundedReceiver<Command>,
}

impl BackendWorker {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        engine: MpvEngine,
        main_rx: mpsc::UnboundedReceiver<EngineEvent>,
        commands: mpsc::UnboundedSender<Command>,
        command_rx: mpsc::UnboundedReceiver<Command>,
        running: Arc<AtomicBool>,
        current_is_http: Arc<AtomicBool>,
        video_supported: Arc<AtomicBool>,
    ) -> Self {
        Self {
            engine,
            main_rx: Some(main_rx),
            spare_rx: None,
            bridge_rx: None,
            events: None,
            device: "auto".to_owned(),
            mode: OutputMode::Shared,
            volume: 1.0,
            muted: false,
            dsp: DspChain::flat(),
            poll_interval: Duration::from_millis(500),
            current: None,
            next: None,
            dsp_settle_at: None,
            crossfade: CrossfadeRuntime::new(),
            direct: DirectOutput::new(),
            audio_path: AudioPath::default(),
            recovered_pinned: false,
            running,
            current_is_http,
            video_supported,
            commands,
            command_rx,
        }
    }

    pub(super) fn emit(&self, event: BackendEvent) {
        if let Some(sink) = &self.events {
            sink(event);
        }
    }

    /// The worker's main loop: commands and events are all awaited, never polled.
    pub(super) async fn run(mut self) {
        loop {
            let next = tokio::select! {
                cmd = self.command_rx.recv() => match cmd {
                    Some(cmd) => Selected::Command(cmd),
                    None => break,
                },
                evt = recv_opt(&mut self.main_rx) => match evt {
                    Some(evt) => Selected::Main(evt),
                    None => {
                        self.main_rx = None;
                        continue;
                    }
                },
                evt = recv_opt(&mut self.spare_rx) => match evt {
                    Some(evt) => Selected::Spare(evt),
                    None => {
                        self.spare_rx = None;
                        // The spare's dispatcher closed without an `Exited` we could handle.
                        if self.crossfade.is_active() {
                            self.fail_crossfade("spare stream closed");
                        }
                        self.crossfade.drop_dead_spare();
                        continue;
                    }
                },
                evt = recv_opt(&mut self.bridge_rx) => match evt {
                    Some(evt) => Selected::Bridge(evt),
                    None => {
                        self.bridge_rx = None;
                        Selected::Bridge(direct::BridgeEvent::Disconnected(
                            "bridge channel closed".to_owned(),
                        ))
                    }
                },
            };
            let stop = match next {
                Selected::Command(cmd) => self.handle_command(cmd).await,
                Selected::Main(evt) => {
                    self.handle_main_event(evt);
                    false
                }
                Selected::Spare(evt) => {
                    self.handle_spare_event(evt);
                    false
                }
                Selected::Bridge(evt) => {
                    self.handle_bridge_event(evt);
                    false
                }
            };
            if stop {
                break;
            }
        }
        self.running.store(false, Ordering::Release);
    }

    pub(super) async fn handle_command(&mut self, cmd: Command) -> bool {
        match cmd {
            Command::Start(sink) => self.events = Some(sink),
            Command::SelectOutput(request, reply) => {
                let outcome = self.select_output_impl(request).await;
                self.refresh_running();
                let _ = reply.send(outcome);
            }
            Command::Outputs(reply) => {
                let infos = self.outputs_impl().await;
                let _ = reply.send(infos);
            }
            Command::Status(reply) => {
                if self.direct.is_active() {
                    self.direct.refresh(&self.engine).await;
                }
                let _ = reply.send(self.status_sync());
            }
            Command::Load(item, start, autoplay) => self.load_item(item, start, autoplay),
            Command::SetNext(item) => self.set_next_item(item),
            Command::SetPaused(paused) => self.engine.set_paused(paused),
            Command::TogglePause => self.engine.toggle_pause(),
            Command::Seek(pos) => self.engine.seek(pos.as_secs_f64()),
            Command::Stop => self.stop_playback().await,
            Command::SetVolume(linear, reply) => {
                let _ = reply.send(self.set_volume_impl(linear));
            }
            Command::SetMute(muted) => self.set_mute_impl(muted),
            Command::SetDsp(chain) => {
                self.dsp = chain;
                self.apply_dsp_now();
            }
            Command::SetPollInterval(interval) => {
                self.poll_interval = interval.max(Duration::from_millis(100));
                self.engine.set_poll_interval(self.poll_interval);
                self.crossfade.set_poll_interval(self.poll_interval);
            }
            Command::EnsureRunning(reply) => {
                let ok = if self.engine.is_running() {
                    true
                } else if self.start_engine().is_ok() {
                    self.restore_next_slot();
                    true
                } else {
                    false
                };
                self.refresh_running();
                let _ = reply.send(ok);
            }
            Command::BeginCrossfade(next, dur, reply) => {
                let outcome = self.begin_crossfade_impl(next, dur).await;
                let _ = reply.send(outcome);
            }
            Command::StepCrossfade(base_vol, reply) => {
                let _ = reply.send(self.crossfade.step(&self.engine, base_vol));
            }
            Command::CompleteCrossfade(base_vol, muted, reply) => {
                let _ = reply.send(self.complete_crossfade_impl(base_vol, muted));
            }
            Command::CancelCrossfade(restore_vol, muted) => {
                self.crossfade.cancel(&self.engine, restore_vol, muted);
            }
            Command::WaitForCardFree(reply) => {
                let result = match self.direct.device() {
                    Some(device) => direct::wait_for_card_free(device).await,
                    None => Ok(()),
                };
                let _ = reply.send(result);
            }
            Command::Tick(reply) => {
                self.tick_impl().await;
                let _ = reply.send(());
            }
            Command::EnableVideo(max_height, reply) => {
                let result = self
                    .engine
                    .enable_video(max_height)
                    .map(|slot| slot as Arc<dyn VideoSurface>)
                    .map_err(|e| e.to_string());
                let _ = reply.send(result);
            }
            Command::DisableVideo => self.engine.disable_video(),
            Command::SetVideoMaxHeight(max_height) => self.engine.set_video_max_height(max_height),
            Command::Shutdown(reply) => {
                self.shutdown_impl().await;
                let _ = reply.send(());
                return true;
            }
            Command::ItemGain { key, tags } => self.apply_item_gain(&key, tags),
            Command::OutputFailure {
                key,
                reason,
                holders,
            } => self.emit(BackendEvent::Error {
                key,
                reason,
                kind: BackendErrorKind::Output,
                holders,
            }),
        }
        false
    }

    pub(super) async fn select_output_impl(
        &mut self,
        request: OutputRequest,
    ) -> Result<OutputChange, OutputError> {
        if !self.recovered_pinned {
            self.recovered_pinned = true;
            self.direct.recover_pinned().await;
        }
        // Stage the requested app volume before the engine starts, so the first hardware write
        // and mpv's first volume both use it.
        self.volume = request.volume.clamp(0.0, 1.0);
        self.muted = request.muted;
        let mut new_volume = None;
        let mut new_muted = None;
        // An output switch cannot keep a fade: the spare would go on fading on the old sink
        // while the engine has already forgotten the fade. Cancel it for both branches here,
        // before any device changes, so the engine and the backend always agree.
        self.crossfade.cancel(&self.engine, self.volume, self.muted);
        match &request.id {
            azurose_core::backend::OutputId::DirectAlsa(device) => {
                self.crossfade.shutdown_async().await;
                self.spare_rx = None;
                let old_bridge_rx = self.bridge_rx.take();
                let gain = self.current.as_ref().and_then(|item| item.gain);
                let entered = self
                    .direct
                    .enter(
                        &mut self.engine,
                        device,
                        &request,
                        self.dsp.replay_gain,
                        gain,
                    )
                    .await;
                let bridge_alive = self.direct.has_bridge();
                let (next_bridge_rx, entered) =
                    bridge_rx_after_enter(old_bridge_rx, entered, bridge_alive);
                self.bridge_rx = next_bridge_rx;
                entered?;
                self.device = device.clone();
                self.mode = OutputMode::Direct;
                if !self.engine.is_running() {
                    self.start_engine().map_err(OutputError::Backend)?;
                }
            }
            // A direct id declared by another platform's backend (Android `usb-direct`, e.g. via
            // a restored backup): this backend cannot open it. The engine's startup/switch
            // handling falls back to the system output for a refused direct request.
            azurose_core::backend::OutputId::Direct(_) => {
                return Err(OutputError::Unsupported(
                    "this direct output belongs to another platform's backend",
                ));
            }
            azurose_core::backend::OutputId::SystemDefault
            | azurose_core::backend::OutputId::Named(_) => {
                let device = request.id.as_setting().to_owned();
                if self.direct.is_active() || self.mode == OutputMode::Direct {
                    let restored = self
                        .direct
                        .leave(&mut self.engine, &device, request.live, request.playing)
                        .await;
                    self.bridge_rx = None;
                    if let Some(volume) = restored.volume
                        && (volume - self.volume).abs() > f64::EPSILON
                    {
                        self.volume = volume;
                        new_volume = Some(volume);
                    }
                    if let Some(muted) = restored.muted
                        && muted != self.muted
                    {
                        self.muted = muted;
                        new_muted = Some(muted);
                    }
                }
                self.device = device;
                self.mode = OutputMode::Shared;
                if !self.engine.is_running() {
                    self.start_engine().map_err(OutputError::Backend)?;
                } else {
                    self.engine.set_audio_device(&self.device);
                    self.apply_dsp_now();
                    self.apply_volume_now();
                }
                // A kept spare follows the new output instead of staying on the old device.
                let target = self.engine_device();
                self.crossfade.sync_device(&target);
            }
        }
        Ok(OutputChange {
            status: self.status_sync(),
            volume: new_volume,
            muted: new_muted,
        })
    }

    pub(super) async fn shutdown_impl(&mut self) {
        self.engine.stop_playback();
        // Detach mpv from the card before stopping it, as the old controller did: a timed
        // shutdown must not leave libmpv holding the `hw:` PCM.
        if self.direct.is_active() {
            self.engine.set_audio_device("null");
        }
        // Only the audio engines are time-boxed; Direct release and the bridge teardown must
        // always run afterwards or the default sink stays pinned to the bridge.
        let _ = tokio::time::timeout(AUDIO_SHUTDOWN, async {
            tokio::join!(
                self.engine.shutdown_async(),
                self.crossfade.shutdown_async()
            );
        })
        .await;
        self.spare_rx = None;
        self.bridge_rx = None;
        let _ = tokio::time::timeout(DIRECT_SHUTDOWN, self.direct.teardown(&mut self.engine)).await;
        info!("Mpv backend shut down");
    }

    fn refresh_running(&self) {
        self.running
            .store(self.engine.is_running(), Ordering::Release);
        self.video_supported
            .store(self.engine.supports_video(), Ordering::Release);
    }

    pub(super) async fn outputs_impl(&mut self) -> Vec<OutputInfo> {
        if !self.engine.is_running() {
            return Vec::new();
        }
        let mpv_devices = self.engine.get_audio_devices().await;
        let direct_devices = direct::list_direct_devices().await;
        super::devices::build_output_infos(&mpv_devices, &direct_devices, &self.device)
    }

    async fn stop_playback(&mut self) {
        self.engine.stop_playback();
        if !self.crossfade.is_active() && self.crossfade.spare.is_some() {
            self.crossfade.reap_spare().await;
            self.spare_rx = None;
        }
        self.current = None;
        self.next = None;
        self.current_is_http.store(false, Ordering::Release);
        self.direct.set_item_gain(None);
    }

    fn load_item(&mut self, item: MediaItem, start: Duration, autoplay: bool) {
        let target = target(&item);
        self.current_is_http
            .store(!item.source.is_local(), Ordering::Release);
        self.current = Some(item.clone());
        self.next = None;
        self.direct.set_item_gain(item.gain);
        self.engine
            .play_target_with_pause(&item.key, &target, start.as_secs_f64(), !autoplay);
        if self.direct.is_active() {
            self.direct.refresh_gain();
        }
        self.spawn_gain_read_if_needed(&item);
    }

    pub(super) fn set_next_item(&mut self, item: Option<MediaItem>) {
        match &item {
            Some(item) => {
                let target = target(item);
                self.engine.set_next_target(Some((&item.key, &target)));
                self.spawn_gain_read_if_needed(item);
            }
            None => self.engine.set_next_target(None),
        }
        self.next = item;
    }

    pub(super) fn set_volume_impl(&mut self, linear: f64) -> VolumeApply {
        let v = linear.clamp(0.0, 1.0);
        if self.direct.is_active() {
            let apply = self.direct.set_app_volume(v, self.muted);
            if apply == VolumeApply::Applied {
                self.volume = v;
            }
            return apply;
        }
        self.volume = v;
        if !self.crossfade.is_active() {
            self.engine.set_volume(v);
        }
        VolumeApply::Applied
    }

    pub(super) fn set_mute_impl(&mut self, muted: bool) {
        self.muted = muted;
        if self.direct.is_active() {
            self.direct.set_app_mute(muted, &self.engine);
        } else {
            self.engine.set_mute(muted);
            self.crossfade.set_mute(muted);
        }
    }

    /// A Direct DAC's hardware ReplayGain needs the item tags; the old engine read them on the
    /// actor. The worker reads them on a blocking task and applies the result through `ItemGain`.
    pub(super) fn spawn_gain_read_if_needed(&self, item: &MediaItem) {
        if item.gain.is_some() || !self.direct.needs_tags() {
            return;
        }
        let azurose_core::backend::MediaSource::LocalFile(path) = &item.source else {
            return;
        };
        let path = path.clone();
        let key = item.key.clone();
        let commands = self.commands.clone();
        tokio::spawn(async move {
            let tags = tokio::task::spawn_blocking(move || {
                azurose_core::replaygain::read_replaygain_tags(Path::new(&path))
            })
            .await
            .unwrap_or_default();
            let _ = commands.send(Command::ItemGain { key, tags });
        });
    }

    fn apply_item_gain(&mut self, key: &str, tags: ReplayGainTags) {
        if let Some(item) = self.current.as_mut()
            && item.key == key
            && item.gain.is_none()
        {
            item.gain = Some(tags);
            self.direct.set_item_gain(Some(tags));
            self.direct.refresh_gain();
            return;
        }
        if let Some(item) = self.next.as_mut()
            && item.key == key
            && item.gain.is_none()
        {
            item.gain = Some(tags);
        }
    }

    async fn tick_impl(&mut self) {
        const SPARE_IDLE_MAX: Duration = Duration::from_secs(45);
        if self.crossfade.reap_if_idle(SPARE_IDLE_MAX).await {
            self.spare_rx = None;
        }
        if self.dsp_settle_at.is_none() && !self.direct.is_active() {
            // Nothing to settle and no Direct mixer to poll: the 1 s tick has no work.
            return;
        }
        if let Some(since) = self.dsp_settle_at
            && since.elapsed() >= Duration::from_millis(600)
        {
            self.dsp_settle_at = None;
            self.apply_dsp_force();
        }
        if self.direct.is_active() {
            let (changed, muted) = self
                .direct
                .tick(&self.engine, self.volume, self.muted)
                .await;
            if let Some(muted) = muted {
                self.muted = muted;
                // An external unmute cleared the app mute: tell the engine, as the old bridge
                // path did.
                self.emit(BackendEvent::VolumeChanged {
                    volume: self.volume,
                    muted,
                });
            }
            if changed {
                self.emit(BackendEvent::Status(self.status_sync()));
            }
        }
    }
}

enum Selected {
    Command(Command),
    Main(EngineEvent),
    Spare(EngineEvent),
    Bridge(direct::BridgeEvent),
}

async fn recv_opt<T>(rx: &mut Option<mpsc::UnboundedReceiver<T>>) -> Option<T> {
    match rx.as_mut() {
        Some(receiver) => receiver.recv().await,
        None => std::future::pending().await,
    }
}
