//! The spare-instance crossfade runtime, moved from `azurose-engine/src/crossfade/manager.rs`.
//!
//! The engine keeps the decision (which pair, when, the equal-power policy) and calls
//! [`super::MpvBackend::begin_crossfade`] / `step_crossfade` / `complete_crossfade` /
//! `cancel_crossfade`. This module owns the second `MpvEngine` that is faded in, and swaps it
//! into the main slot when the curve reaches 1.0, exactly as the iced controller did.
//!
//! The runtime is generic over [`SpareStream`] so the state machine (begin/step/complete/cancel
//! and the promoted item) is unit-tested with a fake spare, without libmpv.

use std::time::{Duration, Instant};

use azurose_core::backend::{CrossfadeSwap, FadeStep, MediaItem, MediaSource, StreamInfo};
use tokio::sync::mpsc;
use tracing::warn;

use crate::mpv_engine::{AudioPath, EngineEvent, MpvEngine, PeqFilterSpec};

/// What the runtime needs from the spare engine. Implemented by [`MpvEngine`] in production and
/// by a recording fake in the unit tests.
pub(super) trait SpareStream: Send {
    fn set_volume(&self, volume: f64);
    fn set_mute(&self, muted: bool);
    fn stop_playback(&self);
    fn set_poll_interval(&mut self, interval: Duration);
    fn set_audio_device(&mut self, device: &str);
    fn set_peq_filters(
        &mut self,
        enabled: bool,
        direct: bool,
        preamp_db: f64,
        bands: &[PeqFilterSpec],
        sample_rate_hz: Option<i32>,
    );
    fn update_peq_live(
        &mut self,
        preamp_db: f64,
        bands: &[PeqFilterSpec],
        sample_rate_hz: Option<i32>,
    ) -> bool;
    async fn shutdown(&mut self);
}

impl SpareStream for MpvEngine {
    fn set_volume(&self, volume: f64) {
        MpvEngine::set_volume(self, volume);
    }

    fn set_mute(&self, muted: bool) {
        MpvEngine::set_mute(self, muted);
    }

    fn stop_playback(&self) {
        MpvEngine::stop_playback(self);
    }

    fn set_poll_interval(&mut self, interval: Duration) {
        MpvEngine::set_poll_interval(self, interval);
    }

    fn set_audio_device(&mut self, device: &str) {
        MpvEngine::set_audio_device(self, device);
    }

    fn set_peq_filters(
        &mut self,
        enabled: bool,
        direct: bool,
        preamp_db: f64,
        bands: &[PeqFilterSpec],
        sample_rate_hz: Option<i32>,
    ) {
        MpvEngine::set_peq_filters(self, enabled, direct, preamp_db, bands, sample_rate_hz);
    }

    fn update_peq_live(
        &mut self,
        preamp_db: f64,
        bands: &[PeqFilterSpec],
        sample_rate_hz: Option<i32>,
    ) -> bool {
        MpvEngine::update_peq_live(self, preamp_db, bands, sample_rate_hz)
    }

    async fn shutdown(&mut self) {
        MpvEngine::shutdown_async(self).await;
    }
}

struct ActiveFade {
    started_at: Instant,
    duration: Duration,
    target_item: MediaItem,
}

/// The spare and the bookkeeping the main-slot swap needs.
pub(super) struct SwapParts<S> {
    pub(super) spare: S,
    pub(super) target_item: MediaItem,
    pub(super) audio_path: Option<AudioPath>,
    pub(super) position_s: Option<f64>,
    pub(super) duration_s: Option<f64>,
}

/// The state of the spare stream between `begin` and `complete`/`cancel`.
pub(super) struct CrossfadeRuntime<S: SpareStream = MpvEngine> {
    pub(super) spare: Option<S>,
    pub(super) spare_audio_path: Option<AudioPath>,
    pub(super) spare_position_s: Option<f64>,
    pub(super) spare_duration_s: Option<f64>,
    pub(super) spare_idle_since: Option<Instant>,
    active: Option<ActiveFade>,
}

impl<S: SpareStream> CrossfadeRuntime<S> {
    pub(super) fn new() -> Self {
        Self {
            spare: None,
            spare_audio_path: None,
            spare_position_s: None,
            spare_duration_s: None,
            spare_idle_since: None,
            active: None,
        }
    }

    pub(super) fn is_active(&self) -> bool {
        self.active.is_some()
    }

    pub(super) fn drop_dead_spare(&mut self) {
        self.spare = None;
        self.spare_idle_since = None;
        self.clear_spare_state();
    }

