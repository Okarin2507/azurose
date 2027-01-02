//! Persistence worker and coordinator save helpers.
//!
//! The worker coalesces to the latest message of each type (a queue drag must not write every
//! intermediate state), keeps session-state vs queue ordering with a per-message sequence, and
//! answers `Flush` so shutdown can wait for the disk. Port of
//! `legacy/desktop-iced/src/controller/persist.rs`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use azurose_core::library_view::ensure_default_smart_playlists;
use azurose_core::{
    Album, AppSettings, CollectionsData, CollectionsStore, LibraryStore, PlayStats, SessionState,
    SessionStore, build_track_map,
};
use tokio::sync::{mpsc, oneshot};
use tracing::{info, warn};

use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{NoticeCode, NoticeKind, NoticeParam};
use crate::queue::session::{RestoredSession, SavedSession};

pub(crate) enum PersistMsg {
    Settings(Box<AppSettings>),
    /// Shared with the query feed: no copy of the collections for the write.
    Collections(Arc<CollectionsData>),
    /// Shared with the query feed: no copy of the play stats for the write.
    Stats(Arc<PlayStats>),
    SessionState(SessionState),
    SessionQueue(SavedSession),
    Flush(oneshot::Sender<()>),
}

pub(crate) fn spawn_persist_worker() -> mpsc::UnboundedSender<PersistMsg> {
    let (tx, mut rx) = mpsc::unbounded_channel::<PersistMsg>();
    tokio::task::spawn_blocking(move || {
        let mut seq: u64 = 0;
        while let Some(first) = rx.blocking_recv() {
            let mut settings: Option<Box<AppSettings>> = None;
            let mut collections: Option<Arc<CollectionsData>> = None;
            let mut stats: Option<Arc<PlayStats>> = None;
            let mut session_state: Option<(u64, SessionState)> = None;
            let mut session_queue: Option<(u64, SavedSession)> = None;
            let mut flushes: Vec<oneshot::Sender<()>> = Vec::new();

            let mut push = |msg: PersistMsg| {
                seq += 1;
                match msg {
                    PersistMsg::Settings(s) => settings = Some(s),
                    PersistMsg::Collections(c) => collections = Some(c),
                    PersistMsg::Stats(st) => stats = Some(st),
                    PersistMsg::SessionState(s) => session_state = Some((seq, s)),
                    PersistMsg::SessionQueue(s) => session_queue = Some((seq, s)),
                    PersistMsg::Flush(done) => flushes.push(done),
                }
            };

            push(first);
            while let Ok(more) = rx.try_recv() {
                push(more);
            }

            if let Some(s) = settings {
                s.save();
            }
            if let Some(c) = collections {
                CollectionsStore::save(&c);
            }
            if let Some(st) = stats {
                st.save();
            }
            write_session_files(session_queue, session_state);
            for tx_done in flushes {
                let _ = tx_done.send(());
            }
        }
    });
    tx
}

/// A newer standalone state wins over the one that came with the queue, but the three id lists
/// always come from the newest `SessionQueue`. The user queue is written before the state file:
/// a crash between the writes can leave a mismatched set either way, and the loader tolerates it
/// (R14).
fn write_session_files(
    session_queue: Option<(u64, SavedSession)>,
    session_state: Option<(u64, SessionState)>,
) {
    match (session_queue, session_state) {
        (Some((q_seq, queue)), Some((s_seq, state))) => {
            write_session_queue(&queue);
            note_write("state");
            if s_seq >= q_seq {
                SessionStore::save_state(&state);
            } else {
                SessionStore::save_state(&queue.state);
            }
        }
        (Some((_, queue)), None) => {
            write_session_queue(&queue);
            note_write("state");
            SessionStore::save_state(&queue.state);
        }
        (None, Some((_, state))) => {
            note_write("state");
            SessionStore::save_state(&state);
        }
        (None, None) => {}
    }
}

fn write_session_queue(queue: &SavedSession) {
    note_write("queue");
    SessionStore::save_queue(&queue.source_ids);
    note_write("original");
    SessionStore::save_original_queue(&queue.original_ids);
    note_write("user");
    SessionStore::save_user_queue(&queue.user_ids);
}

/// Records the session write order for the persist tests without touching production builds.
#[cfg(test)]
pub(crate) mod write_log {
    use std::sync::Mutex;

    static ORDER: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

    pub(crate) fn clear() {
        ORDER.lock().unwrap_or_else(|p| p.into_inner()).clear();
    }

    pub(crate) fn note(step: &'static str) {
        ORDER.lock().unwrap_or_else(|p| p.into_inner()).push(step);
    }

    pub(crate) fn take() -> Vec<&'static str> {
        std::mem::take(&mut *ORDER.lock().unwrap_or_else(|p| p.into_inner()))
    }
}

#[cfg(test)]
fn note_write(step: &'static str) {
    write_log::note(step);
}

