//! YTM stream cache lookups, stream-info events and pre-resolve.
//!
//! Split from [`super::playback`] to keep files under the 600-line rule.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::SystemTime;

use crate::backend::{MediaItem, MediaSource};
use azurose_core::{PlayableTrack, YtmTrack};
use azurose_online::ytm::YtmError;

use super::state::{YtmPreresolveDone, should_preresolve};
use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::StreamInfo;

impl Coordinator {
    pub(crate) fn cached_ytm_item(&self, ytm: &YtmTrack) -> Option<MediaItem> {
        if !self.settings.ytm_enabled || !self.ytm.current_file_loaded {
            return None;
        }
        let cached = self.ytm.cache.get(
            &ytm.video_id,
            self.settings.ytm_quality,
            self.ytm.auth_epoch,
            SystemTime::now(),
        )?;
        Some(MediaItem {
            key: ytm.key.to_string(),
            source: MediaSource::Stream {
                url: cached.url.clone(),
            },
            gain: None,
            bits_per_sample: 0,
        })
    }

    pub(crate) fn emit_cached_stream_info_for_current(&self) {
        let Some(PlayableTrack::YouTubeMusic(ytm)) = self.queue.current() else {
            return;
        };
        if let Some(stream) = self.ytm.cache.get(
            &ytm.video_id,
            self.settings.ytm_quality,
            self.ytm.auth_epoch,
            SystemTime::now(),
        ) {
            self.emit(EventKind::Audio(event::audio::Event::StreamInfoUpdated(
                StreamInfo {
                    key: ytm.key.to_string(),
                    codec: stream.acodec.clone(),
                    bitrate_kbps: stream.abr_kbps,
                    sample_rate: stream.asr_hz,
                    bit_perfect_reasons: vec![
                        crate::protocol::types::BitPerfectReason::LossyCodec,
                    ],
                },
            )));
        }
    }

    pub(super) fn emit_stream_info(
        &self,
        key: &str,
        codec: String,
        bitrate_kbps: i32,
        sample_rate: i32,
    ) {
        self.emit(EventKind::Audio(event::audio::Event::StreamInfoUpdated(
            StreamInfo {
                key: key.to_owned(),
                codec,
                bitrate_kbps,
                sample_rate,
                // A YTM stream is lossy by definition: direct at best, never bit-perfect.
                bit_perfect_reasons: vec![crate::protocol::types::BitPerfectReason::LossyCodec],
            },
        )));
    }
    pub(crate) fn maybe_preresolve_next_ytm(&mut self, pos_s: f64) {
        if !self.settings.ytm_enabled
            || !self.is_playing
            || !should_preresolve(pos_s, self.duration_s)
        {
            return;
        }
        if self.ytm.preresolve_vid.is_some() {
            return;
        }
        let Some(next_ref) = self.queue.next_auto() else {
            return;
        };
        let Some(PlayableTrack::YouTubeMusic(next_ytm)) = self.queue.track_at(next_ref) else {
            return;
        };
        let auth_epoch = self.ytm.auth_epoch;
        if self
            .ytm
            .preresolve_failed
            .contains(&(next_ytm.video_id.clone(), auth_epoch))
        {
            return;
        }
        if self
            .ytm
            .cache
            .get(
                &next_ytm.video_id,
                self.settings.ytm_quality,
                auth_epoch,
                SystemTime::now(),
            )
            .is_some()
        {
            return;
        }

        let video_id = next_ytm.video_id.clone();
        let quality = self.settings.ytm_quality;
        let cancel = Arc::new(AtomicBool::new(false));
        let tx = self.ytm.sender();
        self.ytm.preresolve_gen = self.ytm.preresolve_gen.wrapping_add(1);
        let preresolve_gen = self.ytm.preresolve_gen;
        self.ytm.preresolve_vid = Some(video_id.clone());
        self.ytm.preresolve_quality = Some(quality);
        self.ytm.preresolve_auth_epoch = auth_epoch;
        self.ytm.preresolve_cancel = Some(Arc::clone(&cancel));

        let resolver = Arc::clone(&self.ytm.resolver);
        let auth = self.ytm.auth_context.clone();
        tokio::task::spawn_blocking(move || {
            let result = resolver.resolve(&video_id, quality, auth.as_ref(), &cancel);
            let _ = tx.send(super::state::YtmMsg::Preresolve(YtmPreresolveDone {
                preresolve_gen,
                video_id,
                auth_epoch,
                result,
            }));
        });
    }

    pub(crate) async fn handle_ytm_preresolve_done(&mut self, done: Option<YtmPreresolveDone>) {
        let Some(done) = done else {
            self.ytm.preresolve_cancel = None;
            self.ytm.preresolve_vid = None;
            self.ytm.preresolve_quality = None;
            return;
        };
        if self.ytm.promoted_preresolve_gen == Some(done.preresolve_gen) {
            self.ytm.promoted_preresolve_gen = None;
            let generation = self.ytm.resolve_gen;
            self.handle_ytm_resolve_done(Some(super::state::YtmResolveDone {
                generation,
                result: done.result,
            }))
            .await;
            return;
        }
        if done.preresolve_gen != self.ytm.preresolve_gen {
            return;
        }
        self.ytm.preresolve_cancel = None;
        let expected_vid = self.ytm.preresolve_vid.take();
        self.ytm.preresolve_quality = None;
        if expected_vid.as_deref() != Some(done.video_id.as_str())
            || done.auth_epoch != self.ytm.auth_epoch
        {
            return;
        }
        match done.result {
            Ok(stream) => {
                self.ytm
                    .preresolve_failed
                    .remove(&(done.video_id, done.auth_epoch));
                if super::state::cache_resolved_stream_for_epoch(
                    &mut self.ytm.cache,
                    self.ytm.auth_epoch,
                    done.auth_epoch,
                    stream,
                ) && self.ytm.current_file_loaded
                {
                    self.sync_mpv_next();
                }
            }
            Err(YtmError::Cancelled) => {}
            Err(YtmError::AuthExpired) => {
                let key = (done.video_id, done.auth_epoch);
                if !self.ytm.preresolve_failed.contains(&key)
                    && self.ytm.preresolve_failed.len() >= 256
                {
                    self.ytm.preresolve_failed.clear();
                }
                self.ytm.preresolve_failed.insert(key);
                self.expire_ytm_auth(
                    done.auth_epoch,
                    "YouTube session rejected during pre-resolve".to_owned(),
                );
            }
            Err(_) => {
                let key = (done.video_id, done.auth_epoch);
                if !self.ytm.preresolve_failed.contains(&key)
                    && self.ytm.preresolve_failed.len() >= 256
                {
                    self.ytm.preresolve_failed.clear();
                }
                self.ytm.preresolve_failed.insert(key);
            }
        }
    }
}
