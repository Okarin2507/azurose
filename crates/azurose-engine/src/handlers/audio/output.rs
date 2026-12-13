//! Backend start/select, output switching, volume/mute and the DSP chain.
//!
//! The engine keeps settings, notices and protocol events; the `PlaybackBackend` owns mpv, ALSA
//! and PipeWire (`azurose-audio-mpv`). Ported from
//! `legacy/desktop-iced/src/controller/audio.rs:224-365` and `:856-916`.

use std::time::Instant;

use tracing::{info, warn};

use super::device::{device_option, direct_failure_message, output_request};
use crate::backend::{OutputError, OutputId, OutputChange, VolumeApply};
use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{NoticeCode, NoticeKind, NoticeParam};

impl Coordinator {
    pub(crate) async fn initialize_audio_output(&mut self) {
        let saved = self.settings.audio_device.clone();
        if let Some(next) = self.backend.saved_output_replacement(&saved) {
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
        let id = OutputId::from_setting(&self.settings.audio_device);
        let request = output_request(
            &self.settings,
            id.clone(),
            false,
            false,
            self.shared_vol,
            self.shared_muted,
        );
        match self.backend.select_output(request).await {
            Ok(change) => self.apply_output_change(change),
            Err(err) => {
                warn!(error = %err, "Could not open the saved output");
                if id.is_direct() {
                    // Keep the setting; play through the system output until the DAC is available.
                    self.output_override = Some("auto".to_owned());
                    let fallback = output_request(
                        &self.settings,
                        OutputId::SystemDefault,
                        false,
                        false,
                        self.shared_vol,
                        self.shared_muted,
                    );
                    match self.backend.select_output(fallback).await {
                        Ok(change) => self.apply_output_change(change),
                        Err(err) => self.notice_coded(
                            NoticeKind::Error,
                            format!("Audio engine failed · {err}"),
                            Some(NoticeCode::AudioEngineFailed),
                            vec![NoticeParam::new("error", err.to_string())],
                        ),
                    }
                } else {
                    self.notice_coded(
                        NoticeKind::Error,
                        format!("Audio engine failed · {err}"),
                        Some(NoticeCode::AudioEngineFailed),
                        vec![NoticeParam::new("error", err.to_string())],
                    );
                }
            }
        }
        // The saved DSP chain (EQ and ReplayGain mode) only reaches the backend once an output is
        // selected: apply it now, as the old controller did after starting mpv.
        self.apply_dsp();
        self.emit_volume();
        self.emit_direct_status();
    }

    pub(crate) fn apply_output_change(&mut self, change: OutputChange) {
        let was_direct = self.output_status.direct_active;
        if let Some(volume) = change.volume
            && (volume - self.shared_vol).abs() > f64::EPSILON
        {
            self.set_master_volume(volume);
            self.settings.volume = volume;
            self.settings_dirty_since = Some(Instant::now());
        }
        if let Some(muted) = change.muted
            && muted != self.shared_muted
        {
            self.set_master_muted(muted);
        }
        self.output_status = change.status;
        if was_direct && !self.output_status.direct_active {
            // The "volume stays at 100%" toast may be shown again after the card was released.
            self.volume_lock_told = false;
        }
    }

    pub(crate) fn ensure_mpv_running(&mut self) -> bool {
        if self.backend.is_running() {
            return true;
        }
        info!("The audio engine is not running; starting it again");
        if self.backend.ensure_running() {
            true
        } else {
            self.notice_coded(
                NoticeKind::Error,
                "Audio engine failed · the audio engine could not be started",
                Some(NoticeCode::AudioEngineFailed),
                vec![NoticeParam::new(
                    "error",
                    "the audio engine could not be started",
                )],
            );
            false
        }
    }

    /// The device mpv should open when it is (re)started: the Direct card while Direct is active.
    pub(crate) fn is_direct_output(&self) -> bool {
        self.output_status.direct_active
            || (self.output_override.is_none()
                && OutputId::from_setting(&self.settings.audio_device).is_direct())
    }

    pub(crate) fn current_sample_rate_hz(&self) -> Option<i32> {
        self.output_status
            .audio_path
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

    /// Applies the whole DSP chain (or removes it) on the backend.
    pub(crate) fn apply_dsp(&mut self) {
        let sample_rate = self.current_sample_rate_hz();
        let chain = super::device::dsp_chain(&self.settings, sample_rate, false);
        self.backend.set_dsp(chain);
    }

    /// Re-applies the chain preferring live `af-command` edits (EQ drags).
    pub(crate) fn apply_dsp_live(&mut self) {
        let sample_rate = self.current_sample_rate_hz();
        let chain = super::device::dsp_chain(&self.settings, sample_rate, true);
        self.backend.set_dsp(chain);
    }

    pub(crate) async fn refresh_devices(&mut self) {
        let infos = self.backend.outputs().await;
        let opts: Vec<_> = infos.iter().map(device_option).collect();
        let prev_devices = std::mem::replace(&mut self.last_devices, opts.clone());
        self.emit(EventKind::Audio(event::audio::Event::DevicesUpdated(opts.clone())));
        self.note_output_device_lost(&prev_devices, &opts);
    }

    /// Applies the app volume through the backend (mpv, the Direct hardware control or the
    /// bridge sink).
    pub(crate) async fn apply_volume(&mut self, vol: f64) {
        let v = vol.clamp(0.0, 1.0);
        match self.backend.set_volume(v) {
            VolumeApply::Applied => {
                self.set_master_volume(v);
                self.settings.volume = v;
                self.settings_dirty_since = Some(std::time::Instant::now());
            }
            VolumeApply::Locked => self.tell_volume_is_locked(),
        }
        self.emit_volume();
        self.sync_mpris();
    }

    pub(crate) fn apply_mute(&mut self, muted: bool) {
        self.set_master_muted(muted);
        self.backend.set_mute(muted);
        self.emit_volume();
    }

    pub(crate) fn tell_volume_is_locked(&mut self) {
        if self.volume_lock_told {
            return;
        }
        self.volume_lock_told = true;
        self.notice_coded(
            NoticeKind::Info,
            "Direct output · this card has no volume control: volume stays at 100%, use the DAC's own volume",
            Some(NoticeCode::DirectVolumeLocked),
            Vec::new(),
        );
    }

    pub(crate) fn emit_volume(&self) {
        self.emit(EventKind::Audio(event::audio::Event::VolumeChanged {
            volume: self.shared_vol,
            muted: self.shared_muted,
        }));
    }

    pub(crate) async fn switch_output_device(&mut self, device: String) {
        let id = OutputId::from_setting(&device);
        let request = output_request(
            &self.settings,
            id.clone(),
            true,
            self.is_playing,
            self.shared_vol,
            self.shared_muted,
        );
        // A fade cannot survive a device change: cancel it through the backend before the
        // switch, and the backend cancels its own at the top of the same switch, so both
        // sides always agree on whether a spare is still fading.
        self.crossfade
            .cancel(&mut *self.backend, self.shared_vol, self.shared_muted);
        match self.backend.select_output(request).await {
            Ok(change) => {
                self.settings.audio_device = device;
                self.save_settings_async();
                self.emit(EventKind::Settings(event::settings::Event::Saved(
                    Box::new(self.settings.clone()),
                )));
                self.output_override = None;
                self.output_retries = 0;
                self.apply_output_change(change);
                self.sync_mpv_next();
                self.emit_volume();
                self.sync_mpris();
                self.emit_direct_status();
            }
            Err(err) => {
                let message = match &err {
                    OutputError::NotDirectCapable => {
                        "Direct output · only USB DACs can be opened directly".to_owned()
                    }
                    OutputError::UnknownDevice => {
                        "Direct output · device not found".to_owned()
                    }
                    OutputError::Busy { holders } => direct_failure_message(holders),
                    OutputError::InUse { .. } => format!("Direct output · card in use: {err}"),
                    OutputError::Unsupported(why) => {
                        format!("Direct output · not supported: {why}")
                    }
                    OutputError::Backend(_) => format!("Audio output failed · {err}"),
                };
                warn!(error = %err, device = id.as_setting(), "Could not switch output");
                self.notice_coded(
                    NoticeKind::Warn,
                    message.clone(),
                    Some(NoticeCode::OutputSwitchFailed),
                    vec![
                        NoticeParam::new("error", message),
                        NoticeParam::new("device", id.as_setting()),
                    ],
                );
                self.emit(EventKind::Settings(event::settings::Event::Saved(
                    Box::new(self.settings.clone()),
                )));
                self.emit_direct_status();
            }
        }
    }

    /// Caches a status pushed by the backend and reports it.
    pub(crate) fn apply_output_status(&mut self, status: crate::backend::OutputStatus) {
        if self.output_status.direct_active && !status.direct_active {
            self.volume_lock_told = false;
        }
        self.output_status = status;
        self.emit_direct_status();
    }
}
