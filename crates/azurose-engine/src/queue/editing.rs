//! Queue editing: removal, clearing, reordering and library refresh.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use azurose_core::{PlayableTrack, Track};

use super::model::{Current, PlaybackQueue};
use crate::protocol::types::{QueueRef, QueueScope};

/// What [`PlaybackQueue::move_in_queue`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MoveResult {
    Moved,
    /// Both ends are the same item.
    Unchanged,
    /// One end is not in the queue (any more), or a cross-section destination is past the end of
    /// the target section.
    OutOfRange,
}

impl PlaybackQueue {
    /// Removes one item. Removing the current track makes the next one current. Returns `false`
    /// when the slot is already gone.
    pub(crate) fn remove(&mut self, queue_ref: QueueRef) -> bool {
        match queue_ref {
            QueueRef::PlayNext(i) => self.remove_user(i as usize),
            QueueRef::Source(i) => self.remove_source(i as usize),
        }
    }

    fn remove_user(&mut self, i: usize) -> bool {
        if i >= self.play_next.len() {
            return false;
        }
        let was_current = self.current == Some(Current::PlayNext(i));
        if i < self.play_next_pos {
            self.play_next_pos -= 1;
        }
        self.play_next.remove(i);
        if let Some(Current::PlayNext(c)) = self.current
            && !was_current
            && c > i
        {
            self.current = Some(Current::PlayNext(c - 1));
        }
        if was_current {
            self.mark_entry_moved();
            self.advance_after_user_removal();
        }
        true
    }

    /// The current user item was removed: play the next unplayed one, else return to the source.
    fn advance_after_user_removal(&mut self) {
        if self.play_next_pos < self.play_next.len() {
            let next = self.play_next_pos;
            self.set_current(Current::PlayNext(next));
        } else if self.source.user_boundary < self.source.order.len() {
            let next = self.source.user_boundary;
            self.set_current(Current::Source(next));
        } else {
            self.current = None;
        }
    }

    fn remove_source(&mut self, i: usize) -> bool {
        if i >= self.source.order.len() {
            return false;
        }
        let was_current = self.current == Some(Current::Source(i));
        let removed = self.source.order.remove(i);
        prune_original(&mut self.source.original, &removed, &self.source.order);
        if i < self.source.user_boundary {
            self.source.user_boundary -= 1;
        }
        if was_current {
            self.mark_entry_moved();
            if self.play_next_pos < self.play_next.len() {
                let next = self.play_next_pos;
                self.set_current(Current::PlayNext(next));
            } else if i < self.source.order.len() {
                self.set_current(Current::Source(i));
            } else {
                self.current = None;
                self.source.cursor = self
                    .source
                    .cursor
                    .min(self.source.order.len().saturating_sub(1));
            }
            return true;
        }
        if i < self.source.cursor {
            self.source.cursor -= 1;
            if matches!(self.current, Some(Current::Source(_))) {
                self.current = Some(Current::Source(self.source.cursor));
            }
        }
        true
    }

    /// Clears the given scope. The current track goes idle when its section is cleared; the
    /// `Upcoming` scope never clears the current track, only what would play after it.
    pub(crate) fn clear(&mut self, scope: QueueScope) {
        if scope == QueueScope::Upcoming {
            self.clear_upcoming();
            return;
        }
        if matches!(scope, QueueScope::All | QueueScope::PlayNext) {
            self.play_next.clear();
            self.play_next_pos = 0;
            if matches!(self.current, Some(Current::PlayNext(_))) {
                self.current = None;
                self.mark_entry_moved();
            }
        }
        if matches!(scope, QueueScope::All | QueueScope::Source) {
            self.source.order.clear();
            self.source.original = None;
            self.source.cursor = 0;
            self.source.user_boundary = 0;
            self.source.descriptor = Default::default();
            if matches!(self.current, Some(Current::Source(_))) {
                self.current = None;
                self.mark_entry_moved();
            }
        }
    }

    /// Clears everything that would play after the current track, in both sections, and leaves
    /// the current track (and the played history reachable with Previous) in place.
    ///
    /// With nothing playing everything is upcoming, so the result equals `All`.
    fn clear_upcoming(&mut self) {
        let Some(current) = self.current else {
            self.clear(QueueScope::All);
            return;
        };
        match current {
            Current::PlayNext(i) => {
                // Keep the user items up to and including the current one; every later user item
                // and every source track behind the user section is upcoming.
                let keep_user = (i + 1).min(self.play_next.len());
                self.play_next.truncate(keep_user);
                self.play_next_pos = keep_user;
                let keep_source = self
                    .source
                    .user_boundary
                    .min(self.source.cursor.saturating_add(1))
                    .min(self.source.order.len());
                self.truncate_source_tail(keep_source);
                self.source.user_boundary = keep_source;
                self.source.cursor = self
                    .source
                    .cursor
                    .min(self.source.order.len().saturating_sub(1));
            }
            Current::Source(i) => {
                // Keep the played user items and the source up to the current track. The user
                // section stays where it is when it already played; otherwise it is empty.
                let keep_user = self.play_next_pos.min(self.play_next.len());
                self.play_next.truncate(keep_user);
                self.play_next_pos = keep_user;
                let keep_source = (i + 1).min(self.source.order.len());
                self.truncate_source_tail(keep_source);
                self.source.user_boundary = self
                    .source
                    .user_boundary
                    .min(keep_source);
                self.source.cursor = i.min(self.source.order.len().saturating_sub(1));
            }
        }
    }

