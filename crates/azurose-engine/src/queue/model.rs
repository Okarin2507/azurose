use std::collections::HashSet;
use std::sync::Arc;

use azurose_core::PlayableTrack;

use crate::protocol::types::RepeatMode;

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

#[derive(Debug, Default)]
pub(crate) struct PlaybackQueue {
    /// Shared with the UI ([`PlaybackQueue::shared_tracks`]): moving to another track only changes
    /// `index`, so sending the queue costs nothing; an edit copies it once (`Arc::make_mut`).
    pub(super) tracks: Arc<Vec<PlayableTrack>>,
    /// The queue from before shuffle; `None` while not shuffling, or after a restart that did not
    /// keep it.
    pub(super) unshuffled: Option<Vec<PlayableTrack>>,
    pub(super) index: Option<usize>,
    pub(super) shuffle: bool,
    pub(super) repeat: RepeatMode,
    /// How many of the tracks right after the current one were queued by hand.
    pub(super) hand: usize,
}

impl PlaybackQueue {
    pub(crate) fn tracks(&self) -> &[PlayableTrack] {
        &self.tracks
    }

    /// The play order, shared (no copy) for the UI.
    #[allow(dead_code)] // TODO(step2b/3)
    pub(crate) fn shared_tracks(&self) -> Arc<Vec<PlayableTrack>> {
        Arc::clone(&self.tracks)
    }

    #[allow(dead_code)] // TODO(step2b/3)
    pub(crate) fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    pub(crate) fn index(&self) -> Option<usize> {
        self.index
    }

    pub(crate) fn current(&self) -> Option<&PlayableTrack> {
        self.index.and_then(|i| self.tracks.get(i))
    }

    pub(crate) fn shuffle(&self) -> bool {
        self.shuffle
    }

    pub(crate) fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    /// How many upcoming tracks were queued by hand (they sit right after the current one).
    pub(crate) fn hand_len(&self) -> usize {
        self.hand
    }

    pub(crate) fn set_repeat(&mut self, repeat: RepeatMode) {
        self.repeat = repeat;
    }

    pub(crate) fn can_go_next(&self) -> bool {
        match self.index {
            Some(i) => {
                i + 1 < self.tracks.len()
                    || (self.repeat == RepeatMode::All && !self.tracks.is_empty())
            }
            None => !self.tracks.is_empty(),
        }
    }

    pub(crate) fn can_go_previous(&self) -> bool {
        match self.index {
            Some(i) => i > 0 || (self.repeat == RepeatMode::All && self.tracks.len() > 1),
            None => false,
        }
    }

    /// Returns all **local** track IDs in the queue (never returns synthetic `ytm:` keys).
    #[allow(dead_code)] // TODO(step2b/3)
    pub(crate) fn all_track_ids(&self) -> HashSet<String> {
        let mut ids: HashSet<String> = self
            .tracks
            .iter()
            .filter_map(|t| t.local_id().map(str::to_owned))
            .collect();
        if let Some(back) = &self.unshuffled {
            ids.extend(back.iter().filter_map(|t| t.local_id().map(str::to_owned)));
        }
        ids
    }
}
