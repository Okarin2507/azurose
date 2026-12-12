//! Gapless next-target hand-feeding and EOF stepping.
//!
//! Port of `legacy/desktop-iced/src/controller/playback.rs:545-610`.

use std::path::PathBuf;

use azurose_audio_mpv::PlayTarget;
use azurose_core::PlayableTrack;

use crate::coordinator::Coordinator;
use crate::protocol::types::QueueRef;

impl Coordinator {
    /// Tells mpv which file comes next for gapless playback, or nothing when crossfade/shuffle-wrap
    /// applies.
    pub(crate) fn sync_mpv_next(&mut self) {
        if self.mpv_loaded_track_id.is_none() {
            self.hand_mpv_next(None);
            return;
        }
        let direct = self.is_direct_output();
        let at_shuffle_round_end = self.queue.at_shuffle_round_end();
        let next = self
            .queue
            .next_auto()
            .filter(|&next_ref| {
                !(at_shuffle_round_end && next_ref == QueueRef::Source(0))
                    && !self.queue.crossfade_applies(
                        next_ref,
                        self.settings.crossfade_seconds,
                        direct,
                    )
            });
        self.hand_mpv_next(next);
    }

    pub(crate) fn hand_mpv_next(&mut self, next: Option<QueueRef>) {
        let resolved = next.and_then(|queue_ref| match self.queue.track_at(queue_ref)? {
            PlayableTrack::Local(t) => Some((
                queue_ref,
                t.id.clone(),
                PlayTarget::LocalFile(PathBuf::from(&t.file_path)),
            )),
            PlayableTrack::YouTubeMusic(y) => {
                self.cached_ytm_target(y).map(|(k, target)| (queue_ref, k, target))
            }
        });
        match resolved {
            Some((queue_ref, key, target)) => {
                self.mpv_next = Some(queue_ref);
                self.mpv.set_next_target(Some((&key, &target)));
            }
            None => {
                self.mpv_next = None;
                self.mpv.set_next_target(None);
            }
        }
    }

    pub(crate) fn sync_mpv_next_ignoring_crossfade(&mut self) {
        let at_shuffle_round_end = self.queue.at_shuffle_round_end();
        let next = self.queue.next_auto().filter(|&next_ref| {
            !(at_shuffle_round_end && next_ref == QueueRef::Source(0))
        });
        self.hand_mpv_next(next);
    }

    pub(crate) async fn step_queue(&mut self, from_eof: bool) {
        if self.queue.step_next(from_eof).is_some() {
            self.emit_queue();
            self.start_current_track(0.0).await;
        } else if from_eof {
            self.stop_playback_keep_track(true, true).await;
        }
    }
}
