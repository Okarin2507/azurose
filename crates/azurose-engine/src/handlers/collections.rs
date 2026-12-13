//! Likes, custom playlists, smart playlists, ordering and playlist covers.
//!
//! Port of `legacy/desktop-iced/src/controller/playlists.rs` (the local collection half; imports
//! and exports live in [`super::playlists`]).

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use azurose_core::library_view::ensure_default_smart_playlists;
use azurose_core::{
    CollectionsData, CollectionsStore, CoverPaths, LibraryStore, PlaylistCovers, PlaylistData,
    SmartPlaylistData, collect_playlist_cover_paths, delete_unreferenced_covers_with_extra,
    reorder_by_ids,
};

use crate::coordinator::Coordinator;
use crate::protocol::command::collections::Command as CollectionsCommand;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{NoticeKind, UndoKind};
use crate::undo::UndoAction;

/// Playlist-cover references owned by the coordinator (shared with the off-thread GC).
pub(crate) struct PlaylistState {
    pub(crate) live_covers: Arc<Mutex<HashSet<PathBuf>>>,
    pub(crate) pending_import_covers: Arc<Mutex<HashSet<PathBuf>>>,
    /// Covers held by the single undo slot: a deleted playlist may share a content-addressed
    /// cover with a live one, and the other GC paths must not collect it while the undo can still
    /// restore it.
    pub(crate) undo_covers: Arc<Mutex<HashSet<PathBuf>>>,
    pub(crate) io_tx: tokio::sync::mpsc::UnboundedSender<super::playlists::PlaylistIoDone>,
    pub(crate) io_rx:
        Option<tokio::sync::mpsc::UnboundedReceiver<super::playlists::PlaylistIoDone>>,
    pub(crate) import_in_flight: bool,
}

impl PlaylistState {
    pub(crate) fn new() -> Self {
        let (io_tx, io_rx) = tokio::sync::mpsc::unbounded_channel();
        Self {
            live_covers: Arc::new(Mutex::new(HashSet::new())),
            pending_import_covers: Arc::new(Mutex::new(HashSet::new())),
            undo_covers: Arc::new(Mutex::new(HashSet::new())),
            io_tx,
            io_rx: Some(io_rx),
            import_in_flight: false,
        }
    }
}

/// Strict lock order: `live` -> `pending` -> `undo` (`LibraryStore::write_lock()` -> `live`
/// before all of them).
pub(crate) fn sync_live_playlist_covers_with_pending(
    collections: &CollectionsData,
    live: &Mutex<HashSet<PathBuf>>,
    pending: &Mutex<HashSet<PathBuf>>,
    undo: &Mutex<HashSet<PathBuf>>,
) {
    let mut set = HashSet::new();
    collect_playlist_cover_paths(collections, &mut set);
    if let Ok(mut live_guard) = live.lock() {
        if let Ok(pending_guard) = pending.lock() {
            set.extend(pending_guard.iter().cloned());
        }
        if let Ok(undo_guard) = undo.lock() {
            set.extend(undo_guard.iter().cloned());
        }
        *live_guard = set;
    }
}

pub(crate) fn clear_pending_and_sync_live_covers(
    collections: &CollectionsData,
    live: &Mutex<HashSet<PathBuf>>,
    pending: &Mutex<HashSet<PathBuf>>,
    undo: &Mutex<HashSet<PathBuf>>,
) {
    let mut set = HashSet::new();
    collect_playlist_cover_paths(collections, &mut set);
    if let Ok(mut live_guard) = live.lock() {
        if let Ok(mut pending_guard) = pending.lock() {
            pending_guard.clear();
        }
        if let Ok(undo_guard) = undo.lock() {
            set.extend(undo_guard.iter().cloned());
        }
        *live_guard = set;
    }
}

