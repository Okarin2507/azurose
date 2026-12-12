//! Backend event reconciliation: position, duration, pause, EOF, track advance and failures.
//!
//! Port of `legacy/desktop-iced/src/controller/playback.rs:762-1113`. The events now come from the
//! `PlaybackBackend`; the engine maps them to protocol state exactly as it mapped mpv's events.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use crate::backend::PlaybackBackend as _;

use azurose_core::PlayableTrack;
use tracing::{info, warn};

use super::MAX_FAILED_SKIPS;
use crate::backend::{BackendErrorKind, BackendEvent, FadeStep};
use crate::coordinator::Coordinator;
use crate::handlers::audio::{OUTPUT_RETRIES, OUTPUT_RETRY_BASE};
use crate::handlers::library::failed_track_rescan_target;
use crate::persist::PersistMsg;
use crate::playback_policy::stale_after_seek;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::NoticeKind;
use crate::queue::MpvAdvance;

impl Coordinator {
    pub(crate) async fn handle_backend_event(&mut self, evt: BackendEvent) {
        match evt {
            BackendEvent::Position(t) => {
                if stale_after_seek(&mut self.seek_guard, t, Instant::now()) {
                    return;
                }
                self.position_s = t;
                self.emit_playback_tick();
                self.set_mpris_position(t).await;

                if let Some(track_id) =
                    self.play_tracker
                        .on_time_pos(t, self.duration_s, self.is_playing)
                    && !track_key_is_ytm(&track_id)
                {
                    self.stats.record_now(&track_id);
                    let stats_save = self.stats.clone();
                    self.emit(EventKind::Collections(
                        event::collections::Event::StatsUpdated(Arc::new(stats_save.clone())),
                    ));
                    let _ = self.persist_tx.send(PersistMsg::Stats(stats_save));
                }

                self.maybe_preresolve_next_ytm(t);
                self.maybe_begin_crossfade(t).await;
            }
            BackendEvent::Duration(d) => {
                self.duration_s = d;
                self.playback_failures = 0;
                self.emit_playback();
                self.sync_mpris().await;
            }
            BackendEvent::Pause(p) => {
                if p && self.crossfade.is_active() {
                    return;
                }
                let playing = !p && self.mpv_loaded_track_id.is_some();
                if playing == self.is_playing {
                    return;
                }
                self.is_playing = playing;
                self.emit_playback();
                self.save_session_state_async();
                self.sync_mpris().await;
                self.sync_tray().await;
            }
            BackendEvent::FileLoaded => {
                self.on_ytm_file_loaded();
                self.on_ytm_video_file_loaded().await;
                self.sync_mpv_next();
            }
            BackendEvent::Buffering(buffering) => {
                self.buffering = buffering;
                self.emit(EventKind::Transport(
                    event::transport::Event::BufferingChanged(buffering),
                ));
            }
            BackendEvent::Ended => {
                if self.crossfade.is_active() {
                    if !self.finish_crossfade_swap().await {
                        self.step_queue(true).await;
                    }
                } else if !self.try_ytm_premature_eof_retry().await {
                    self.step_queue(true).await;
                }
            }
            BackendEvent::Advanced { key } => {
                let expected = self.mpv_next.take();
                self.clear_ytm_current_file_loaded();
                match self.queue.on_mpv_advanced(&key, expected) {
                    MpvAdvance::Followed(track) => {
                        self.playback_failures = 0;
                        self.emit_queue();
                        self.emit_cached_stream_info_for_current();
                        self.activate_playing_track(track, 0.0, 0.0, None).await;
                    }
                    MpvAdvance::Reload(track) => {
                        info!(
                            key,
                            intended = track.runtime_key(),
                            "The backend entered a track that is no longer next; loading the intended one"
                        );
                        self.playback_failures = 0;
                        self.emit_queue();
                        self.start_current_track(0.0).await;
                    }
                    MpvAdvance::Stop => {
                        self.mpv.stop();
                        self.stop_playback_keep_track(true, true).await;
                    }
                }
            }
            BackendEvent::StreamInfo(info) => {
                let prev_rate = self.output_status.audio_path.input.as_ref().map(|a| a.rate);
                let next_rate = info.audio_path.input.as_ref().map(|a| a.rate);
                if info.audio_path.output.is_some() {
                    self.output_retries = 0;
                }
                self.output_status.audio_path = info.audio_path;
                if self.settings.eq_enabled && !self.is_direct_output() && prev_rate != next_rate {
                    self.apply_dsp();
                }
                if self.output_status.direct_active {
                    self.output_status = self.mpv.status().await;
                }
                self.emit_direct_status();
            }
            BackendEvent::Status(status) => self.apply_output_status(status),
            BackendEvent::DevicesChanged(infos) => {
                let opts: Vec<_> = infos.iter().map(crate::handlers::audio::device_option).collect();
                self.last_devices = opts.clone();
                self.emit(EventKind::Audio(event::audio::Event::DevicesUpdated(opts)));
            }
            BackendEvent::VolumeChanged { volume, muted } => {
                if (volume - self.shared_vol).abs() > f64::EPSILON {
                    self.set_master_volume(volume);
                    self.settings.volume = self.shared_vol;
                    self.settings_dirty_since = Some(Instant::now());
                }
                if muted != self.shared_muted {
                    self.set_master_muted(muted);
                }
                self.emit_volume();
                self.sync_mpris().await;
            }
            BackendEvent::Error {
                key,
                reason,
                kind: BackendErrorKind::Output,
            } => {
                warn!(key, reason, "The backend could not open the audio output");
                self.handle_output_failure(&key).await;
            }
            BackendEvent::Error { key, reason, .. } => {
                warn!(key, reason, "Backend playback failed");
                let current = self
                    .queue
                    .current()
                    .filter(|t| key.is_empty() || t.runtime_key() == key)
                    .cloned();
                match current {
                    Some(track)
                        if self.mpv_loaded_track_id.as_deref() == Some(track.runtime_key()) =>
                    {
                        if !self.try_ytm_playback_failed_retry(&track).await {
                            self.skip_failed_track(&track, &reason).await;
                        }
                    }
                    _ => self.notice(NoticeKind::Error, format!("Playback failed · {reason}")),
                }
            }
            BackendEvent::Exited => {
                warn!("The audio engine exited unexpectedly");
                self.crossfade.clear();
                if self.is_playing {
                    self.notice(
                        NoticeKind::Error,
                        "Audio engine stopped · press play to resume",
                    );
                }
                if self.mpv_loaded_track_id.is_some() && self.position_s > 0.0 {
                    self.pending_restore_seek = Some(self.position_s);
                }
                self.stop_playback_keep_track(false, false).await;
            }
            BackendEvent::CrossfadeFailed(reason) => {
                warn!(reason, "Crossfade failed; falling back to gapless/EOF");
                self.crossfade.clear();
                self.crossfade_attempted_track_id =
                    self.queue.current().map(|t| t.runtime_key().to_owned());
                self.sync_mpv_next_ignoring_crossfade();
                self.notice(NoticeKind::Warn, format!("Crossfade failed · {reason}"));
            }
        }
    }

