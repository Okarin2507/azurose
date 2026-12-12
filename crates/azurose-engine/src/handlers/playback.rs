//! Transport, queue commands and the playing-track lifecycle.
//!
//! Port of `legacy/desktop-iced/src/controller/playback.rs:60-610` and `:1115-1165`.
//! Submodules: [`events`] (mpv event reconciliation), [`gapless`] (next-target hand-feeding),
//! [`crossfade`] (fade stepping and swap).
//!
//! TEMPORARY(WP3.3): the handler drives `MpvEngine` and the spare crossfade instance directly;
//! `PlaybackBackend` replaces them.

mod crossfade;
mod emit;
mod events;
#[cfg(feature = "ytm")]
pub(crate) use events::track_key_is_ytm;
mod gapless;

use std::path::PathBuf;
use std::time::Instant;

use azurose_audio_mpv::PlayTarget;
use azurose_core::PlayableTrack;
use tracing::warn;

use crate::coordinator::Coordinator;
use crate::playback_policy::should_emit_on_tick_mode_change;
use crate::protocol::command::transport::Command as TransportCommand;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{NoticeKind, PlaybackTickMode, QueueRef, QueueScope, RepeatMode};

/// Tracks that fail to load sequentially are skipped up to this many times before stopping.
pub(crate) const MAX_FAILED_SKIPS: u32 = 5;

impl Coordinator {
    /// Queue-section operations wait for the two-section model (WP3.2 step 3).
    // TODO(step3): implement the user/source queue sections and remove this warning path.
    fn queue_not_yet_ported(&self, what: &str) {
        warn!(target: "azurose_engine::queue", "{what}: not yet ported (WP3.2 step 3)");
    }
}

impl Coordinator {
    pub(crate) async fn handle_transport_command(&mut self, cmd: TransportCommand) {
        match cmd {
            TransportCommand::SetTickMode(mode) => self.set_playback_tick_mode(mode),
            TransportCommand::PlaySource {
                source,
                tracks,
                start,
                shuffle,
            } => {
                self.source_descriptor = source;
                self.play_track_list(tracks, start.map(|i| i as usize), shuffle)
                    .await;
            }
            TransportCommand::InsertPlayNext(tracks) => {
                self.enqueue_with_notice(tracks, true).await
            }
            TransportCommand::InsertIntoQueue(tracks) => {
                self.enqueue_with_notice(tracks, false).await
            }
            TransportCommand::RemoveFromQueue(queue_ref) => match queue_ref {
                QueueRef::Source(idx) => self.remove_queue_index(idx as usize).await,
                // TODO(step3): the flat step-2 queue has no user section; the two-section model
                // resolves this to `play_next`.
                QueueRef::PlayNext(_) => self.queue_not_yet_ported("RemoveFromQueue(PlayNext)"),
            },
            TransportCommand::MoveInQueue { .. } => self.queue_not_yet_ported("MoveInQueue"),
            TransportCommand::ClearQueue(scope) => match scope {
                QueueScope::All => self.clear_queue().await,
                QueueScope::PlayNext | QueueScope::Source => {
                    self.queue_not_yet_ported("ClearQueue(play-next/source)")
                }
            },
            TransportCommand::JumpToQueue(queue_ref) => match queue_ref {
                QueueRef::Source(idx) => self.jump_to_queue_index(idx as usize).await,
                QueueRef::PlayNext(_) => self.queue_not_yet_ported("JumpToQueue(PlayNext)"),
            },
            TransportCommand::TogglePlayPause => self.toggle_play_pause().await,
            TransportCommand::Next => self.next_track().await,
            TransportCommand::Previous => self.previous_track().await,
            TransportCommand::ToggleShuffle => self.toggle_shuffle_mode().await,
            TransportCommand::CycleRepeat => self.cycle_repeat_mode().await,
            TransportCommand::SeekSeconds(sec) => self.seek_seconds(sec).await,
        }
    }