    /// Drops everything after `keep` in the source play order, keeping the pre-shuffle order in
    /// step so turning shuffle off does not bring a cleared track back.
    fn truncate_source_tail(&mut self, keep: usize) {
        while self.source.order.len() > keep {
            let Some(removed) = self.source.order.pop() else {
                break;
            };
            prune_original(&mut self.source.original, &removed, &self.source.order);
        }
    }

    /// Reorders inside one section or moves an item across the two sections (queue drag and
    /// drop). Cross-section semantics:
    ///
    /// * A source item moved into "Play next" becomes a user item at the drop position. Dropping
    ///   it into the played region of the user section makes it played, like an in-section move.
    /// * A "Play next" item moved into the source is inserted into the source context at the drop
    ///   position. Dropping it before the source gap makes it history; dropping it after the gap
    ///   makes it part of what the source plays next.
    ///
    /// The destination index of a cross-section move may equal the target section's length
    /// (drop at the end, e.g. on empty space); in-section moves keep naming an existing row.
    pub(crate) fn move_in_queue(&mut self, from: QueueRef, to: QueueRef) -> MoveResult {
        match (from, to) {
            (QueueRef::PlayNext(f), QueueRef::PlayNext(t)) => {
                self.move_in_user(f as usize, t as usize)
            }
            (QueueRef::Source(f), QueueRef::Source(t)) => {
                self.move_in_source(f as usize, t as usize)
            }
            (QueueRef::Source(f), QueueRef::PlayNext(t)) => {
                self.move_source_to_user(f as usize, t as usize)
            }
            (QueueRef::PlayNext(f), QueueRef::Source(t)) => {
                self.move_user_to_source(f as usize, t as usize)
            }
        }
    }
    /// A source item dropped into "Play next": it becomes a user item, and the user section
    /// re-anchors behind the source track that is playing (like "Play next"/"Add to queue").
    fn move_source_to_user(&mut self, from: usize, to: usize) -> MoveResult {
        if from >= self.source.order.len() || to > self.play_next.len() {
            return MoveResult::OutOfRange;
        }
        let was_current = self.current == Some(Current::Source(from));
        let removed = self.source.order.remove(from);
        prune_original(&mut self.source.original, &removed, &self.source.order);
        if from < self.source.user_boundary {
            self.source.user_boundary -= 1;
        }
        if from < self.source.cursor {
            self.source.cursor -= 1;
        }
        if let Some(Current::Source(c)) = self.current
            && !was_current
            && c > from
        {
            self.current = Some(Current::Source(c - 1));
        }
        self.source.cursor = self
            .source
            .cursor
            .min(self.source.order.len().saturating_sub(1));
        if to < self.play_next_pos {
            self.play_next_pos += 1;
        }
        if let Some(Current::PlayNext(c)) = self.current
            && to <= c
        {
            self.current = Some(Current::PlayNext(c + 1));
        }
        self.play_next.insert(to, removed);
        if was_current {
            // The moved track keeps playing; it is a user item now and is the played boundary.
            // The user section re-anchors where the row was: what followed it plays after the
            // section, and the source history ends with the track before it.
            self.source.user_boundary = from;
            self.source.cursor = from
                .saturating_sub(1)
                .min(self.source.order.len().saturating_sub(1));
            self.set_current(Current::PlayNext(to));
        } else if matches!(self.current, Some(Current::Source(_))) {
            // New user items play right behind the source track that is playing.
            if let Some(Current::Source(c)) = self.current {
                self.source.user_boundary = c + 1;
            }
        }
        MoveResult::Moved
    }

