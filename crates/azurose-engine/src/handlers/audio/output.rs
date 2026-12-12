//! MPV start/stop, output selection and volume.
//!
//! Port of `legacy/desktop-iced/src/controller/audio.rs:224-365` and `:856-916`.
//!
//! TEMPORARY(WP3.3): the mpv engine is constructed and driven here; the backend trait replaces it.

use std::time::Duration;

use azurose_audio_linux::AlsaDirect;
use tracing::{info, warn};

use super::device::{build_device_options, peq_filter_specs, saved_device_replacement};
use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::NoticeKind;

const CARD_FREE_POLL: Duration = Duration::from_millis(50);
const CARD_FREE_POLLS: u32 = 50;
const CARD_FREE_STABLE: u32 = 3;
/// After leaving direct, how long to wait for PipeWire's sink for the DAC to come back.
pub(super) const LEAVE_DIRECT_SETTLE: Duration = Duration::from_millis(1000);

impl Coordinator {
    pub(crate) async fn initialize_audio_output(&mut self) {
        let saved = self.settings.audio_device.clone();
        let replacement = tokio::task::spawn_blocking(move || saved_device_replacement(&saved))
            .await
            .ok()
            .flatten();
        if let Some(next) = replacement {
            info!(
                next,
                "Saved output is not offered any more; using system default"
            );
            self.settings.audio_device = next;
            self.save_settings_async();
            self.emit(EventKind::Settings(event::settings::Event::Saved(
                Box::new(self.settings.clone()),
            )));
        }
        self.recover_pinned_default_sink().await;
        let target = self.settings.audio_device.clone();
        if AlsaDirect::is_direct(&target) && !self.enter_direct_mode(&target, false, false).await {
            self.output_override = Some("auto".to_owned());
        }
        self.start_mpv_engine();
    }

    pub(crate) fn ensure_mpv_running(&mut self) -> bool {
        if self.mpv.is_running() {
            return true;
        }
        info!("libmpv is not running; starting it again");
        self.start_mpv_engine()
    }

    pub(crate) fn mpv_device(&self) -> String {
        self.output_override
            .clone()
            .unwrap_or_else(|| self.settings.audio_device.clone())
    }

    fn start_mpv_engine(&mut self) -> bool {
        let target = self.mpv_device();
        let rg = if self.is_direct_output() {
            "no".to_owned()
        } else {
            self.settings.replay_gain.clone()
        };
        if let Err(err) = self.mpv.start(Some(&target), Some(&rg)) {
            warn!(error = %err, "Failed to start libmpv");
            self.notice(NoticeKind::Error, format!("Audio engine failed · {err}"));
            return false;
        }
        self.apply_mpv_filters_and_gain();
        if self.direct_card.is_some() {
            self.mpv.set_volume(1.0);
            self.mpv
                .set_mute(self.direct_control.is_none() && self.current_muted);
        } else {
            self.mpv.set_volume(self.current_vol);
            self.mpv.set_mute(self.current_muted);
        }
        self.emit_volume();
        self.emit_direct_status();
        true
    }

    pub(crate) fn is_direct_output(&self) -> bool {
        self.direct_card.is_some()
            || (self.output_override.is_none()
                && AlsaDirect::is_direct(&self.settings.audio_device))
    }

    pub(crate) fn current_sample_rate_hz(&self) -> Option<i32> {
        self.last_audio_path
            .input
            .as_ref()
            .map(|a| a.rate)
            .filter(|&r| r > 0)
            .or_else(|| {
                self.queue
                    .current()
                    .and_then(|t| t.local_track())
                    .map(|t| t.sample_rate)
                    .filter(|&r| r > 0)
            })
    }

