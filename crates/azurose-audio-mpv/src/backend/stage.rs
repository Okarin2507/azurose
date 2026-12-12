//! Backend state helpers: engine (re)start, volume/DSP staging, status and target mapping.

use std::time::Instant;

use azurose_core::backend::{MediaItem, MediaSource, OutputMode, OutputStatus};
use tracing::warn;

use super::worker::BackendWorker;
use super::peq_specs;
use crate::mpv_engine::PlayTarget;

impl BackendWorker {
    /// The device string mpv opens in the current mode: the Direct card while it is held.
    pub(super) fn engine_device(&self) -> String {
        self.direct
            .device()
            .map(str::to_owned)
            .unwrap_or_else(|| self.device.clone())
    }

    pub(super) fn replay_gain_for_engine(&self) -> &'static str {
        if self.direct.is_active() {
            "no"
        } else {
            self.dsp.replay_gain.as_setting()
        }
    }

    /// Starts libmpv; the caller turns the error into a single notice.
    pub(super) fn start_engine(&mut self) -> Result<(), String> {
        let device = self.engine_device();
        let rg = self.replay_gain_for_engine();
        if let Err(err) = self.engine.start(Some(&device), Some(rg)) {
            warn!(error = %err, "Failed to start libmpv");
            return Err(err.to_string());
        }
        self.engine.set_poll_interval(self.poll_interval);
        self.apply_dsp_now();
        self.apply_volume_now();
        // A fresh mpv starts unmuted; a mixerless Direct DAC mutes inside mpv.
        self.direct.sync_engine_mute(&self.engine);
        Ok(())
    }

    pub(super) fn apply_volume_now(&mut self) {
        if self.direct.is_active() {
            self.direct
                .set_app_volume(self.volume, self.muted);
        } else {
            self.engine.set_volume(self.volume);
            self.engine.set_mute(self.muted);
        }
    }

    pub(super) fn apply_dsp_now(&mut self) {
        let direct = self.direct.is_active();
        let (preamp, specs, sr, enabled) = match &self.dsp.peq {
            Some(chain) => (
                chain.preamp_db,
                peq_specs(&chain.bands),
                chain.sample_rate_hz,
                true,
            ),
            None => (0.0, Vec::new(), None, false),
        };
        if direct {
            // Bit-perfect: no filter, no software ReplayGain; the DAC control carries the gain.
            self.engine.set_peq_filters(false, true, 0.0, &[], None);
            self.engine.set_replay_gain("no");
            self.direct
                .set_replay_gain(self.dsp.replay_gain);
            return;
        }
        let mut live_used = false;
        if enabled && self.dsp.live {
            live_used = self.engine.update_peq_live(preamp, &specs, sr);
        }
        if !live_used {
            self.engine
                .set_peq_filters(enabled, false, preamp, &specs, sr);
        }
        self.dsp_settle_at = live_used.then(Instant::now);
        self.engine
            .set_replay_gain(self.dsp.replay_gain.as_setting());
        // A running spare stream must follow live edits too, or the promoted stream would pop.
        // Dragging a band uses the live `af-command` path; a topology change rebuilds.
        if enabled && self.dsp.live {
            self.crossfade
                .update_peq_live(preamp, &specs, sr, enabled);
        } else {
            self.crossfade.sync_peq(enabled, preamp, &specs, sr);
        }
    }

    /// Applies the DSP chain with a full rebuild (settles live `af-command` edits).
    pub(super) fn apply_dsp_force(&mut self) {
        let live = self.dsp.live;
        self.dsp.live = false;
        self.apply_dsp_now();
        self.dsp.live = live;
    }

    pub(super) fn status_sync(&self) -> OutputStatus {
        let is_stream = self
            .current
            .as_ref()
            .is_some_and(|item| !item.source.is_local());
        let mut status = self.direct.status(
            &self.audio_path,
            self.current.as_ref().map_or(0, |item| item.bits_per_sample),
            self.dsp.replay_gain,
            is_stream,
        );
        if !status.direct_active && self.mode == OutputMode::Direct {
            status.bit_perfect = self.direct.inactive_status();
        }
        status
    }
}

/// The mpv target for an item. Platform URIs are handed to mpv as a stream when they are HTTP(S)
/// and as a file path otherwise (mpv accepts `file://` and plain paths on every platform).
pub(super) fn target(item: &MediaItem) -> PlayTarget {
    match &item.source {
        MediaSource::LocalFile(path) => PlayTarget::LocalFile(path.clone()),
        MediaSource::Stream { url } => PlayTarget::HttpStream { url: url.clone() },
        MediaSource::StreamWithVideo {
            video_url,
            audio_url,
        } => PlayTarget::HttpStreamWithVideo {
            video_url: video_url.clone(),
            audio_url: audio_url.clone(),
        },
        MediaSource::Uri(uri) if uri.starts_with("http://") || uri.starts_with("https://") => {
            PlayTarget::HttpStream { url: uri.clone() }
        }
        MediaSource::Uri(uri) => PlayTarget::LocalFile(uri.into()),
    }
}