    /// The crossfade trigger: the engine decides, the backend fades.
    async fn maybe_begin_crossfade(&mut self, position: f64) {
        let direct = self.is_direct_output();
        if !self.is_playing
            || direct
            || self.crossfade.is_active()
            || self.mpv.caps().crossfade == crate::backend::CrossfadeMode::None
            || self.settings.crossfade_seconds <= 0
            || self.duration_s <= 0.0
        {
            return;
        }
        let remaining = self.duration_s - position;
        if remaining <= 0.25 || remaining > self.settings.crossfade_seconds as f64 {
            return;
        }
        let Some(next_ref) = self.queue.next_auto() else {
            return;
        };
        let Some(cur_key) = self.queue.current().map(|t| t.runtime_key().to_owned()) else {
            return;
        };
        if self.crossfade_attempted_track_id.as_deref() == Some(cur_key.as_str()) {
            return;
        }
        if !self.queue.crossfade_applies(
            next_ref,
            self.settings.crossfade_seconds,
            direct,
        ) {
            return;
        }
        let Some(next_track) = self.queue.track_at(next_ref).cloned() else {
            return;
        };
        let Some(item) = self.media_item(&next_track) else {
            return;
        };
        self.crossfade_attempted_track_id = Some(cur_key);
        let fade_dur = std::time::Duration::from_secs_f64((remaining - 0.1).clamp(0.4, 12.0));
        match self.mpv.begin_crossfade(item, fade_dur).await {
            Ok(()) => self.crossfade.begin(next_track, next_ref),
            Err(err) => {
                warn!(error = %err, "Crossfade begin failed; falling back to gapless/EOF");
                self.notice(NoticeKind::Warn, format!("Crossfade failed · {err}"));
                self.sync_mpv_next_ignoring_crossfade();
            }
        }
    }

