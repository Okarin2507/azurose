//! The source section: starting a new source, shuffle, radio append and shuffle rounds.
//!
//! Shuffle and repeat are scoped to the source (the album, playlist, artist or radio stream
//! playback was started from). Starting a new source keeps the user "Play next" items.

use std::sync::Arc;

use azurose_core::PlayableTrack;

use super::model::{Current, PlaybackQueue};
use super::shuffle::shuffle_slice;
use crate::protocol::types::{RepeatMode, SourceDescriptor, SourceKind};

impl PlaybackQueue {
    /// Starts a new source (`PlaySource`). The unplayed user items stay: the start track plays
    /// immediately, then the user items, then the rest of the source.
    pub(crate) fn set_source(
        &mut self,
        descriptor: SourceDescriptor,
        tracks: Vec<PlayableTrack>,
        start_index: Option<usize>,
        shuffle: Option<bool>,
    ) {
        if let Some(enabled) = shuffle {
            self.source.shuffle = enabled;
        }
        let current_before = self.current;
        self.source.descriptor = descriptor;
        self.source.original = None;
        self.source.cursor = 0;
        if tracks.is_empty() {
            self.source.order.clear();
            self.source.user_boundary = 0;
            if !matches!(self.current, Some(Current::PlayNext(_))) {
                // Nothing sourced is left to play: continue with the user section, else idle.
                self.current = None;
                if self.play_next_pos < self.play_next.len() {
                    let next = self.play_next_pos;
                    self.set_current(Current::PlayNext(next));
                }
            }
            if self.current != current_before {
                self.mark_entry_moved();
            }
            return;
        }
        let tracks: Vec<Arc<PlayableTrack>> = tracks.into_iter().map(Arc::new).collect();
        if self.source.shuffle {
            self.source.original = Some(tracks.clone());
            let mut order = tracks;
            match start_index {
                Some(idx) if idx < order.len() => {
                    let anchor = order.remove(idx);
                    shuffle_slice(&mut order);
                    order.insert(0, anchor);
                }
                _ => shuffle_slice(&mut order),
            }
            self.source.order = order;
            self.source.cursor = 0;
        } else {
            let idx = start_index.unwrap_or(0).min(tracks.len() - 1);
            self.source.order = tracks;
            self.source.cursor = idx;
        }
        self.source.user_boundary = (self.source.cursor + 1).min(self.source.order.len());
        // A new source's start row is a new entry even when its slot equals the old one.
        self.mark_entry_moved();
        self.set_current(Current::Source(self.source.cursor));
        // A new source starts fresh: the user items the old one played through are stale history.
        self.drop_played_user_items();
    }

    /// Turns shuffle on or off. Shuffle applies to the source only; the user section is untouched.
    pub(crate) fn set_shuffle(&mut self, enabled: bool) {
        if self.source.shuffle == enabled {
            return;
        }
        self.source.shuffle = enabled;
        if self.source.order.is_empty() {
            self.source.original = None;
            return;
        }
        if enabled {
            self.source.original = Some(self.source.order.clone());
            self.build_order();
        } else {
            self.restore_unshuffled();
        }
    }

    /// Puts the current source track first and shuffles the rest. While a user item is current the
    /// anchor is the title the source was on (its cursor), so it resumes right after the user items.
    fn build_order(&mut self) {
        let len = self.source.order.len();
        if len == 0 {
            return;
        }
        if self.nothing_sourced_played() {
            // No source track played before the user section: every one of them is still ahead,
            // so none may be anchored in front of the gap.
            shuffle_slice(&mut self.source.order);
            self.source.cursor = 0;
            return;
        }
        let anchor = self.source.cursor.min(len - 1);
        let track = self.source.order.remove(anchor);
        shuffle_slice(&mut self.source.order);
        self.source.order.insert(0, track);
        self.source.cursor = 0;
        // The user section stays right behind the track it was anchored on, now in slot 0.
        self.source.user_boundary = 1;
        if matches!(self.current, Some(Current::Source(_))) {
            self.current = Some(Current::Source(0));
        }
    }

