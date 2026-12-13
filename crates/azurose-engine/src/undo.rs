//! The single-slot, time-boxed Undo journal (GAP-E4).
//!
//! One undoable edit at a time: the UI shows one snackbar, so a newer journaled edit replaces the
//! slot (and withdraws the old button with `Engine::UndoExpired`). An `Undo` command names the
//! slot by token, so a stale button can never undo a newer edit.
//!
//! A queue slot records the current queue *entry* (row) as it was immediately after the edit. It
//! stays valid only while that entry is still current: **any** entry change withdraws it — natural
//! end, an error skip, gapless or crossfade advance, Next/Previous/Jump, a play on an empty queue,
//! an open file or a radio start. The queue module flags every entry move (`PlaybackQueue::select`
//! for navigation, `mark_entry_moved` for a removed or replaced current row) and the coordinator
//! folds the flag into `entry_gen` in `sync_entry_gen`, so a second copy of the same id is a
//! change while retries, resumes, resolve completions, backend restarts and repeat-one (or
//! one-track repeat-all) replays, gapless or not, keep it. Automatic queue changes that leave the
//! current entry alone (radio `append_auto`, a repeat toggle) keep it. Explicit user edits
//! (insert, remove, clear, move, a new source, shuffle) always withdraw it, whatever they do to the
//! current track.
//!
//! A slot is also invalidated by:
//!
//! * **expiry** — [`UNDO_WINDOW`] after the edit (the snackbar itself is 6 s, with slack);
//! * **a collections change** for a playlist delete (custom or smart, both `DeletePlaylist`);
//! * **a library change that removed a track the slot's snapshot references** (an album purge or a
//!   rescan); an additive rescan keeps the slot;
//! * **replacement** — a newer journaled edit takes the single slot;
//! * **shutdown** — the coordinator drops it.
//!
//! Undo also refuses defensively when the queue current or the loaded/resolving track no longer
//! matches the post-edit current, so a path that missed `emit_queue` cannot create a queue/audio
//! desync. Queue undo restores the two sections, the current index and the played boundary, and
//! carries the live repeat mode across. It never jumps audio unless the original edit changed the
//! current track and playback is playing at undo time; otherwise the restored queue adopts the
//! loaded track. An edit that stopped playback restores the queue, its position and the
//! current-track announcements without resuming and without starting a listen for the silent
//! track. A deleted playlist's cover stays pinned in the live set until its slot is dropped, so a
//! shared content-addressed cover survives the replacement and the undo.

use std::time::{Duration, Instant};

use azurose_core::{PlaylistData, SmartPlaylistData};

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
    /// The current track key immediately after the edit (queue slots). A cheap first check; the
    /// slot is valid only while the current queue entry (row) is unchanged, which `entry_gen`
    /// decides.
    pub(crate) current_key: Option<String>,
    /// The coordinator's `entry_gen` after the edit. A duplicate id started at another entry is
    /// still an entry change, so the key alone is not enough; retries/resumes do not bump it.
    pub(crate) entry_gen: u64,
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
    /// A deleted smart playlist (same `UndoKind::DeletePlaylist` and the same collections
    /// invalidation as a custom playlist; it has no cover).
    SmartPlaylist {
        data: SmartPlaylistData,
        /// Position in `CollectionsData::smart`.
        index: usize,
    },
}

impl UndoAction {
    /// The deleted playlist's cover URL, when this slot holds one.
    pub(crate) fn cover(&self) -> Option<&str> {
        match self {
            Self::Queue { .. } | Self::SmartPlaylist { .. } => None,
            Self::Playlist { cover_gc, .. } => cover_gc.as_deref(),
        }
    }
}