    pub(crate) async fn play_track_list(
        &mut self,
        tracks: Vec<PlayableTrack>,
        start_index: Option<usize>,
        shuffle: Option<bool>,
    ) {
        self.crossfade
            .cancel(&self.mpv, self.shared_vol, self.shared_muted);
        self.cancel_ytm_radio();
        self.queue
            .set_queue_with_shuffle(tracks, start_index, shuffle);
        self.playback_failures = 0;
        self.emit_queue();
        self.save_queue_async();
        self.start_current_track(0.0).await;
    }

    pub(crate) async fn jump_to_queue_index(&mut self, idx: usize) {
        self.playback_failures = 0;
        self.crossfade
            .cancel(&self.mpv, self.shared_vol, self.shared_muted);
        if self.queue.jump_to(idx).is_some() {
            self.emit_queue();
            self.start_current_track(0.0).await;
        }
    }

    pub(crate) async fn enqueue_with_notice(&mut self, tracks: Vec<PlayableTrack>, at_front: bool) {
        let n = tracks.len();
        if n == 0 {
            return;
        }
        let first_title = tracks[0].title().to_owned();
        self.enqueue_hand(tracks, at_front).await;
        let msg = match (at_front, n) {
            (true, 1) => format!("Plays next · {first_title}"),
            (true, _) => format!("Plays next · {n} tracks"),
            (false, 1) => format!("Track added · queue: {first_title}"),
            (false, _) => format!("Tracks added · queue ({n})"),
        };
        self.notice(NoticeKind::Success, msg);
    }

    pub(crate) async fn enqueue_hand(&mut self, tracks: Vec<PlayableTrack>, at_front: bool) {
        if tracks.is_empty() {
            return;
        }
        if self.crossfade.is_active() {
            self.crossfade
                .cancel(&self.mpv, self.shared_vol, self.shared_muted);
        }
        self.crossfade_attempted_track_id = None;
        let started_new = if at_front {
            self.queue.play_next(tracks)
        } else {
            self.queue.enqueue(tracks)
        };
        self.emit_queue();
        self.save_queue_async();
        if !started_new {
            self.sync_mpv_next();
            self.sync_mpris().await;
        } else {
            self.start_current_track(0.0).await;
        }
    }

    pub(crate) async fn remove_queue_index(&mut self, idx: usize) {
        let was_current = self.queue.index() == Some(idx);
        if !self.queue.remove_at(idx) {
            return;
        }
        self.crossfade_attempted_track_id = None;
        if was_current {
            self.crossfade
                .cancel(&self.mpv, self.shared_vol, self.shared_muted);
        } else {
            self.cancel_crossfade_if_target_missing();
        }
        self.emit_queue();
        self.save_queue_async();
        if was_current {
            if self.queue.current().is_some() {
                self.start_current_track(0.0).await;
            } else {
                self.stop_to_idle().await;
            }
        } else {
            self.sync_mpv_next();
            self.sync_mpris().await;
            self.maybe_trigger_ytm_autoplay_radio();
        }
    }

    pub(crate) async fn clear_queue(&mut self) {
        self.cancel_ytm_radio();
        self.crossfade
            .cancel(&self.mpv, self.shared_vol, self.shared_muted);
        self.crossfade_attempted_track_id = None;
        self.queue.clear();
        self.emit_queue();
        self.save_queue_async();
        self.stop_to_idle().await;
    }

    pub(crate) async fn toggle_play_pause(&mut self) {
        self.playback_failures = 0;
        self.output_retries = 0;
        let had_track = self.mpv_loaded_track_id.is_some();
        let was_running = self.mpv.is_running();
        if had_track {
            if !self.ensure_mpv_running() {
                return;
            }
            if !was_running {
                // Fresh mpv instance has no file loaded yet: reload from the current position.
                let resume = self
                    .pending_restore_seek
                    .take()
                    .unwrap_or(self.position_s)
                    .max(0.0);
                self.start_current_track(resume).await;
                return;
            }
            if self.is_playing && self.crossfade.is_active() {
                self.crossfade
                    .cancel(&self.mpv, self.shared_vol, self.shared_muted);
            }
            self.mpv.toggle_pause();
        } else if !self.toggle_ytm_resolving_pause() {
            self.play_or_resume().await;
        }
    }

