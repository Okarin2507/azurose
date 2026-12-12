//! `MpvBackend`: libmpv plus Direct ALSA behind the engine's [`PlaybackBackend`] contract.
//!
//! Everything hardware- and libmpv-specific that the engine used to drive directly lives here:
//!
//! * the main [`MpvEngine`] and its event stream (polled by [`MpvBackend::poll_events`], which the
//!   engine's actor loop calls),
//! * the spare-instance crossfade manager ([`crossfade`]), moved out of
//!   `azurose-engine/src/crossfade/manager.rs`,
//! * Direct ALSA: card reservation, the hardware mixer, the PipeWire volume bridge and the
//!   bit-perfect verdict ([`direct`]),
//! * output enumeration, the PEQ/ReplayGain stages and volume/mute staging.
//!
//! The engine keeps the decisions: which item plays, when a crossfade starts, which duplicate
//! samples are dropped from the menu. The backend executes them and reports back through the
//! [`BackendEventSink`] it was started with.

mod crossfade;
#[cfg(target_os = "linux")]
mod devices;
#[cfg(not(target_os = "linux"))]
#[path = "devices_stub.rs"]
mod devices;
#[cfg(target_os = "linux")]
mod direct;
#[cfg(not(target_os = "linux"))]
#[path = "direct_stub.rs"]
mod direct;
mod events;
mod stage;
#[cfg(test)]
mod tests;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::mpv_engine::{AudioPath, EngineEvent, MpvEngine, PeqFilterKind, PeqFilterSpec};
use azurose_core::backend::{
    BackendCaps, BackendEvent, BackendEventSink, BackendFuture, BitPerfect, CrossfadeMode,
    CrossfadeSwap, DsdMode, DspChain, FadeStep, MediaItem, OutputChange, OutputError, OutputInfo,
    OutputMode, OutputRequest, OutputStatus, PeqStage, PlaybackBackend, VideoSurface, VolumeApply,
};
use tokio::sync::mpsc;

use crossfade::CrossfadeRuntime;
use direct::DirectOutput;

/// mpv plays the next file itself (gapless) and reports the advance through `AdvancedToNext`.
/// The backend still hands it the target through `set_next`.
pub struct MpvBackend {
    engine: MpvEngine,
    main_rx: Option<mpsc::UnboundedReceiver<EngineEvent>>,
    events: Option<BackendEventSink>,
    /// Effective output setting (`"auto"`, `"pipewire/…"`, `"alsa/hw:…"`).
    device: String,
    mode: OutputMode,
    /// App volume (0..=1), the only volume the engine knows; Direct stages it on the DAC.
    volume: f64,
    muted: bool,
    dsp: DspChain,
    poll_interval: Duration,
    /// The item loaded into the main stream, with its ReplayGain tags and bit depth.
    current: Option<MediaItem>,
    /// The item in the gapless slot.
    next: Option<MediaItem>,
    /// `Some` while a live `af-command` edit still needs a settled full reapply.
    dsp_settle_at: Option<Instant>,
    crossfade: Mutex<CrossfadeRuntime>,
    direct: DirectOutput,
    /// Last audio path reported by mpv (cached for the status when Direct is inactive).
    audio_path: AudioPath,
    /// A stale pinned default sink was recovered once at startup.
    recovered_pinned: bool,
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
        let engine = MpvEngine::new(tx);
        Self {
            engine,
            main_rx: Some(rx),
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
            crossfade: Mutex::new(CrossfadeRuntime::new()),
            direct: DirectOutput::new(),
            audio_path: AudioPath::default(),
            recovered_pinned: false,
        }
    }

    fn emit(&self, event: BackendEvent) {
        if let Some(sink) = &self.events {
            sink(event);
        }
    }

    async fn select_output_impl(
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
        match &request.id {
            azurose_core::backend::OutputId::DirectAlsa(device) => {
                self.cancel_crossfade(self.volume, self.muted);
                self.shutdown_crossfade().await;
                self.direct
                    .enter(
                        &mut self.engine,
                        device,
                        &request,
                        self.dsp.replay_gain,
                        self.current.as_ref().and_then(|i| i.gain),
                    )
                    .await?;
                self.device = device.clone();
                self.mode = OutputMode::Direct;
                if !self.engine.is_running() && !self.start_engine() {
                    return Err(OutputError::Backend(
                        "the audio engine could not be started".to_owned(),
                    ));
                }
            }
            azurose_core::backend::OutputId::SystemDefault
            | azurose_core::backend::OutputId::Named(_) => {
                let device = request.id.as_setting().to_owned();
                if self.direct.is_active() || self.mode == OutputMode::Direct {
                    let restored = self
                        .direct
                        .leave(&mut self.engine, &device, request.live, request.playing)
                        .await;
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
                    if !self.start_engine() {
                        return Err(OutputError::Backend(
                            "the audio engine could not be started".to_owned(),
                        ));
                    }
                } else {
                    self.engine.set_audio_device(&self.device);
                    self.apply_dsp_now();
                    self.apply_volume_now();
                }
            }
        }
        Ok(OutputChange {
            status: self.status_sync(),
            volume: new_volume,
            muted: new_muted,
        })
    }
}

