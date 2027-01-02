//! YTM stream playback: cache hits, resolve/preresolve, retries and stream info.
//!
//! Port of `legacy/desktop-iced/src/controller/ytm.rs` (the playback half).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use azurose_core::{PlayableTrack, YtmTrack};

use crate::backend::{MediaItem, MediaSource};

use super::state::{
    ResolveOutcomeAction, YtmMsg, YtmPendingResolve, YtmResolveDone, classify_resolve_outcome,
    download_and_cache_ytm_art, is_premature_http_eof, prepare_ytm_playback_failure_retry,
};
use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::NoticeKind;

impl Coordinator {
    pub(crate) fn is_ytm_resolving(&self) -> bool {
        self.ytm.pending.is_some()
    }

    pub(crate) fn on_ytm_file_loaded(&mut self) {
        self.ytm.current_file_loaded = true;
    }

    pub(crate) fn reset_ytm_track_flags(&mut self) {
        self.ytm.current_file_loaded = false;
        self.ytm.eof_retried_key = None;
        self.ytm.fail_retried_key = None;
        self.ytm.preresolve_failed.clear();
    }

    pub(crate) fn clear_ytm_current_file_loaded(&mut self) {
        self.ytm.current_file_loaded = false;
    }

    pub(crate) fn cancel_ytm_resolve(&mut self) {
        self.ytm.resolve_gen = self.ytm.resolve_gen.wrapping_add(1);
        self.ytm.promoted_preresolve_gen = None;
        if let Some(cancel) = self.ytm.resolve_cancel.take() {
            cancel.store(true, Ordering::Release);
        }
        if self.ytm.pending.take().is_some() {
            self.emit(EventKind::Ytm(event::ytm::Event::Resolving(None)));
        }
    }

    pub(crate) fn cancel_ytm_preresolve(&mut self) {
        self.ytm.preresolve_gen = self.ytm.preresolve_gen.wrapping_add(1);
        if let Some(cancel) = self.ytm.preresolve_cancel.take() {
            cancel.store(true, Ordering::Release);
        }
        self.ytm.preresolve_vid = None;
        self.ytm.preresolve_quality = None;
    }

    /// Cancels an in-flight pre-resolve unless it already matches the YTM track about to start
    /// (allowing `start_ytm_track` to promote it instead of aborting & restarting from scratch).
    pub(crate) fn cancel_ytm_preresolve_unless_matches(&mut self, video_id: &str) {
        let matches = self.ytm.preresolve_vid.as_deref() == Some(video_id)
            && self.ytm.preresolve_quality == Some(self.settings.ytm_quality)
            && self.ytm.preresolve_auth_epoch == self.ytm.auth_epoch
            && self.ytm.preresolve_cancel.is_some();
        if !matches {
            self.cancel_ytm_preresolve();
        }
    }

    pub(crate) fn toggle_ytm_resolving_pause(&mut self) -> bool {
        let Some(pending) = self.ytm.pending.as_mut() else {
            return false;
        };
        if self
            .queue
            .current()
            .is_none_or(|t| t.runtime_key() != pending.track.key.as_ref())
        {
            return false;
        }
        pending.start_paused = !pending.start_paused;
        self.emit_playback();
        true
    }

    pub(crate) fn set_ytm_resolving_paused(&mut self, paused: bool) -> bool {
        let Some(pending) = self.ytm.pending.as_mut() else {
            return false;
        };
        if self
            .queue
            .current()
            .is_none_or(|t| t.runtime_key() != pending.track.key.as_ref())
        {
            return false;
        }
        pending.start_paused = paused;
        true
    }

    pub(crate) fn set_ytm_resolving_seek(&mut self, sec: f64) -> bool {
        let Some(pending) = self.ytm.pending.as_mut() else {
            return false;
        };
        if self
            .queue
            .current()
            .is_none_or(|t| t.runtime_key() != pending.track.key.as_ref())
        {
            return false;
        }
        pending.start_pos = sec.max(0.0);
        true
    }

