//! Crossfade completion and the spare→main swap.
//!
//! Port of `legacy/desktop-iced/src/controller/playback.rs:708-760`. The backend performs the
//! swap; the engine updates the queue, the current track and the audio-path status. An
//! engine-driven fade (`CrossfadeMode::EngineSpare`) is completed from `complete_crossfade`; a
//! backend-driven fade arrives as [`BackendEvent::CrossfadeCompleted`](crate::backend::BackendEvent::CrossfadeCompleted)
//! and is applied without calling the backend again.

use crate::backend::CrossfadeSwap;
use crate::coordinator::Coordinator;
use crate::protocol::types::{QueueRef, RepeatMode};

impl Coordinator {
    pub(crate) async fn finish_crossfade_swap(&mut self) -> bool {
        let Some((target_id, hint)) = self
            .crossfade
            .active_target()
            .map(|(id, hint)| (id.to_owned(), hint))
        else {
            return false;
        };

        if self.queue.repeat() == RepeatMode::One
            || self.queue.find_track_near(hint, &target_id).is_none()
        {
            self.crossfade
                .cancel(&mut *self.backend, self.shared_vol, self.shared_muted);
            self.emit_queue();
            self.sync_mpv_next();
            self.sync_mpris();
            return false;
        }

        let Some(swap) = self
            .backend
            .complete_crossfade(self.shared_vol, self.shared_muted)
        else {
            return false;
        };
        self.apply_crossfade_swap(swap, hint).await
    }

    /// Applies a fade the backend already completed on its own (`CrossfadeMode::BackendDriven`).
    pub(crate) async fn finish_crossfade_swap_from(&mut self, swap: CrossfadeSwap) {
        let Some((_, hint)) = self
            .crossfade
            .active_target()
            .map(|(id, hint)| (id.to_owned(), hint))
        else {
            return;
        };
        if self.queue.repeat() == RepeatMode::One
            || self.queue.find_track_near(hint, &swap.key).is_none()
        {
            self.crossfade.clear();
            self.emit_queue();
            self.sync_mpv_next();
            self.sync_mpris();
            return;
        }
        self.apply_crossfade_swap(swap, hint).await;
    }

    async fn apply_crossfade_swap(&mut self, swap: CrossfadeSwap, hint: QueueRef) -> bool {
        let Some(track) = self.crossfade.active_track().cloned() else {
            return false;
        };
        let prev = self.queue.current_ref();
        let source_len = self.queue.source_len();
        self.crossfade.clear();
        let _ = self
            .queue
            .jump_to_track_near(hint, swap.key.as_str());
        if prev == Some(QueueRef::Source(source_len.saturating_sub(1) as u32))
            && self.queue.current_ref() == Some(QueueRef::Source(0))
        {
            self.queue.reshuffle_after_wrap();
        }
        self.output_status.audio_path = swap.stream.audio_path;
        self.emit_direct_status();

        self.emit_queue();
        let pos_s = swap.position_s.unwrap_or(0.0);
        self.activate_playing_track(track, pos_s, pos_s, swap.duration_s)
            .await;
        true
    }
}
