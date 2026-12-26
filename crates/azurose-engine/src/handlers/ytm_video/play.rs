//! Music-video playback: Cover/Video toggle, the mpv surface, fallbacks and reset.
//!
//! Split from [`super`] to keep files under the 600-line rule.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use azurose_core::{PlayableTrack, YtmTrack};

use crate::backend::{MediaItem, MediaSource};
use azurose_online::ytm::{ResolvedVideoStream, YtmError};
use tracing::debug;

use super::{HIDE_GRACE, STREAM_CAP, VideoUi, YtmVideoResolveDone, map_position};
use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::NoticeKind;

impl Coordinator {
    pub(crate) async fn set_ytm_video_view(&mut self, open: bool) {
        if self.ytm_video.view_open == open {
            return;
        }
        self.ytm_video.view_open = open;
        if open {
            self.refresh_ytm_video_probe();
            // Video mode was left on: bring the video back (the song is already loaded,
            // so no `FileLoaded` would do it).
            self.start_wanted_ytm_video(false).await;
        } else {
            self.stop_ytm_video_output();
            self.emit_ytm_video();
        }
    }

    /// Stops drawing video (and any pending video resolve) without touching playback.
    fn stop_ytm_video_output(&mut self) {
        self.ytm_video.cancel_resolve();
        self.ytm_video.hidden_at = None;
        self.ytm_video.ui.shown = false;
        if let Some(surface) = self.ytm_video.surface.take() {
            self.publish_video_surface(None);
            drop(surface);
            self.backend.disable_video();
        }
    }

    /// Turns off a video that stayed hidden behind Cover for [`HIDE_GRACE`]. Called from
    /// the coordinator's 1 s housekeeping tick.
    pub(crate) fn expire_hidden_ytm_video(&mut self) {
        if self
            .ytm_video
            .hidden_at
            .is_some_and(|at| at.elapsed() >= HIDE_GRACE)
        {
            debug!("Hidden music video expired; turning video off");
            self.ytm_video.hidden_at = None;
            self.ytm_video.ui.shown = false;
            if let Some(surface) = self.ytm_video.surface.take() {
                self.publish_video_surface(None);
                drop(surface);
                self.backend.disable_video();
            }
            self.emit_ytm_video();
        }
    }

    /// Starts resolving the current track's music video streams in the background so a
    /// later Video click skips that step.
    pub(crate) async fn set_ytm_video_active(&mut self, on: bool) {
        if !on {
            self.ytm_video.want_video = false;
            self.hide_ytm_video_output();
            return;
        }
        self.ytm_video.clicked_at = Some(Instant::now());
        // Hidden behind Cover but still decoding: just show it again.
        if let Some(slot) = &self.ytm_video.surface {
            self.ytm_video.want_video = true;
            slot.set_hidden(false);
            self.ytm_video.hidden_at = None;
            self.ytm_video.ui.shown = true;
            self.emit_ytm_video();
            return;
        }
        if !self.ytm_video.view_open || !self.ytm_video.ui.available {
            return;
        }
        if !self.backend.supports_video() {
            self.notice(
                NoticeKind::Warn,
                "This libmpv build cannot draw video (render API missing)",
            );
            return;
        }
        self.ytm_video.want_video = true;
        self.start_wanted_ytm_video(true).await;
    }