pub(crate) fn spawn_covers_gc(
    urls: Vec<String>,
    live_playlist_covers: Arc<Mutex<HashSet<PathBuf>>>,
) {
    if urls.is_empty() {
        return;
    }
    tokio::task::spawn_blocking(move || {
        let mut seen = HashSet::new();
        let mut candidates = Vec::new();
        for url in urls {
            let Some(local) = CoverPaths::to_local_path(Some(&url)) else {
                continue;
            };
            let thumb = PlaylistCovers::thumb_for(&local);
            if seen.insert(local.clone()) {
                candidates.push(local);
            }
            if seen.insert(thumb.clone()) {
                candidates.push(thumb);
            }
        }
        if candidates.is_empty() {
            return;
        }
        let _guard = LibraryStore::write_lock()
            .lock()
            .expect("library write lock poisoned");
        if let Ok(library) = LibraryStore::load_raw_locked() {
            let collections = CollectionsStore::load();
            let extra_refs = live_playlist_covers
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default();
            delete_unreferenced_covers_with_extra(&candidates, &library, &collections, &extra_refs);
        }
    });
}

/// Deduped ids of `track_ids` that are (`present`) or are not already in `liked`, in input order.
pub(crate) fn unique_toggle_ids(
    track_ids: &[String],
    liked: &HashSet<&str>,
    present: bool,
) -> Vec<String> {
    let mut seen: HashSet<&str> = HashSet::new();
    track_ids
        .iter()
        .filter(|id| liked.contains(id.as_str()) == present && seen.insert(id.as_str()))
        .cloned()
        .collect()
}

impl Coordinator {
    pub(crate) async fn handle_collections_command(&mut self, cmd: CollectionsCommand) {
        match cmd {
            CollectionsCommand::ToggleLike(id) => self.toggle_like(id),
            CollectionsCommand::ToggleLikeTracks(ids) => self.toggle_like_tracks(ids),
            CollectionsCommand::CreatePlaylist(name) => self.create_playlist(&name),
            CollectionsCommand::CreatePlaylistWithTracks { name, track_ids } => {
                self.create_playlist_with_tracks(&name, track_ids)
            }
            CollectionsCommand::DeletePlaylist(id) => self.delete_playlist(id).await,
            CollectionsCommand::RenamePlaylist { id, name } => self.rename_playlist(id, &name),
            CollectionsCommand::AddTracksToPlaylist {
                playlist_id,
                track_ids,
            } => self.add_tracks_to_playlist(playlist_id, track_ids),
            CollectionsCommand::TogglePlaylistTracks {
                playlist_id,
                track_ids,
            } => self.toggle_playlist_tracks(playlist_id, track_ids),
            CollectionsCommand::RemoveTrackFromPlaylist {
                playlist_id,
                track_id,
            } => self.remove_track_from_playlist(playlist_id, &track_id),
            CollectionsCommand::SetPlaylistOrder {
                playlist_id,
                track_ids,
            } => self.set_playlist_order(playlist_id, &track_ids),
            CollectionsCommand::SetLikedOrder(ids) => self.set_liked_order(&ids),
            CollectionsCommand::SetAlbumOrder {
                name,
                artist,
                track_ids,
            } => {
                self.set_album_order(name, artist, track_ids).await;
            }
            CollectionsCommand::SetPlaylistCover {
                playlist_id,
                image_path,
            } => self.set_playlist_cover(playlist_id, image_path).await,
            CollectionsCommand::RemovePlaylistCover(id) => self.remove_playlist_cover(id).await,
            CollectionsCommand::SaveSmartPlaylist(sp) => self.save_smart_playlist(sp),
            CollectionsCommand::DeleteSmartPlaylist(id) => self.delete_smart_playlist(id).await,
        }
    }

    pub(crate) fn sync_live_playlist_covers(&self) {
        sync_live_playlist_covers_with_pending(
            &self.collections,
            &self.playlists.live_covers,
            &self.playlists.pending_import_covers,
            &self.playlists.undo_covers,
        );
    }