    pub(crate) fn ensure_ytm_track_art(&mut self, ytm: &YtmTrack) {
        if azurose_online::ytm::resolve_ytm_art_path(&ytm.video_id, true).is_some() {
            return;
        }
        if !self.ytm.art_in_flight.insert(ytm.video_id.clone()) {
            return;
        }
        let tx = self.ytm.sender();
        let track_key = ytm.key.to_string();
        let video_id = ytm.video_id.clone();
        let artwork_url = ytm.artwork_url.clone();
        tokio::task::spawn_blocking(move || {
            let cached = download_and_cache_ytm_art(&video_id, artwork_url.as_deref()).is_some();
            let _ = tx.send(YtmMsg::ArtCached {
                track_key,
                video_id,
                cached,
            });
        });
    }

    pub(crate) fn handle_ytm_art_cached(&mut self, track_key: String, video_id: String, cached: bool) {
        self.ytm.art_in_flight.remove(&video_id);
        if !cached {
            return;
        }
        let Some(current) = self.queue.current().cloned() else {
            return;
        };
        if current.runtime_key() != track_key {
            return;
        }
        self.load_accent_async(Some(&current));
        self.sync_mpris();
    }

    pub(crate) async fn start_ytm_track(
        &mut self,
        ytm: YtmTrack,
        start_pos: f64,
        retried_transient: bool,
        resume_tracker: Option<(f64, bool)>,
    ) {
        if !self.settings.ytm_enabled {
            self.mpv_loaded_track_id = None;
            self.is_playing = false;
            self.notice(NoticeKind::Warn, "YouTube Music is disabled in Settings");
            self.stop_to_idle().await;
            return;
        }

        self.ytm.current_file_loaded = false;
        self.on_ytm_video_track_changed();
        self.ensure_ytm_track_art(&ytm);

        if let Some(stream) = self
            .ytm
            .cache
            .get(
                &ytm.video_id,
                self.settings.ytm_quality,
                self.ytm.auth_epoch,
                SystemTime::now(),
            )
            .cloned()
        {
            let item = MediaItem {
                key: ytm.key.to_string(),
                source: MediaSource::Stream {
                    url: stream.url.clone(),
                },
                gain: None,
                bits_per_sample: 0,
            };
            self.emit(EventKind::Ytm(event::ytm::Event::Resolving(None)));
            self.emit_stream_info(
                &ytm.key,
                stream.acodec.clone(),
                stream.abr_kbps,
                stream.asr_hz,
            );
            self.backend
                .load(item, std::time::Duration::from_secs_f64(start_pos.max(0.0)), true);
            self.activate_playing_track_with_resume(
                PlayableTrack::YouTubeMusic(ytm),
                start_pos,
                0.0,
                stream.duration_s,
                resume_tracker,
            )
            .await;
            return;
        }

        // Cache miss: enter `Resolving` state cleanly so old TimePos never corrupts PlayStats
        // or crossfade while yt-dlp runs (2-6 s).
        self.backend.stop();
        self.mpv_next = None;
        if resume_tracker.is_none() {
            self.finalize_listen();
            self.play_tracker.reset(None);
            self.listens.current = None;
        }
        self.mpv_loaded_track_id = None;
        self.crossfade_attempted_track_id = None;
        self.is_playing = false;
        self.position_s = start_pos.max(0.0);
        self.duration_s = ytm.duration;

        let quality = self.settings.ytm_quality;
        let use_fallback = self.ytm.fail_retried_key.as_deref() == Some(ytm.key.as_ref())
            || self.ytm.eof_retried_key.as_deref() == Some(ytm.key.as_ref());

        // If a background pre-resolve for this exact (video_id, quality, auth_epoch) is already
        // in flight, promote it into the interactive pending slot instead of cancelling and
        // restarting the network/cipher work from scratch.
        let promoted = if !use_fallback
            && self.ytm.preresolve_vid.as_deref() == Some(ytm.video_id.as_str())
            && self.ytm.preresolve_quality == Some(quality)
            && self.ytm.preresolve_auth_epoch == self.ytm.auth_epoch
            && self.ytm.preresolve_cancel.is_some()
        {
            let preresolve_cancel = self.ytm.preresolve_cancel.take();
            let preresolve_gen = self.ytm.preresolve_gen;
            self.ytm.preresolve_vid = None;
            self.ytm.preresolve_quality = None;
            Some((preresolve_gen, preresolve_cancel))
        } else {
            if self.ytm.preresolve_vid.as_deref() == Some(ytm.video_id.as_str()) {
                self.cancel_ytm_preresolve();
            }
            None
        };

        self.ytm.resolve_gen = self.ytm.resolve_gen.wrapping_add(1);
        let generation = self.ytm.resolve_gen;
        let cancel = if let Some((preresolve_gen, Some(existing_cancel))) = promoted {
            self.ytm.promoted_preresolve_gen = Some(preresolve_gen);
            self.ytm.resolve_cancel = Some(existing_cancel);
            None
        } else {
            self.ytm.promoted_preresolve_gen = None;
            let c = Arc::new(AtomicBool::new(false));
            self.ytm.resolve_cancel = Some(Arc::clone(&c));
            Some(c)
        };
        self.ytm.pending = Some(YtmPendingResolve {
            track: ytm.clone(),
            start_pos: start_pos.max(0.0),
            start_paused: false,
            retried_transient,
            resume_tracker,
            auth_epoch: self.ytm.auth_epoch,
        });
        self.sync_ytm_video_pending();

        self.emit(EventKind::Transport(
            event::transport::Event::CurrentChanged {
                track: Some((&PlayableTrack::YouTubeMusic(ytm.clone())).into()),
            },
        ));
        self.emit(EventKind::Lyrics(event::lyrics::Event::Updated {
            track_id: Some(ytm.key.to_string()),
            lyrics: None,
        }));
        self.emit(EventKind::Ytm(event::ytm::Event::Resolving(Some(
            ytm.key.to_string(),
        ))));
        self.emit_playback();
        self.sync_mpris();

        let Some(cancel) = cancel else {
            return;
        };
        let tx = self.ytm.sender();
        let resolver = Arc::clone(&self.ytm.resolver);
        let video_id = ytm.video_id;
        let auth = self.ytm.auth_context.clone();
        tokio::task::spawn_blocking(move || {
            // Playback-failure and premature-EOF retries prefer the signed-in client so a
            // rejected or truncated anonymous URL is not simply re-issued; normal interactive
            // starts stay on the fast path.
            let result = if use_fallback {
                resolver.resolve_fallback(&video_id, quality, auth.as_ref(), &cancel)
            } else {
                resolver.resolve_now(&video_id, quality, auth.as_ref(), &cancel)
            };
            let _ = tx.send(super::state::YtmMsg::Resolve(YtmResolveDone {
                generation,
                result,
            }));
        });
    }

