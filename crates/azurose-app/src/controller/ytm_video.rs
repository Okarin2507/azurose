//! Official music videos for YouTube Music tracks, shown in Fullscreen Now Playing.
//!
//! While the Fullscreen view is open the coordinator looks up the music video (OMV) of the
//! current track off-thread and, once found, resolves its streams ahead of time so turning
//! Video on only has to reload mpv. Turning Video on reloads mpv on the OMV's video + audio
//! streams under the same runtime key (queue, stats and likes stay on the song) and starts
//! libmpv's software renderer into a [`VideoFrameSlot`] the UI draws. Switching to Cover hides
//! the video but keeps it decoding (as thumbnails) for [`HIDE_GRACE`], so switching back is
//! instant; after that, or when Fullscreen closes, the renderer is freed (`vid=no`). The music
//! video's audio keeps playing until the track changes.

#[cfg(feature = "youtube-music")]
mod imp {
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant, SystemTime};

    use azurose_audio::PlayTarget;
    use azurose_core::{PlayableTrack, YtmTrack};
    use azurose_linux::ytm::{InnertubeClient, ResolvedVideoStream, YtmError, resolve_music_video};
    use tokio::sync::mpsc;
    use tracing::debug;

    use super::super::Coordinator;
    use super::super::types::{ControllerEvent, NoticeKind, YtmVideoUiState};

    /// Music-video lookups kept per session (song video id → music video id or none).
    const LOOKUP_CAP: usize = 256;
    /// Resolved video streams kept per session.
    const STREAM_CAP: usize = 16;
    /// A cached stream must stay valid at least this long to be reused.
    const STREAM_MIN_TTL: Duration = Duration::from_secs(120);
    /// A failed lookup is not retried for the same song before this.
    const PROBE_RETRY_AFTER: Duration = Duration::from_secs(60);
    /// How long a video hidden behind Cover keeps decoding before it is turned off.
    pub(in super::super) const HIDE_GRACE: Duration = Duration::from_secs(45);

    pub(in super::super) struct YtmVideoProbeDone {
        generation: u64,
        video_id: String,
        result: Result<Option<String>, YtmError>,
    }

    pub(in super::super) struct YtmVideoResolveDone {
        generation: u64,
        key: Arc<str>,
        max_height: u32,
        started: Instant,
        result: Result<ResolvedVideoStream, YtmError>,
    }

    pub(in super::super) struct YtmVideoState {
        view_open: bool,
        lookup: HashMap<String, Option<String>>,
        /// Song video id → when its lookup last failed.
        probe_failed: HashMap<String, Instant>,
        probe_gen: u64,
        probe_vid: Option<String>,
        pub probe_rx: Option<mpsc::UnboundedReceiver<YtmVideoProbeDone>>,
        /// Music video id → (max height it was resolved for, stream).
        streams: HashMap<String, (u32, ResolvedVideoStream)>,
        resolve_gen: u64,
        resolve_cancel: Option<Arc<AtomicBool>>,
        pub resolve_rx: Option<mpsc::UnboundedReceiver<YtmVideoResolveDone>>,
        /// Music video id the in-flight resolve is for.
        resolve_for: Option<String>,
        /// Play the music video as soon as the in-flight resolve finishes (Video was clicked);
        /// otherwise the resolve is a prefetch that only fills `streams`.
        play_pending: bool,
        /// While mpv plays a music video: its id, the song's duration and the video's.
        playing: Option<(String, f64, Option<f64>)>,
        /// When the video was hidden behind Cover (still decoding).
        hidden_at: Option<Instant>,
        /// When Video was clicked, for load timing logs.
        clicked_at: Option<Instant>,
        /// Video (not Cover) is the selected mode: it carries over to the next tracks, whose
        /// music videos start on their own once the song is loaded.
        want_video: bool,
        ui: YtmVideoUiState,
    }

    impl YtmVideoState {
        pub(in super::super) fn new() -> Self {
            Self {
                view_open: false,
                lookup: HashMap::new(),
                probe_failed: HashMap::new(),
                probe_gen: 0,
                probe_vid: None,
                probe_rx: None,
                streams: HashMap::new(),
                resolve_gen: 0,
                resolve_cancel: None,
                resolve_rx: None,
                resolve_for: None,
                play_pending: false,
                playing: None,
                hidden_at: None,
                clicked_at: None,
                want_video: false,
                ui: YtmVideoUiState::default(),
            }
        }

        fn cached_stream(
            &self,
            mv_id: &str,
            max_height: u32,
            auth_epoch: u64,
        ) -> Option<ResolvedVideoStream> {
            let (h, stream) = self.streams.get(mv_id)?;
            let fresh = stream
                .expires_at
                .duration_since(SystemTime::now())
                .is_ok_and(|left| left >= STREAM_MIN_TTL);
            (*h == max_height && stream.auth_epoch == auth_epoch && fresh).then(|| stream.clone())
        }

        fn cancel_resolve(&mut self) {
            self.resolve_gen = self.resolve_gen.wrapping_add(1);
            if let Some(cancel) = self.resolve_cancel.take() {
                cancel.store(true, Ordering::Release);
            }
            self.resolve_rx = None;
            self.resolve_for = None;
            self.play_pending = false;
            self.ui.loading = false;
        }
    }

    /// Maps a position in the song onto the music video by relative progress (music videos
    /// often run longer than the song), clamped inside the target.
    pub(in super::super) fn map_position(pos_s: f64, from_s: f64, to_s: Option<f64>) -> f64 {
        let pos = if pos_s.is_finite() {
            pos_s.max(0.0)
        } else {
            0.0
        };
        match to_s.filter(|d| d.is_finite() && *d > 0.0) {
            Some(to) if from_s.is_finite() && from_s > 0.0 => {
                (pos * to / from_s).clamp(0.0, (to - 1.0).max(0.0))
            }
            Some(to) => pos.min((to - 1.0).max(0.0)),
            None => pos,
        }
    }

    impl Coordinator {
        fn current_ytm(&self) -> Option<YtmTrack> {
            self.queue
                .current()
                .and_then(PlayableTrack::ytm_track)
                .cloned()
        }

        fn emit_ytm_video(&self) {
            let _ = self
                .ui_tx
                .send(ControllerEvent::YtmVideoUpdated(self.ytm_video.ui.clone()));
        }

        /// Fullscreen opened (`true`) or closed/hidden (`false`).
        pub(in super::super) async fn set_ytm_video_view(&mut self, open: bool) {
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
            if self.ytm_video.ui.surface.take().is_some() {
                self.mpv.disable_video();
            }
        }

        /// Turns off a video that stayed hidden behind Cover for [`HIDE_GRACE`]. Called from
        /// the coordinator's 1 s housekeeping tick.
        pub(in super::super) fn expire_hidden_ytm_video(&mut self) {
            if self
                .ytm_video
                .hidden_at
                .is_some_and(|at| at.elapsed() >= HIDE_GRACE)
            {
                debug!("Hidden music video expired; turning video off");
                self.ytm_video.hidden_at = None;
                self.ytm_video.ui.shown = false;
                if self.ytm_video.ui.surface.take().is_some() {
                    self.mpv.disable_video();
                }
                self.emit_ytm_video();
            }
        }

        /// Starts resolving the current track's music video streams in the background so a
        /// later Video click skips that step.
        fn prefetch_ytm_video_stream(&mut self, ytm: &YtmTrack) {
            let Some(Some(mv_id)) = self.ytm_video.lookup.get(&ytm.video_id).cloned() else {
                return;
            };
            // Wait until the song's own stream is resolved and handed to mpv: resolving both at
            // once would slow the song down (its yt-dlp fallback shares a lock with ours).
            if !self.ytm_video.view_open
                || self.ytm_video.ui.mv_audio
                || self.is_ytm_resolving()
                || self.mpv_loaded_track_id.as_deref() != Some(ytm.key.as_ref())
                || self.ytm_video.resolve_for.as_deref() == Some(mv_id.as_str())
            {
                return;
            }
            let max_height = self.settings.ytm_video_max_height.height();
            if self
                .ytm_video
                .cached_stream(&mv_id, max_height, self.ytm.auth_epoch)
                .is_some()
            {
                return;
            }
            self.start_ytm_video_resolve(ytm, mv_id, false);
        }

        /// mpv opened the current file: the song is playing, so a music video found for it can
        /// be prefetched now.
        pub(in super::super) async fn on_ytm_video_file_loaded(&mut self) {
            if let Some(ytm) = self.current_ytm().filter(|_| self.settings.ytm_enabled) {
                if self.ytm_video.want_video {
                    self.start_wanted_ytm_video(false).await;
                } else {
                    self.prefetch_ytm_video_stream(&ytm);
                }
            }
        }

        fn start_ytm_video_resolve(&mut self, ytm: &YtmTrack, mv_id: String, play: bool) {
            self.ytm_video.cancel_resolve();
            let generation = self.ytm_video.resolve_gen;
            let cancel = Arc::new(AtomicBool::new(false));
            let (tx, rx) = mpsc::unbounded_channel();
            self.ytm_video.resolve_cancel = Some(Arc::clone(&cancel));
            self.ytm_video.resolve_rx = Some(rx);
            self.ytm_video.resolve_for = Some(mv_id.clone());
            self.ytm_video.play_pending = play;
            let max_height = self.settings.ytm_video_max_height.height();
            let auth_epoch = self.ytm.auth_epoch;
            let auth = self.ytm.auth_context.clone();
            let key = Arc::clone(&ytm.key);
            tokio::task::spawn_blocking(move || {
                let started = Instant::now();
                let mut result = resolve_music_video(&mv_id, max_height, auth.as_ref(), &cancel);
                if let Ok(stream) = &mut result {
                    stream.auth_epoch = auth_epoch;
                }
                let _ = tx.send(YtmVideoResolveDone {
                    generation,
                    key,
                    max_height,
                    started,
                    result,
                });
            });
        }

        /// Re-keys the mirrored state to the current track and looks up its music video while
        /// the Fullscreen view is open.
        fn refresh_ytm_video_probe(&mut self) {
            let current = self.current_ytm().filter(|_| self.settings.ytm_enabled);
            let Some(ytm) = current else {
                if self.ytm_video.ui.key.is_some() {
                    self.ytm_video.ui = YtmVideoUiState::default();
                    self.emit_ytm_video();
                }
                return;
            };
            if self.ytm_video.ui.key.as_deref() != Some(ytm.key.as_ref()) {
                self.ytm_video.ui = YtmVideoUiState {
                    key: Some(Arc::clone(&ytm.key)),
                    ..YtmVideoUiState::default()
                };
            }
            if let Some(found) = self.ytm_video.lookup.get(&ytm.video_id) {
                self.ytm_video.ui.available = found.is_some();
                self.update_ytm_video_pending(&ytm);
                self.emit_ytm_video();
                self.prefetch_ytm_video_stream(&ytm);
                return;
            }
            let recently_failed = self
                .ytm_video
                .probe_failed
                .get(&ytm.video_id)
                .is_some_and(|at| at.elapsed() < PROBE_RETRY_AFTER);
            if !self.ytm_video.view_open
                || recently_failed
                || self.ytm_video.probe_vid.as_deref() == Some(ytm.video_id.as_str())
            {
                self.update_ytm_video_pending(&ytm);
                self.emit_ytm_video();
                return;
            }
            self.ytm_video.probe_gen = self.ytm_video.probe_gen.wrapping_add(1);
            let generation = self.ytm_video.probe_gen;
            self.ytm_video.probe_vid = Some(ytm.video_id.clone());
            self.update_ytm_video_pending(&ytm);
            self.emit_ytm_video();
            let (tx, rx) = mpsc::unbounded_channel();
            self.ytm_video.probe_rx = Some(rx);
            let auth = self.ytm.auth_context.clone();
            tokio::task::spawn_blocking(move || {
                let result = InnertubeClient::shared()
                    .find_music_video(&ytm, auth.as_ref())
                    .map(|found| found.map(|mv| mv.video_id));
                let _ = tx.send(YtmVideoProbeDone {
                    generation,
                    video_id: ytm.video_id,
                    result,
                });
            });
        }

        /// In Video mode, `loading` stands for "this track's music video is on its way" (its
        /// lookup, the song load, the resolve), so the Fullscreen view keeps the video layout
        /// across a track change instead of flashing the cover in between.
        fn update_ytm_video_pending(&mut self, ytm: &YtmTrack) {
            if !self.ytm_video.want_video
                || !self.ytm_video.view_open
                || self.ytm_video.ui.surface.is_some()
            {
                return;
            }
            // Only while this track is actually starting or playing (not stopped on it).
            let song_on = self.is_ytm_resolving()
                || self.mpv_loaded_track_id.as_deref() == Some(ytm.key.as_ref());
            if !song_on {
                self.ytm_video.ui.loading = false;
                return;
            }
            let pending = match self.ytm_video.lookup.get(&ytm.video_id) {
                Some(found) => found.is_some(),
                None => self.ytm_video.probe_vid.as_deref() == Some(ytm.video_id.as_str()),
            };
            self.ytm_video.ui.loading = pending || self.ytm_video.resolve_for.is_some();
        }

        pub(in super::super) async fn handle_ytm_video_probe_done(
            &mut self,
            done: Option<YtmVideoProbeDone>,
        ) {
            self.ytm_video.probe_rx = None;
            self.ytm_video.probe_vid = None;
            let Some(done) = done else {
                if self.ytm_video.resolve_for.is_none()
                    && std::mem::take(&mut self.ytm_video.ui.loading)
                {
                    self.emit_ytm_video();
                }
                return;
            };
            if done.generation != self.ytm_video.probe_gen {
                return;
            }
            match done.result {
                Ok(found) => {
                    if self.ytm_video.lookup.len() >= LOOKUP_CAP {
                        self.ytm_video.lookup.clear();
                    }
                    self.ytm_video.probe_failed.remove(&done.video_id);
                    self.ytm_video.lookup.insert(done.video_id.clone(), found);
                }
                Err(err) => {
                    // Not retried at once: a later track change or reopening the view after
                    // `PROBE_RETRY_AFTER` tries again.
                    debug!(video_id = done.video_id, error = %err, "Music video lookup failed");
                    if self.ytm_video.probe_failed.len() >= LOOKUP_CAP {
                        self.ytm_video.probe_failed.clear();
                    }
                    let is_current = self
                        .current_ytm()
                        .is_some_and(|y| y.video_id == done.video_id);
                    self.ytm_video
                        .probe_failed
                        .insert(done.video_id, Instant::now());
                    if is_current
                        && self.ytm_video.resolve_for.is_none()
                        && std::mem::take(&mut self.ytm_video.ui.loading)
                    {
                        self.emit_ytm_video();
                    }
                    return;
                }
            }
            let is_current = self
                .current_ytm()
                .is_some_and(|y| y.video_id == done.video_id);
            if is_current {
                // Re-emits availability and prefetches the streams of a found video.
                self.refresh_ytm_video_probe();
                self.start_wanted_ytm_video(false).await;
            }
        }

        /// Cover | Video toggle from the Fullscreen view.
        pub(in super::super) async fn set_ytm_video_active(&mut self, on: bool) {
            if !on {
                self.ytm_video.want_video = false;
                self.hide_ytm_video_output();
                return;
            }
            self.ytm_video.clicked_at = Some(Instant::now());
            // Hidden behind Cover but still decoding: just show it again.
            if let Some(slot) = &self.ytm_video.ui.surface {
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
            if !self.mpv.supports_video() {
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
        async fn start_wanted_ytm_video(&mut self, clicked: bool) {
            if !self.ytm_video.want_video
                || !self.ytm_video.view_open
                || self.ytm_video.ui.surface.is_some()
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
            if !self.mpv.supports_video() {
                self.ytm_video.ui.loading = false;
                self.emit_ytm_video();
                return;
            }
            // mpv has opened the song (`FileLoaded`), so the music video's `loadfile replace`
            // never races the song's own open.
            let song_loaded = self.mpv_loaded_track_id.as_deref() == Some(ytm.key.as_ref())
                && self.ytm.current_file_loaded
                && !self.is_ytm_resolving()
                && !self.crossfade.is_active();
            if !song_loaded {
                // `FileLoaded` of the song tries again; `loading` was set above only while
                // the song is resolving or handed to mpv.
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
                self.play_ytm_music_video(ytm, stream).await;
                return;
            }
            // A prefetch for this video is already running: play when it lands.
            if self.ytm_video.resolve_for.as_deref() != Some(mv_id.as_str()) {
                self.start_ytm_video_resolve(&ytm, mv_id, true);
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
            if let Some(slot) = &self.ytm_video.ui.surface {
                slot.set_hidden(true);
                self.ytm_video.hidden_at = Some(Instant::now());
            }
            self.emit_ytm_video();
        }

        pub(in super::super) async fn handle_ytm_video_resolve_done(
            &mut self,
            done: Option<YtmVideoResolveDone>,
        ) {
            let Some(done) = done else {
                self.ytm_video.resolve_rx = None;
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
            self.ytm_video.resolve_rx = None;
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
                        && self.ytm_video.view_open
                        && self.mpv_loaded_track_id.as_deref() == Some(ytm.key.as_ref())
                        && !self.is_ytm_resolving()
                        && !self.crossfade.is_active() =>
                {
                    self.play_ytm_music_video(ytm, stream).await;
                }
                _ => self.emit_ytm_video(),
            }
        }

        /// Reloads mpv on the music video at the matching point of the song. The runtime key
        /// stays the song's, so the queue, listens and stats keep following it.
        async fn play_ytm_music_video(&mut self, ytm: YtmTrack, stream: ResolvedVideoStream) {
            let mv_duration = stream.duration_s.filter(|d| d.is_finite() && *d > 0.0);
            let song_duration = self.duration_s;
            let pos = map_position(self.position_s, song_duration, mv_duration);
            let resume = self.play_tracker.snapshot_for_resume(&ytm.key);
            let target = PlayTarget::HttpStreamWithVideo {
                video_url: stream.video_url.clone(),
                audio_url: stream.audio_url.clone(),
            };
            self.ytm_video.ui.aspect = (stream.width > 0 && stream.height > 0)
                .then(|| stream.width as f32 / stream.height as f32);
            // Renderer and `vid=auto` first, so the file opens with its video track selected.
            // Without a renderer there is nothing to show: keep playing the song version.
            if !self.start_ytm_video_output() {
                return;
            }
            if let Some(at) = self.ytm_video.clicked_at {
                debug!(
                    since_click_ms = at.elapsed().as_millis() as u64,
                    "Loading music video in mpv"
                );
            }
            self.seek_guard = None;
            self.mpv
                .play_target_with_pause(&ytm.key, &target, pos, !self.is_playing);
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
            let _ = self.ui_tx.send(ControllerEvent::StreamInfoUpdated {
                key: Arc::clone(&ytm.key),
                codec: stream.acodec.clone(),
                bitrate_kbps: stream.abr_kbps,
                sample_rate: stream.asr_hz,
            });
            self.emit_ytm_video();
            self.emit_playback();
            self.sync_mpris().await;
        }

        /// Enables the renderer and shows it; false (with a notice) when that failed.
        fn start_ytm_video_output(&mut self) -> bool {
            let max_height = self.settings.ytm_video_max_height.height();
            self.ytm_video.hidden_at = None;
            let ok = match self.mpv.enable_video(max_height) {
                Ok(slot) => {
                    self.ytm_video.ui.surface = Some(slot);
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
        pub(in super::super) fn on_ytm_video_track_changed(&mut self) {
            self.stop_ytm_video_output();
            self.ytm_video.playing = None;
            self.ytm_video.ui.mv_audio = false;
            self.refresh_ytm_video_probe();
        }

        /// The song's stream resolve started: Video mode shows its placeholder meanwhile.
        pub(in super::super) fn sync_ytm_video_pending(&mut self) {
            if let Some(ytm) = self.current_ytm() {
                let before = self.ytm_video.ui.loading;
                self.update_ytm_video_pending(&ytm);
                if before != self.ytm_video.ui.loading {
                    self.emit_ytm_video();
                }
            }
        }

        pub(in super::super) fn on_ytm_video_settings_changed(&mut self) {
            // A resolve in flight was for the old height; Video has to be pressed again.
            if self.ytm_video.resolve_for.is_some() {
                self.ytm_video.cancel_resolve();
                self.emit_ytm_video();
            }
            self.ytm_video.streams.clear();
            self.mpv
                .set_video_max_height(self.settings.ytm_video_max_height.height());
        }

        /// The current position on the song's timeline (mapped back while the music video's
        /// audio plays), for reloading the song version.
        pub(in super::super) fn ytm_song_position(&self) -> f64 {
            let pos = self.position_s.max(0.0);
            match &self.ytm_video.playing {
                Some((_, song, mv)) if self.ytm_video.ui.mv_audio => {
                    map_position(pos, mv.unwrap_or(0.0), Some(*song).filter(|d| *d > 0.0))
                }
                _ => pos,
            }
        }

        /// When the music video of `key` was playing and failed or ended early: forgets its
        /// stream and returns where the song version should resume. The song's own retry and
        /// cached stream are left alone.
        pub(in super::super) fn take_ytm_music_video_fallback(&mut self, key: &str) -> Option<f64> {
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

        pub(in super::super) fn reset_ytm_video(&mut self) {
            self.ytm_video.want_video = false;
            self.stop_ytm_video_output();
            self.ytm_video.probe_gen = self.ytm_video.probe_gen.wrapping_add(1);
            self.ytm_video.probe_rx = None;
            self.ytm_video.probe_vid = None;
            self.ytm_video.streams.clear();
            if self.ytm_video.ui.key.is_some() {
                self.ytm_video.ui = YtmVideoUiState::default();
                self.emit_ytm_video();
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::map_position;

        #[test]
        fn map_position_scales_by_progress_and_clamps() {
            assert_eq!(map_position(60.0, 200.0, Some(300.0)), 90.0);
            assert_eq!(map_position(199.5, 200.0, Some(210.0)), 209.0);
            assert_eq!(map_position(-3.0, 200.0, Some(300.0)), 0.0);
            assert_eq!(map_position(f64::NAN, 200.0, Some(300.0)), 0.0);
        }
    }
}

#[cfg(not(feature = "youtube-music"))]
mod imp {
    use tokio::sync::mpsc;

    use super::super::Coordinator;

    pub(in super::super) enum YtmVideoProbeDone {}
    pub(in super::super) enum YtmVideoResolveDone {}

    pub(in super::super) struct YtmVideoState {
        pub probe_rx: Option<mpsc::UnboundedReceiver<YtmVideoProbeDone>>,
        pub resolve_rx: Option<mpsc::UnboundedReceiver<YtmVideoResolveDone>>,
    }

    impl YtmVideoState {
        pub(in super::super) fn new() -> Self {
            Self {
                probe_rx: None,
                resolve_rx: None,
            }
        }
    }

    impl Coordinator {
        pub(in super::super) async fn set_ytm_video_view(&mut self, _open: bool) {}
        pub(in super::super) async fn set_ytm_video_active(&mut self, _on: bool) {}
        pub(in super::super) async fn handle_ytm_video_probe_done(
            &mut self,
            _done: Option<YtmVideoProbeDone>,
        ) {
            self.ytm_video.probe_rx = None;
        }
        pub(in super::super) async fn handle_ytm_video_resolve_done(
            &mut self,
            _done: Option<YtmVideoResolveDone>,
        ) {
            self.ytm_video.resolve_rx = None;
        }
        pub(in super::super) fn on_ytm_video_track_changed(&mut self) {}
        pub(in super::super) async fn on_ytm_video_file_loaded(&mut self) {}
        pub(in super::super) fn on_ytm_video_settings_changed(&mut self) {}
        pub(in super::super) fn reset_ytm_video(&mut self) {}
        pub(in super::super) fn expire_hidden_ytm_video(&mut self) {}
    }
}

pub(super) use imp::YtmVideoState;
