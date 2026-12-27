//! The user "Play next" section.
//!
//! Items here are in the order the user chose, are never shuffled and never repeated. "Play next"
//! inserts at the front of the unplayed region (right after the current item), "Add to queue"
//! appends at the end. Playback drains the unplayed items before it returns to the source.

use std::sync::Arc;

use azurose_core::PlayableTrack;

use super::model::{Current, PlaybackQueue};

impl PlaybackQueue {
    /// "Play next": insert at the front of the unplayed user items. Returns `true` when this
    /// started playback in an idle player.
    pub(crate) fn insert_play_next(&mut self, tracks: Vec<PlayableTrack>) -> bool {
        self.insert_user(tracks, true)
    }

    /// "Add to queue": append at the end of the user section. Returns `true` when this started
    /// playback in an idle player.
    pub(crate) fn insert_into_queue(&mut self, tracks: Vec<PlayableTrack>) -> bool {
        self.insert_user(tracks, false)
    }

    fn insert_user(&mut self, tracks: Vec<PlayableTrack>, at_front: bool) -> bool {
        if tracks.is_empty() {
            return false;
        }
        let idle = self.current.is_none();
        if matches!(self.current, Some(Current::Source(_))) {
            // The user section is being re-anchored behind the playing source track: the items the
            // previous anchor played through are stale, and the new ones go right behind this track.
            self.drop_played_user_items();
        }
        let at = if at_front {
            self.play_next_pos
        } else {
            self.play_next.len()
        };
        self.play_next
            .splice(at..at, tracks.into_iter().map(Arc::new));
        if let Some(Current::Source(i)) = self.current {
            // The user items now play right after the track that is playing.
            self.source.user_boundary = i + 1;
        }
        if idle {
            // Nothing was playing: the first inserted track starts.
            self.select(Current::PlayNext(at));
            return true;
        }
        // Inserted at or after the unplayed boundary, so they stay unplayed.
        false
    }
}
