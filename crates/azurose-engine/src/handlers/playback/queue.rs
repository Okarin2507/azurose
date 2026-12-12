//! Queue editing: insert, remove, reorder and clear across the two sections.
//!
//! Split from the transport handler to keep files under the 600-line rule.

use azurose_core::PlayableTrack;
use tracing::warn;

use crate::coordinator::Coordinator;
use crate::protocol::types::{NoticeKind, QueueRef, QueueScope};
use crate::queue::MoveResult;

impl Coordinator {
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
                .cancel(&mut *self.backend, self.shared_vol, self.shared_muted);
        }
        self.crossfade_attempted_track_id = None;
        let started_new = if at_front {
            self.queue.insert_play_next(tracks)
        } else {
            self.queue.insert_into_queue(tracks)
        };
        self.emit_queue();
        self.save_queue_async();
        if !started_new {
            self.sync_mpv_next();
            self.sync_mpris();
        } else {
            self.start_current_track(0.0).await;
        }
    }

    pub(crate) async fn remove_from_queue(&mut self, queue_ref: QueueRef) {
        let was_current = self.queue.current_ref() == Some(queue_ref);
        if !self.queue.remove(queue_ref) {
            return;
        }
        self.crossfade_attempted_track_id = None;
        if was_current {
            self.crossfade
                .cancel(&mut *self.backend, self.shared_vol, self.shared_muted);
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
            self.sync_mpris();
            self.maybe_trigger_ytm_autoplay_radio();
        }
    }

    pub(crate) async fn move_in_queue(&mut self, from: QueueRef, to: QueueRef) {
        match self.queue.move_in_queue(from, to) {
            MoveResult::Moved => {
                self.crossfade_attempted_track_id = None;
                self.emit_queue();
                self.save_queue_async();
                self.sync_mpv_next();
                self.sync_mpris();
            }
            MoveResult::CrossSection => {
                warn!(
                    ?from,
                    ?to,
                    "Reordering across queue sections is not supported yet"
                );
                self.notice(
                    NoticeKind::Warn,
                    "Reordering across queue sections is not supported yet",
                );
            }
            MoveResult::OutOfRange => {
                warn!(?from, ?to, "Queue reorder target not found");
            }
            MoveResult::Unchanged => {}
        }
    }

    pub(crate) async fn clear_queue(&mut self, scope: QueueScope) {
        let cleared_current = self.queue.current_ref().is_some_and(|cur| {
            matches!(
                (scope, cur),
                (QueueScope::All, _)
                    | (QueueScope::PlayNext, QueueRef::PlayNext(_))
                    | (QueueScope::Source, QueueRef::Source(_))
            )
        });
        if scope == QueueScope::All {
            self.cancel_ytm_radio();
        }
        self.crossfade
            .cancel(&mut *self.backend, self.shared_vol, self.shared_muted);
        self.crossfade_attempted_track_id = None;
        self.queue.clear(scope);
        self.emit_queue();
        self.save_queue_async();
        if cleared_current {
            self.stop_to_idle().await;
        } else {
            self.sync_mpv_next();
            self.sync_mpris();
            self.maybe_trigger_ytm_autoplay_radio();
        }
    }
}