#[cfg(not(test))]
fn note_write(_step: &'static str) {}

/// Collections, play stats, the saved session, and the unshuffled and user queues read at startup.
#[derive(Default)]
pub(crate) struct SavedState {
    pub collections: CollectionsData,
    pub stats: PlayStats,
    pub session: Option<(SessionState, Vec<String>)>,
    pub original_queue: Option<Vec<String>>,
    pub user_queue: Option<Vec<String>>,
}

impl Coordinator {
    pub(crate) async fn load_initial_state(
        &mut self,
        library_task: tokio::task::JoinHandle<Result<Arc<[Album]>, String>>,
        saved_state_task: tokio::task::JoinHandle<SavedState>,
    ) {
        match library_task.await {
            Ok(Ok(albums)) => {
                info!(albums = albums.len(), "Loaded library");
                self.set_albums(albums);
            }
            Ok(Err(err)) => {
                warn!(error = %err, "Failed loading library");
                self.notice_coded(
                    NoticeKind::Error,
                    format!("Library error · {err}"),
                    Some(NoticeCode::LibraryError),
                    vec![NoticeParam::new("error", err.to_string())],
                );
                self.set_albums(Arc::from(Vec::new()));
            }
            Err(err) => {
                warn!(error = %err, "Library load task panicked");
                self.set_albums(Arc::from(Vec::new()));
            }
        }
        self.library_generation += 1;
        let track_count: usize = self.albums.iter().map(|a| a.tracks.len()).sum();
        self.emit(EventKind::Library(event::library::Event::Changed {
            generation: self.library_generation,
            album_count: self.albums.len() as u32,
            track_count: track_count as u32,
            library_folder_count: self.library_folder_count(),
            restored_from_backup: LibraryStore::restored_from_backup(),
        }));

        let SavedState {
            mut collections,
            stats,
            session,
            original_queue,
            user_queue,
        } = saved_state_task.await.unwrap_or_default();

        if ensure_default_smart_playlists(&mut collections) {
            let _ = self
                .persist_tx
                .send(PersistMsg::Collections(Arc::new(collections.clone())));
        }
        self.collections = Arc::new(collections);
        self.sync_live_playlist_covers();
        self.stats = Arc::new(stats);
        self.emit(EventKind::Collections(event::collections::Event::Updated));
        self.emit(EventKind::Collections(
            event::collections::Event::StatsUpdated,
        ));

        if let Some((state, queue_ids)) = session {
            let track_map = build_track_map(&self.albums);
            if let Some(restored) = self.queue.restore_session(
                &track_map,
                &state,
                &queue_ids,
                original_queue.as_deref(),
                user_queue.as_deref(),
            ) {
                let RestoredSession { track, position_s } = restored;
                let dur = track.duration();
                self.duration_s = dur;
                self.position_s = position_s.clamp(0.0, dur.max(0.0));
                self.pending_restore_seek = (self.position_s > 0.0).then_some(self.position_s);
                self.finalize_listen();
                self.play_tracker.reset_at(
                    Some(track.runtime_key().to_owned()),
                    self.position_s,
                    0.0,
                );
                self.begin_listen(&track, self.position_s);
                // The UI drops a palette/lyrics result that names a track it has not switched
                // to yet, so announce the track first.
                self.emit(EventKind::Transport(
                    event::transport::Event::CurrentChanged {
                        track: Some(self.track_ref(&track)),
                    },
                ));
                self.load_lyrics_async(&track);
                self.load_accent_async(Some(&track));
                self.emit_playback();
            }
            self.emit_queue();
            self.sync_mpris();
            self.sync_tray();
        }
    }

    pub(crate) async fn flush_persist(&self) {
        let (done_tx, done_rx) = oneshot::channel();
        if self.persist_tx.send(PersistMsg::Flush(done_tx)).is_ok() {
            let _ = tokio::time::timeout(Duration::from_secs(2), done_rx).await;
        }
    }

    /// Persist collections and announce them.
    ///
    /// Collections changed: a playlist-delete undo no longer describes the live collections, so
    /// its slot is withdrawn proactively (the held cover is released after the next flush).
    pub(crate) fn persist_collections(&mut self) {
        self.drop_playlist_undo();
        self.sync_live_playlist_covers();
        let data = Arc::clone(&self.collections);
        self.emit(EventKind::Collections(event::collections::Event::Updated));
        let _ = self.persist_tx.send(PersistMsg::Collections(data));
    }

    pub(crate) fn save_settings_async(&self) {
        let _ = self
            .persist_tx
            .send(PersistMsg::Settings(Box::new(self.settings.clone())));
    }

    pub(crate) fn save_session_state_async(&mut self) {
        let state = self.queue.session_state(self.position_s);
        self.session_last_saved = Instant::now();
        let _ = self.persist_tx.send(PersistMsg::SessionState(state));
    }

    pub(crate) fn save_queue_async(&mut self) {
        let session = self.queue.to_session(self.position_s);
        self.session_last_saved = Instant::now();
        let _ = self.persist_tx.send(PersistMsg::SessionQueue(session));
    }
}

#[cfg(test)]
mod tests;