    /// Shuts down and frees the idle spare engine (bounded so a stalled libmpv teardown cannot
    /// block the command loop).
    pub(super) async fn reap_spare(&mut self) {
        self.spare_idle_since = None;
        self.clear_spare_state();
        if let Some(mut spare) = self.spare.take() {
            let _ = tokio::time::timeout(super::worker::AUDIO_SHUTDOWN, spare.shutdown()).await;
        }
    }

    /// Reaps the spare engine if it has been idle for at least `max_idle`.
    pub(super) async fn reap_if_idle(&mut self, max_idle: Duration) -> bool {
        if self.active.is_some() || self.spare.is_none() {
            return false;
        }
        if self
            .spare_idle_since
            .is_some_and(|since| since.elapsed() >= max_idle)
        {
            self.reap_spare().await;
            return true;
        }
        false
    }

    fn clear_spare_state(&mut self) {
        self.spare_audio_path = None;
        self.spare_position_s = None;
        self.spare_duration_s = None;
    }

    /// Records the fade the worker just started.
    pub(super) fn begin(&mut self, target_item: MediaItem, duration: Duration) {
        self.clear_spare_state();
        self.spare_idle_since = None;
        self.active = Some(ActiveFade {
            started_at: Instant::now(),
            duration,
            target_item,
        });
    }

    /// One equal-power step of the fade; returns `Completed` at the end of the curve.
    pub(super) fn step(&self, main: &MpvEngine, base_vol: f64) -> FadeStep {
        let Some(fade) = &self.active else {
            return FadeStep::Inactive;
        };
        let t =
            (fade.started_at.elapsed().as_secs_f64() / fade.duration.as_secs_f64()).clamp(0.0, 1.0);
        let (out_gain, in_gain) = azurose_core::backend::equal_power_gains(t, base_vol);
        main.set_volume(out_gain);
        if let Some(spare) = &self.spare {
            spare.set_volume(in_gain);
        }
        if t >= 1.0 {
            FadeStep::Completed
        } else {
            FadeStep::InProgress
        }
    }

    pub(super) fn cancel(&mut self, main: &MpvEngine, restore_vol: f64, muted: bool) {
        if self.active.take().is_some() {
            self.clear_spare_state();
            if let Some(spare) = &self.spare {
                spare.stop_playback();
                spare.set_volume(0.0);
                self.spare_idle_since = Some(Instant::now());
            }
            main.set_volume(restore_vol.clamp(0.0, 1.0));
            main.set_mute(muted);
        }
    }

    pub(super) fn set_mute(&mut self, muted: bool) {
        if let Some(spare) = &self.spare {
            spare.set_mute(muted);
        }
    }

    pub(super) fn set_poll_interval(&mut self, interval: Duration) {
        if let Some(spare) = &mut self.spare {
            spare.set_poll_interval(interval);
        }
    }

    /// The spare follows an output switch instead of being dropped between tracks.
    pub(super) fn sync_device(&mut self, device: &str) {
        if let Some(spare) = &mut self.spare {
            spare.set_audio_device(device);
        }
    }

    /// Rebuilds the spare's filter graph (a topology change, a fresh chain).
    pub(super) fn sync_peq(
        &mut self,
        enabled: bool,
        preamp_db: f64,
        bands: &[PeqFilterSpec],
        sample_rate_hz: Option<i32>,
    ) {
        if let Some(spare) = &mut self.spare {
            spare.set_peq_filters(enabled, false, preamp_db, bands, sample_rate_hz);
        }
    }

    /// Applies a band drag through the live `af-command` path; falls back to a rebuild when the
    /// spare cannot edit in place.
    pub(super) fn update_peq_live(
        &mut self,
        preamp_db: f64,
        bands: &[PeqFilterSpec],
        sample_rate_hz: Option<i32>,
        enabled: bool,
    ) {
        let Some(spare) = &mut self.spare else {
            return;
        };
        if !spare.update_peq_live(preamp_db, bands, sample_rate_hz) {
            spare.set_peq_filters(enabled, false, preamp_db, bands, sample_rate_hz);
        }
    }

    /// Takes the spare out for the main-slot swap; `None` when the fade is not active.
    pub(super) fn take_swap(&mut self) -> Option<SwapParts<S>> {
        let fade = self.active.take()?;
        let spare = self.spare.take()?;
        Some(SwapParts {
            spare,
            target_item: fade.target_item,
            audio_path: self.spare_audio_path.take(),
            position_s: self.spare_position_s.take(),
            duration_s: self.spare_duration_s.take(),
        })
    }