    pub(crate) fn toggle_like(&mut self, track_id: String) {
        let was_liked = self.collections.liked.iter().any(|id| id == &track_id);
        if was_liked {
            // `retain`, not `position` + `remove`: an imported list can contain duplicates and
            // unliking must remove every occurrence.
            Arc::make_mut(&mut self.collections)
                .liked
                .retain(|id| id != &track_id);
        } else {
            Arc::make_mut(&mut self.collections)
                .liked
                .push(track_id.clone());
        }
        self.persist_collections();
        let (added, removed) = if was_liked {
            (Vec::new(), vec![track_id])
        } else {
            (vec![track_id], Vec::new())
        };
        self.emit_liked_changed(added, removed);
    }

    /// Announces the set delta after the full `CollectionsUpdated` has been queued. Ids are
    /// unique and in the order they were added/removed; a no-op toggle sends nothing.
    fn emit_liked_changed(&self, added: Vec<String>, removed: Vec<String>) {
        if added.is_empty() && removed.is_empty() {
            return;
        }
        self.emit(EventKind::Collections(
            event::collections::Event::LikedChanged { added, removed },
        ));
    }

    pub(crate) fn toggle_like_tracks(&mut self, track_ids: Vec<String>) {
        if track_ids.is_empty() {
            return;
        }
        let liked: HashSet<&str> = self.collections.liked.iter().map(String::as_str).collect();
        let all_liked = track_ids.iter().all(|id| liked.contains(id.as_str()));
        if all_liked {
            let removed = unique_toggle_ids(&track_ids, &liked, true);
            let drop_set: HashSet<&str> = track_ids.iter().map(String::as_str).collect();
            let before = self.collections.liked.len();
            Arc::make_mut(&mut self.collections)
                .liked
                .retain(|id| !drop_set.contains(id.as_str()));
            let removed_count = before - self.collections.liked.len();
            self.persist_collections();
            self.emit_liked_changed(Vec::new(), removed);
            self.notice(
                NoticeKind::Info,
                format!("Tracks removed · favorites ({removed_count})"),
            );
        } else {
            let added_ids = unique_toggle_ids(&track_ids, &liked, false);
            for id in &added_ids {
                Arc::make_mut(&mut self.collections).liked.push(id.clone());
            }
            if !added_ids.is_empty() {
                let added = added_ids.len();
                self.persist_collections();
                self.emit_liked_changed(added_ids, Vec::new());
                self.notice(
                    NoticeKind::Success,
                    format!("Tracks added · favorites ({added})"),
                );
            }
        }
    }