    pub(crate) fn apply_mpv_filters_and_gain(&mut self) {
        let direct = self.is_direct_output();
        let (preamp, specs) = peq_filter_specs(&self.settings.peq_profile);
        let sr = self.current_sample_rate_hz();
        self.mpv
            .set_peq_filters(self.settings.eq_enabled, direct, preamp, &specs, sr);
        self.peq_af_dirty_since = None;
        self.mpv.set_replay_gain(if direct {
            "no"
        } else {
            &self.settings.replay_gain
        });
        let spare_device = if direct {
            "auto".to_owned()
        } else {
            self.mpv_device()
        };
        self.crossfade.sync_config(
            &spare_device,
            &self.settings.replay_gain,
            self.settings.eq_enabled,
            preamp,
            &specs,
            sr,
        );
    }

    pub(crate) async fn wait_for_card_free(device: &str) -> Result<(), Vec<String>> {
        let probe = |dev: String| async move {
            tokio::task::spawn_blocking(move || AlsaDirect::pcm_is_open(&dev))
                .await
                .ok()
                .flatten()
        };
        let holders = |dev: String| async move {
            tokio::task::spawn_blocking(move || AlsaDirect::pcm_holders(&dev))
                .await
                .unwrap_or_default()
        };
        let mut closed_for = 0;
        for _ in 0..CARD_FREE_POLLS {
            match probe(device.to_owned()).await {
                Some(true) => closed_for = 0,
                _ => {
                    closed_for += 1;
                    if closed_for >= CARD_FREE_STABLE {
                        return Ok(());
                    }
                }
            }
            tokio::time::sleep(CARD_FREE_POLL).await;
        }
        let still = holders(device.to_owned()).await;
        if still.is_empty() { Ok(()) } else { Err(still) }
    }

    pub(crate) async fn refresh_devices(&mut self) {
        let mpv_devs = self.mpv.get_audio_devices().await;
        let direct_devs = tokio::task::spawn_blocking(AlsaDirect::list_devices)
            .await
            .unwrap_or_default();
        let opts = build_device_options(&mpv_devs, &direct_devs, &self.settings.audio_device);
        self.last_devices = opts.clone();
        self.emit(EventKind::Audio(event::audio::Event::DevicesUpdated(opts)));
    }

    pub(crate) async fn apply_volume(&mut self, vol: f64, echo_pw: bool) {
        let v = vol.clamp(0.0, 1.0);
        if self.direct_card.is_some() && self.direct_control.is_none() {
            // Mixerless direct output: the samples stay at 100 %, the shown volume is left as is.
            self.tell_volume_is_locked();
            if !echo_pw && let Some(pw) = &self.pw_bridge {
                pw.set_volume(self.current_vol);
            }
            self.emit_volume();
            return;
        }
        self.current_vol = v;
        if self.direct_card.is_some() && self.direct_control.is_some() {
            // The app volume is its own stage on top of the system (bridge) volume, exactly as in
            // shared mode, so it is not mirrored to the bridge sink.
            let _ = echo_pw;
            self.shared_vol = v;
            self.push_direct_gain();
            self.settings.volume = v;
            self.settings_dirty_since = Some(std::time::Instant::now());
        } else {
            self.shared_vol = v;
            self.settings.volume = v;
            self.settings_dirty_since = Some(std::time::Instant::now());
            if !self.crossfade.is_active() {
                self.mpv.set_volume(v);
            }
        }
        self.emit_volume();
        self.sync_mpris().await;
    }

    pub(crate) fn apply_mute(&mut self, muted: bool, echo_pw: bool) {
        self.current_muted = muted;
        if self.direct_card.is_some() {
            if self.direct_control.is_some() {
                self.shared_muted = muted;
                self.push_direct_mute();
            } else {
                // Mixerless direct DAC mutes safely inside mpv without touching shared_muted.
                self.mpv.set_mute(muted);
                if echo_pw && let Some(pw) = &self.pw_bridge {
                    pw.set_mute(muted);
                }
            }
        } else {
            self.shared_muted = muted;
            self.mpv.set_mute(muted);
            self.crossfade.set_mute(muted);
        }
        self.emit_volume();
    }

    pub(crate) fn emit_volume(&self) {
        self.emit(EventKind::Audio(event::audio::Event::VolumeChanged {
            volume: self.current_vol,
            muted: self.current_muted,
        }));
    }
}