    pub(crate) async fn handle_ytm_resolve_done(&mut self, done: Option<YtmResolveDone>) {
        let Some(done) = done else {
            self.ytm.resolve_cancel = None;
            if self.ytm.pending.take().is_some() {
                self.emit(EventKind::Ytm(event::ytm::Event::Resolving(None)));
            }
            return;
        };
        if done.generation != self.ytm.resolve_gen {
            return;
        }
        self.ytm.resolve_cancel = None;
        let Some(pending) = self.ytm.pending.take() else {
            self.emit(EventKind::Ytm(event::ytm::Event::Resolving(None)));
            return;
        };
        let current_key = self.queue.current().map(|t| t.runtime_key().to_owned());
        let action = classify_resolve_outcome(
            done.generation,
            self.ytm.resolve_gen,
            &pending,
            current_key.as_deref(),
            &done.result,
        );

        match (action, done.result) {
            (ResolveOutcomeAction::StaleDrop | ResolveOutcomeAction::Cancelled, _) => {
                self.emit(EventKind::Ytm(event::ytm::Event::Resolving(None)));
            }
            (ResolveOutcomeAction::CacheAndPlay, Ok(stream)) => {
                self.emit(EventKind::Ytm(event::ytm::Event::Resolving(None)));
                self.emit_stream_info(
                    &pending.track.key,
                    stream.acodec.clone(),
                    stream.abr_kbps,
                    stream.asr_hz,
                );
                let dur_override = stream.duration_s;
                let url = stream.url.clone();
                // Always cache resolved streams for the active auth epoch: `resolve_now` already
                // tries `WEB_REMIX` first for signed-in `High` quality, so signed-in free accounts
                // (~128–160 kbps) should still get 0 ms cache hits on replay/revisit.
                super::state::cache_resolved_stream_for_epoch(
                    &mut self.ytm.cache,
                    self.ytm.auth_epoch,
                    pending.auth_epoch,
                    stream,
                );

                if !self.ensure_mpv_running() {
                    self.pending_restore_seek =
                        (pending.start_pos > 0.0).then_some(pending.start_pos);
                    self.emit_playback();
                    self.sync_mpris();
                    return;
                }
                let item = MediaItem {
                    key: pending.track.key.to_string(),
                    source: MediaSource::Stream { url },
                    gain: None,
                    bits_per_sample: 0,
                };
                self.backend.load(
                    item,
                    std::time::Duration::from_secs_f64(pending.start_pos.max(0.0)),
                    true,
                );
                self.activate_playing_track_with_resume(
                    PlayableTrack::YouTubeMusic(pending.track),
                    pending.start_pos,
                    0.0,
                    dur_override,
                    pending.resume_tracker,
                )
                .await;
            }
            (ResolveOutcomeAction::CacheAndPause, Ok(stream)) => {
                self.emit(EventKind::Ytm(event::ytm::Event::Resolving(None)));
                self.emit_stream_info(
                    &pending.track.key,
                    stream.acodec.clone(),
                    stream.abr_kbps,
                    stream.asr_hz,
                );
                if let Some(d) = stream.duration_s.filter(|d| d.is_finite() && *d > 0.0) {
                    self.duration_s = d;
                }
                super::state::cache_resolved_stream_for_epoch(
                    &mut self.ytm.cache,
                    self.ytm.auth_epoch,
                    pending.auth_epoch,
                    stream,
                );
                self.pending_restore_seek = (pending.start_pos > 0.0).then_some(pending.start_pos);
                self.emit_playback();
                self.sync_mpris();
            }
            (ResolveOutcomeAction::AuthFallbackRetry, _) => {
                self.emit(EventKind::Ytm(event::ytm::Event::Resolving(None)));
                self.expire_ytm_auth(
                    pending.auth_epoch,
                    "YouTube session rejected during playback".to_owned(),
                );
                if !pending.retried_transient {
                    self.start_ytm_track(
                        pending.track,
                        pending.start_pos,
                        true,
                        pending.resume_tracker,
                    )
                    .await;
                } else {
                    self.skip_failed_track(
                        &PlayableTrack::YouTubeMusic(pending.track),
                        "YouTube authentication rejected",
                        &[],
                    )
                    .await;
                }
            }
            (ResolveOutcomeAction::StopOffline, Err(err)) => {
                self.emit(EventKind::Ytm(event::ytm::Event::Resolving(None)));
                self.notice(NoticeKind::Error, format!("Offline · {err}"));
                self.stop_playback_keep_track(false, false).await;
            }
            (ResolveOutcomeAction::StopToolMissing, Err(err)) => {
                self.emit(EventKind::Ytm(event::ytm::Event::Resolving(None)));
                self.emit(EventKind::Ytm(event::ytm::Event::ToolStatus {
                    ytdlp_version: None,
                    js_runtime: self.ytm.last_js_runtime.clone(),
                }));
                self.notice(NoticeKind::Error, err.to_string());
                self.stop_playback_keep_track(false, false).await;
            }
            (ResolveOutcomeAction::RetryTransient, _) => {
                self.emit(EventKind::Ytm(event::ytm::Event::Resolving(None)));
                self.start_ytm_track(
                    pending.track,
                    pending.start_pos,
                    true,
                    pending.resume_tracker,
                )
                .await;
            }
            (ResolveOutcomeAction::SkipPermanent, Err(err)) => {
                self.emit(EventKind::Ytm(event::ytm::Event::Resolving(None)));
                self.skip_failed_track(
                    &PlayableTrack::YouTubeMusic(pending.track),
                    &err.to_string(),
                    &[],
                )
                .await;
            }
            _ => {}
        }
    }

