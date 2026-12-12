//! Gapless next-target hand-feeding and EOF stepping.
//!
//! Port of `legacy/desktop-iced/src/controller/playback.rs:545-610`.

use std::path::PathBuf;

use azurose_audio_mpv::PlayTarget;
use azurose_core::PlayableTrack;

use crate::coordinator::Coordinator;
use crate::protocol::types::RepeatMode;

impl Coordinator {
    /// Tells mpv which file comes next for gapless playback, or nothing when crossfade/shuffle-wrap applies.
    pub(crate) fn sync_mpv_next(&mut self) {
        if self.mpv_loaded_track_id.is_none() {
            self.hand_mpv_next(None);
            return;
        }
        let direct = self.is_direct_output();
        let len = self.queue.tracks().len();
        let at_shuffle_round_end = self.queue.shuffle()
            && self.queue.repeat() == RepeatMode::All
            && len > 1
            && self.queue.index() == Some(len - 1);
        let next = self.queue.auto_next_index().filter(|&idx| {
            !(at_shuffle_round_end && idx == 0)
                && !self
                    .queue
                    .crossfade_applies(idx, self.settings.crossfade_seconds, direct)
        });
        self.hand_mpv_next(next);
    }

    pub(crate) fn hand_mpv_next(&mut self, next: Option<usize>) {
        let next = next.filter(|&i| i < self.queue.tracks().len());
        let resolved = next.and_then(|i| match &self.queue.tracks()[i] {
            PlayableTrack::Local(t) => Some((
                i,
                t.id.clone(),
                PlayTarget::LocalFile(PathBuf::from(&t.file_path)),
            )),
            PlayableTrack::YouTubeMusic(y) => {
                self.cached_ytm_target(y).map(|(k, target)| (i, k, target))
            }
        });
        match resolved {
            Some((idx, key, target)) => {
                self.mpv_next = Some(idx);
                self.mpv.set_next_target(Some((&key, &target)));
            }
            None => {
                self.mpv_next = None;
                self.mpv.set_next_target(None);
            }
        }
    }

    pub(crate) fn sync_mpv_next_ignoring_crossfade(&mut self) {
        let len = self.queue.tracks().len();
        let at_shuffle_round_end = self.queue.shuffle()
            && self.queue.repeat() == RepeatMode::All
            && len > 1
            && self.queue.index() == Some(len - 1);
        let next = self
            .queue
            .auto_next_index()
            .filter(|&idx| !(at_shuffle_round_end && idx == 0));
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
