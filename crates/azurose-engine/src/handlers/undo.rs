//! Undo command handling and journal upkeep (GAP-E4).
//!
//! Queue and playlist edits arm one slot; `Undo` applies it once. The slot is dropped by the
//! actor's expiry timer or by a newer journaled edit. See [`crate::undo`] for the invalidation
//! rules and the documented playback behaviour.
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use crate::coordinator::Coordinator;
use crate::handlers::collections::spawn_covers_gc;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::UndoKind;
use crate::undo::{UndoAction, UndoSlot};

impl Coordinator {
    /// Arms the single undo slot for an edit that just completed. The caller must have emitted
    /// the edit's own event first, so the generation recorded here is the post-edit one.
    pub(crate) async fn arm_undo(&mut self, kind: UndoKind, action: UndoAction) {
        let generation = match &action {
            UndoAction::Queue { .. } => self.queue_revision,
            UndoAction::Playlist { .. } => self.collections_generation.load(Ordering::Relaxed),
        };
        let token = self.undo_next_token;
        self.undo_next_token += 1;
        if let Some(previous) = self.undo.take() {
            self.emit(EventKind::Engine(event::engine::Event::UndoExpired {
                token: previous.token,
            }));
            self.release_undo_covers(previous.action).await;
        }
        let deadline = Instant::now() + self.undo_window;
        let expires_at_ms = deadline
            .saturating_duration_since(self.started_at)
            .as_millis() as u64;
        self.undo = Some(UndoSlot {
            token,
            kind,
            deadline,
            generation,
            action,
        });
        self.emit(EventKind::Engine(event::engine::Event::UndoAvailable {
            kind,
            token,
            expires_at_ms,
        }));
    }

    /// Rewinds the last journaled edit when `token` still names it.
    pub(crate) async fn undo(&mut self, token: u64) {
        let Some(slot) = self.undo.as_ref() else {
            self.emit(EventKind::Engine(event::engine::Event::UndoExpired {
                token,
            }));
            return;
        };
        if slot.token != token {
            // A stale button: withdraw it, but leave the live slot alone.
            self.emit(EventKind::Engine(event::engine::Event::UndoExpired {
                token,
            }));
            return;
        }
        let Some(slot) = self.undo.take() else {
            return;
        };
        let current_generation = match slot.kind {
            UndoKind::DeletePlaylist => self.collections_generation.load(Ordering::Relaxed),
            UndoKind::RemoveFromQueue | UndoKind::ClearQueue | UndoKind::MoveInQueue => {
                self.queue_revision
            }
        };
        if slot.expired(Instant::now()) || current_generation != slot.generation {
            self.emit(EventKind::Engine(event::engine::Event::UndoExpired {
                token: slot.token,
            }));
            self.release_undo_covers(slot.action).await;
            return;
        }
        match slot.action {
            UndoAction::Queue {
                queue,
                position_s,
                was_playing,
                stopped,
            } => {
                self.restore_queue_undo(queue, position_s, was_playing, stopped)
                    .await;
            }
            UndoAction::Playlist { data, index, .. } => {
                let id = data.id;
                let playlists = &mut Arc::make_mut(&mut self.collections).playlists;
                if playlists.iter().any(|playlist| playlist.id == id) {
                    // A newer playlist took the id; never overwrite live data.
                    return;
                }
                let at = index.min(playlists.len());
                playlists.insert(at, data);
                self.persist_collections();
            }
        }
    }

    /// Drops the slot when its window passed and tells the UI to withdraw the button.
    pub(crate) async fn expire_undo(&mut self) {
        let Some(slot) = self.undo.as_ref() else {
            return;
        };
        if !slot.expired(Instant::now()) {
            return;
        }
        let Some(slot) = self.undo.take() else {
            return;
        };
        self.emit(EventKind::Engine(event::engine::Event::UndoExpired {
            token: slot.token,
        }));
        self.release_undo_covers(slot.action).await;
    }

    /// Restores the queue snapshot. Audio is only touched when the original edit advanced the
    /// current track without stopping playback; a stopped queue stays stopped (documented).
    async fn restore_queue_undo(
        &mut self,
        queue: crate::queue::PlaybackQueue,
        position_s: f64,
        was_playing: bool,
        stopped: bool,
    ) {
        let playing_ref = self.queue.current_ref();
        let playing_key = self
            .queue
            .current()
            .map(|track| track.runtime_key().to_owned());
        let restored_key = queue.current().map(|track| track.runtime_key().to_owned());
        self.crossfade
            .cancel(&mut *self.backend, self.shared_vol, self.shared_muted);
        self.crossfade_attempted_track_id = None;
        self.queue = queue;
        if !stopped
            && !was_playing
            && playing_key != restored_key
            && let (Some(key), Some(hint)) = (playing_key.as_deref(), playing_ref)
            && let Some(found) = self.queue.find_track_near(hint, key)
        {
            // The edit advanced a paused current row and started playing the next one. The queue
            // data comes back, but it must keep describing the audio the backend still holds.
            self.queue.adopt_current(found);
        }
        self.emit_queue();
        self.save_queue_async();
        if stopped {
            // The edit stopped playback: the queue is back, but Undo does not auto-resume.
            self.mpv_next = None;
            self.sync_mpris();
            self.sync_tray();
            return;
        }
        if playing_key == restored_key {
            // The edit and its undo left the playing track alone: do not touch the audio path.
            self.sync_mpv_next();
            self.sync_mpris();
            return;
        }
        if was_playing && self.queue.current().is_some() {
            // Removing the current row advanced to the next track. Undo puts the removed row back
            // and resumes it where it was, so the queue's current index and the audio agree.
            self.start_current_track(position_s.max(0.0)).await;
            return;
        }
        self.sync_mpv_next();
        self.sync_mpris();
    }

    /// Releases the cover file of a deleted playlist whose undo slot was dropped without an undo.
    async fn release_undo_covers(&mut self, action: UndoAction) {
        let UndoAction::Playlist {
            cover_gc: Some(url),
            ..
        } = action
        else {
            return;
        };
        // The GC reads the collections file; make sure the delete is on disk first.
        self.flush_persist().await;
        spawn_covers_gc(vec![url], Arc::clone(&self.playlists.live_covers));
    }
}
