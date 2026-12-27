//! Feature-enabled music-video handler: probe, resolve, mpv surface and fallbacks.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use crate::backend::VideoSurface;
use azurose_core::{PlayableTrack, YtmTrack};
use azurose_online::ytm::{
    InnertubeClient, ResolvedVideoStream, YtmError, resolve_music_video,
    resolve_music_video_fallback,
};
use tokio::sync::mpsc;
use tracing::debug;

use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::YtmVideoState as ProtocolYtmVideoState;

#[path = "play.rs"]
mod play;

/// Music-video lookups kept per session (song video id → music video id or none).
const LOOKUP_CAP: usize = 256;
/// Resolved video streams kept per session.
const STREAM_CAP: usize = 16;
/// A cached stream must stay valid at least this long to be reused.
const STREAM_MIN_TTL: Duration = Duration::from_secs(120);
/// A failed lookup is not retried for the same song before this.
const PROBE_RETRY_AFTER: Duration = Duration::from_secs(60);
/// How long a video hidden behind Cover keeps decoding before it is turned off.
const HIDE_GRACE: Duration = Duration::from_secs(45);

pub(crate) struct YtmVideoProbeDone {
    generation: u64,
    video_id: String,
    result: Result<Option<String>, YtmError>,
}

pub(crate) struct YtmVideoResolveDone {
    generation: u64,
    key: Arc<str>,
    max_height: u32,
    started: Instant,
    result: Result<ResolvedVideoStream, YtmError>,
}

/// Every music-video worker result, routed through one channel.
pub(crate) enum YtmVideoMsg {
    Probe(YtmVideoProbeDone),
    Resolve(YtmVideoResolveDone),
}

/// The UI mirror, kept internal because it owns the decoded frame surface.
#[derive(Debug, Clone, Default)]
struct VideoUi {
    key: Option<String>,
    available: bool,
    loading: bool,
    mv_audio: bool,
    shown: bool,
    aspect: Option<f32>,
}

pub(crate) struct YtmVideoState {
    view_open: bool,
    lookup: HashMap<String, Option<String>>,
    /// Song video id → when its lookup last failed.
    probe_failed: HashMap<String, Instant>,
    probe_gen: u64,
    probe_vid: Option<String>,
    /// Music video id → (max height it was resolved for, stream).
    streams: HashMap<String, (u32, ResolvedVideoStream)>,
    resolve_gen: u64,
    resolve_cancel: Option<Arc<AtomicBool>>,
    /// Music video id the in-flight resolve is for.
    resolve_for: Option<String>,
    /// Play the music video as soon as the in-flight resolve finishes (Video was clicked);
    /// otherwise the resolve is a prefetch that only fills `streams`.
    play_pending: bool,
    /// While mpv plays a music video: its id, the song's duration and the video's.
    playing: Option<(String, f64, Option<f64>)>,
    /// Music video id already retried with the signed-in fallback after playback failed/truncated.
    fail_retried_mv_id: Option<String>,
    /// When the video was hidden behind Cover (still decoding).
    hidden_at: Option<Instant>,
    /// When Video was clicked, for load timing logs.
    clicked_at: Option<Instant>,
    /// Video (not Cover) is the selected mode: it carries over to the next tracks, whose
    /// music videos start on their own once the song is loaded.
    want_video: bool,
    ui: VideoUi,
    /// Decoded frames, never serialized into the protocol.
    surface: Option<Arc<dyn VideoSurface>>,
    pub(crate) msg_rx: Option<mpsc::UnboundedReceiver<YtmVideoMsg>>,
    msg_tx: mpsc::UnboundedSender<YtmVideoMsg>,
}

impl YtmVideoState {
    pub(crate) fn new(autoplay: bool) -> Self {
        let (msg_tx, msg_rx) = mpsc::unbounded_channel();
        Self {
            view_open: false,
            lookup: HashMap::new(),
            probe_failed: HashMap::new(),
            probe_gen: 0,
            probe_vid: None,
            streams: HashMap::new(),
            resolve_gen: 0,
            resolve_cancel: None,
            resolve_for: None,
            play_pending: false,
            playing: None,
            fail_retried_mv_id: None,
            hidden_at: None,
            clicked_at: None,
            want_video: autoplay,
            ui: VideoUi::default(),
            surface: None,
            msg_rx: Some(msg_rx),
            msg_tx,
        }
    }

