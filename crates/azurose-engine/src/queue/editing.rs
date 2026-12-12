//! Queue editing: removal, clearing, reordering and library refresh.

use std::collections::{HashMap, HashSet};

use azurose_core::{PlayableTrack, Track};

use super::model::{Current, PlaybackQueue};
use crate::protocol::types::{QueueRef, QueueScope};

/// What [`PlaybackQueue::move_in_queue`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MoveResult {
    Moved,
    /// Both ends are the same item.
    Unchanged,
    /// One end is in the user section and the other in the source. WP4.9 defines cross-section
    /// drag; until then the move is rejected.
    CrossSection,
    /// One end is not in the queue (any more).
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

    /// Clears one or both sections. The current track goes idle when its section is cleared.
    pub(crate) fn clear(&mut self, scope: QueueScope) {
        if matches!(scope, QueueScope::All | QueueScope::PlayNext) {
            self.play_next.clear();
            self.play_next_pos = 0;
            if matches!(self.current, Some(Current::PlayNext(_))) {
                self.current = None;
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
            }
        }
    }

    /// Reorders within one section (drag and drop in the queue sheet); cross-section moves are
    /// rejected until WP4.9.
    pub(crate) fn move_in_queue(&mut self, from: QueueRef, to: QueueRef) -> MoveResult {
        match (from, to) {
            (QueueRef::PlayNext(f), QueueRef::PlayNext(t)) => {
                self.move_in_user(f as usize, t as usize)
            }
            (QueueRef::Source(f), QueueRef::Source(t)) => {
                self.move_in_source(f as usize, t as usize)
            }
            _ => MoveResult::CrossSection,
        }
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
        let user_changed = self.play_next.iter().any(|t| !keep(t));
        let source_changed = self.source.order.iter().any(|t| !keep(t));
        let original_changed = self
            .source
            .original
            .as_ref()
            .is_some_and(|b| b.iter().any(|t| !keep(t)));
        if !user_changed && !source_changed && !original_changed {
            return (false, false);
        }

        let current_removed = self.current().is_some_and(|t| !keep(t));
        if let Some(back) = self.source.original.as_mut() {
            back.retain(&keep);
        }
        if current_removed {
            self.play_next.retain(&keep);
            self.source.order.retain(&keep);
            self.play_next_pos = 0;
            self.source.cursor = 0;
            self.source.user_boundary = 0;
            self.current = None;
            return (true, true);
        }

        let user_current = self.current_in(true);
        let removed_before = match user_current {
            Some(c) => self.play_next[..c].iter().filter(|t| !keep(t)).count(),
            None => self.play_next[..self.play_next_pos.min(self.play_next.len())]
                .iter()
                .filter(|t| !keep(t))
                .count(),
        };
        self.play_next.retain(&keep);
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
            Some(c) => self.source.order[..c].iter().filter(|t| !keep(t)).count(),
            None => self.source.order[..self.source.cursor.min(self.source.order.len())]
                .iter()
                .filter(|t| !keep(t))
                .count(),
        };
        let removed_before_boundary = self.source.order[..self
            .source
            .user_boundary
            .min(self.source.order.len())]
            .iter()
            .filter(|t| !keep(t))
            .count();
        self.source.order.retain(&keep);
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
        let fresh = |item: &mut PlayableTrack| {
            if let PlayableTrack::Local(t) = item
                && let Some(&f) = track_map.get(t.id.as_str())
            {
                *t = f.clone();
            }
        };
        self.play_next.iter_mut().for_each(fresh);
        self.source.order.iter_mut().for_each(fresh);
        if let Some(back) = self.source.original.as_mut() {
            back.iter_mut().for_each(fresh);
        }
    }
}

/// The queue from before shuffle keeps no more copies of a removed track than the play order still
/// has, so a duplicate id elsewhere is never dropped by mistake.
fn prune_original(
    original: &mut Option<Vec<PlayableTrack>>,
    removed: &PlayableTrack,
    order: &[PlayableTrack],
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