    pub(crate) async fn try_ytm_premature_eof_retry(&mut self) -> bool {
        let Some(PlayableTrack::YouTubeMusic(ytm)) = self.queue.current().cloned() else {
            return false;
        };
        if self.backend.is_stream()
            && self.position_s.is_finite()
            && self.position_s < self.duration_s - 3.0
        {
            if self.try_ytm_music_video_retry(&ytm.key) {
                return true;
            }
            if let Some(resume_pos) = self.take_ytm_music_video_fallback(&ytm.key) {
                let resume_tracker = self.play_tracker.snapshot_for_resume(&ytm.key);
                self.start_ytm_track(ytm, resume_pos, false, resume_tracker)
                    .await;
                return true;
            }
        }
        if !is_premature_http_eof(
            self.backend.is_stream(),
            self.position_s,
            self.duration_s,
            &ytm.key,
            self.ytm.eof_retried_key.as_deref(),
        ) {
            return false;
        }
        self.ytm.eof_retried_key = Some(ytm.key.to_string());
        self.ytm.cache.invalidate_video(&ytm.video_id);
        let resume_pos = self.position_s.max(0.0);
        let resume_tracker = self.play_tracker.snapshot_for_resume(&ytm.key);
        self.start_ytm_track(ytm, resume_pos, false, resume_tracker)
            .await;
        true
    }