    /// Starts (or keeps waiting for) the current track's music video while Video mode is
    /// selected. Called on a Video click, when the lookup lands and when mpv opened the
    /// song; it only acts once the song is loaded, so a click during a track change is
    /// queued instead of refused.
    pub(super) async fn start_wanted_ytm_video(&mut self, clicked: bool) {
        if !self.ytm_video.want_video
            || !self.ytm_video.view_open
            || self.ytm_video.surface.is_some()
        {
            return;
        }
        let Some(ytm) = self.current_ytm() else {
            return;
        };
        if self.ytm_video.ui.key.as_deref() != Some(ytm.key.as_ref()) {
            return;
        }
        if self.ytm_video.ui.mv_audio {
            self.ytm_video.ui.loading = false;
            self.start_ytm_video_output();
            return;
        }
        self.update_ytm_video_pending(&ytm);
        let Some(Some(mv_id)) = self.ytm_video.lookup.get(&ytm.video_id).cloned() else {
            self.emit_ytm_video();
            return;
        };
        if !self.backend.supports_video() {
            self.ytm_video.ui.loading = false;
            self.emit_ytm_video();
            return;
        }
        // Either mpv already opened the song (`FileLoaded`), or the song's audio stream is still
        // resolving and has not been handed to the backend yet — in the second case we can jump
        // straight to the music video once its stream is ready, skipping the intermediate Cover
        // audio load completely.
        let resolving_same = self
            .ytm
            .pending
            .as_ref()
            .is_some_and(|p| p.track.key == ytm.key)
            && !self.crossfade.is_active();
        let song_loaded = self.mpv_loaded_track_id.as_deref() == Some(ytm.key.as_ref())
            && self.ytm.current_file_loaded
            && !self.is_ytm_resolving()
            && !self.crossfade.is_active();
        if !song_loaded && !resolving_same {
            // Prefetch the music-video streams while the song finishes loading so `FileLoaded`
            // starts the video immediately from cache without racing the song's open.
            self.prefetch_ytm_video_stream(&ytm);
            self.emit_ytm_video();
            return;
        }
        if !clicked {
            self.ytm_video.clicked_at = Some(Instant::now());
        }
        let max_height = self.settings.ytm_video_max_height.height();
        let auth_epoch = self.ytm.auth_epoch;
        if let Some(stream) = self.ytm_video.cached_stream(&mv_id, max_height, auth_epoch) {
            self.ytm_video.ui.loading = false;
            if resolving_same {
                self.start_direct_mv_from_resolving(ytm, stream).await;
            } else {
                self.play_ytm_music_video(ytm, stream).await;
            }
            return;
        }
        // A prefetch for this video is already running: play when it lands.
        let was_resolving = self.ytm_video.resolve_for.as_deref() == Some(mv_id.as_str());
        if !was_resolving {
            self.start_ytm_video_resolve(&ytm, mv_id, true, false);
        }
        // After starting the resolve: it begins with `cancel_resolve`, which clears these.
        self.ytm_video.play_pending = true;
        self.ytm_video.ui.loading = true;
        self.emit_ytm_video();
    }

    /// Cover selected: hide the video but keep it decoding for [`HIDE_GRACE`]; a load
    /// still in flight finishes as a prefetch instead of starting playback.
    fn hide_ytm_video_output(&mut self) {
        self.ytm_video.play_pending = false;
        self.ytm_video.ui.loading = false;
        self.ytm_video.ui.shown = false;
        if let Some(slot) = &self.ytm_video.surface {
            slot.set_hidden(true);
            self.ytm_video.hidden_at = Some(Instant::now());
        }
        self.emit_ytm_video();
    }