    /// A "Play next" item dropped into the source: it joins the source context at the drop
    /// position. The user section's insertion gap moves with an insert at or before it.
    fn move_user_to_source(&mut self, from: usize, to: usize) -> MoveResult {
        if from >= self.play_next.len() || to > self.source.order.len() {
            return MoveResult::OutOfRange;
        }
        let was_current = self.current == Some(Current::PlayNext(from));
        let removed = self.play_next.remove(from);
        if from < self.play_next_pos {
            self.play_next_pos -= 1;
        }
        if let Some(Current::PlayNext(c)) = self.current
            && !was_current
            && c > from
        {
            self.current = Some(Current::PlayNext(c - 1));
        }
        if to < self.source.user_boundary {
            self.source.user_boundary += 1;
        }
        if to <= self.source.cursor {
            self.source.cursor += 1;
            if matches!(self.current, Some(Current::Source(_))) {
                self.current = Some(Current::Source(self.source.cursor));
            }
        }
        self.source.order.insert(to, removed.clone());
        self.source.cursor = self
            .source
            .cursor
            .min(self.source.order.len().saturating_sub(1));
        if let Some(back) = self.source.original.as_mut() {
            // The item has no canonical slot in the pre-shuffle order; keeping it at the end is
            // enough to survive a shuffle toggle without losing it.
            back.push(removed);
        }
        if was_current {
            // The user item is now the current source track; the remaining user items play next.
            self.set_current(Current::Source(to));
            self.source.user_boundary = to + 1;
        }
        MoveResult::Moved
    }

    /// The current item follows the dragged track; the played/unplayed boundary follows the item
    /// it was drawn on. Dragging an unplayed item into the played region skips it, and the other
    /// way round brings it back (same rule as the old hand line).
    fn move_in_user(&mut self, from: usize, to: usize) -> MoveResult {
        let len = self.play_next.len();
        if from >= len || to >= len {
            return MoveResult::OutOfRange;
        }
        if from == to {
            return MoveResult::Unchanged;
        }
        let current = self.current_in(true);
        let boundary = self.play_next_pos;
        let item = self.play_next.remove(from);
        self.play_next.insert(to, item);
        match current {
            Some(c) => {
                // A user item is playing: it stays current and is the boundary, so the boundary
                // follows its (re-computed) index. Moving it, or dragging another item across it,
                // is a boundary move; a move on one side of it keeps that side's items as they are.
                let c_removed = if from < c { c - 1 } else { c };
                let new_current = if from == c {
                    to
                } else if to <= c_removed {
                    c_removed + 1
                } else {
                    c_removed
                };
                self.set_current(Current::PlayNext(new_current));
            }
            None => {
                // No user item is playing: the boundary is a count. A move entirely inside the
                // played region (`to < boundary`, the drag destination is the item's final index)
                // or entirely inside the unplayed one keeps it; only a move across it changes the
                // dragged item's status by one.
                let was_played = from < boundary;
                let is_played = to < boundary;
                self.play_next_pos = match (was_played, is_played) {
                    (true, false) => boundary.saturating_sub(1),
                    (false, true) => (boundary + 1).min(self.play_next.len()),
                    _ => boundary.min(self.play_next.len()),
                };
            }
        }
        MoveResult::Moved
    }

    /// The source cursor (and the current index, when the source is playing) follows the track it
    /// points at. The order from before shuffle is left alone: a move reorders what plays now, so
    /// turning shuffle off restores the album order.
    fn move_in_source(&mut self, from: usize, to: usize) -> MoveResult {
        let len = self.source.order.len();
        if from >= len || to >= len {
            return MoveResult::OutOfRange;
        }
        if from == to {
            return MoveResult::Unchanged;
        }
        let cursor = self.source.cursor;
        let boundary = self.source.user_boundary;
        let new_boundary = if boundary > 0 && from == boundary - 1 {
            // The user section is anchored right behind this track: it moves with it.
            to + 1
        } else if from < boundary {
            let moved = boundary - 1;
            if to < moved { moved + 1 } else { moved }
        } else if to < boundary {
            boundary + 1
        } else {
            boundary
        };
        let new_cursor = if from == cursor {
            to
        } else {
            let cursor_removed = if from < cursor { cursor - 1 } else { cursor };
            if to <= cursor_removed {
                cursor_removed + 1
            } else {
                cursor_removed
            }
        };
        let item = self.source.order.remove(from);
        self.source.order.insert(to, item);
        self.source.cursor = new_cursor;
        self.source.user_boundary = new_boundary;
        if matches!(self.current, Some(Current::Source(_))) {
            self.current = Some(Current::Source(new_cursor));
        }
        MoveResult::Moved
    }

    /// Drops all tracks whose `runtime_key` is in `ids`, keeping the section positions consistent
    /// when the current track survives, or clearing playback state (`current_was_removed = true`).
    /// Returns `(queue_changed, current_was_removed)`.
    pub(crate) fn remove_tracks_by_id(&mut self, ids: &HashSet<String>) -> (bool, bool) {
        if ids.is_empty() {
            return (false, false);
        }
        self.retain_tracks(|t| !ids.contains(t.runtime_key()))
    }

