//! Queue editing: replacing the queue, the hand-queued line, removal and library refresh.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use azurose_core::{PlayableTrack, Track};

use super::model::PlaybackQueue;
use super::shuffle::shuffle_slice;

impl PlaybackQueue {
    /// Sets the active queue from an album or playlist. When shuffle is enabled:
    /// - `Some(idx)` keeps that track first and shuffles the remaining tracks in `tracks`.
    /// - `None` shuffles all tracks in `tracks` and starts from a random track at index `0`.
    pub(crate) fn set_queue(&mut self, tracks: Vec<PlayableTrack>, start_index: Option<usize>) {
        self.set_queue_with_shuffle(tracks, start_index, None);
    }

    /// Like [`PlaybackQueue::set_queue`], optionally forcing shuffle on or off for the new queue.
    pub(crate) fn set_queue_with_shuffle(
        &mut self,
        tracks: Vec<PlayableTrack>,
        start_index: Option<usize>,
        shuffle: Option<bool>,
    ) {
        if let Some(enabled) = shuffle {
            self.shuffle = enabled;
        }
        if tracks.is_empty() {
            self.clear();
            return;
        }
        self.hand = 0;
        if self.shuffle {
            self.unshuffled = Some(tracks.clone());
            self.tracks = Arc::new(tracks);
            self.index = start_index.map(|i| i.min(self.tracks.len() - 1));
            self.build_order();
            self.index = Some(0);
        } else {
            let idx = start_index.unwrap_or(0).min(tracks.len() - 1);
            self.tracks = Arc::new(tracks);
            self.index = Some(idx);
            self.unshuffled = None;
        }
    }

    pub(crate) fn set_shuffle(&mut self, enabled: bool) {
        if self.shuffle == enabled {
            return;
        }
        self.shuffle = enabled;
        self.hand = 0; // the queue is rebuilt around the current track
        if enabled {
            if self.tracks.is_empty() {
                return;
            }
            self.unshuffled = Some(self.tracks.to_vec());
            self.build_order();
        } else {
            self.restore_unshuffled();
        }
    }

    /// Builds a fresh round within the current queue: the current track stays first when known,
    /// and every other track in the queue follows in random order.
    fn build_order(&mut self) {
        match self.index {
            Some(cur) if cur < self.tracks.len() => {
                let tracks = Arc::make_mut(&mut self.tracks);
                let current = tracks.remove(cur);
                shuffle_slice(tracks.as_mut_slice());
                tracks.insert(0, current);
                self.index = Some(0);
            }
            _ => shuffle_slice(Arc::make_mut(&mut self.tracks).as_mut_slice()),
        }
    }

    /// Restores the queue from before shuffle, at the track now playing.
    fn restore_unshuffled(&mut self) {
        let Some(back) = self.unshuffled.take() else {
            return;
        };
        let Some(current) = self.current().cloned() else {
            self.tracks = Arc::new(back);
            self.index = None;
            return;
        };
        if let Some(idx) = back
            .iter()
            .position(|t| t.runtime_key() == current.runtime_key())
        {
            self.tracks = Arc::new(back);
            self.index = Some(idx);
        } else {
            let mut list = Vec::with_capacity(back.len() + 1);
            list.push(current);
            list.extend(back);
            self.tracks = Arc::new(list);
            self.index = Some(0);
        }
    }

    /// Play next: right after the current track, ahead of the tracks queued before. Returns `true`
    /// when nothing was queued and this started a new queue (the caller starts playback).
    pub(crate) fn play_next(&mut self, tracks: Vec<PlayableTrack>) -> bool {
        self.enqueue_by_hand(tracks, true)
    }

    /// Add to queue: after the current track and the tracks queued by hand before it, without
    /// interrupting playback. Returns `true` when this started a new queue.
    pub(crate) fn enqueue(&mut self, tracks: Vec<PlayableTrack>) -> bool {
        self.enqueue_by_hand(tracks, false)
    }

    /// Appends auto-generated tracks (e.g. Radio / Autoplay) strictly at the end of the queue
    /// without marking them as hand-queued or splicing before existing upcoming tracks.
    #[allow(dead_code)] // TODO(step2b/3)
    pub(crate) fn append_auto(&mut self, list: Vec<PlayableTrack>) -> bool {
        if list.is_empty() {
            return false;
        }
        if self.index.filter(|&i| i < self.tracks.len()).is_none() {
            self.set_queue(list, Some(0));
            return true;
        }
        if let Some(back) = self.unshuffled.as_mut() {
            back.extend(list.iter().cloned());
        }
        Arc::make_mut(&mut self.tracks).extend(list);
        false
    }

    fn enqueue_by_hand(&mut self, list: Vec<PlayableTrack>, at_front: bool) -> bool {
        if list.is_empty() {
            return false;
        }
        let Some(cur) = self.index.filter(|&i| i < self.tracks.len()) else {
            // Nothing queued: start playing.
            self.set_queue(list, Some(0));
            return true;
        };
        let upcoming = self.tracks.len() - cur - 1;
        let offset = if at_front { 0 } else { self.hand.min(upcoming) };
        self.keep_unshuffled_insert(&list, offset);
        let n = list.len();
        let at = cur + 1 + offset;
        Arc::make_mut(&mut self.tracks).splice(at..at, list);
        self.hand = self.hand.min(upcoming) + n;
        false
    }

