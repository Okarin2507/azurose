//! Undo command handling and journal upkeep (GAP-E4).
//!
//! Queue and playlist edits arm one slot; `Undo` applies it once. A queue slot is dropped by the
//! actor's expiry timer, a newer journaled edit, any current-entry change, an explicit user edit,
//! or a settings/library change that removed queued tracks. Automatic changes that leave the
//! current entry alone keep it. See [`crate::undo`] for the invalidation rules and the documented
//! playback behaviour.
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
        // A move the edit made is folded in first, so the slot records the post-edit entry.
        self.sync_entry_gen();
        let generation = match &action {
            UndoAction::Queue { .. } => self.queue_revision,
            UndoAction::Playlist { .. } | UndoAction::SmartPlaylist { .. } => {
                self.collections_generation.load(Ordering::Relaxed)
            }
        };
        let token = self.undo_next_token;
        self.undo_next_token += 1;
        let deadline = Instant::now() + self.undo_window;
        let expires_at_ms = deadline
            .saturating_duration_since(self.started_at)
            .as_millis() as u64;
        let (current_key, entry_gen) = match &action {
            UndoAction::Queue { .. } => (
                self.queue
                    .current()
                    .map(|track| track.runtime_key().to_owned()),
                self.entry_gen,
            ),
            UndoAction::Playlist { .. } | UndoAction::SmartPlaylist { .. } => (None, 0),
        };
        let slot = UndoSlot {
            token,
            kind,
            deadline,
            generation,
            current_key,
            entry_gen,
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
        self.sync_entry_gen();
        let stale = slot.expired(Instant::now())
            || (slot.kind == UndoKind::DeletePlaylist
                && self.collections_generation.load(Ordering::Relaxed) != slot.generation);
        if stale || self.queue_slot_desynced(&slot) {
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
            UndoAction::SmartPlaylist { data, index } => {
                let smart = Arc::make_mut(&mut self.collections)
                    .smart
                    .get_or_insert_with(Vec::new);
                if smart.iter().any(|playlist| playlist.id == data.id) {
                    // A newer smart playlist took the id; never overwrite live data.
                    return;
                }
                let at = index.min(smart.len());
                smart.insert(at, data);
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

    /// Withdraws a queue slot as soon as the current entry changes for any reason: natural end,
    /// gapless/crossfade advance, an error skip, Next/Previous/Jump, a play on an empty queue,
    /// open-file or radio. Called from `emit_queue`, the single announcement every queue change
    /// goes through; it folds the queue's entry-move flag into `entry_gen` first.
    pub(crate) fn withdraw_queue_undo_if_current_changed(&mut self) {
        self.sync_entry_gen();
        let Some(slot) = self.undo.as_ref() else {
            return;
        };
        if slot.kind == UndoKind::DeletePlaylist {
            return;
        }
        let now = self
            .queue
            .current()
            .map(|track| track.runtime_key().to_owned());
        if now == slot.current_key && self.entry_gen == slot.entry_gen {
            return;
        }
        self.drop_queue_undo();
    }

    /// True when the loaded/resolving track or the queue current no longer matches what the slot
    /// recorded right after its edit. Undo refuses in that case instead of creating a desync.
    fn queue_slot_desynced(&self, slot: &UndoSlot) -> bool {
        if slot.kind == UndoKind::DeletePlaylist {
            return false;
        }
        let queue_current = self
            .queue
            .current()
            .map(|track| track.runtime_key().to_owned());
        let audible = self.audible_key();
        self.entry_gen != slot.entry_gen
            || queue_current != slot.current_key
            || audible
                .as_deref()
                .is_some_and(|key| Some(key) != slot.current_key.as_deref())
    }

    /// The track the backend holds (or is resolving): what the user would actually hear.
    fn audible_key(&self) -> Option<String> {
        if let Some(key) = &self.mpv_loaded_track_id {
            return Some(key.clone());
        }
        self.ytm.resolving_key()
    }

    /// Drops a queue undo slot without touching audio. Called by explicit user edits that change
    /// the queue but not the current entry (insert, new source, shuffle toggle), and by
    /// `emit_queue` when the current entry (row) moved.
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

    /// Drops a queue or playlist slot whose snapshot references any of `removed` (an album purge
    /// or a library reload that dropped tracks). Additive changes keep the slot.
    pub(crate) fn drop_undo_for_removed_ids(
        &mut self,
        removed: &std::collections::HashSet<String>,
    ) {
        let Some(slot) = self.undo.as_ref() else {
            return;
        };
        let holds = match &slot.action {
            UndoAction::Queue { queue, .. } => {
                queue.all_track_ids().iter().any(|id| removed.contains(id))
            }
            UndoAction::Playlist { data, .. } => {
                data.track_ids.iter().any(|id| removed.contains(id))
            }
            // A smart playlist holds rules, not track ids.
            UndoAction::SmartPlaylist { .. } => false,
        };
        if holds {
            self.drop_any_undo();
        }
    }

    /// The local ids in the live undo snapshot, if a slot is open.
    fn slot_ids(&self) -> Option<std::collections::HashSet<String>> {
        match &self.undo.as_ref()?.action {
            UndoAction::Queue { queue, .. } => Some(queue.all_track_ids()),
            UndoAction::Playlist { data, .. } => Some(data.track_ids.iter().cloned().collect()),
            UndoAction::SmartPlaylist { .. } => Some(std::collections::HashSet::new()),
        }
    }

    /// Before a reload, the slot ids that are library tracks right now. Only those can be
    /// removed by the reload; copied ids are the slot's, not the whole library.
    pub(crate) fn capture_undo_library_ids(&self) -> Option<std::collections::HashSet<String>> {
        let slot_ids = self.slot_ids()?;
        let mut found = std::collections::HashSet::new();
        for album in self.albums.iter() {
            for track in &album.tracks {
                if slot_ids.contains(&track.id) {
                    found.insert(track.id.clone());
                }
            }
        }
        Some(found)
    }

    /// Drops a slot when a reload removed one of the library tracks captured before it.
    ///
    /// Ids the slot holds that were never library tracks (`ytm:` streams, an unplugged drive's
    /// paths) were not captured and are not invalidated; an additive reload removes none.
    pub(crate) fn drop_undo_for_library_reload(
        &mut self,
        watched: Option<std::collections::HashSet<String>>,
    ) {
        let Some(mut missing) = watched else {
            return;
        };
        if missing.is_empty() {
            return;
        }
        for album in self.albums.iter() {
            for track in &album.tracks {
                missing.remove(&track.id);
                if missing.is_empty() {
                    return;
                }
            }
        }
        self.drop_any_undo();
    }

    fn drop_any_undo(&mut self) {
        match self.undo.as_ref().map(|slot| slot.kind) {
            Some(UndoKind::DeletePlaylist) => self.drop_playlist_undo(),
            Some(_) => self.drop_queue_undo(),
            None => {}
        }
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
        // Repeat is a live mode, not part of the queue edit (a repeat toggle keeps the slot).
        let live_repeat = self.queue.repeat();
        let live_shuffle = self.queue.shuffle();
        self.crossfade
            .cancel(&mut *self.backend, self.shared_vol, self.shared_muted);
        self.crossfade_attempted_track_id = None;
        self.queue = queue;
        // The snapshot replaces every row: count it as an entry move (no slot is open now).
        self.queue.mark_entry_moved();
        self.queue.set_repeat(live_repeat);
        debug_assert_eq!(
            self.queue.shuffle(),
            live_shuffle,
            "shuffle toggles withdraw the slot, so the restored flag must match"
        );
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
        debug_assert!(
            self.audible_key().is_none(),
            "a stopped queue restore must not run while audio is loaded or resolving"
        );
        let Some(track) = self.queue.current().cloned() else {
            return;
        };
        let duration = track.duration();
        self.duration_s = duration;
        self.position_s = position_s.clamp(0.0, duration.max(0.0));
        self.pending_restore_seek = (self.position_s > 0.0).then_some(self.position_s);
        // Nothing is audible: do not start a listen for the restored-but-silent track. Pressing
        // Play later goes through `activate_playing_track`, which begins the listen at the resume
        // position.
        // Announce the track before the palette/lyrics results (the UI drops results for a track
        // it has not switched to yet).
        self.emit(EventKind::Transport(
            event::transport::Event::CurrentChanged {
                track: Some(self.track_ref(&track)),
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
