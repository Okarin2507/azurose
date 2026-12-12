//! Queue navigation: track changes, next/previous, gapless reconciliation and crossfade policy.

use azurose_core::PlayableTrack;

use super::model::{MpvAdvance, PlaybackQueue};
use crate::crossfade::CrossfadeMath;
use crate::protocol::types::RepeatMode;

impl PlaybackQueue {
    /// A new current track: moving on to the next track in order uses up one hand-queued track;
    /// repeating the current track (`new_index == index`) preserves the hand-queued line; a jump
    /// anywhere else ends the line (what it skipped stays as ordinary tracks).
    pub(super) fn note_track_change(&mut self, new_index: usize) {
        if self.index == Some(new_index) {
            return;
        }
        let in_order = self.index.is_some_and(|i| i + 1 == new_index);
        self.hand = if in_order {
            self.hand.saturating_sub(1)
        } else {
            0
        };
    }

    pub(super) fn set_index(&mut self, new_index: usize) {
        self.note_track_change(new_index);
        self.index = Some(new_index);
    }

    pub(crate) fn jump_to(&mut self, idx: usize) -> Option<PlayableTrack> {
        if idx < self.tracks.len() {
            self.set_index(idx);
            self.tracks.get(idx).cloned()
        } else {
            None
        }
    }

    pub(crate) fn find_track_near(&self, hint: usize, track_key: &str) -> Option<usize> {
        let len = self.tracks.len();
        if len == 0 {
            return None;
        }
        if hint < len && self.tracks[hint].runtime_key() == track_key {
            return Some(hint);
        }
        for dist in 1..=len {
            if let Some(left) = hint.checked_sub(dist)
                && left < len
                && self.tracks[left].runtime_key() == track_key
            {
                return Some(left);
            }
            let right = hint.saturating_add(dist);
            if right < len && self.tracks[right].runtime_key() == track_key {
                return Some(right);
            }
        }
        None
    }

    pub(crate) fn jump_to_track_near(&mut self, hint: usize, track_key: &str) -> Option<usize> {
        let idx = self.find_track_near(hint, track_key)?;
        self.set_index(idx);
        Some(idx)
    }

    /// Returns the track index that should play next automatically (gapless / EOF), the current
    /// one on `RepeatMode::One`.
    pub(crate) fn auto_next_index(&self) -> Option<usize> {
        if self.tracks.is_empty() {
            return None;
        }
        let cur = self.index?;
        if self.repeat == RepeatMode::One {
            return Some(cur);
        }
        if cur + 1 < self.tracks.len() {
            Some(cur + 1)
        } else if self.repeat == RepeatMode::All {
            Some(0)
        } else {
            None
        }
    }

    /// Whether the change from the current track to `next` fades.
    pub(crate) fn crossfade_applies(
        &self,
        next: usize,
        crossfade_seconds: i32,
        is_direct: bool,
    ) -> bool {
        let Some(cur) = self.index else {
            return false;
        };
        if next == cur {
            return false;
        }
        let (Some(current), Some(following)) = (self.tracks.get(cur), self.tracks.get(next)) else {
            return false;
        };
        CrossfadeMath::should_crossfade(
            crossfade_seconds,
            self.repeat,
            is_direct,
            self.shuffle,
            current,
            following,
        )
    }

    pub(crate) fn step_next(&mut self, from_eof: bool) -> Option<PlayableTrack> {
        let len = self.tracks.len();
        if len == 0 {
            return None;
        }
        let cur = match self.index {
            Some(i) => i,
            None => {
                self.hand = 0;
                self.index = Some(0);
                return self.tracks.first().cloned();
            }
        };
        if from_eof && self.repeat == RepeatMode::One {
            self.set_index(cur);
            return self.tracks.get(cur).cloned();
        }
        if cur + 1 < len {
            self.set_index(cur + 1);
            return self.tracks.get(cur + 1).cloned();
        }
        if self.repeat == RepeatMode::All {
            self.hand = 0;
            if self.shuffle && len > 1 {
                // Every track has had its turn: deal a new round, not opening with the one just played.
                let last_key = self.tracks[cur].runtime_key().to_owned();
                let tracks = std::sync::Arc::make_mut(&mut self.tracks);
                super::shuffle::shuffle_slice(tracks.as_mut_slice());
                if tracks[0].runtime_key() == last_key
                    && let Some(other) = tracks.iter().position(|t| t.runtime_key() != last_key)
                {
                    tracks.swap(0, other);
                }
            }
            self.index = Some(0);
            return self.tracks.first().cloned();
        }
        None
    }

    /// Deals a new shuffle round after a `RepeatMode::All` wrap that already started `tracks[0]`.
    pub(crate) fn reshuffle_after_wrap(&mut self) {
        if self.shuffle && self.repeat == RepeatMode::All && self.tracks.len() > 1 {
            super::shuffle::shuffle_slice(&mut std::sync::Arc::make_mut(&mut self.tracks)[1..]);
        }
    }

    pub(crate) fn step_prev(&mut self) -> Option<PlayableTrack> {
        let len = self.tracks.len();
        if len == 0 {
            return None;
        }
        let cur = self.index.unwrap_or(0);
        let target = if cur > 0 {
            cur - 1
        } else if self.repeat == RepeatMode::All {
            len - 1
        } else {
            0
        };
        self.set_index(target);
        self.tracks.get(target).cloned()
    }

    /// mpv ran from the current file into the one queued behind it (`runtime_key`); `expected` is
    /// the slot that was handed to it as next. When the queue changed at the boundary (a track
    /// queued by hand just as mpv moved on), mpv's file is not the intended one: the intended next
    /// track becomes current instead and must be loaded, so the hand-queued line is not skipped.
    pub(crate) fn on_mpv_advanced(
        &mut self,
        runtime_key: &str,
        expected: Option<usize>,
    ) -> MpvAdvance {
        if let Some(e) = expected
            && self
                .tracks
                .get(e)
                .is_some_and(|t| t.runtime_key() == runtime_key)
        {
            self.set_index(e);
            return MpvAdvance::Followed(self.tracks[e].clone());
        }
        match self.auto_next_index() {
            Some(want) => {
                self.set_index(want);
                MpvAdvance::Reload(self.tracks[want].clone())
            }
            None => MpvAdvance::Stop,
        }
    }
}