    pub(crate) fn sender(&self) -> mpsc::UnboundedSender<YtmVideoMsg> {
        self.msg_tx.clone()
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
        self.resolve_for = None;
        self.play_pending = false;
        self.ui.loading = false;
    }

    pub(crate) fn protocol_state(&self) -> ProtocolYtmVideoState {
        ProtocolYtmVideoState {
            key: self.ui.key.clone(),
            available: self.ui.available,
            loading: self.ui.loading,
            mv_audio: self.ui.mv_audio,
            shown: self.ui.shown,
            aspect: self.ui.aspect,
        }
    }
}

/// Maps a position in the song onto the music video by relative progress (music videos
/// often run longer than the song), clamped inside the target.
pub(crate) fn map_position(pos_s: f64, from_s: f64, to_s: Option<f64>) -> f64 {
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
        self.emit(EventKind::Ytm(event::ytm::Event::VideoState(
            self.ytm_video.protocol_state(),
        )));
    }

    /// Prefetches the current track's music-video streams while Fullscreen is open (or eagerly
    /// when `want_video` autoplay mode is active for a starting/playing track) so a Video click
    /// or opening Fullscreen hits cache immediately with zero `/player` wait. Pure-Rust HTTP
    /// resolution shares no subprocess lock with song resolution, so both can overlap safely.
    pub(super) fn prefetch_ytm_video_stream(&mut self, ytm: &YtmTrack) {
        let Some(Some(mv_id)) = self.ytm_video.lookup.get(&ytm.video_id).cloned() else {
            return;
        };
        let song_active = self.is_ytm_resolving()
            || self.mpv_loaded_track_id.as_deref() == Some(ytm.key.as_ref());
        if !(self.ytm_video.view_open || self.ytm_video.want_video)
            || self.ytm_video.ui.mv_audio
            || !song_active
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
        self.start_ytm_video_resolve(ytm, mv_id, false, false);
    }

    /// mpv opened the current file: the song is playing, so a music video found for it can
    /// be prefetched now.
    pub(crate) async fn on_ytm_video_file_loaded(&mut self) {
        if let Some(ytm) = self.current_ytm().filter(|_| self.settings.ytm_enabled) {
            if self.ytm_video.want_video {
                self.start_wanted_ytm_video(false).await;
            } else {
                self.prefetch_ytm_video_stream(&ytm);
            }
        }
    }

    fn start_ytm_video_resolve(
        &mut self,
        ytm: &YtmTrack,
        mv_id: String,
        play: bool,
        fallback: bool,
    ) {
        self.ytm_video.cancel_resolve();
        let generation = self.ytm_video.resolve_gen;
        let cancel = Arc::new(AtomicBool::new(false));
        let tx = self.ytm_video.sender();
        self.ytm_video.resolve_cancel = Some(Arc::clone(&cancel));
        self.ytm_video.resolve_for = Some(mv_id.clone());
        self.ytm_video.play_pending = play;
        let max_height = self.settings.ytm_video_max_height.height();
        let auth_epoch = self.ytm.auth_epoch;
        let auth = self.ytm.auth_context.clone();
        let key = Arc::clone(&ytm.key);
        tokio::task::spawn_blocking(move || {
            let started = Instant::now();
            let mut result = if fallback {
                resolve_music_video_fallback(&mv_id, max_height, auth.as_ref(), &cancel)
            } else {
                resolve_music_video(&mv_id, max_height, auth.as_ref(), &cancel)
            };
            if let Ok(stream) = &mut result {
                stream.auth_epoch = auth_epoch;
            }
            let _ = tx.send(YtmVideoMsg::Resolve(YtmVideoResolveDone {
                generation,
                key,
                max_height,
                started,
                result,
            }));
        });
    }

    /// Re-keys the mirrored state to the current track and looks up its music video while
    /// the Fullscreen view is open.
    fn refresh_ytm_video_probe(&mut self) {
        let current = self.current_ytm().filter(|_| self.settings.ytm_enabled);
        let Some(ytm) = current else {
            if self.ytm_video.ui.key.is_some() {
                self.ytm_video.ui = VideoUi::default();
                self.emit_ytm_video();
            }
            return;
        };
        if self.ytm_video.ui.key.as_deref() != Some(ytm.key.as_ref()) {
            self.ytm_video.ui = VideoUi {
                key: Some(ytm.key.to_string()),
                ..VideoUi::default()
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
        // Probe OMV availability while Fullscreen is open, or eagerly when Video autoplay mode is
        // enabled for an actively starting/playing track so opening Fullscreen hits the cached OMV
        // id immediately without firing lookups for stopped/restored tracks.
        let song_on = self.is_ytm_resolving()
            || self.mpv_loaded_track_id.as_deref() == Some(ytm.key.as_ref());
        if !(self.ytm_video.view_open || (self.ytm_video.want_video && song_on))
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
        let tx = self.ytm_video.sender();
        let auth = self.ytm.auth_context.clone();
        tokio::task::spawn_blocking(move || {
            let result = InnertubeClient::shared()
                .find_music_video(&ytm, auth.as_ref())
                .map(|found| found.map(|mv| mv.video_id));
            let _ = tx.send(YtmVideoMsg::Probe(YtmVideoProbeDone {
                generation,
                video_id: ytm.video_id,
                result,
            }));
        });
    }

    /// In Video mode, `loading` stands for "this track's music video is on its way" (its
    /// lookup, the song load, the resolve), so the Fullscreen view keeps the video layout
    /// across a track change instead of flashing the cover in between.
    fn update_ytm_video_pending(&mut self, ytm: &YtmTrack) {
        if !self.ytm_video.want_video
            || !self.ytm_video.view_open
            || self.ytm_video.surface.is_some()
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

    pub(crate) async fn handle_ytm_video_probe_done(&mut self, done: Option<YtmVideoProbeDone>) {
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
}

#[cfg(test)]
mod tests {
    use super::{YtmVideoState, map_position};

    #[test]
    fn map_position_scales_by_progress_and_clamps() {
        assert_eq!(map_position(60.0, 200.0, Some(300.0)), 90.0);
        assert_eq!(map_position(199.5, 200.0, Some(210.0)), 209.0);
        assert_eq!(map_position(-3.0, 200.0, Some(300.0)), 0.0);
        assert_eq!(map_position(f64::NAN, 200.0, Some(300.0)), 0.0);
    }

    #[test]
    fn video_state_seeds_want_video_from_the_autoplay_setting() {
        assert!(!YtmVideoState::new(false).want_video);
        assert!(YtmVideoState::new(true).want_video);
    }

    #[test]
    fn autoplay_setting_update_toggles_video_mode_for_the_session() {
        use crate::backend::SilentBackend;
        use crate::emit::Emitter;
        use crate::queries::FeedCell;
        use crate::runtime::EngineOptions;
        use azurose_core::platform::{PlatformEvent, PlatformEventSender};

        let (_guard, _dir) = crate::test_util::app_dir("ytm-video-autoplay");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("test runtime");
        runtime.block_on(async {
            let (emitter, _events) = Emitter::channel();
            let mut startup = EngineOptions::new(Box::new(SilentBackend::new())).with_settings(
                azurose_core::AppSettings {
                    enable_tray: false,
                    enable_discord_rpc: false,
                    watch_folders: false,
                    scan_on_startup: false,
                    ytm_enabled: true,
                    ytm_video_autoplay: true,
                    ..azurose_core::AppSettings::default()
                },
            );
            let (platform_tx, platform_rx) =
                tokio::sync::mpsc::unbounded_channel::<PlatformEvent>();
            let platform_events = PlatformEventSender::new(move |event| {
                let _ = platform_tx.send(event);
            });
            let mut coord = crate::coordinator::build_for_tests(
                &mut startup,
                emitter,
                FeedCell::new(),
                crate::queries::QueryCache::new(),
                platform_events,
                platform_rx,
                std::sync::Arc::new(std::sync::RwLock::new(None)),
            )
            .await;
            assert!(coord.ytm_video.want_video);

            let mut next = coord.settings.clone();
            next.ytm_video_autoplay = false;
            coord.apply_updated_settings(next).await;
            assert!(!coord.ytm_video.want_video);

            let mut next = coord.settings.clone();
            next.ytm_video_autoplay = true;
            coord.apply_updated_settings(next).await;
            assert!(coord.ytm_video.want_video);
        });
    }
}
