//! Undo command handling and journal upkeep (GAP-E4).
//!
//! Queue and playlist edits arm one slot; `Undo` applies it once. The slot is dropped by the
//! actor's expiry timer, a newer journaled edit, an explicit user edit, or a settings/library
//! change that removed queued tracks. Automatic queue changes keep it. See [`crate::undo`] for the
//! invalidation rules and the documented playback behaviour.
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use azurose_core::CoverPaths;

use crate::coordinator::Coordinator;
use crate::handlers::collections::spawn_covers_gc;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::UndoKind;
use crate::undo::{UndoAction, UndoSlot};

impl Coordinator {
    /// Arms the single undo slot for an edit that just completed. The caller must have emitted
    /// the edit's own event first, so the generation recorded here is the post-edit one.
    ///
    /// The new slot is installed (and its cover pinned) **before** the previous slot is released:
    /// two playlists can share a content-addressed cover, and the old slot's cleanup must not
    /// collect the file the new slot still needs.
    pub(crate) async fn arm_undo(&mut self, kind: UndoKind, action: UndoAction) {
        let generation = match &action {
            UndoAction::Queue { .. } => self.queue_revision,
            UndoAction::Playlist { .. } => self.collections_generation.load(Ordering::Relaxed),
        };
        let token = self.undo_next_token;
        self.undo_next_token += 1;
        let deadline = Instant::now() + self.undo_window;
        let expires_at_ms = deadline
            .saturating_duration_since(self.started_at)
            .as_millis() as u64;
        let slot = UndoSlot {
            token,
            kind,
            deadline,
            generation,
            action,
        };
        self.pin_undo_cover(&slot.action);
        let previous = self.undo.replace(slot);
        if let Some(previous) = &previous {
            self.emit(EventKind::Engine(event::engine::Event::UndoExpired {
                token: previous.token,
            }));
        }
        self.emit(EventKind::Engine(event::engine::Event::UndoAvailable {
            kind,
            token,
            expires_at_ms,
        }));
        if let Some(previous) = previous {
            self.release_undo_covers(previous.action).await;
        }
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
        let stale = slot.expired(Instant::now())
            || (slot.kind == UndoKind::DeletePlaylist
                && self.collections_generation.load(Ordering::Relaxed) != slot.generation);
        if stale {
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
                stopped,
                changed_current,
            } => {
                self.restore_queue_undo(queue, position_s, stopped, changed_current)
                    .await;
            }
            UndoAction::Playlist { data, index, .. } => {
                let cover = data.cover_art.clone();
                self.unpin_undo_cover(cover.as_deref());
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

    /// Drops an open queue undo slot without touching audio. Called by explicit user edits that
    /// change the queue (insert, remove, clear, move, new source, shuffle toggle) but never by
    /// automatic changes (track end/advance, crossfade, radio append, repeat toggle).
    pub(crate) fn drop_queue_undo(&mut self) {
        let Some(slot) = self.undo.as_ref() else {
            return;
        };
        if slot.kind == UndoKind::DeletePlaylist {
            return;
        }
        let Some(slot) = self.undo.take() else {
            return;
        };
        self.emit(EventKind::Engine(event::engine::Event::UndoExpired {
            token: slot.token,
        }));
    }

    /// Drops an open playlist-delete slot when collections changed under it. The cover is queued
    /// for release; the actor's housekeeping (or shutdown) flushes the collections first.
    pub(crate) fn drop_playlist_undo(&mut self) {
        let Some(slot) = self.undo.as_ref() else {
            return;
        };
        if slot.kind != UndoKind::DeletePlaylist {
            return;
        }
        let Some(slot) = self.undo.take() else {
            return;
        };
        self.emit(EventKind::Engine(event::engine::Event::UndoExpired {
            token: slot.token,
        }));
        if let Some(url) = slot.action.cover().map(str::to_owned) {
            self.unpin_undo_cover(Some(&url));
            self.pending_undo_cover_gc.push(url);
        }
    }

    /// Flushes queued cover releases (a dropped playlist undo). Called from the actor's
    /// housekeeping tick and shutdown.
    pub(crate) async fn flush_pending_undo_covers(&mut self) {
        if self.pending_undo_cover_gc.is_empty() {
            return;
        }
        let urls = std::mem::take(&mut self.pending_undo_cover_gc);
        self.flush_persist().await;
        for url in urls {
            spawn_covers_gc(vec![url], Arc::clone(&self.playlists.live_covers));
        }
    }

    /// Pins a held cover in the live set so any other GC (a shared content-addressed cover) keeps
    /// the file the undo still needs.
    fn pin_undo_cover(&self, action: &UndoAction) {
        let Some(url) = action.cover() else {
            return;
        };
        if let Some(path) = CoverPaths::to_local_path(Some(url))
            && let Ok(mut guard) = self.playlists.undo_covers.lock()
        {
            guard.insert(path);
        }
        self.sync_live_playlist_covers();
    }

    /// Removes a cover from the undo pin set (without collecting it).
    pub(crate) fn unpin_undo_cover(&self, url: Option<&str>) {
        let Some(url) = url else {
            return;
        };
        if let Some(path) = CoverPaths::to_local_path(Some(url))
            && let Ok(mut guard) = self.playlists.undo_covers.lock()
        {
            guard.remove(&path);
        }
        self.sync_live_playlist_covers();
    }

    /// Restores the queue snapshot. Audio only moves when the original edit changed the current
    /// track and playback is playing now; later navigation, a paused player and automatic queue
    /// changes leave the audio path alone (the queue is reconciled with the loaded track instead).
    async fn restore_queue_undo(
        &mut self,
        queue: crate::queue::PlaybackQueue,
        position_s: f64,
        stopped: bool,
        changed_current: bool,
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
        if !stopped && changed_current && self.is_playing && self.queue.current().is_some() {
            // The edit advanced the playing track (removing the current row). Undo puts the
            // removed row back and resumes it at the saved position.
            self.emit_queue();
            self.save_queue_async();
            self.start_current_track(position_s.max(0.0)).await;
            return;
        }
        if !stopped
            && playing_key != restored_key
            && let (Some(key), Some(hint)) = (playing_key.as_deref(), playing_ref)
            && let Some(found) = self.queue.find_track_near(hint, key)
        {
            // The edit did not change the playing track (or the player is paused): keep the queue
            // describing what the backend actually holds instead of jumping the audio.
            self.queue.adopt_current(found);
        }
        self.emit_queue();
        self.save_queue_async();
        if stopped {
            self.restore_stopped_state(position_s);
        } else {
            self.sync_mpv_next();
            self.sync_mpris();
        }
    }

    /// A stopped queue keeps its restored current track visible and its position; pressing Play
    /// resumes there. This mirrors what a session restore announces (persist.rs).
    fn restore_stopped_state(&mut self, position_s: f64) {
        let Some(track) = self.queue.current().cloned() else {
            return;
        };
        let duration = track.duration();
        self.duration_s = duration;
        self.position_s = position_s.clamp(0.0, duration.max(0.0));
        self.pending_restore_seek = (self.position_s > 0.0).then_some(self.position_s);
        self.finalize_listen();
        self.play_tracker
            .reset_at(Some(track.runtime_key().to_owned()), self.position_s, 0.0);
        self.begin_listen(&track, self.position_s);
        // Announce the track before the palette/lyrics results (the UI drops results for a track
        // it has not switched to yet).
        self.emit(EventKind::Transport(
            event::transport::Event::CurrentChanged {
                track: Some((&track).into()),
            },
        ));
        self.load_lyrics_async(&track);
        self.load_accent_async(Some(&track));
        self.emit_playback();
        self.save_queue_async();
        self.sync_mpris();
        self.sync_tray();
    }

    /// Releases the cover of a deleted playlist whose undo slot was dropped without an undo.
    async fn release_undo_covers(&mut self, action: UndoAction) {
        let Some(url) = action.cover().map(str::to_owned) else {
            return;
        };
        if self
            .undo
            .as_ref()
            .and_then(|slot| slot.action.cover())
            .is_some_and(|held| held == url.as_str())
        {
            // A newer slot still holds the same shared cover; its pin stays.
            return;
        }
        self.unpin_undo_cover(Some(&url));
        // The GC reads the collections file; make sure the delete is on disk first.
        self.flush_persist().await;
        spawn_covers_gc(vec![url], Arc::clone(&self.playlists.live_covers));
    }
}
