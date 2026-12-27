use std::collections::HashSet;
use std::sync::Arc;

use azurose_core::PlayableTrack;

use crate::protocol::types::{QueueRef, RepeatMode, SourceDescriptor};

/// What [`PlaybackQueue::on_mpv_advanced`] found when mpv moved on into its queued file by itself.
#[derive(Debug, Clone)]
pub(crate) enum MpvAdvance {
    /// mpv entered the file it was handed: this track is now current and already playing.
    Followed(PlayableTrack),
    /// The queue was edited right at the boundary and mpv entered a file that is no longer next:
    /// the intended track is now current and has to be loaded.
    Reload(PlayableTrack),
    /// Nothing is meant to follow: stop.
    Stop,
}

/// Which section holds the current track.
///
/// Invariants: `PlayNext(i)` implies `i + 1 == play_next_pos` (the current user item is the last
/// played one) and `i < play_next.len()`; `Source(i)` implies `i == source.cursor` and
/// `i < source.order.len()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Current {
    PlayNext(usize),
    Source(usize),
}

impl Current {
    pub(crate) fn as_ref(self) -> QueueRef {
        match self {
            Self::PlayNext(i) => QueueRef::PlayNext(i as u32),
            Self::Source(i) => QueueRef::Source(i as u32),
        }
    }
}

/// The playback source: the album, playlist, artist, search or radio playback started from.
#[derive(Debug, Default, Clone)]
pub(crate) struct Source {
    pub(super) descriptor: SourceDescriptor,
    /// Play order: what plays in order, shuffled while `shuffle` is on.
    pub(super) order: Vec<Arc<PlayableTrack>>,
    /// The order from before shuffle; `Some` only while shuffling.
    pub(super) original: Option<Vec<Arc<PlayableTrack>>>,
    /// Index in `order` of the last sourced track played.
    pub(super) cursor: usize,
    /// Boundary in `order` where the user section sits: the user items play after `order[boundary-1]`
    /// and before `order[boundary]`. Kept apart from `cursor`, which follows the current source
    /// track, so Previous and Next across the section agree (`b1, u1, b2` goes both ways).
    pub(super) user_boundary: usize,
    pub(super) shuffle: bool,
}

/// The two-section play queue (O-15).
///
/// `play_next` is the user section: tracks inserted with "Play next" or "Add to queue", in the
/// order the user chose. `source` is the album/playlist/artist playback was started from. Playback
/// drains the unplayed user items first, then continues the source after the track it was on.
/// Shuffle and repeat apply to the source only; user items never repeat.
#[derive(Debug, Default, Clone)]
pub(crate) struct PlaybackQueue {
    /// User "Play next": explicit order, never shuffled, never repeated.
    pub(super) play_next: Vec<Arc<PlayableTrack>>,
    /// Items before this index in `play_next` have played.
    pub(super) play_next_pos: usize,
    pub(super) source: Source,
    /// Applies to the source only.
    pub(super) repeat: RepeatMode,
    pub(super) current: Option<Current>,
    /// Set when the current *entry* (row) changed to another row, or the current row was removed
    /// or replaced; never by a re-index of the same row (an edit elsewhere, a move, a shuffle
    /// toggle). The coordinator drains it with [`PlaybackQueue::take_entry_moved`] into its queue
    /// undo generation, so every path that moves the current entry goes through this module.
    pub(super) entry_moved: bool,
}

impl PlaybackQueue {
    /// Both sections are empty: there is nothing to play.
    pub(crate) fn is_empty(&self) -> bool {
        self.play_next.is_empty() && self.source.order.is_empty()
    }

    /// Every queued item, user section and source.
    pub(crate) fn len(&self) -> usize {
        self.play_next.len() + self.source.order.len()
    }

    pub(crate) fn current(&self) -> Option<&PlayableTrack> {
        match self.current? {
            Current::PlayNext(i) => self.play_next.get(i).map(Arc::as_ref),
            Current::Source(i) => self.source.order.get(i).map(Arc::as_ref),
        }
    }

    pub(crate) fn current_ref(&self) -> Option<QueueRef> {
        self.current.map(Current::as_ref)
    }

    pub(crate) fn track_at(&self, queue_ref: QueueRef) -> Option<&PlayableTrack> {
        match queue_ref {
            QueueRef::PlayNext(i) => self.play_next.get(i as usize).map(Arc::as_ref),
            QueueRef::Source(i) => self.source.order.get(i as usize).map(Arc::as_ref),
        }
    }

    pub(crate) fn play_next_len(&self) -> usize {
        self.play_next.len()
    }

    /// The user "Play next" section in play order (shared with the queue page query).
    pub(crate) fn play_next_tracks(&self) -> &[Arc<PlayableTrack>] {
        &self.play_next
    }

    pub(crate) fn play_next_pos(&self) -> usize {
        self.play_next_pos
    }

    pub(crate) fn source_len(&self) -> usize {
        self.source.order.len()
    }