    pub(crate) async fn play_or_resume(&mut self) {
        self.playback_failures = 0;
        self.output_retries = 0;
        if self.mpv_loaded_track_id.is_some() {
            let was_running = self.mpv.is_running();
            if !self.ensure_mpv_running() {
                return;
            }
            if !was_running {
                let resume = self
                    .pending_restore_seek
                    .take()
                    .unwrap_or(self.position_s)
                    .max(0.0);
                self.start_current_track(resume).await;
            } else {
                self.mpv.set_paused(false);
            }
        } else if self.is_ytm_resolving() {
            self.set_ytm_resolving_paused(false);
        } else if self.queue.current().is_some() {
            let seek = self.pending_restore_seek.take().unwrap_or(0.0);
            self.start_current_track(seek).await;
        } else if let Some(first) = self.first_library_track() {
            self.queue.set_queue(vec![first], Some(0));
            self.emit_queue();
            self.save_queue_async();
            self.start_current_track(0.0).await;
        }
    }

    pub(crate) async fn next_track(&mut self) {
        self.playback_failures = 0;
        self.crossfade
            .cancel(&self.mpv, self.shared_vol, self.shared_muted);
        self.step_queue(false).await;
    }

    pub(crate) async fn previous_track(&mut self) {
        self.playback_failures = 0;
        self.crossfade
            .cancel(&self.mpv, self.shared_vol, self.shared_muted);
        self.crossfade_attempted_track_id = None;
        if self.position_s > 3.0 {
            if self.mpv_loaded_track_id.is_some() {
                self.mpv.seek(0.0);
            } else if !self.set_ytm_resolving_seek(0.0) {
                self.pending_restore_seek = Some(0.0);
            }
            self.position_s = 0.0;
            self.emit_playback();
            self.sync_discord_rpc();
            if self.mpv_loaded_track_id.is_none() {
                self.save_session_state_async();
            }
            if let Some(mpris) = &self.mpris {
                mpris.seeked_to(0).await;
            }
        } else if self.queue.step_prev().is_some() {
            self.emit_queue();
            self.start_current_track(0.0).await;
        }
    }

    pub(crate) async fn toggle_shuffle_mode(&mut self) {
        self.set_shuffle_mode(!self.queue.shuffle()).await;
    }

    pub(crate) async fn set_shuffle_mode(&mut self, enabled: bool) {
        self.crossfade
            .cancel(&self.mpv, self.shared_vol, self.shared_muted);
        self.crossfade_attempted_track_id = None;
        self.queue.set_shuffle(enabled);
        self.emit_queue();
        self.save_queue_async();
        self.sync_mpv_next();
        self.sync_mpris().await;
        self.maybe_trigger_ytm_autoplay_radio();
    }

    pub(crate) async fn cycle_repeat_mode(&mut self) {
        let next = self.queue.repeat().cycle();
        self.set_repeat_mode(next).await;
    }

    pub(crate) async fn set_repeat_mode(&mut self, mode: RepeatMode) {
        self.queue.set_repeat(mode);
        self.crossfade_attempted_track_id = None;
        let fade_valid = mode != RepeatMode::One
            && self
                .queue
                .auto_next_index()
                .zip(self.crossfade.active_target())
                .is_some_and(|(next_idx, (tid, hint))| {
                    self.queue.find_track_near(hint, tid) == Some(next_idx)
                        && self.queue.crossfade_applies(
                            next_idx,
                            self.settings.crossfade_seconds,
                            self.is_direct_output(),
                        )
                });
        if !fade_valid && self.crossfade.is_active() {
            self.crossfade
                .cancel(&self.mpv, self.shared_vol, self.shared_muted);
        }
        self.emit_queue();
        self.save_session_state_async();
        self.sync_mpv_next();
        self.sync_mpris().await;
        self.maybe_trigger_ytm_autoplay_radio();
    }

