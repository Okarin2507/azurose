//! Queue editing: insert, remove, reorder and clear across the two sections.
//!
//! Split from the transport handler to keep files under the 600-line rule. Edits that the UX
//! offers an Undo for (remove, clear, move) arm the single undo slot after their own event.
use azurose_core::PlayableTrack;
use tracing::warn;

use crate::coordinator::Coordinator;
use crate::protocol::types::{NoticeCode, NoticeKind, NoticeParam, QueueRef, QueueScope, UndoKind};
use crate::queue::MoveResult;
use crate::undo::UndoAction;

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
        self.notice_coded(
            NoticeKind::Success,
            msg,
            Some(NoticeCode::TracksQueued),
            vec![
                NoticeParam::new("count", n.to_string()),
                NoticeParam::new("front", at_front.to_string()),
                NoticeParam::new("title", first_title),
            ],
        );
    }

    pub(crate) async fn enqueue_hand(&mut self, tracks: Vec<PlayableTrack>, at_front: bool) {
        if tracks.is_empty() {
            return;
        }
        // Inserting tracks is a user edit: a queue undo from before it no longer applies.
        self.drop_queue_undo();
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
        let before = self.queue.clone();
        let position_before = self.position_s;
        let current_ref_before = self.queue.current_ref();
        let had_current = current_ref_before.is_some();
        let current_before = self.queue.current().map(|track| track.runtime_key().to_owned());
        let was_current = current_ref_before == Some(queue_ref);
        // Removing the current row is an entry move even when the next row slides into its index;
        // the queue records it. Removing another row only re-indexes the current one.
        if !self.queue.remove(queue_ref) {
            return;
        }
        let stopped = had_current && self.queue.current_ref().is_none();
        let changed_current = current_before.as_deref()
            != self.queue.current().map(|track| track.runtime_key());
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
        // Arm after the edit's own audio transition: a removed current row starts the next track,
        // and the slot records that entry's generation.
        self.arm_undo(
            UndoKind::RemoveFromQueue,
            UndoAction::Queue {
                queue: before,
                position_s: position_before,
                stopped,
                changed_current,
            },
        )
        .await;
    }

    pub(crate) async fn move_in_queue(&mut self, from: QueueRef, to: QueueRef) {
        let before = self.queue.clone();
        let position_before = self.position_s;
        match self.queue.move_in_queue(from, to) {
            MoveResult::Moved => {
                self.crossfade_attempted_track_id = None;
                // A drag can move the active crossfade target away from the next slot.
                self.cancel_crossfade_if_target_not_next();
                self.emit_queue();
                self.save_queue_async();
                self.arm_undo(
                    UndoKind::MoveInQueue,
                    UndoAction::Queue {
                        queue: before,
                        position_s: position_before,
                        stopped: false,
                        changed_current: false,
                    },
                )
                .await;
                self.sync_mpv_next();
                self.sync_mpris();
            }
            MoveResult::OutOfRange => {
                warn!(?from, ?to, "Queue reorder target not found");
            }
            MoveResult::Unchanged => {}
        }
    }

    pub(crate) async fn clear_queue(&mut self, scope: QueueScope) {
        let before = self.queue.clone();
        let before_shape = (before.play_next_len(), before.source_len());
        let before_current = before.current_ref();
        let current_before = before.current().map(|track| track.runtime_key().to_owned());
        let position_before = self.position_s;
        let cleared_current = before_current.is_some_and(|cur| {
            matches!(
                (scope, cur),
                (QueueScope::All, _)
                    | (QueueScope::PlayNext, QueueRef::PlayNext(_))
                    | (QueueScope::Source, QueueRef::Source(_))
            )
        });
        if matches!(scope, QueueScope::All | QueueScope::Upcoming) {
            self.cancel_ytm_radio();
        }
        self.crossfade
            .cancel(&mut *self.backend, self.shared_vol, self.shared_muted);
        self.crossfade_attempted_track_id = None;
        self.queue.clear(scope);
        let changed = (self.queue.play_next_len(), self.queue.source_len()) != before_shape
            || self.queue.current_ref() != before_current;
        let stopped = cleared_current && self.queue.current_ref().is_none();
        let changed_current = current_before.as_deref()
            != self.queue.current().map(|track| track.runtime_key());
        self.emit_queue();
        self.save_queue_async();
        if cleared_current {
            self.stop_to_idle().await;
        } else {
            self.sync_mpv_next();
            self.sync_mpris();
            // Clearing the queue must not immediately refill it with autoplay radio.
            if scope != QueueScope::Upcoming {
                self.maybe_trigger_ytm_autoplay_radio();
            }
        }
        // Arm after the edit's own audio transition (ClearQueue(All) stops; the new current is
        // whatever the clear left), so the slot records the final post-edit state.
        if changed {
            self.arm_undo(
                UndoKind::ClearQueue,
                UndoAction::Queue {
                    queue: before,
                    position_s: position_before,
                    stopped,
                    changed_current,
                },
            )
            .await;
        }
    }
}