    /// Restores the source from before shuffle, at the track now playing (else at the cursor).
    fn restore_unshuffled(&mut self) {
        let Some(back) = self.source.original.take() else {
            return;
        };
        if self.nothing_sourced_played() {
            // Nothing of the source has played yet: it resumes from its first track.
            self.source.order = back;
            self.source.cursor = 0;
            return;
        }
        let anchor_idx = match self.current {
            Some(Current::Source(i)) => i,
            _ => self.source.cursor,
        };
        let Some(anchor) = self.source.order.get(anchor_idx).cloned() else {
            self.source.order = back;
            self.source.cursor = 0;
            return;
        };
        let source_current = matches!(self.current, Some(Current::Source(_)));
        match back
            .iter()
            .position(|t| t.runtime_key() == anchor.runtime_key())
        {
            Some(idx) => {
                self.source.order = back;
                self.source.cursor = idx;
                self.source.user_boundary = idx + 1;
                if source_current {
                    self.current = Some(Current::Source(idx));
                }
            }
            None => {
                let mut list = Vec::with_capacity(back.len() + 1);
                list.push(anchor);
                list.extend(back);
                self.source.order = list;
                self.source.cursor = 0;
                self.source.user_boundary = 1;
                if source_current {
                    self.current = Some(Current::Source(0));
                }
            }
        }
    }

    /// A user item plays and no source track played before the user section: the whole source is
    /// still ahead (the playing first row was dragged into "Play next").
    fn nothing_sourced_played(&self) -> bool {
        self.source.user_boundary == 0 && matches!(self.current, Some(Current::PlayNext(_)))
    }

    /// The source is on the last slot of a shuffled `RepeatMode::All` round: the wrap deals a new
    /// round instead of handing mpv slot 0.
    pub(crate) fn at_shuffle_round_end(&self) -> bool {
        self.source.shuffle
            && self.repeat == RepeatMode::All
            && self.source.order.len() > 1
            && matches!(self.current, Some(Current::Source(i)) if i + 1 == self.source.order.len())
    }

    /// Deals a new shuffle round after a `RepeatMode::All` wrap that already entered slot 0.
    pub(crate) fn reshuffle_after_wrap(&mut self) {
        if self.source.shuffle && self.repeat == RepeatMode::All && self.source.order.len() > 1 {
            shuffle_slice(&mut self.source.order[1..]);
            self.source.cursor = 0;
            self.source.user_boundary = 1;
        }
    }

    /// Deals a new shuffled round that starts at slot 0 and does not open with the track just heard.
    pub(super) fn deal_new_source_round(&mut self, last_key: &str) {
        if self.source.order.len() < 2 {
            self.source.cursor = 0;
            self.source.user_boundary = self.source.order.len();
            self.select(Current::Source(0));
            return;
        }
        shuffle_slice(&mut self.source.order);
        if self.source.order[0].runtime_key() == last_key
            && let Some(other) = self
                .source
                .order
                .iter()
                .position(|t| t.runtime_key() != last_key)
        {
            self.source.order.swap(0, other);
        }
        self.source.cursor = 0;
        self.source.user_boundary = 1;
        self.select(Current::Source(0));
    }

    /// Appends automatically found tracks (YouTube Music radio) after everything in the source.
    /// Returns `true` when this started playback in an idle player.
    #[cfg_attr(not(feature = "ytm"), allow(dead_code))] // YouTube Music radio only
    pub(crate) fn append_auto(&mut self, list: Vec<PlayableTrack>) -> bool {
        if list.is_empty() {
            return false;
        }
        if self.current.is_none() && self.source.order.is_empty() {
            self.set_source(
                SourceDescriptor {
                    kind: SourceKind::Radio,
                    ..SourceDescriptor::default()
                },
                list,
                Some(0),
                Some(false),
            );
            return true;
        }
        let arcs: Vec<Arc<PlayableTrack>> = list.into_iter().map(Arc::new).collect();
        if let Some(back) = self.source.original.as_mut() {
            back.extend(arcs.iter().cloned());
        }
        self.source.order.extend(arcs);
        false
    }
}