    pub(crate) async fn seek_seconds(&mut self, sec: f64) {
        let target = if self.duration_s > 0.0 {
            sec.clamp(0.0, self.duration_s)
        } else {
            sec.max(0.0)
        };
        self.crossfade
            .cancel(&self.mpv, self.shared_vol, self.shared_muted);
        if self.mpv_loaded_track_id.is_some() {
            self.seek_guard = Some((target, Instant::now()));
            self.mpv.seek(target);
        } else if !self.set_ytm_resolving_seek(target) && self.queue.current().is_some() {
            self.pending_restore_seek = Some(target);
        }
        self.position_s = target;
        self.crossfade_attempted_track_id = None;
        self.emit_playback();
        self.sync_discord_rpc();
        // A seek is a deliberate position change; save it even though the periodic 15 s save
        // would eventually catch it.
        self.save_session_state_async();
        if let Some(mpris) = &self.mpris {
            mpris
                .seeked_to((self.position_s * 1_000_000.0) as i64)
                .await;
        }
    }

    pub(crate) fn set_playback_tick_mode(&mut self, mode: PlaybackTickMode) {
        let prev = self.playback_tick_mode;
        self.playback_tick_mode = mode;
        if should_emit_on_tick_mode_change(prev, mode, self.is_playing) {
            self.emit_playback();
        }
    }

    pub(crate) fn set_crossfade_seconds(&mut self, secs: i32) {
        if self.direct_card.is_some() {
            self.emit(EventKind::Settings(event::settings::Event::Saved(
                Box::new(self.settings.clone()),
            )));
            return;
        }
        let normalized = if azurose_core::CROSSFADE_CHOICES.contains(&secs) {
            secs
        } else {
            0
        };
        self.settings.crossfade_seconds = normalized;
        self.crossfade_attempted_track_id = None;
        if normalized == 0 && self.crossfade.is_active() {
            self.crossfade
                .cancel(&self.mpv, self.shared_vol, self.shared_muted);
        }
        self.sync_mpv_next();
        self.settings_dirty_since = Some(Instant::now());
        self.emit(EventKind::Settings(event::settings::Event::Saved(
            Box::new(self.settings.clone()),
        )));
    }

    pub(crate) fn cancel_crossfade_if_target_missing(&mut self) {
        if let Some((tid, hint)) = self
            .crossfade
            .active_target()
            .map(|(id, i)| (id.to_owned(), i))
            && self.queue.find_track_near(hint, &tid).is_none()
        {
            self.crossfade
                .cancel(&self.mpv, self.shared_vol, self.shared_muted);
        }
    }

    pub(crate) async fn activate_playing_track(
        &mut self,
        track: PlayableTrack,
        pos_s: f64,
        initial_heard: f64,
        duration_override: Option<f64>,
    ) {
        self.activate_playing_track_with_resume(
            track,
            pos_s,
            initial_heard,
            duration_override,
            None,
        )
        .await;
    }

    pub(crate) async fn activate_playing_track_with_resume(
        &mut self,
        track: PlayableTrack,
        pos_s: f64,
        initial_heard: f64,
        duration_override: Option<f64>,
        resume_tracker: Option<(f64, bool)>,
    ) {
        let key = track.runtime_key().to_owned();
        // Loaded id first, so Video mode sees the song as playing (placeholder, prefetch).
        self.mpv_loaded_track_id = Some(key.clone());
        self.seek_guard = None;
        self.on_ytm_video_track_changed();
        self.pending_restore_seek = None;
        self.crossfade_attempted_track_id = None;
        self.position_s = pos_s;
        self.duration_s = duration_override
            .filter(|d| d.is_finite() && *d > 0.0)
            .unwrap_or_else(|| track.duration());
        self.is_playing = true;
        match resume_tracker {
            // Crossfade/gapless overlap of the same play: keep the accumulated listen credit.
            Some((heard, recorded))
                if self
                    .listens
                    .current
                    .as_ref()
                    .is_some_and(|(cur, _, _)| cur.runtime_key() == key) =>
            {
                self.play_tracker.restore_at(key, pos_s, heard, recorded);
            }
            _ => {
                self.finalize_listen();
                self.play_tracker.reset_at(Some(key), pos_s, initial_heard);
                self.begin_listen(&track, pos_s);
            }
        }

        self.sync_mpv_next();
        self.emit(EventKind::Transport(
            event::transport::Event::CurrentChanged {
                track: Some((&track).into()),
            },
        ));
        self.emit_playback();
        self.load_lyrics_async(&track);
        self.load_accent_async(Some(&track));
        self.save_session_state_async();
        self.sync_mpris().await;
        self.sync_tray().await;
        self.try_drain_deferred_replay_gain();
        self.refresh_direct_rg().await;
        self.maybe_trigger_ytm_autoplay_radio();
    }