    pub(crate) async fn handle_ytm_video_resolve_done(
        &mut self,
        done: Option<YtmVideoResolveDone>,
    ) {
        let Some(done) = done else {
            self.ytm_video.resolve_cancel = None;
            self.ytm_video.resolve_for = None;
            self.ytm_video.play_pending = false;
            if std::mem::take(&mut self.ytm_video.ui.loading) {
                self.emit_ytm_video();
            }
            return;
        };
        if done.generation != self.ytm_video.resolve_gen {
            return;
        }
        let play = std::mem::take(&mut self.ytm_video.play_pending);
        self.ytm_video.resolve_cancel = None;
        self.ytm_video.resolve_for = None;
        self.ytm_video.ui.loading = false;
        let stream = match done.result {
            Ok(stream) => stream,
            Err(YtmError::Cancelled) => {
                self.emit_ytm_video();
                return;
            }
            Err(err) => {
                debug!(error = %err, play, "Music video resolve failed");
                if play {
                    if self.ytm_video.ui.mv_audio
                        && let Some(ytm) = self.current_ytm().filter(|y| y.key == done.key)
                        && let Some(resume_pos) = self.take_ytm_music_video_fallback(&ytm.key)
                    {
                        let resume_tracker = self.play_tracker.snapshot_for_resume(&ytm.key);
                        self.start_ytm_track(ytm, resume_pos, false, resume_tracker)
                            .await;
                        return;
                    }
                    self.ytm_video.want_video = false;
                    self.notice(NoticeKind::Warn, format!("Music video unavailable · {err}"));
                }
                self.emit_ytm_video();
                return;
            }
        };
        debug!(
            elapsed_ms = done.started.elapsed().as_millis() as u64,
            play,
            height = stream.height,
            "Music video streams resolved"
        );
        if self.ytm_video.streams.len() >= STREAM_CAP {
            self.ytm_video.streams.clear();
        }
        self.ytm_video
            .streams
            .insert(stream.video_id.clone(), (done.max_height, stream.clone()));
        let still_current = self.current_ytm().filter(|y| y.key == done.key);
        match still_current {
            Some(ytm)
                if play
                    && self.ytm_video.want_video
                    && self.ytm_video.view_open
                    && !self.crossfade.is_active() =>
            {
                if self
                    .ytm
                    .pending
                    .as_ref()
                    .is_some_and(|p| p.track.key == ytm.key)
                {
                    self.start_direct_mv_from_resolving(ytm, stream).await;
                } else if self.mpv_loaded_track_id.as_deref() == Some(ytm.key.as_ref())
                    && !self.is_ytm_resolving()
                {
                    self.play_ytm_music_video(ytm, stream).await;
                } else {
                    self.emit_ytm_video();
                }
            }
            _ => self.emit_ytm_video(),
        }
    }

    /// Starts the music video directly while the track's Cover audio stream is still resolving,
    /// cancelling the Cover resolve so the backend loads `StreamWithVideo` once instead of
    /// buffering Cover first and tearing it down on `FileLoaded`.
    async fn start_direct_mv_from_resolving(&mut self, ytm: YtmTrack, stream: ResolvedVideoStream) {
        if !self.backend.supports_video() {
            return;
        }
        let Some(pending) = self.ytm.pending.take() else {
            return;
        };
        self.cancel_ytm_resolve();
        self.emit(EventKind::Ytm(event::ytm::Event::Resolving(None)));
        if !self.ensure_mpv_running() {
            self.pending_restore_seek = (pending.start_pos > 0.0).then_some(pending.start_pos);
            self.emit_playback();
            self.sync_mpris();
            return;
        }
        self.activate_playing_track_with_resume(
            PlayableTrack::YouTubeMusic(ytm.clone()),
            pending.start_pos,
            0.0,
            None,
            pending.resume_tracker,
        )
        .await;
        if pending.start_paused {
            self.is_playing = false;
        }
        if !self.play_ytm_music_video(ytm.clone(), stream).await {
            // Video output could not start after cancelling Cover resolve: fall back cleanly to
            // the audio track instead of leaving playback idle.
            let resume_tracker = self.play_tracker.snapshot_for_resume(&ytm.key);
            self.start_ytm_track(ytm, pending.start_pos, false, resume_tracker)
                .await;
        }
    }

