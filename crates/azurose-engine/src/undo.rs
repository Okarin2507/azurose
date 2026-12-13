//! The single-slot, time-boxed Undo journal (GAP-E4).
//!
//! One undoable edit at a time: the UI shows one snackbar, so a newer journaled edit replaces the
//! slot (and withdraws the old button with `Engine::UndoExpired`). An `Undo` command names the
//! slot by token, so a stale button can never undo a newer edit.
//!
//! A slot is invalidated by:
//!
//! * **expiry** — [`UNDO_WINDOW`] after the edit (the snackbar itself is 6 s, with slack);
//! * **an explicit user edit of the same list** — insert, remove, clear, move, new source or
//!   shuffle toggle for the queue; any collections change for a playlist delete. Automatic queue
//!   changes (track end/advance, crossfade completion, gapless advance, radio append, repeat
//!   toggle) deliberately keep the slot alive;
//! * **replacement** — a newer journaled edit takes the single slot;
//! * **shutdown** — the coordinator drops it.
//!
//! Queue undo restores the two sections, the current index and the played boundary. It never
//! jumps the audio unless the original edit changed the current track and playback is playing at
//! undo time; otherwise it keeps the queue aligned with the track the backend holds (a later
//! navigation, a paused player and automatic queue changes are not undone as transport). An edit
//! that stopped playback restores the queue, its position and the current-track announcements, but
//! does not resume. A deleted playlist's cover stays pinned in the live set until its slot is
//! dropped, so a shared content-addressed cover survives the replacement and the undo.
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
        /// The edit stopped playback (cleared or removed the current track and nothing followed).
        /// Undo then restores the queue without starting audio again.
        stopped: bool,
        /// The edit changed which track was current. Undo may then reload it; when the edit only
        /// removed a later row, a later navigation must not make undo jump the audio.
        changed_current: bool,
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

impl UndoAction {
    /// The deleted playlist's cover URL, when this slot holds one.
    pub(crate) fn cover(&self) -> Option<&str> {
        match self {
            Self::Queue { .. } => None,
            Self::Playlist { cover_gc, .. } => cover_gc.as_deref(),
        }
    }
}