    /// Drops all YouTube Music tracks from the queue (used when `ytm_enabled` is turned off).
    /// Returns `(queue_changed, current_was_removed)`.
    pub(crate) fn remove_ytm_tracks(&mut self) -> (bool, bool) {
        self.retain_tracks(PlayableTrack::is_local)
    }

    fn retain_tracks(&mut self, keep: impl Fn(&PlayableTrack) -> bool) -> (bool, bool) {
        let user_changed = self.play_next.iter().any(|t| !keep(t.as_ref()));
        let source_changed = self.source.order.iter().any(|t| !keep(t.as_ref()));
        let original_changed = self
            .source
            .original
            .as_ref()
            .is_some_and(|b| b.iter().any(|t| !keep(t.as_ref())));
        if !user_changed && !source_changed && !original_changed {
            return (false, false);
        }

        let current_removed = self.current().is_some_and(|t| !keep(t));
        if let Some(back) = self.source.original.as_mut() {
            back.retain(|t| keep(t.as_ref()));
        }
        if current_removed {
            self.play_next.retain(|t| keep(t.as_ref()));
            self.source.order.retain(|t| keep(t.as_ref()));
            self.play_next_pos = 0;
            self.source.cursor = 0;
            self.source.user_boundary = 0;
            self.current = None;
            self.mark_entry_moved();
            return (true, true);
        }

        let user_current = self.current_in(true);
        let removed_before = match user_current {
            Some(c) => self.play_next[..c].iter().filter(|t| !keep(t.as_ref())).count(),
            None => self.play_next[..self.play_next_pos.min(self.play_next.len())]
                .iter()
                .filter(|t| !keep(t.as_ref()))
                .count(),
        };
        self.play_next.retain(|t| keep(t.as_ref()));
        match user_current {
            Some(c) => {
                let nc = c - removed_before;
                self.set_current(Current::PlayNext(nc));
            }
            None => {
                self.play_next_pos = self
                    .play_next_pos
                    .saturating_sub(removed_before)
                    .min(self.play_next.len());
            }
        }

        let source_current = self.current_in(false);
        let removed_before = match source_current {
            Some(c) => self.source.order[..c]
                .iter()
                .filter(|t| !keep(t.as_ref()))
                .count(),
            None => self.source.order[..self.source.cursor.min(self.source.order.len())]
                .iter()
                .filter(|t| !keep(t.as_ref()))
                .count(),
        };
        let removed_before_boundary = self.source.order[..self
            .source
            .user_boundary
            .min(self.source.order.len())]
            .iter()
            .filter(|t| !keep(t.as_ref()))
            .count();
        self.source.order.retain(|t| keep(t.as_ref()));
        self.source.user_boundary = self
            .source
            .user_boundary
            .saturating_sub(removed_before_boundary)
            .min(self.source.order.len());
        self.source.cursor = self
            .source
            .cursor
            .saturating_sub(removed_before)
            .min(self.source.order.len().saturating_sub(1));
        if source_current.is_some() {
            self.current = Some(Current::Source(self.source.cursor));
        }
        (true, false)
    }

    pub(crate) fn refresh_from_library(&mut self, track_map: &HashMap<&str, &Track>) {
        // Cache refreshed `Arc`s per track id so duplicates shared across `play_next`,
        // `source.order`, and `source.original` clone the `Track` only once, and existing
        // `UndoSlot` snapshots holding old `Arc`s are never mutated.
        let mut cache: HashMap<&str, Arc<PlayableTrack>> = HashMap::new();
        let mut fresh = |item: &mut Arc<PlayableTrack>| {
            if let PlayableTrack::Local(t) = item.as_ref()
                && let Some(&f) = track_map.get(t.id.as_str())
            {
                let arc = cache
                    .entry(f.id.as_str())
                    .or_insert_with(|| Arc::new(PlayableTrack::Local(f.clone())));
                *item = Arc::clone(arc);
            }
        };
        self.play_next.iter_mut().for_each(&mut fresh);
        self.source.order.iter_mut().for_each(&mut fresh);
        if let Some(back) = self.source.original.as_mut() {
            back.iter_mut().for_each(&mut fresh);
        }
    }
}

/// The queue from before shuffle keeps no more copies of a removed track than the play order still
/// has, so a duplicate id elsewhere is never dropped by mistake.
fn prune_original(
    original: &mut Option<Vec<Arc<PlayableTrack>>>,
    removed: &PlayableTrack,
    order: &[Arc<PlayableTrack>],
) {
    let Some(back) = original.as_mut() else {
        return;
    };
    let key = removed.runtime_key();
    let left = order.iter().filter(|t| t.runtime_key() == key).count();
    while back.iter().filter(|t| t.runtime_key() == key).count() > left {
        match back.iter().rposition(|t| t.runtime_key() == key) {
            Some(at) => {
                back.remove(at);
            }
            None => break,
        }
    }
}
