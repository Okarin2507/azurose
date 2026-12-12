//! Queue navigation: jumps, next/previous, gapless reconciliation and crossfade policy.

use azurose_core::PlayableTrack;

use super::model::{Current, MpvAdvance, PlaybackQueue};
use crate::crossfade::CrossfadeMath;
use crate::protocol::types::QueueRef;

impl PlaybackQueue {
    /// Jumps to a queue item. A source jump ends the user line: the skipped user items stay
    /// reachable with Previous.
    pub(crate) fn jump_to(&mut self, queue_ref: QueueRef) -> Option<PlayableTrack> {
        let track = self.track_at(queue_ref)?.clone();
        match queue_ref {
            QueueRef::PlayNext(i) => {
                if let Some(Current::Source(j)) = self.current {
                    // The whole user section now sits behind the track that was playing.
                    self.source.user_boundary = j + 1;
                }
                self.set_current(Current::PlayNext(i as usize));
            }
            QueueRef::Source(i) => {
                // The jump ends the user line: the items it already played through are stale, the
                // ones it skipped stay right before the jumped-to track for Previous.
                self.drop_played_user_items();
                self.play_next_pos = self.play_next.len();
                self.source.user_boundary = i as usize;
                self.set_current(Current::Source(i as usize));
            }
        }
        Some(track)
    }

    /// Finds the slot of `track_key`, starting at `hint` in the hinted section and then trying the
    /// other section. Duplicate ids resolve to the copy nearest the hint, as before.
    pub(crate) fn find_track_near(&self, hint: QueueRef, track_key: &str) -> Option<QueueRef> {
        match hint {
            QueueRef::PlayNext(i) => find_in(&self.play_next, i as usize, track_key)
                .map(|i| QueueRef::PlayNext(i as u32))
                .or_else(|| {
                    find_in(&self.source.order, 0, track_key)
                        .map(|i| QueueRef::Source(i as u32))
                }),
            QueueRef::Source(i) => find_in(&self.source.order, i as usize, track_key)
                .map(|i| QueueRef::Source(i as u32))
                .or_else(|| {
                    find_in(&self.play_next, 0, track_key).map(|i| QueueRef::PlayNext(i as u32))
                }),
        }
    }

    /// Jumps to the slot `find_track_near` resolves; returns it when the track is still queued.
    /// Unlike [`PlaybackQueue::jump_to`] this keeps the unplayed user items: a crossfade into the
    /// next track is not a user jump.
    pub(crate) fn jump_to_track_near(
        &mut self,
        hint: QueueRef,
        track_key: &str,
    ) -> Option<QueueRef> {
        let found = self.find_track_near(hint, track_key)?;
        match found {
            QueueRef::PlayNext(i) => self.set_current(Current::PlayNext(i as usize)),
            QueueRef::Source(i) => self.set_current(Current::Source(i as usize)),
        }
        Some(found)
    }

    /// Whether the change from the current track to `next` fades.
    pub(crate) fn crossfade_applies(
        &self,
        next: QueueRef,
        crossfade_seconds: i32,
        is_direct: bool,
    ) -> bool {
        let Some(cur_ref) = self.current_ref() else {
            return false;
        };
        if next == cur_ref {
            return false;
        }
        let (Some(current), Some(following)) = (self.current(), self.track_at(next)) else {
            return false;
        };
        CrossfadeMath::should_crossfade(
            crossfade_seconds,
            self.repeat,
            is_direct,
            self.shuffle(),
            current,
            following,
        )
    }

    /// Moves to the next track. `from_eof` means playback ran out: `RepeatMode::One` then loops the
    /// current track whichever section it is in. A manual skip ignores it, as before.
    pub(crate) fn step_next(&mut self, from_eof: bool) -> Option<PlayableTrack> {
        if self.is_empty() {
            return None;
        }
        let target = if from_eof {
            self.next_auto_target()
        } else {
            self.following()
        };
        let target = target?;
        let wrap = matches!(target, Current::Source(0)) && self.at_shuffle_round_end();
        if wrap {
            let last = self
                .current()
                .map(|t| t.runtime_key().to_owned())
                .unwrap_or_default();
            self.deal_new_source_round(&last);
        } else {
            self.set_current(target);
        }
        self.current().cloned()
    }

    /// Moves to the previous track. At the very start of the queue the current track restarts.
    pub(crate) fn step_prev(&mut self) -> Option<PlayableTrack> {
        if self.is_empty() {
            return None;
        }
        match self.prev_target() {
            Some(target) => {
                self.set_current(target);
                self.current().cloned()
            }
            None => self.current().cloned(),
        }
    }

    /// mpv ran from the current file into the one queued behind it (`runtime_key`); `expected` is
    /// the slot that was handed to it as next. When the queue changed at the boundary (a track
    /// queued by hand just as mpv moved on), mpv's file is not the intended one: the intended next
    /// track becomes current instead and must be loaded, so the user line is not skipped.
    pub(crate) fn on_mpv_advanced(
        &mut self,
        runtime_key: &str,
        expected: Option<QueueRef>,
    ) -> MpvAdvance {
        let next = self.next_auto();
        let followed = expected.and_then(|slot| {
            let track = self.track_at(slot)?;
            if track.runtime_key() != runtime_key {
                return None;
            }
            // The intended next track is still this one, even when its slot moved.
            let still_next = next == Some(slot)
                || next
                    .and_then(|next| self.track_at(next))
                    .is_some_and(|t| t.runtime_key() == runtime_key);
            still_next.then(|| (slot, track.clone()))
        });
        if let Some((slot, track)) = followed {
            if matches!(slot, QueueRef::Source(0)) && self.at_shuffle_round_end() {
                // mpv already plays slot 0: keep it first and deal the rest of the new round.
                self.reshuffle_after_wrap();
            }
            match slot {
                QueueRef::PlayNext(i) => self.set_current(Current::PlayNext(i as usize)),
                QueueRef::Source(i) => self.set_current(Current::Source(i as usize)),
            }
            return MpvAdvance::Followed(track);
        }
        match self.next_auto_target() {
            Some(want) => {
                let wrap = matches!(want, Current::Source(0)) && self.at_shuffle_round_end();
                if wrap {
                    let last = self
                        .current()
                        .map(|t| t.runtime_key().to_owned())
                        .unwrap_or_default();
                    self.deal_new_source_round(&last);
                } else {
                    self.set_current(want);
                }
                match self.current().cloned() {
                    Some(track) => MpvAdvance::Reload(track),
                    None => MpvAdvance::Stop,
                }
            }
            None => MpvAdvance::Stop,
        }
    }
}

fn find_in(list: &[PlayableTrack], hint: usize, track_key: &str) -> Option<usize> {
    let len = list.len();
    if len == 0 {
        return None;
    }
    if hint < len && list[hint].runtime_key() == track_key {
        return Some(hint);
    }
    for dist in 1..=len {
        if let Some(left) = hint.checked_sub(dist)
            && left < len
            && list[left].runtime_key() == track_key
        {
            return Some(left);
        }
        let right = hint.saturating_add(dist);
        if right < len && list[right].runtime_key() == track_key {
            return Some(right);
        }
    }
    None
}