    pub(super) async fn shutdown_async(&mut self) {
        self.active = None;
        self.spare_idle_since = None;
        self.clear_spare_state();
        if let Some(mut spare) = self.spare.take() {
            spare.shutdown().await;
            warn!(target: "azurose_audio_mpv::backend", "Shut down spare crossfade engine");
        }
    }
}

impl super::worker::BackendWorker {
    pub(super) async fn begin_crossfade_impl(
        &mut self,
        next: MediaItem,
        dur: Duration,
    ) -> Result<(), String> {
        if dur.is_zero() {
            return Err("Crossfade disabled".to_owned());
        }
        let MediaSource::LocalFile(path) = &next.source else {
            return Err("Crossfade not supported for streams".to_owned());
        };
        let path = path.clone();
        let start_wall = Instant::now();
        if self.crossfade.spare.is_none() {
            let dev = if self.direct.is_active() {
                "auto".to_owned()
            } else {
                self.device.clone()
            };
            let rg = self.dsp.replay_gain.as_setting();
            let peq = self.dsp.peq.clone();
            let poll = self.poll_interval;
            let muted = self.muted;
            let (eng, rx) = tokio::task::spawn_blocking(
                move || -> Result<(MpvEngine, mpsc::UnboundedReceiver<EngineEvent>), String> {
                    let (tx, rx) = mpsc::unbounded_channel();
                    let mut eng = MpvEngine::new(tx);
                    eng.set_poll_interval(poll);
                    eng.start(Some(&dev), Some(rg))
                        .map_err(|e| format!("Failed starting spare crossfade mpv: {e}"))?;
                    if let Some(chain) = peq {
                        let (preamp, specs) = super::crossfade::peq_chain_specs(&chain);
                        eng.set_peq_filters(true, false, preamp, &specs, chain.sample_rate_hz);
                    }
                    eng.set_volume(0.0);
                    eng.set_mute(muted);
                    Ok((eng, rx))
                },
            )
            .await
            .map_err(|e| format!("Spare crossfade init task failed: {e}"))??;
            self.crossfade.spare = Some(eng);
            self.spare_rx = Some(rx);
        }

        let adjusted = dur
            .saturating_sub(start_wall.elapsed())
            .max(Duration::from_millis(200));
        let Some(spare) = self.crossfade.spare.as_mut() else {
            return Err("Spare engine unavailable".to_owned());
        };
        spare.set_poll_interval(self.poll_interval);
        spare.set_volume(0.0);
        spare.set_mute(self.muted);
        spare.play(&path.to_string_lossy(), 0.0);
        self.crossfade.begin(next, adjusted);
        Ok(())
    }

    pub(super) fn complete_crossfade_impl(
        &mut self,
        base_vol: f64,
        muted: bool,
    ) -> Option<CrossfadeSwap> {
        let parts = self.crossfade.take_swap()?;
        let SwapParts {
            mut spare,
            target_item,
            audio_path,
            position_s,
            duration_s,
        } = parts;
        let key = target_item.key.clone();

        self.engine.stop_playback();
        self.engine.set_volume(0.0);
        std::mem::swap(&mut self.engine, &mut spare);
        // The promoted spare's events become the main stream; the stopped old main keeps its
        // receiver as the next spare (it is reused for the following fade).
        let promoted = self.spare_rx.take();
        let demoted = self.main_rx.take();
        if let Some(promoted) = promoted {
            self.main_rx = Some(promoted);
            // The stopped old main becomes the next spare and keeps its event receiver.
            self.spare_rx = demoted;
        } else {
            self.main_rx = demoted;
            self.spare_rx = None;
        }
        self.crossfade.spare = Some(spare);
        self.crossfade.spare_idle_since = Some(Instant::now());

        self.engine.set_volume(base_vol.clamp(0.0, 1.0));
        self.engine.set_mute(muted);
        self.current = Some(target_item);
        Some(CrossfadeSwap {
            key,
            position_s,
            duration_s,
            stream: StreamInfo {
                audio_path: audio_path.unwrap_or_default(),
                alteration: None,
                bit_perfect_reasons: Vec::new(),
            },
        })
    }

    /// Re-arms the gapless slot after the engine restarted.
    pub(super) fn restore_next_slot(&mut self) {
        let next = self.next.take();
        self.set_next_item(next);
    }
}

/// The engine's `PeqChain` as the preamp and filter specs libmpv takes.
pub(super) fn peq_chain_specs(
    chain: &azurose_core::backend::PeqChain,
) -> (f64, Vec<PeqFilterSpec>) {
    (chain.preamp_db, super::peq_specs(&chain.bands))
}
