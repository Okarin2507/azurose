//! Crossfade stepping and the spare→main swap.
//!
//! Port of `legacy/desktop-iced/src/controller/playback.rs:708-760`.

use crate::coordinator::Coordinator;
use crate::crossfade::FadeStep;
use crate::protocol::types::RepeatMode;

impl Coordinator {
    pub(crate) async fn step_crossfade(&mut self) {
        let step = self.crossfade.step(&self.mpv, self.shared_vol);
        if matches!(step, FadeStep::Completed) {
            let _ = self.finish_crossfade_swap().await;
        }
    }

    pub(crate) async fn finish_crossfade_swap(&mut self) -> bool {
        let Some((target_id, hint_idx)) = self
            .crossfade
            .active_target()
            .map(|(id, i)| (id.to_owned(), i))
        else {
            return false;
        };

        if self.queue.repeat() == RepeatMode::One
            || self.queue.find_track_near(hint_idx, &target_id).is_none()
        {
            self.crossfade
                .cancel(&self.mpv, self.shared_vol, self.shared_muted);
            self.emit_queue();
            self.sync_mpv_next();
            self.sync_mpris().await;
            return false;
        }

        let prev_idx = self.queue.index();
        let queue_len = self.queue.tracks().len();
        let Some(swap) = self.crossfade.complete_swap(
            &mut self.mpv,
            &mut self.mpv_rx,
            self.shared_vol,
            self.shared_muted,
        ) else {
            return false;
        };

        let _ = self
            .queue
            .jump_to_track_near(hint_idx, swap.track.runtime_key());
        if prev_idx == Some(queue_len.saturating_sub(1)) && self.queue.index() == Some(0) {
            self.queue.reshuffle_after_wrap();
        }
        if let Some(ap) = swap.audio_path {
            self.last_audio_path = ap;
            self.emit_direct_status();
        }

        self.emit_queue();
        let pos_s = swap.pos_s.unwrap_or(0.0);
        self.activate_playing_track(swap.track, pos_s, pos_s, swap.duration_s)
            .await;
        true
    }
}