    /// Tracks queued by hand go to the same place in the queue from before: after the current track
    /// (and the line).
    fn keep_unshuffled_insert(&mut self, list: &[PlayableTrack], offset: usize) {
        let Some(current_key) = self.current().map(|t| t.runtime_key().to_owned()) else {
            return;
        };
        let Some(back) = self.unshuffled.as_mut() else {
            return;
        };
        let pos = match back.iter().position(|t| t.runtime_key() == current_key) {
            Some(at) => (at + 1 + offset).min(back.len()),
            None => back.len(),
        };
        back.splice(pos..pos, list.iter().cloned());
    }

    pub(crate) fn remove_at(&mut self, idx: usize) -> bool {
        if idx >= self.tracks.len() {
            return false;
        }
        if let Some(cur) = self.index {
            if idx == cur {
                // The track after it becomes current: one hand-queued track used up.
                self.hand = self.hand.saturating_sub(1);
            } else if idx > cur && idx - cur - 1 < self.hand {
                self.hand -= 1;
            }
        }
        let removed = Arc::make_mut(&mut self.tracks).remove(idx);
        let removed_key = removed.runtime_key();
        if let Some(back) = self.unshuffled.as_mut() {
            // The queue from before keeps no more copies of this track than the play order still
            // has, so a duplicate id elsewhere is never dropped by mistake.
            let left = self
                .tracks
                .iter()
                .filter(|t| t.runtime_key() == removed_key)
                .count();
            while back
                .iter()
                .filter(|t| t.runtime_key() == removed_key)
                .count()
                > left
            {
                match back.iter().rposition(|t| t.runtime_key() == removed_key) {
                    Some(at) => {
                        back.remove(at);
                    }
                    None => break,
                }
            }
        }
        self.index = match self.index {
            None => None,
            Some(_) if self.tracks.is_empty() => None,
            Some(cur) if idx < cur => Some(cur - 1),
            Some(cur) if idx == cur => (cur < self.tracks.len()).then_some(cur),
            Some(cur) => Some(cur),
        };
        true
    }

    pub(crate) fn clear(&mut self) {
        self.unshuffled = None;
        self.tracks = Arc::default();
        self.index = None;
        self.hand = 0;
    }

    /// Drops all tracks whose `runtime_key` is in `ids`, keeping `index` and `hand` consistent
    /// when the current track survives, or clearing playback state (`current_was_removed = true`).
    /// Returns `(queue_changed, current_was_removed)`.
    #[allow(dead_code)] // TODO(step2b/3)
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
        let had_drop_in_tracks = self.tracks.iter().any(|t| !keep(t));
        let had_drop_in_back = self
            .unshuffled
            .as_ref()
            .is_some_and(|b| b.iter().any(|t| !keep(t)));
        if !had_drop_in_tracks && !had_drop_in_back {
            return (false, false);
        }

        let cur_idx = self.index.filter(|&i| i < self.tracks.len());
        let current_removed = cur_idx
            .and_then(|i| self.tracks.get(i))
            .is_some_and(|t| !keep(t));

        if let Some(back) = self.unshuffled.as_mut() {
            back.retain(&keep);
        }

        if current_removed {
            Arc::make_mut(&mut self.tracks).retain(&keep);
            self.index = None;
            self.hand = 0;
            return (true, true);
        }

        let mut removed_before_cur = 0usize;
        let mut removed_in_hand = 0usize;
        if let Some(ci) = cur_idx {
            for (i, t) in self.tracks.iter().enumerate() {
                if !keep(t) {
                    if i < ci {
                        removed_before_cur += 1;
                    } else if i > ci && (i - ci - 1) < self.hand {
                        removed_in_hand += 1;
                    }
                }
            }
        }
        Arc::make_mut(&mut self.tracks).retain(&keep);
        if self.tracks.is_empty() {
            self.index = None;
            self.hand = 0;
        } else if let Some(ci) = cur_idx {
            let nc = (ci - removed_before_cur).min(self.tracks.len() - 1);
            let upcoming = self.tracks.len() - nc - 1;
            self.index = Some(nc);
            self.hand = self.hand.saturating_sub(removed_in_hand).min(upcoming);
        }
        (true, false)
    }

    #[allow(dead_code)] // TODO(step2b/3)
    pub(crate) fn refresh_from_library(&mut self, track_map: &HashMap<&str, &Track>) {
        let fresh = |item: &mut PlayableTrack| {
            if let PlayableTrack::Local(t) = item
                && let Some(&f) = track_map.get(t.id.as_str())
            {
                *t = f.clone();
            }
        };
        Arc::make_mut(&mut self.tracks).iter_mut().for_each(fresh);
        if let Some(back) = self.unshuffled.as_mut() {
            back.iter_mut().for_each(fresh);
        }
    }
}