    async fn handle_output_failure(&mut self, key: &str) {
        let Some(track) = self
            .queue
            .current()
            .filter(|t| key.is_empty() || t.runtime_key() == key)
            .filter(|t| self.mpv_loaded_track_id.as_deref() == Some(t.runtime_key()))
            .cloned()
        else {
            self.notice(
                NoticeKind::Error,
                "Playback failed · the audio output could not be opened",
            );
            return;
        };
        let position = self.position_s.max(0.0);
        let was_playing = self.is_playing;
        self.mpv_loaded_track_id = None;
        self.is_playing = false;
        self.sync_discord_rpc();
        let device = self.settings.audio_device.clone();
        let direct = self.is_direct_output();

        self.output_retries += 1;
        if was_playing && self.output_retries <= OUTPUT_RETRIES {
            let backoff = OUTPUT_RETRY_BASE * 2u32.pow(self.output_retries - 1);
            info!(
                attempt = self.output_retries,
                ?backoff,
                device,
                "Output failed to open; retrying"
            );
            tokio::time::sleep(backoff).await;
            if self
                .queue
                .current()
                .is_some_and(|t| t.runtime_key() == track.runtime_key())
                && self.mpv_loaded_track_id.is_none()
            {
                self.start_current_track(position).await;
                return;
            }
        }

        self.output_retries = 0;
        let message = if direct {
            "Direct output · the card could not be opened. Press play to retry".to_owned()
        } else {
            "Audio output failed · the output device could not be opened. Press play to retry"
                .to_owned()
        };
        self.notice(NoticeKind::Error, message);
        self.pending_restore_seek = (position > 0.0).then_some(position);
        self.position_s = position;
        self.emit_playback();
        self.save_session_state_async();
        self.sync_mpris().await;
        self.sync_tray().await;
    }

    pub(crate) async fn skip_failed_track(&mut self, track: &PlayableTrack, reason: &str) {
        let (missing, rescan_target) = if let Some(local) = track.local_track() {
            let path = PathBuf::from(&local.file_path);
            let folders = self.settings.library_folders.clone();
            tokio::task::spawn_blocking(move || {
                let exists = path.exists();
                let target = (!exists)
                    .then(|| failed_track_rescan_target(&path, &folders))
                    .flatten();
                (!exists, target)
            })
            .await
            .unwrap_or((false, None))
        } else {
            (false, None)
        };
        if let Some(target) = rescan_target {
            self.handle_watched_paths(vec![target]);
        }
        let title = track.title().to_owned();
        self.notice(
            NoticeKind::Error,
            if missing {
                format!("File not found · {title}")
            } else {
                format!("Playback failed · {title} · {reason}")
            },
        );
        self.crossfade
            .cancel(&self.mpv, self.shared_vol, self.shared_muted);
        self.playback_failures += 1;
        if self.playback_failures < MAX_FAILED_SKIPS
            && self.queue.len() > 1
            && self.queue.step_next(false).is_some()
        {
            self.emit_queue();
            self.start_current_track(0.0).await;
            return;
        }
        self.stop_playback_keep_track(true, true).await;
    }

    /// One 40 ms step of a running crossfade; called from the coordinator loop.
    pub(crate) async fn step_crossfade_tick(&mut self) {
        if !self.crossfade.is_active() {
            return;
        }
        let step = self.mpv.step_crossfade(self.shared_vol);
        if matches!(step, FadeStep::Completed) {
            let _ = self.finish_crossfade_swap().await;
        }
    }
}

pub(crate) fn track_key_is_ytm(key: &str) -> bool {
    key.starts_with("ytm:")
}