    /// Reloads mpv on the music video at the matching point of the song. The runtime key
    /// stays the song's, so the queue, listens and stats keep following it. Returns `false`
    /// when the video renderer could not be enabled (no backend load was issued).
    async fn play_ytm_music_video(&mut self, ytm: YtmTrack, stream: ResolvedVideoStream) -> bool {
        let mv_duration = stream.duration_s.filter(|d| d.is_finite() && *d > 0.0);
        // When retrying the same music video after a playback error, keep the original song
        // duration and current MV position instead of scaling the position a second time.
        let (song_duration, pos) = match &self.ytm_video.playing {
            Some((mv_id, orig_song_duration, _))
                if self.ytm_video.ui.mv_audio && mv_id == &stream.video_id =>
            {
                (*orig_song_duration, self.position_s.max(0.0))
            }
            _ => (
                self.duration_s,
                map_position(self.position_s, self.duration_s, mv_duration),
            ),
        };
        let resume = self.play_tracker.snapshot_for_resume(&ytm.key);
        let item = MediaItem {
            key: ytm.key.to_string(),
            source: MediaSource::StreamWithVideo {
                video_url: stream.video_url.clone(),
                audio_url: stream.audio_url.clone(),
            },
            gain: None,
            bits_per_sample: 0,
        };
        self.ytm_video.ui.aspect = (stream.width > 0 && stream.height > 0)
            .then(|| stream.width as f32 / stream.height as f32);
        // Renderer and `vid=auto` first, so the file opens with its video track selected.
        // Without a renderer there is nothing to show: keep playing the song version.
        if !self.start_ytm_video_output() {
            return false;
        }
        if let Some(at) = self.ytm_video.clicked_at {
            debug!(
                since_click_ms = at.elapsed().as_millis() as u64,
                "Loading music video in mpv"
            );
        }
        self.seek_guard = None;
        self.backend.load(
            item,
            std::time::Duration::from_secs_f64(pos.max(0.0)),
            self.is_playing,
        );
        self.ytm_video.playing = Some((stream.video_id.clone(), song_duration, mv_duration));
        // `loadfile replace` dropped the gapless entry; `FileLoaded` appends it again.
        self.mpv_next = None;
        self.clear_ytm_current_file_loaded();
        self.position_s = pos;
        if let Some(d) = mv_duration {
            self.duration_s = d;
        }
        if let Some((heard, recorded)) = resume {
            self.play_tracker
                .restore_at(ytm.key.to_string(), pos, heard, recorded);
        }
        self.ytm_video.ui.mv_audio = true;
        self.emit_ytm_stream_info(
            &ytm.key,
            stream.acodec.clone(),
            stream.abr_kbps,
            stream.asr_hz,
        );
        self.emit_ytm_video();
        self.emit_playback();
        self.sync_mpris();
        true
    }

    /// Enables the renderer and shows it; false (with a notice) when that failed.
    fn start_ytm_video_output(&mut self) -> bool {
        let max_height = self.settings.ytm_video_max_height.height();
        self.ytm_video.hidden_at = None;
        let ok = match self.backend.enable_video(max_height) {
            Ok(slot) => {
                self.publish_video_surface(Some(Arc::clone(&slot)));
                self.ytm_video.surface = Some(slot);
                self.ytm_video.ui.shown = true;
                true
            }
            Err(err) => {
                // Leave Video mode, or every following track would fail the same way.
                self.ytm_video.want_video = false;
                self.ytm_video.ui.loading = false;
                self.notice(NoticeKind::Warn, format!("Video output failed · {err}"));
                false
            }
        };
        self.emit_ytm_video();
        ok
    }

    /// A different file is (about to be) playing: video goes off, the next track plays its
    /// song version, and the view re-probes for the new track.
    pub(crate) fn on_ytm_video_track_changed(&mut self) {
        self.stop_ytm_video_output();
        self.ytm_video.playing = None;
        self.ytm_video.fail_retried_mv_id = None;
        self.ytm_video.ui.mv_audio = false;
        self.refresh_ytm_video_probe();
    }

    /// The song's stream resolve started: Video mode shows its placeholder meanwhile.
    pub(crate) fn sync_ytm_video_pending(&mut self) {
        if let Some(ytm) = self.current_ytm() {
            let before = self.ytm_video.ui.loading;
            self.update_ytm_video_pending(&ytm);
            if before != self.ytm_video.ui.loading {
                self.emit_ytm_video();
            }
        }
    }

    pub(crate) fn on_ytm_video_settings_changed(&mut self) {
        // A resolve in flight was for the old height; Video has to be pressed again.
        if self.ytm_video.resolve_for.is_some() {
            self.ytm_video.cancel_resolve();
            self.emit_ytm_video();
        }
        self.ytm_video.streams.clear();
        self.ytm_video.fail_retried_mv_id = None;
        self.backend
            .set_video_max_height(self.settings.ytm_video_max_height.height());
    }