    pub(crate) async fn stop_playback_keep_track(&mut self, clear_restore: bool, reset_pos: bool) {
        self.cancel_ytm_resolve();
        self.cancel_ytm_preresolve();
        self.reset_ytm_track_flags();
        self.cancel_lyrics_load();
        // End of queue / engine exit: the finished play is recorded now (`take_finished` is
        // one-shot, and a replay restarts through `activate_playing_track`).
        self.finalize_listen();
        self.is_playing = false;
        self.mpv_loaded_track_id = None;
        // After the resolve and loaded id are cleared, so Video mode stops waiting.
        self.on_ytm_video_track_changed();
        self.crossfade_attempted_track_id = None;
        if clear_restore {
            self.pending_restore_seek = None;
        }
        if reset_pos {
            self.position_s = 0.0;
        }
        self.emit_playback();
        self.save_session_state_async();
        self.sync_mpris().await;
        self.sync_tray().await;
        self.try_drain_deferred_replay_gain();
    }

    pub(crate) async fn stop_to_idle(&mut self) {
        self.cancel_ytm_resolve();
        self.cancel_ytm_preresolve();
        self.reset_ytm_track_flags();
        self.cancel_lyrics_load();
        self.mpv.stop_playback();
        self.mpv_next = None;
        self.mpv_loaded_track_id = None;
        self.pending_restore_seek = None;
        self.crossfade_attempted_track_id = None;
        self.is_playing = false;
        self.position_s = 0.0;
        self.duration_s = 0.0;
        self.finalize_listen();
        self.play_tracker.reset(None);
        self.listens.current = None;
        self.on_ytm_video_track_changed();
        self.emit(EventKind::Transport(
            event::transport::Event::CurrentChanged { track: None },
        ));
        self.emit(EventKind::Lyrics(event::lyrics::Event::Updated {
            track_id: None,
            lyrics: None,
        }));
        self.load_accent_async(None);
        self.emit_playback();
        self.sync_mpris().await;
        self.sync_tray().await;
        self.try_drain_deferred_replay_gain();
    }

    pub(crate) async fn start_current_track(&mut self, start_seconds: f64) {
        self.cancel_ytm_resolve();
        self.cancel_ytm_preresolve();
        self.reset_ytm_track_flags();
        self.cancel_lyrics_load();
        let Some(track) = self.queue.current().cloned() else {
            return;
        };
        if !self.ensure_mpv_running() {
            self.mpv_loaded_track_id = None;
            self.pending_restore_seek = (start_seconds > 0.0).then_some(start_seconds);
            self.is_playing = false;
            self.emit_playback();
            self.sync_mpris().await;
            return;
        }
        if self.peq_af_dirty_since.is_some() {
            self.apply_mpv_filters_and_gain();
        }
        match track {
            PlayableTrack::Local(ref local) => {
                self.mpv.play_target(
                    &local.id,
                    &PlayTarget::LocalFile(PathBuf::from(&local.file_path)),
                    start_seconds,
                );
                self.activate_playing_track(track, start_seconds, 0.0, None)
                    .await;
            }
            PlayableTrack::YouTubeMusic(ytm) => {
                self.start_ytm_track(ytm, start_seconds, false, None).await;
            }
        }
    }

    pub(crate) fn first_library_track(&self) -> Option<PlayableTrack> {
        self.albums
            .first()
            .and_then(|a| a.tracks.first().cloned().map(PlayableTrack::Local))
    }
}