    /// The source's play order (shared with the radio dedup and the queue page query).
    pub(crate) fn source_tracks(&self) -> &[Arc<PlayableTrack>] {
        &self.source.order
    }

    /// Where the playback source came from.
    #[cfg_attr(not(test), allow(dead_code))] // read by the queue tests
    pub(crate) fn source_descriptor(&self) -> &SourceDescriptor {
        &self.source.descriptor
    }

    /// Index in the source play order of the last sourced track played.
    pub(crate) fn source_cursor(&self) -> usize {
        self.source.cursor
    }

    /// The playback source as the snapshot/event protocol announces it.
    pub(crate) fn source_summary(&self) -> crate::protocol::snapshot::SourceSummary {
        crate::protocol::snapshot::SourceSummary {
            descriptor: self.source.descriptor.clone(),
            len: self.source.order.len() as u32,
            cursor: self.source.cursor as u32,
        }
    }

    /// First upcoming source index: where "Next from …" listing starts.
    ///
    /// While a user track plays this is the user section's boundary in the
    /// source (the source track after the last played sourced track), not
    /// `cursor + 1` — the two diverge when the playing source row itself
    /// was dragged into "Play next" (re-anchored boundary) or when
    /// `user_boundary == 0`. While a source track plays it is `cursor + 1`
    /// (the current source row is `cursor`, by invariant). With nothing
    /// playing it is 0: `following()` restarts at `Source(0)` in that
    /// state, so the pane must list from the top (WP5.4 review round 2).
    /// Clamped to the source length.
    pub(crate) fn upcoming_source_start(&self) -> usize {
        let start = match self.current {
            Some(Current::PlayNext(_)) => self.source.user_boundary,
            Some(Current::Source(_)) => self.source.cursor + 1,
            None => 0,
        };
        start.min(self.source.order.len())
    }

    pub(crate) fn shuffle(&self) -> bool {
        self.source.shuffle
    }

    pub(crate) fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    pub(crate) fn set_repeat(&mut self, repeat: RepeatMode) {
        self.repeat = repeat;
    }

    /// How many tracks play after the current one, user section included; `None` without a current.
    #[cfg_attr(not(feature = "ytm"), allow(dead_code))] // read by the autoplay-radio trigger
    pub(crate) fn pending_after_current(&self) -> Option<usize> {
        match self.current? {
            Current::PlayNext(_) => {
                Some(self.play_next.len() - self.play_next_pos + self.source_after_boundary())
            }
            Current::Source(i) => Some(
                self.play_next.len() - self.play_next_pos
                    + self.source.order.len().saturating_sub(i + 1),
            ),
        }
    }

    /// Source tracks left after the user section's insertion point.
    #[cfg_attr(not(feature = "ytm"), allow(dead_code))] // only `pending_after_current` reads it
    fn source_after_boundary(&self) -> usize {
        self.source
            .order
            .len()
            .saturating_sub(self.source.user_boundary)
    }

    /// Everything that follows the current track, ignoring `RepeatMode`.
    pub(super) fn following(&self) -> Option<Current> {
        match self.current {
            // Nothing is playing: start with the user items, then the source.
            None => {
                if self.play_next_pos < self.play_next.len() {
                    Some(Current::PlayNext(self.play_next_pos))
                } else if self.source.order.is_empty() {
                    None
                } else {
                    Some(Current::Source(0))
                }
            }
            Some(Current::PlayNext(_)) => {
                if self.play_next_pos < self.play_next.len() {
                    Some(Current::PlayNext(self.play_next_pos))
                } else {
                    self.source_after_user_section()
                }
            }
            Some(Current::Source(i)) => {
                if i + 1 == self.source.user_boundary
                    && self.play_next_pos < self.play_next.len()
                {
                    // The user section sits right behind this source track.
                    Some(Current::PlayNext(self.play_next_pos))
                } else if i + 1 < self.source.order.len() {
                    Some(Current::Source(i + 1))
                } else if self.repeat == RepeatMode::All && !self.source.order.is_empty() {
                    Some(Current::Source(0))
                } else {
                    None
                }
            }
        }
    }

    /// The first source track that follows the user section, wrapping under `RepeatMode::All`.
    pub(super) fn source_after_user_section(&self) -> Option<Current> {
        if self.source.order.is_empty() {
            return None;
        }
        if self.source.user_boundary < self.source.order.len() {
            Some(Current::Source(self.source.user_boundary))
        } else if self.repeat == RepeatMode::All {
            Some(Current::Source(0))
        } else {
            None
        }
    }

    /// What plays next automatically (EOF, gapless, crossfade): the unplayed user items first, then
    /// the source. `RepeatMode::One` loops the current track whichever section it is in.
    pub(super) fn next_auto_target(&self) -> Option<Current> {
        if self.repeat == RepeatMode::One
            && let Some(current) = self.current
            && self.current().is_some()
        {
            return Some(current);
        }
        self.following()
    }

