//! The spare-instance crossfade manager.
//!
//! TEMPORARY(WP3.3): this owns a second `MpvEngine` directly; `PlaybackBackend` replaces it with
//! a backend-owned spare stream and an explicit crossfade capability.
//!
//! Port of `legacy/desktop-iced/src/playback/crossfade.rs:74-341` (the pure math stays in
//! [`super::policy`]).

use std::time::{Duration, Instant};

use azurose_audio_mpv::{AudioPath, EngineEvent, MpvEngine, PeqFilterSpec};
use azurose_core::PlayableTrack;
use tokio::sync::mpsc;
use tracing::warn;

use super::CrossfadeMath;
use crate::protocol::types::QueueRef;

/// What [`CrossfadeManager::complete_swap`] hands back once the spare stream became `main`.
pub(crate) struct CompletedSwap {
    pub(crate) track: PlayableTrack,
    pub(crate) audio_path: Option<AudioPath>,
    pub(crate) pos_s: Option<f64>,
    pub(crate) duration_s: Option<f64>,
}

struct ActiveFade {
    started_at: Instant,
    duration: Duration,
    target_track: PlayableTrack,
    target_ref: QueueRef,
}

pub(crate) enum FadeStep {
    Inactive,
    InProgress,
    Completed,
}

/// Manages an auxiliary `MpvEngine` for smooth equal-power crossfades on shared outputs.
/// Never active during direct bit-perfect `alsa/hw:` playback.
pub(crate) struct CrossfadeManager {
    spare: Option<MpvEngine>,
    pub(crate) spare_rx: Option<mpsc::UnboundedReceiver<EngineEvent>>,
    spare_audio_path: Option<AudioPath>,
    spare_pos_s: Option<f64>,
    spare_duration_s: Option<f64>,
    configured_device: String,
    configured_replay_gain: String,
    configured_eq_enabled: bool,
    configured_preamp: f64,
    configured_peq: Vec<PeqFilterSpec>,
    configured_sample_rate: Option<i32>,
    active: Option<ActiveFade>,
}

impl CrossfadeManager {
    pub(crate) fn new(
        device: String,
        replay_gain: String,
        eq_enabled: bool,
        preamp_db: f64,
        peq: Vec<PeqFilterSpec>,
    ) -> Self {
        Self {
            spare: None,
            spare_rx: None,
            spare_audio_path: None,
            spare_pos_s: None,
            spare_duration_s: None,
            configured_device: device,
            configured_replay_gain: replay_gain,
            configured_eq_enabled: eq_enabled,
            configured_preamp: preamp_db,
            configured_peq: peq,
            configured_sample_rate: None,
            active: None,
        }
    }

    pub(crate) fn is_active(&self) -> bool {
        self.active.is_some()
    }

    pub(crate) fn active_target(&self) -> Option<(&str, QueueRef)> {
        self.active
            .as_ref()
            .map(|a| (a.target_track.runtime_key(), a.target_ref))
    }

    pub(crate) fn active_target_path(&self) -> Option<&str> {
        self.active
            .as_ref()
            .and_then(|a| a.target_track.local_track().map(|t| t.file_path.as_str()))
    }

    pub(crate) fn set_spare_audio_path(&mut self, ap: AudioPath) {
        self.spare_audio_path = Some(ap);
    }

    pub(crate) fn set_spare_position(&mut self, pos_s: f64) {
        self.spare_pos_s = Some(pos_s.max(0.0));
    }

    pub(crate) fn set_spare_duration(&mut self, duration_s: f64) {
        self.spare_duration_s = (duration_s.is_finite() && duration_s > 0.0).then_some(duration_s);
    }

    pub(crate) fn set_mute(&self, muted: bool) {
        if let Some(spare) = &self.spare {
            spare.set_mute(muted);
        }
    }

    pub(crate) fn update_peq_live(
        &mut self,
        preamp_db: f64,
        bands: &[PeqFilterSpec],
        sample_rate_hz: Option<i32>,
    ) {
        self.configured_eq_enabled = true;
        self.configured_preamp = preamp_db;
        self.configured_peq = bands.to_vec();
        self.configured_sample_rate = sample_rate_hz;
        if let Some(spare) = &mut self.spare {
            let _ = spare.update_peq_live(preamp_db, bands, sample_rate_hz);
        }
    }

    pub(crate) fn drop_dead_spare(&mut self) {
        self.spare = None;
        self.spare_rx = None;
        self.spare_audio_path = None;
        self.spare_pos_s = None;
        self.spare_duration_s = None;
    }

    pub(crate) fn sync_config(
        &mut self,
        device: &str,
        replay_gain: &str,
        eq_enabled: bool,
        preamp_db: f64,
        bands: &[PeqFilterSpec],
        sample_rate_hz: Option<i32>,
    ) {
        self.configured_device = device.to_owned();
        self.configured_replay_gain = replay_gain.to_owned();
        self.configured_eq_enabled = eq_enabled;
        self.configured_preamp = preamp_db;
        self.configured_peq = bands.to_vec();
        self.configured_sample_rate = sample_rate_hz;

        if let Some(spare) = &mut self.spare {
            spare.set_audio_device(device);
            spare.set_replay_gain(replay_gain);
            spare.set_peq_filters(eq_enabled, false, preamp_db, bands, sample_rate_hz);
        }
    }