    /// The persisted `ytm_video_autoplay` setting changed (D-31).
    ///
    /// Turning it on arms Video mode and, while a YouTube Music track is playing with the
    /// Fullscreen view open, starts its music video right away. Turning it off leaves Video mode
    /// for the following tracks without touching the runtime Cover/Video toggle.
    pub(crate) async fn on_ytm_video_autoplay_changed(&mut self) {
        if !self.settings.ytm_video_autoplay {
            self.ytm_video.want_video = false;
            if self.ytm_video.surface.is_none() {
                self.ytm_video.play_pending = false;
                if self.ytm_video.ui.loading {
                    self.ytm_video.ui.loading = false;
                    self.emit_ytm_video();
                }
            }
            return;
        }
        self.ytm_video.want_video = true;
        if !self.ytm_video.view_open
            || self
                .current_ytm()
                .filter(|_| self.settings.ytm_enabled)
                .is_none()
        {
            return;
        }
        self.refresh_ytm_video_probe();
        self.start_wanted_ytm_video(false).await;
    }

    /// The current position on the song's timeline (mapped back while the music video's
    /// audio plays), for reloading the song version.
    pub(crate) fn ytm_song_position(&self) -> f64 {
        let pos = self.position_s.max(0.0);
        match &self.ytm_video.playing {
            Some((_, song, mv)) if self.ytm_video.ui.mv_audio => {
                map_position(pos, mv.unwrap_or(0.0), Some(*song).filter(|d| *d > 0.0))
            }
            _ => pos,
        }
    }

    /// Retries a failed or truncated music video once via signed-in WEB_REMIX before giving up
    /// and falling back to the audio-only song version.
    pub(crate) fn try_ytm_music_video_retry(&mut self, key: &str) -> bool {
        if !self.ytm_video.ui.mv_audio
            || !self.ytm_video.view_open
            || self.ytm_video.ui.key.as_deref() != Some(key)
            || self.ytm.auth_context.is_none()
        {
            return false;
        }
        let Some((mv_id, _, _)) = self.ytm_video.playing.clone() else {
            return false;
        };
        if self.ytm_video.fail_retried_mv_id.as_deref() == Some(mv_id.as_str()) {
            return false;
        }
        let Some(ytm) = self.current_ytm().filter(|y| y.key.as_ref() == key) else {
            return false;
        };
        self.ytm_video.fail_retried_mv_id = Some(mv_id.clone());
        self.ytm_video.streams.remove(&mv_id);
        self.start_ytm_video_resolve(&ytm, mv_id, true, true);
        self.ytm_video.play_pending = true;
        self.ytm_video.ui.loading = true;
        self.emit_ytm_video();
        true
    }

    /// When the music video of `key` was playing and failed or ended early: forgets its
    /// stream and returns where the song version should resume. The song's own retry and
    /// cached stream are left alone.
    pub(crate) fn take_ytm_music_video_fallback(&mut self, key: &str) -> Option<f64> {
        if !self.ytm_video.ui.mv_audio || self.ytm_video.ui.key.as_deref() != Some(key) {
            return None;
        }
        let pos = self.ytm_song_position();
        if let Some((mv_id, _, _)) = &self.ytm_video.playing {
            self.ytm_video.streams.remove(mv_id);
        }
        self.ytm_video.want_video = false;
        self.notice(
            NoticeKind::Warn,
            "Music video stopped · playing the song instead",
        );
        Some(pos)
    }

    pub(crate) fn reset_ytm_video(&mut self) {
        self.ytm_video.want_video = false;
        self.stop_ytm_video_output();
        self.ytm_video.probe_gen = self.ytm_video.probe_gen.wrapping_add(1);
        self.ytm_video.probe_vid = None;
        self.ytm_video.fail_retried_mv_id = None;
        self.ytm_video.streams.clear();
        if self.ytm_video.ui.key.is_some() {
            self.ytm_video.ui = VideoUi::default();
            self.emit_ytm_video();
        }
    }

    pub(crate) fn shutdown_ytm_video(&mut self) {
        if let Some(cancel) = self.ytm_video.resolve_cancel.take() {
            cancel.store(true, Ordering::Release);
        }
    }
}
