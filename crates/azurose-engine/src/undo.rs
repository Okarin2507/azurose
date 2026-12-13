//! The single-slot, time-boxed Undo journal (GAP-E4).
//!
//! One undoable edit at a time: the UI shows one snackbar, so a newer journaled edit replaces the
//! slot (and withdraws the old button with `Engine::UndoExpired`). An `Undo` command names the
//! slot by token, so a stale button can never undo a newer edit.
//!
//! A slot is invalidated by:
//!
//! * **expiry** — [`UNDO_WINDOW`] after the edit (the snackbar itself is 6 s, with slack);
//! * **a newer edit of the same list** — any queue change (`emit_queue`) withdraws a queue slot
//!   immediately, and the queue revision or collections generation recorded with the slot is
//!   checked again when `Undo` arrives;
//! * **replacement** — a newer journaled edit takes the single slot;
//! * **shutdown** — the coordinator drops it.
//!
//! Queue undo restores the two sections, the current index and the played boundary, but it never
//! resumes playback that the original edit stopped. When the original edit advanced the current
//! track (removing the current row), the restored row keeps its place and the track that kept
//! playing stays current; the audio is only reloaded when the original edit changed the current
//! track while it was playing. If the row was removed while paused, the restored queue stays on
//! the track the backend holds, so it never names a different track than the one loaded.
use std::time::{Duration, Instant};

use azurose_core::PlaylistData;

use crate::protocol::types::UndoKind;
use crate::queue::PlaybackQueue;

/// How long an undo stays valid. UX_SPEC §10.4 gives the snackbar 6 s; the engine keeps two extra
/// seconds so a click that lands while the snackbar animates out is still honoured.
pub(crate) const UNDO_WINDOW: Duration = Duration::from_secs(8);

/// What one undo slot remembers.
pub(crate) struct UndoSlot {
    pub(crate) token: u64,
    pub(crate) kind: UndoKind,
    pub(crate) deadline: Instant,
    /// The queue revision (queue edits) or collections generation (playlist delete) after the
    /// edit that created the slot. Any later edit of the same list changes it.
    pub(crate) generation: u64,
    pub(crate) action: UndoAction,
}

impl UndoSlot {
    pub(crate) fn expired(&self, now: Instant) -> bool {
        now >= self.deadline
    }
}

/// The state one edit replaced.
pub(crate) enum UndoAction {
    Queue {
        queue: PlaybackQueue,
        position_s: f64,
        was_playing: bool,
        /// The edit stopped playback (cleared or removed the current track and nothing followed).
        /// Undo then restores the queue without starting audio again.
        stopped: bool,
    },
    Playlist {
        data: PlaylistData,
        /// Position in `CollectionsData::playlists`, so the list order is restored too.
        index: usize,
        /// The cover file the delete would collect. It is released only when the slot is dropped
        /// without an undo; an undo restores the reference, so the file must still exist.
        cover_gc: Option<String>,
    },
}