impl PlaybackBackend for MpvBackend {
    fn caps(&self) -> BackendCaps {
        BackendCaps {
            bit_perfect: if cfg!(target_os = "linux") {
                BitPerfect::Verified
            } else {
                BitPerfect::Unverified
            },
            gapless: true,
            crossfade: CrossfadeMode::EngineSpare,
            peq_stage: PeqStage::Backend,
            dsd: DsdMode::None,
            hw_volume: cfg!(target_os = "linux"),
            video: false,
        }
    }

    fn start(&mut self, events: BackendEventSink) {
        self.events = Some(events);
    }

    fn is_running(&self) -> bool {
        self.engine.is_running()
    }

    fn ensure_running(&mut self) -> bool {
        if self.engine.is_running() {
            return true;
        }
        let ok = self.start_engine();
        if ok {
            self.restore_next_slot();
        }
        ok
    }

    fn select_output(
        &mut self,
        request: OutputRequest,
    ) -> BackendFuture<'_, Result<OutputChange, OutputError>> {
        Box::pin(async move { self.select_output_impl(request).await })
    }

    fn outputs(&mut self) -> BackendFuture<'_, Vec<OutputInfo>> {
        Box::pin(async move {
            if !self.engine.is_running() {
                return Vec::new();
            }
            let mpv_devices = self.engine.get_audio_devices().await;
            let direct_devices = direct::list_direct_devices().await;
            devices::build_output_infos(&mpv_devices, &direct_devices, &self.device)
        })
    }

    fn status(&mut self) -> BackendFuture<'_, OutputStatus> {
        Box::pin(async move {
            if self.direct.is_active() {
                self.direct.refresh(&self.engine).await;
            }
            self.status_sync()
        })
    }

    fn saved_output_replacement(&self, saved: &str) -> Option<String> {
        direct::saved_device_replacement(saved)
    }

    fn load(&mut self, item: MediaItem, start: Duration, autoplay: bool) {
        let target = Self::target(&item);
        self.current = Some(item.clone());
        self.next = None;
        self.direct.set_item_gain(item.gain);
        self.engine
            .play_target_with_pause(&item.key, &target, start.as_secs_f64(), !autoplay);
        if self.direct.is_active() {
            self.direct.refresh_gain(&self.engine);
        }
    }

    fn set_next(&mut self, item: Option<MediaItem>) {
        match &item {
            Some(item) => {
                let target = Self::target(item);
                self.engine.set_next_target(Some((&item.key, &target)));
            }
            None => self.engine.set_next_target(None),
        }
        self.next = item;
    }

    fn is_stream(&self) -> bool {
        self.engine.current_is_http()
    }

    fn set_paused(&mut self, paused: bool) {
        self.engine.set_paused(paused);
    }

    fn toggle_pause(&mut self) {
        self.engine.toggle_pause();
    }

    fn seek(&mut self, pos: Duration) {
        self.engine.seek(pos.as_secs_f64());
    }

    fn stop(&mut self) {
        self.engine.stop_playback();
        self.current = None;
        self.next = None;
        self.direct.set_item_gain(None);
    }

    fn set_volume(&mut self, linear: f64) -> VolumeApply {
        let v = linear.clamp(0.0, 1.0);
        if self.direct.is_active() {
            let apply = self.direct.set_app_volume(v, self.muted, &self.engine);
            if apply == VolumeApply::Applied {
                self.volume = v;
            }
            return apply;
        }
        self.volume = v;
        if !self.crossfade_active() {
            self.engine.set_volume(v);
        }
        VolumeApply::Applied
    }

    fn set_mute(&mut self, muted: bool) {
        self.muted = muted;
        if self.direct.is_active() {
            self.direct.set_app_mute(muted, &self.engine);
        } else {
            self.engine.set_mute(muted);
            if let Ok(rt) = self.crossfade.lock()
                && let Some(spare) = &rt.spare
            {
                spare.set_mute(muted);
            }
        }
    }

    fn set_dsp(&mut self, chain: DspChain) {
        self.dsp = chain;
        self.apply_dsp_now();
    }

    fn set_poll_interval(&mut self, interval: Duration) {
        self.poll_interval = interval.max(Duration::from_millis(100));
        self.engine.set_poll_interval(self.poll_interval);
        if let Ok(mut rt) = self.crossfade.lock()
            && let Some(spare) = &mut rt.spare
        {
            spare.set_poll_interval(self.poll_interval);
        }
    }

    fn begin_crossfade(
        &mut self,
        next: MediaItem,
        dur: Duration,
    ) -> BackendFuture<'_, Result<(), String>> {
        Box::pin(async move { self.begin_crossfade_impl(next, dur).await })
    }

    fn step_crossfade(&mut self, base_vol: f64) -> FadeStep {
        let Ok(rt) = self.crossfade.lock() else {
            return FadeStep::Inactive;
        };
        rt.step(&self.engine, base_vol)
    }

    fn complete_crossfade(&mut self, base_vol: f64, muted: bool) -> Option<CrossfadeSwap> {
        self.complete_crossfade_impl(base_vol, muted)
    }

    fn cancel_crossfade(&self, restore_vol: f64, muted: bool) {
        let Ok(mut rt) = self.crossfade.lock() else {
            return;
        };
        rt.cancel(&self.engine, restore_vol, muted);
    }

    fn poll_events(&mut self) {
        self.drain_events();
        let outcome = self.direct.poll_bridge();
        if outcome.status_changed {
            self.emit(BackendEvent::Status(self.status_sync()));
        }
        if let Some(volume) = outcome.app_volume {
            self.volume = volume;
            self.emit(BackendEvent::VolumeChanged {
                volume,
                muted: self.muted,
            });
        }
        if let Some(muted) = outcome.app_muted {
            self.muted = muted;
            self.emit(BackendEvent::VolumeChanged {
                volume: self.volume,
                muted,
            });
        }
    }

    fn tick(&mut self) -> BackendFuture<'_, ()> {
        Box::pin(async move {
            if let Some(since) = self.dsp_settle_at
                && since.elapsed() >= Duration::from_millis(600)
            {
                self.dsp_settle_at = None;
                self.apply_dsp_force();
            }
            if self.direct.is_active() {
                let (changed, volume, muted) = self
                    .direct
                    .tick(&self.engine, self.volume, self.muted)
                    .await;
                if let Some(volume) = volume {
                    self.volume = volume;
                }
                if let Some(muted) = muted {
                    self.muted = muted;
                }
                if changed || volume.is_some() || muted.is_some() {
                    self.emit(BackendEvent::Status(self.status_sync()));
                }
            }
        })
    }

    fn shutdown(&mut self) -> BackendFuture<'_, ()> {
        Box::pin(async move {
            self.engine.shutdown_async().await;
            self.shutdown_crossfade().await;
            self.direct.teardown(&mut self.engine).await;
        })
    }

    fn supports_video(&self) -> bool {
        self.engine.supports_video()
    }

    fn enable_video(&mut self, max_height: u32) -> Result<Arc<dyn VideoSurface>, String> {
        self.engine
            .enable_video(max_height)
            .map(|slot| slot as Arc<dyn VideoSurface>)
            .map_err(|e| e.to_string())
    }

    fn disable_video(&mut self) {
        self.engine.disable_video();
    }

    fn set_video_max_height(&mut self, max_height: u32) {
        self.engine.set_video_max_height(max_height);
    }
}

fn peq_specs(bands: &[azurose_core::backend::PeqBandSpec]) -> Vec<PeqFilterSpec> {
    bands
        .iter()
        .map(|b| PeqFilterSpec {
            enabled: b.enabled,
            kind: match b.filter_type {
                azurose_core::PeqFilterType::Pk => PeqFilterKind::Pk,
                azurose_core::PeqFilterType::Lsq => PeqFilterKind::Lsq,
                azurose_core::PeqFilterType::Hsq => PeqFilterKind::Hsq,
                azurose_core::PeqFilterType::Lp => PeqFilterKind::Lp,
                azurose_core::PeqFilterType::Hp => PeqFilterKind::Hp,
            },
            freq: b.freq,
            gain: b.gain,
            q: b.q,
        })
        .collect()
}