    /// The slot of the track that plays next automatically, if any.
    pub(crate) fn next_auto(&self) -> Option<QueueRef> {
        self.next_auto_target().map(Current::as_ref)
    }

    pub(crate) fn can_go_next(&self) -> bool {
        self.following().is_some()
    }

    /// Where a manual Previous goes; `None` at the very start of the queue.
    pub(super) fn prev_target(&self) -> Option<Current> {
        match self.current? {
            Current::PlayNext(i) => {
                if i > 0 {
                    Some(Current::PlayNext(i - 1))
                } else {
                    // Back into the source at the track the user section sits after.
                    self.source.user_boundary.checked_sub(1).map(Current::Source)
                }
            }
            Current::Source(i) => {
                if self.play_next_pos > 0 && i == self.source.user_boundary {
                    // The user section sits right before this source track.
                    Some(Current::PlayNext(self.play_next_pos - 1))
                } else if i > 0 {
                    Some(Current::Source(i - 1))
                } else if self.repeat == RepeatMode::All && self.source.order.len() > 1 {
                    Some(Current::Source(self.source.order.len() - 1))
                } else {
                    None
                }
            }
        }
    }

    pub(crate) fn can_go_previous(&self) -> bool {
        self.prev_target().is_some()
    }

    /// Whether the current entry moved since the last call, and clears the flag.
    pub(crate) fn take_entry_moved(&mut self) -> bool {
        std::mem::take(&mut self.entry_moved)
    }

    /// Records that the current row was removed or replaced, whatever index it ends up at (a row
    /// that slides into the removed row's index is still another entry).
    pub(crate) fn mark_entry_moved(&mut self) {
        self.entry_moved = true;
    }

    /// Navigation: makes `target` current and records an entry move when it is another row than
    /// the current one. Within one navigation step nothing is re-indexed, so the slot comparison
    /// is the row comparison; a replay of the current row (repeat one, a one-track repeat-all
    /// wrap, a jump to the playing row) keeps the entry.
    pub(super) fn select(&mut self, target: Current) {
        if self.current != Some(target) {
            self.entry_moved = true;
        }
        self.set_current(target);
    }

    /// Makes `target` the current track, keeping the section positions consistent. Re-indexes
    /// the same row without recording an entry move; navigation uses [`PlaybackQueue::select`].
    pub(super) fn set_current(&mut self, target: Current) {
        match target {
            Current::PlayNext(i) => {
                self.current = Some(Current::PlayNext(i));
                self.play_next_pos = (i + 1).min(self.play_next.len());
            }
            Current::Source(i) => {
                self.source.cursor = i;
                self.current = Some(Current::Source(i));
            }
        }
    }

    /// Forgets the user items that already played once the current track leaves the user section
    /// for the source. They belong to the history of a source that is no longer playing: keeping
    /// them lets Previous (and the saved session) reach stale items from before the current source.
    ///
    /// The caller either has the source current already in place or sets it right after; a current
    /// user item inside the dropped prefix is cleared. The play order and the source boundary are
    /// untouched.
    pub(super) fn drop_played_user_items(&mut self) {
        if self.play_next_pos == 0 {
            return;
        }
        let played = self.play_next_pos.min(self.play_next.len());
        self.play_next.drain(..played);
        self.play_next_pos = 0;
        if matches!(self.current, Some(Current::PlayNext(_))) {
            self.current = None;
        }
    }

    /// Returns all **local** track IDs in the queue (never returns synthetic `ytm:` keys).
    pub(crate) fn all_track_ids(&self) -> HashSet<String> {
        let mut ids: HashSet<String> = self
            .play_next
            .iter()
            .chain(self.source.order.iter())
            .filter_map(|t| t.local_id().map(str::to_owned))
            .collect();
        if let Some(back) = &self.source.original {
            ids.extend(back.iter().filter_map(|t| t.local_id().map(str::to_owned)));
        }
        ids
    }

    /// Makes an existing slot current without re-anchoring the user section. Undo uses it to
    /// reconcile a restored snapshot with the track the backend still holds when the original edit
    /// advanced the current row while playback was paused.
    pub(crate) fn adopt_current(&mut self, queue_ref: QueueRef) -> bool {
        match queue_ref {
            QueueRef::PlayNext(i) if (i as usize) < self.play_next.len() => {
                self.set_current(Current::PlayNext(i as usize));
                true
            }
            QueueRef::Source(i) if (i as usize) < self.source.order.len() => {
                self.set_current(Current::Source(i as usize));
                true
            }
            _ => false,
        }
    }

    /// The section index of the current track, when it sits in that section.
    pub(super) fn current_in(&self, play_next: bool) -> Option<usize> {
        match self.current? {
            Current::PlayNext(i) if play_next => Some(i),
            Current::Source(i) if !play_next => Some(i),
            _ => None,
        }
    }

}
