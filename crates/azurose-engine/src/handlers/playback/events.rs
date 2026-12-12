//! mpv event reconciliation: time, duration, pause, EOF, track advance and failures.
//!
//! Port of `legacy/desktop-iced/src/controller/playback.rs:762-1113`.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use azurose_audio_linux::AlsaDirect;
use azurose_audio_mpv::{AO_INIT_FAILED, EngineEvent};
use azurose_core::PlayableTrack;
use tracing::{info, warn};

use super::MAX_FAILED_SKIPS;
use crate::coordinator::Coordinator;
use crate::handlers::audio::{OUTPUT_RETRIES, OUTPUT_RETRY_BASE, direct_failure_message};
use crate::handlers::library::failed_track_rescan_target;
use crate::persist::PersistMsg;
use crate::playback_policy::stale_after_seek;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::NoticeKind;
use crate::queue::MpvAdvance;

impl Coordinator {
    pub(crate) async fn handle_mpv_event(&mut self, evt: EngineEvent) {
        match evt {
            EngineEvent::TimePos(t) => {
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

                let direct = self.is_direct_output();
                if self.is_playing
                    && !direct
                    && !self.crossfade.is_active()
                    && self.settings.crossfade_seconds > 0
                    && self.duration_s > 0.0
                {
                    let remaining = self.duration_s - t;
                    if remaining > 0.25
                        && remaining <= self.settings.crossfade_seconds as f64
                        && let Some(next_idx) = self.queue.auto_next_index()
                        && let Some(cur) = self.queue.current()
                        && self.crossfade_attempted_track_id.as_deref() != Some(cur.runtime_key())
                        && self.queue.crossfade_applies(
                            next_idx,
                            self.settings.crossfade_seconds,
                            direct,
                        )
                        && let Some(next_track) = self.queue.tracks().get(next_idx).cloned()
                    {
                        self.crossfade_attempted_track_id = Some(cur.runtime_key().to_owned());
                        let fade_dur =
                            std::time::Duration::from_secs_f64((remaining - 0.1).clamp(0.4, 12.0));
                        let poll =
                            std::time::Duration::from_millis(self.render_tier.poll_interval_ms);
                        let muted = self.shared_muted;
                        if let Err(err) = self
                            .crossfade
                            .begin_async(next_track, next_idx, fade_dur, poll, muted)
                            .await
                        {
                            warn!(error = %err, "Crossfade begin failed; falling back to gapless/EOF");
                            self.notice(NoticeKind::Warn, format!("Crossfade failed · {err}"));
                            self.sync_mpv_next_ignoring_crossfade();
                        }
                    }
                }
            }
            EngineEvent::Duration(d) => {
                self.duration_s = d;
                self.playback_failures = 0;
                self.emit_playback();
                self.sync_mpris().await;
            }
            EngineEvent::Pause(p) => {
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
            EngineEvent::FileLoaded => {
                self.on_ytm_file_loaded();
                self.on_ytm_video_file_loaded().await;
                self.sync_mpv_next();
            }
            EngineEvent::Buffering(buffering) => {
                self.buffering = buffering;
                self.emit(EventKind::Transport(
                    event::transport::Event::BufferingChanged(buffering),
                ));
            }
            EngineEvent::EndOfFile => {
                if self.crossfade.is_active() {
                    if !self.finish_crossfade_swap().await {
                        self.step_queue(true).await;
                    }
                } else if !self.try_ytm_premature_eof_retry().await {
                    self.step_queue(true).await;
                }
            }
            EngineEvent::AdvancedToNext(path) => {
                let expected = self.mpv_next.take();
                self.clear_ytm_current_file_loaded();
                match self.queue.on_mpv_advanced(&path, expected) {
                    MpvAdvance::Followed(track) => {
                        self.playback_failures = 0;
                        self.emit_queue();
                        self.emit_cached_stream_info_for_current();
                        self.activate_playing_track(track, 0.0, 0.0, None).await;
                    }
                    MpvAdvance::Reload(track) => {
                        info!(
                            path,
                            intended = track.runtime_key(),
                            "mpv entered a track that is no longer next; loading the intended one"
                        );
                        self.playback_failures = 0;
                        self.emit_queue();
                        self.start_current_track(0.0).await;
                    }
                    MpvAdvance::Stop => {
                        self.mpv.stop_playback();
                        self.stop_playback_keep_track(true, true).await;
                    }
                }
            }
            EngineEvent::AudioPathChanged(ap) => {
                let prev_rate = self.last_audio_path.input.as_ref().map(|a| a.rate);
                let next_rate = ap.input.as_ref().map(|a| a.rate);
                if ap.output.is_some() {
                    self.output_retries = 0;
                }
                self.last_audio_path = ap;
                if self.settings.eq_enabled
                    && !self.is_direct_output()
                    && (prev_rate != next_rate || self.peq_af_dirty_since.is_some())
                {
                    self.apply_mpv_filters_and_gain();
                }
                if self.direct_card.is_some() {
                    let dev = self.settings.audio_device.clone();
                    let (hw, altered) = tokio::join!(
                        tokio::task::spawn_blocking(move || AlsaDirect::read_hw_params(&dev)),
                        self.mpv.get_sample_alteration()
                    );
                    self.last_hw_params = hw.ok().flatten();
                    self.last_sample_alteration = altered;
                }
                self.emit_direct_status();
            }
            EngineEvent::PlaybackFailed { path, reason } if reason == AO_INIT_FAILED => {
                warn!(path, reason, "mpv could not open the audio output");
                self.handle_output_failure(&path).await;
            }
            EngineEvent::PlaybackFailed { path, reason } => {
                warn!(path, reason, "mpv playback failed");
                let current = self
                    .queue
                    .current()
                    .filter(|t| path.is_empty() || t.runtime_key() == path)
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
            EngineEvent::Exited => {
                warn!("libmpv exited unexpectedly");
                self.crossfade
                    .cancel(&self.mpv, self.shared_vol, self.shared_muted);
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
        }
    }

    async fn handle_output_failure(&mut self, path: &str) {
        let Some(track) = self
            .queue
            .current()
            .filter(|t| path.is_empty() || t.runtime_key() == path)
            .filter(|t| self.mpv_loaded_track_id.as_deref() == Some(t.runtime_key()))
            .cloned()
        else {
            self.notice(
                NoticeKind::Error,
                format!("Playback failed · {AO_INIT_FAILED}"),
            );
            return;
        };
        let position = self.position_s.max(0.0);
        let was_playing = self.is_playing;
        self.mpv_loaded_track_id = None;
        self.is_playing = false;
        self.sync_discord_rpc();
        let device = self.mpv_device();
        let direct = AlsaDirect::is_direct(&device);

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
            let free = if direct {
                Self::wait_for_card_free(&device).await
            } else {
                Ok(())
            };
            if free.is_ok()
                && self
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
            let holders = tokio::task::spawn_blocking({
                let dev = device.clone();
                move || AlsaDirect::pcm_holders(&dev)
            })
            .await
            .unwrap_or_default();
            direct_failure_message(&holders)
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
            && self.queue.tracks().len() > 1
            && self.queue.step_next(false).is_some()
        {
            self.emit_queue();
            self.start_current_track(0.0).await;
            return;
        }
        self.stop_playback_keep_track(true, true).await;
    }

    pub(crate) async fn handle_spare_mpv_event(&mut self, evt: EngineEvent) {
        match evt {
            EngineEvent::AudioPathChanged(ap) => {
                if self.crossfade.is_active() {
                    self.crossfade.set_spare_audio_path(ap);
                }
            }
            EngineEvent::TimePos(t) => {
                if self.crossfade.is_active() {
                    self.crossfade.set_spare_position(t);
                }
            }
            EngineEvent::Duration(d) => {
                if self.crossfade.is_active() {
                    self.crossfade.set_spare_duration(d);
                }
            }
            EngineEvent::PlaybackFailed { path, reason } => {
                warn!(path, reason, "Spare crossfade mpv playback failed");
                if self.crossfade.is_active()
                    && self
                        .crossfade
                        .active_target_path()
                        .is_none_or(|p| p == path || path.is_empty())
                {
                    self.crossfade
                        .cancel(&self.mpv, self.shared_vol, self.shared_muted);
                    self.crossfade_attempted_track_id =
                        self.queue.current().map(|t| t.runtime_key().to_owned());
                    self.sync_mpv_next_ignoring_crossfade();
                    self.notice(NoticeKind::Warn, format!("Crossfade failed · {reason}"));
                }
            }
            EngineEvent::Exited => {
                warn!("Spare crossfade mpv exited unexpectedly");
                if self.crossfade.is_active() {
                    self.crossfade
                        .cancel(&self.mpv, self.shared_vol, self.shared_muted);
                    self.crossfade_attempted_track_id =
                        self.queue.current().map(|t| t.runtime_key().to_owned());
                    self.sync_mpv_next_ignoring_crossfade();
                }
                self.crossfade.drop_dead_spare();
            }
            EngineEvent::FileLoaded
            | EngineEvent::Buffering(_)
            | EngineEvent::Pause(_)
            | EngineEvent::EndOfFile
            | EngineEvent::AdvancedToNext(_) => {}
        }
    }
}

pub(crate) fn track_key_is_ytm(key: &str) -> bool {
    key.starts_with("ytm:")
}