    pub(crate) async fn try_ytm_playback_failed_retry(&mut self, track: &PlayableTrack) -> bool {
        let Some(ytm) = track.ytm_track().cloned() else {
            return false;
        };
        if self.try_ytm_music_video_retry(&ytm.key) {
            return true;
        }
        if let Some(resume_pos) = self.take_ytm_music_video_fallback(&ytm.key) {
            let resume_tracker = self.play_tracker.snapshot_for_resume(&ytm.key);
            self.start_ytm_track(ytm, resume_pos, false, resume_tracker)
                .await;
            return true;
        }
        if !prepare_ytm_playback_failure_retry(
            &mut self.ytm.cache,
            &mut self.ytm.fail_retried_key,
            self.settings.ytm_enabled,
            &ytm,
        ) {
            return false;
        }
        let resume_pos = self.position_s.max(0.0);
        let resume_tracker = self.play_tracker.snapshot_for_resume(&ytm.key);
        self.start_ytm_track(ytm, resume_pos, false, resume_tracker)
            .await;
        true
    }

    pub(crate) async fn on_ytm_quality_changed(&mut self) {
        self.ytm.cache.clear();
        self.ytm.preresolve_failed.clear();
        self.cancel_ytm_preresolve();
        if let Some(PlayableTrack::YouTubeMusic(ytm)) = self.queue.current().cloned() {
            let was_playing =
                self.is_playing || self.ytm.pending.as_ref().is_some_and(|p| !p.start_paused);
            let resume_pos = self.ytm_song_position();
            self.cancel_ytm_resolve();
            self.emit(EventKind::Ytm(event::ytm::Event::Resolving(None)));
            if was_playing {
                let resume_tracker = self.play_tracker.snapshot_for_resume(&ytm.key);
                self.start_ytm_track(ytm, resume_pos, false, resume_tracker)
                    .await;
            } else {
                // Stay paused while dropping the old-quality mpv target so pressing Play later
                // resolves cleanly at the new quality from `resume_pos`.
                self.backend.stop();
                self.mpv_next = None;
                self.pending_restore_seek = (resume_pos > 0.0).then_some(resume_pos);
                self.stop_playback_keep_track(false, false).await;
                self.play_tracker.reset(None);
                self.listens.current = None;
            }
        }
    }
}