    pub(crate) fn create_playlist(&mut self, name: &str) {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return;
        }
        let next_id = self
            .collections
            .playlists
            .iter()
            .map(|p| p.id)
            .max()
            .unwrap_or(0)
            + 1;
        Arc::make_mut(&mut self.collections)
            .playlists
            .push(PlaylistData {
                id: next_id,
                name: trimmed.to_owned(),
                ..Default::default()
            });
        self.persist_collections();
    }

    pub(crate) fn create_playlist_with_tracks(&mut self, name: &str, track_ids: Vec<String>) {
        let trimmed = name.trim();
        let final_name = if trimmed.is_empty() {
            "Imported Playlist"
        } else {
            trimmed
        };
        let valid_ids: HashSet<&str> = self
            .albums
            .iter()
            .flat_map(|a| a.tracks.iter().map(|t| t.id.as_str()))
            .collect();
        let mut seen = HashSet::new();
        let kept: Vec<String> = track_ids
            .into_iter()
            .filter(|id| valid_ids.contains(id.as_str()) && seen.insert(id.clone()))
            .collect();
        if kept.is_empty() {
            self.notice(
                NoticeKind::Error,
                "Import empty · no matching library tracks".to_owned(),
            );
            return;
        }
        let next_id = self
            .collections
            .playlists
            .iter()
            .map(|p| p.id)
            .max()
            .unwrap_or(0)
            + 1;
        let count = kept.len();
        Arc::make_mut(&mut self.collections)
            .playlists
            .push(PlaylistData {
                id: next_id,
                name: final_name.to_owned(),
                track_ids: kept,
                ..Default::default()
            });
        self.persist_collections();
        self.notice(
            NoticeKind::Success,
            format!("Playlist imported · {final_name} ({count} tracks)"),
        );
    }

    pub(crate) async fn delete_playlist(&mut self, id: i64) {
        let existing = self
            .collections
            .playlists
            .iter()
            .enumerate()
            .find(|(_, playlist)| playlist.id == id)
            .map(|(index, playlist)| (index, playlist.clone()));
        let Some((index, data)) = existing else {
            return;
        };
        Arc::make_mut(&mut self.collections)
            .playlists
            .retain(|playlist| playlist.id != id);
        self.persist_collections();
        // The cover is collected only when the undo slot goes away without an undo: restoring the
        // playlist needs the file (UX_SPEC §10.4, GAP-E4).
        let cover_gc = data.cover_art.clone();
        self.arm_undo(
            UndoKind::DeletePlaylist,
            UndoAction::Playlist {
                data,
                index,
                cover_gc,
            },
        )
        .await;
    }

    pub(crate) fn rename_playlist(&mut self, id: i64, name: &str) {
        let trimmed = name.trim();
        if !trimmed.is_empty()
            && let Some(p) = Arc::make_mut(&mut self.collections)
                .playlists
                .iter_mut()
                .find(|p| p.id == id)
        {
            p.name = trimmed.to_owned();
            self.persist_collections();
        }
    }

    pub(crate) fn add_tracks_to_playlist(&mut self, playlist_id: i64, track_ids: Vec<String>) {
        if let Some(p) = Arc::make_mut(&mut self.collections)
            .playlists
            .iter_mut()
            .find(|p| p.id == playlist_id)
        {
            let name = p.name.clone();
            let mut existing: HashSet<String> = p.track_ids.iter().cloned().collect();
            let mut added = 0usize;
            for id in track_ids {
                if existing.insert(id.clone()) {
                    p.track_ids.push(id);
                    added += 1;
                }
            }
            if added > 0 {
                self.persist_collections();
                self.notice(
                    NoticeKind::Success,
                    format!("Tracks added · playlist: {name}"),
                );
            }
        }
    }

    pub(crate) fn toggle_playlist_tracks(&mut self, playlist_id: i64, track_ids: Vec<String>) {
        if track_ids.is_empty() {
            return;
        }
        if let Some(p) = Arc::make_mut(&mut self.collections)
            .playlists
            .iter_mut()
            .find(|p| p.id == playlist_id)
        {
            let name = p.name.clone();
            let set: HashSet<&str> = p.track_ids.iter().map(String::as_str).collect();
            let all_present = track_ids.iter().all(|id| set.contains(id.as_str()));
            let msg = if all_present {
                let drop_set: HashSet<&str> = track_ids.iter().map(String::as_str).collect();
                p.track_ids.retain(|id| !drop_set.contains(id.as_str()));
                (
                    NoticeKind::Info,
                    format!("Tracks removed · playlist: {name}"),
                )
            } else {
                let mut existing: HashSet<String> = p.track_ids.iter().cloned().collect();
                for id in track_ids {
                    if existing.insert(id.clone()) {
                        p.track_ids.push(id);
                    }
                }
                (
                    NoticeKind::Success,
                    format!("Tracks added · playlist: {name}"),
                )
            };
            self.persist_collections();
            self.notice(msg.0, msg.1);
        }
    }

    pub(crate) fn remove_track_from_playlist(&mut self, playlist_id: i64, track_id: &str) {
        if let Some(p) = Arc::make_mut(&mut self.collections)
            .playlists
            .iter_mut()
            .find(|p| p.id == playlist_id)
        {
            p.track_ids.retain(|id| id != track_id);
            self.persist_collections();
        }
    }

    pub(crate) fn set_playlist_order(&mut self, playlist_id: i64, track_ids: &[String]) {
        if let Some(p) = Arc::make_mut(&mut self.collections)
            .playlists
            .iter_mut()
            .find(|p| p.id == playlist_id)
        {
            reorder_by_ids(&mut p.track_ids, track_ids, |s| Some(s.as_str()));
            self.persist_collections();
        }
    }

    pub(crate) fn set_liked_order(&mut self, track_ids: &[String]) {
        reorder_by_ids(
            &mut Arc::make_mut(&mut self.collections).liked,
            track_ids,
            |s| Some(s.as_str()),
        );
        self.persist_collections();
    }

    pub(crate) async fn set_playlist_cover(&mut self, playlist_id: i64, image_path: PathBuf) {
        let prev = self
            .collections
            .playlists
            .iter()
            .find(|p| p.id == playlist_id)
            .and_then(|p| p.cover_art.clone());
        let live_refs = Arc::clone(&self.playlists.live_covers);
        match tokio::task::spawn_blocking(move || {
            let _guard = LibraryStore::write_lock()
                .lock()
                .expect("library write lock poisoned");
            let url = PlaylistCovers::save(&image_path).map_err(|e| e.to_string())?;
            if let Some(local) = CoverPaths::to_local_path(Some(&url))
                && let Ok(mut guard) = live_refs.lock()
            {
                guard.insert(local);
            }
            Ok::<String, String>(url)
        })
        .await
        {
            Ok(Ok(url)) => {
                if let Some(p) = Arc::make_mut(&mut self.collections)
                    .playlists
                    .iter_mut()
                    .find(|p| p.id == playlist_id)
                {
                    p.cover_art = Some(url.clone());
                    self.persist_collections();
                    if let Some(old) = prev.filter(|old| old != &url) {
                        self.flush_persist().await;
                        spawn_covers_gc(vec![old], Arc::clone(&self.playlists.live_covers));
                    }
                } else {
                    self.sync_live_playlist_covers();
                    self.flush_persist().await;
                    spawn_covers_gc(vec![url], Arc::clone(&self.playlists.live_covers));
                }
            }
            Ok(Err(err)) => self.notice(NoticeKind::Error, format!("Cover failed · {err}")),
            Err(err) => self.notice(NoticeKind::Error, format!("Cover failed · {err}")),
        }
    }

    pub(crate) async fn remove_playlist_cover(&mut self, playlist_id: i64) {
        if let Some(p) = Arc::make_mut(&mut self.collections)
            .playlists
            .iter_mut()
            .find(|p| p.id == playlist_id)
            && let Some(prev) = p.cover_art.take()
        {
            self.persist_collections();
            self.flush_persist().await;
            spawn_covers_gc(vec![prev], Arc::clone(&self.playlists.live_covers));
        }
    }

    pub(crate) fn save_smart_playlist(&mut self, sp: SmartPlaylistData) {
        let list = Arc::make_mut(&mut self.collections)
            .smart
            .get_or_insert_with(Vec::new);
        if let Some(existing) = list.iter_mut().find(|x| x.id == sp.id && sp.id > 0) {
            *existing = sp;
        } else {
            let next_id = list.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            let mut created = sp;
            if created.id <= 0 {
                created.id = next_id;
            }
            list.push(created);
        }
        self.persist_collections();
    }

    /// Deletes a smart playlist and arms Undo (UX_SPEC §10.4: custom and smart playlists alike).
    pub(crate) async fn delete_smart_playlist(&mut self, id: i64) {
        let existing = self.collections.smart.as_ref().and_then(|list| {
            list.iter()
                .enumerate()
                .find(|(_, playlist)| playlist.id == id)
                .map(|(index, playlist)| (index, playlist.clone()))
        });
        let Some((index, data)) = existing else {
            return;
        };
        if let Some(list) = &mut Arc::make_mut(&mut self.collections).smart {
            list.retain(|x| x.id != id);
        }
        self.persist_collections();
        self.arm_undo(
            UndoKind::DeletePlaylist,
            UndoAction::SmartPlaylist { data, index },
        )
        .await;
    }

    /// Ensures the built-in smart-playlist examples exist after a restore.
    pub(crate) fn ensure_smart_playlists(&mut self) -> bool {
        let changed = ensure_default_smart_playlists(Arc::make_mut(&mut self.collections));
        if changed {
            self.persist_collections();
        }
        changed
    }
}

#[cfg(test)]
mod tests;
