//! The spare-instance crossfade runtime, moved from `azurose-engine/src/crossfade/manager.rs`.
//!
//! The engine keeps the decision (which pair, when, the equal-power policy) and calls
//! [`super::MpvBackend::begin_crossfade`] / `step_crossfade` / `complete_crossfade` /
//! `cancel_crossfade`. This module owns the second `MpvEngine` that is faded in, and swaps it
//! into the main slot when the curve reaches 1.0, exactly as the iced controller did.
//!
//! The runtime lives behind a `std::sync::Mutex` because `cancel_crossfade` takes `&self` (the
//! frozen `handlers/integrations.rs` call sites still pass an immutable backend). The coordinator
//! is the only user and never holds the lock across an await.

use std::time::{Duration, Instant};

use azurose_core::backend::{CrossfadeSwap, FadeStep, MediaSource, StreamInfo};
use tokio::sync::mpsc;
use tracing::warn;

use crate::backend::MpvBackend;
use crate::mpv_engine::{AudioPath, EngineEvent, MpvEngine};

struct ActiveFade {
    started_at: Instant,
    duration: Duration,
}

/// The state of the spare stream between `begin` and `complete`/`cancel`.
pub(super) struct CrossfadeRuntime {
    pub(super) spare: Option<MpvEngine>,
    pub(super) spare_rx: Option<mpsc::UnboundedReceiver<EngineEvent>>,
    pub(super) spare_audio_path: Option<AudioPath>,
    pub(super) spare_position_s: Option<f64>,
    pub(super) spare_duration_s: Option<f64>,
    active: Option<ActiveFade>,
    target_key: String,
}

impl CrossfadeRuntime {
    pub(super) fn new() -> Self {
        Self {
            spare: None,
            spare_rx: None,
            spare_audio_path: None,
            spare_position_s: None,
            spare_duration_s: None,
            active: None,
            target_key: String::new(),
        }
    }

    pub(super) fn is_active(&self) -> bool {
        self.active.is_some()
    }

    pub(super) fn drop_dead_spare(&mut self) {
        self.spare = None;
        self.spare_rx = None;
        self.clear_spare_state();
    }

    fn clear_spare_state(&mut self) {
        self.spare_audio_path = None;
        self.spare_position_s = None;
        self.spare_duration_s = None;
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
            }
            main.set_volume(restore_vol.clamp(0.0, 1.0));
            main.set_mute(muted);
        }
    }
}

impl MpvBackend {
    pub(super) fn crossfade_active(&self) -> bool {
        self.crossfade
            .lock()
            .map(|rt| rt.is_active())
            .unwrap_or(false)
    }

    pub(super) async fn begin_crossfade_impl(
        &mut self,
        next: azurose_core::backend::MediaItem,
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
        let need_spare = !self
            .crossfade
            .lock()
            .map(|rt| rt.spare.is_some())
            .unwrap_or(false);
        if need_spare {
            let (dev, rg, peq, poll, muted) = (
                if self.direct.is_active() {
                    "auto".to_owned()
                } else {
                    self.device.clone()
                },
                self.dsp.replay_gain.as_setting(),
                self.dsp.peq.clone(),
                self.poll_interval,
                self.muted,
            );
            let (eng, rx) = tokio::task::spawn_blocking(
                move || -> Result<(MpvEngine, mpsc::UnboundedReceiver<EngineEvent>), String> {
                    let (tx, rx) = mpsc::unbounded_channel();
                    let mut eng = MpvEngine::new(tx);
                    eng.set_poll_interval(poll);
                    eng.start(Some(&dev), Some(rg))
                        .map_err(|e| format!("Failed starting spare crossfade mpv: {e}"))?;
                    if let Some(chain) = peq {
                        let (preamp, specs) = peq_chain_specs(&chain);
                        eng.set_peq_filters(true, false, preamp, &specs, chain.sample_rate_hz);
                    }
                    eng.set_volume(0.0);
                    eng.set_mute(muted);
                    Ok((eng, rx))
                },
            )
            .await
            .map_err(|e| format!("Spare crossfade init task failed: {e}"))??;
            let mut rt = self.crossfade.lock().unwrap_or_else(|p| p.into_inner());
            rt.spare = Some(eng);
            rt.spare_rx = Some(rx);
            rt.clear_spare_state();
        }

        let adjusted = dur
            .saturating_sub(start_wall.elapsed())
            .max(Duration::from_millis(200));
        let mut rt = self.crossfade.lock().unwrap_or_else(|p| p.into_inner());
        rt.clear_spare_state();
        let Some(spare) = rt.spare.as_mut() else {
            return Err("Spare engine unavailable".to_owned());
        };
        spare.set_poll_interval(self.poll_interval);
        spare.set_volume(0.0);
        spare.set_mute(self.muted);
        spare.play(&path.to_string_lossy(), 0.0);
        rt.target_key = next.key.clone();
        rt.active = Some(ActiveFade {
            started_at: Instant::now(),
            duration: adjusted,
        });
        Ok(())
    }

    pub(super) fn complete_crossfade_impl(
        &mut self,
        base_vol: f64,
        muted: bool,
    ) -> Option<CrossfadeSwap> {
        let next_item = self.next.take();
        let mut rt = self.crossfade.lock().unwrap_or_else(|p| p.into_inner());
        rt.active.take()?;
        let mut spare = rt.spare.take()?;
        let spare_rx = rt.spare_rx.take();
        let audio_path = rt.spare_audio_path.take();
        let position_s = rt.spare_position_s.take();
        let duration_s = rt.spare_duration_s.take();
        let key = std::mem::take(&mut rt.target_key);

        self.engine.stop_playback();
        self.engine.set_volume(0.0);
        std::mem::swap(&mut self.engine, &mut spare);
        let old_main_rx = std::mem::replace(&mut self.main_rx, spare_rx);
        rt.spare = Some(spare);
        rt.spare_rx = old_main_rx;

        self.engine.set_volume(base_vol.clamp(0.0, 1.0));
        self.engine.set_mute(muted);
        if let Some(item) = next_item {
            self.current = Some(item);
        }
        Some(CrossfadeSwap {
            key,
            position_s,
            duration_s,
            stream: StreamInfo {
                audio_path: audio_path.unwrap_or_default(),
                alteration: None,
            },
        })
    }

    pub(super) async fn shutdown_crossfade(&mut self) {
        let spare = {
            let mut rt = self.crossfade.lock().unwrap_or_else(|p| p.into_inner());
            rt.active = None;
            rt.spare_rx = None;
            rt.clear_spare_state();
            rt.spare.take()
        };
        if let Some(mut spare) = spare {
            spare.shutdown_async().await;
            warn!(target: "azurose_audio_mpv::backend", "Shut down spare crossfade engine");
        }
    }

    /// Re-arms the gapless slot after the engine restarted.
    pub(super) fn restore_next_slot(&mut self) {
        let next = self.next.take();
        azurose_core::backend::PlaybackBackend::set_next(self, next);
    }
}

/// The engine's `PeqChain` as the preamp and filter specs libmpv takes.
pub(super) fn peq_chain_specs(
    chain: &azurose_core::backend::PeqChain,
) -> (f64, Vec<crate::mpv_engine::PeqFilterSpec>) {
    (chain.preamp_db, super::peq_specs(&chain.bands))
}