    pub(crate) async fn begin_async(
        &mut self,
        next_track: PlayableTrack,
        target_ref: QueueRef,
        duration: Duration,
        poll_interval: Duration,
        muted: bool,
    ) -> Result<(), String> {
        if duration.is_zero() {
            return Err("Crossfade disabled".to_owned());
        }
        let next_path = next_track
            .local_track()
            .map(|t| t.file_path.clone())
            .ok_or_else(|| "Crossfade not supported for streams".to_owned())?;
        let start_wall = Instant::now();
        if self.spare.is_none() {
            let dev = self.configured_device.clone();
            let rg = self.configured_replay_gain.clone();
            let eq_on = self.configured_eq_enabled;
            let preamp = self.configured_preamp;
            let peq = self.configured_peq.clone();
            let sr = self.configured_sample_rate;
            let (eng, rx) = tokio::task::spawn_blocking(
                move || -> Result<(MpvEngine, mpsc::UnboundedReceiver<EngineEvent>), String> {
                    let (tx, rx) = mpsc::unbounded_channel();
                    let mut eng = MpvEngine::new(tx);
                    eng.set_poll_interval(poll_interval);
                    eng.start(Some(&dev), Some(&rg))
                        .map_err(|e| format!("Failed starting spare crossfade mpv: {e}"))?;
                    eng.set_peq_filters(eq_on, false, preamp, &peq, sr);
                    eng.set_volume(0.0);
                    eng.set_mute(muted);
                    Ok((eng, rx))
                },
            )
            .await
            .map_err(|e| format!("Spare crossfade init task failed: {e}"))??;
            self.spare = Some(eng);
            self.spare_rx = Some(rx);
        }

        let Some(spare) = &mut self.spare else {
            return Err("Spare engine unavailable".to_owned());
        };
        self.spare_audio_path = None;
        self.spare_pos_s = None;
        self.spare_duration_s = None;
        spare.set_poll_interval(poll_interval);
        spare.set_volume(0.0);
        spare.set_mute(muted);
        spare.play(&next_path, 0.0);

        let adjusted = duration
            .saturating_sub(start_wall.elapsed())
            .max(Duration::from_millis(200));
        self.active = Some(ActiveFade {
            started_at: Instant::now(),
            duration: adjusted,
            target_track: next_track,
            target_ref,
        });
        Ok(())
    }

    pub(crate) fn step(&self, main: &MpvEngine, base_vol: f64) -> FadeStep {
        let Some(fade) = &self.active else {
            return FadeStep::Inactive;
        };
        let t =
            (fade.started_at.elapsed().as_secs_f64() / fade.duration.as_secs_f64()).clamp(0.0, 1.0);
        let (out_gain, in_gain) = CrossfadeMath::equal_power_gains(t, base_vol);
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

    /// Promotes `spare` to `main` once the fade curve reaches 1.0 and stops the old main stream.
    pub(crate) fn complete_swap(
        &mut self,
        main: &mut MpvEngine,
        main_rx: &mut Option<mpsc::UnboundedReceiver<EngineEvent>>,
        base_vol: f64,
        muted: bool,
    ) -> Option<CompletedSwap> {
        let fade = self.active.take()?;
        let mut spare = self.spare.take()?;
        let spare_rx = self.spare_rx.take();
        let spare_ap = self.spare_audio_path.take();
        let spare_pos = self.spare_pos_s.take();
        let spare_dur = self.spare_duration_s.take();

        main.stop_playback();
        main.set_volume(0.0);
        std::mem::swap(main, &mut spare);

        let old_main_rx = std::mem::replace(main_rx, spare_rx);
        self.spare = Some(spare);
        self.spare_rx = old_main_rx;

        main.set_volume(base_vol.clamp(0.0, 1.0));
        main.set_mute(muted);

        Some(CompletedSwap {
            track: fade.target_track,
            audio_path: spare_ap,
            pos_s: spare_pos,
            duration_s: spare_dur,
        })
    }

    pub(crate) fn cancel(&mut self, main: &MpvEngine, restore_vol: f64, muted: bool) {
        if self.active.take().is_some() {
            self.spare_audio_path = None;
            self.spare_pos_s = None;
            self.spare_duration_s = None;
            if let Some(spare) = &self.spare {
                spare.stop_playback();
                spare.set_volume(0.0);
            }
            main.set_volume(restore_vol.clamp(0.0, 1.0));
            main.set_mute(muted);
        }
    }

    pub(crate) fn set_poll_interval(&mut self, interval: Duration) {
        if let Some(spare) = &mut self.spare {
            spare.set_poll_interval(interval);
        }
    }

    pub(crate) async fn shutdown_async(&mut self) {
        self.active = None;
        self.spare_rx = None;
        self.spare_audio_path = None;
        self.spare_pos_s = None;
        self.spare_duration_s = None;
        if let Some(mut spare) = self.spare.take() {
            spare.shutdown_async().await;
            warn!(target: "azurose_engine::crossfade", "Shut down spare crossfade engine");
        }
    }
}
