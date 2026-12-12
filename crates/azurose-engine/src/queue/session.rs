//! Session mapping: restoring `native-session.json` + `native-queue*.json` and saving them back.

use std::collections::HashMap;
use std::sync::Arc;

use azurose_core::{PlayableTrack, SessionState, Track};

use super::model::PlaybackQueue;
use crate::protocol::types::RepeatMode;

impl PlaybackQueue {
    /// Restores a saved queue. A shuffled queue keeps its saved order; the queue from before
    /// comes from `original_queue_ids` when it was saved.
    pub(crate) fn restore_session(
        &mut self,
        track_map: &HashMap<&str, &Track>,
        state: &SessionState,
        queue_ids: &[String],
        original_queue_ids: Option<&[String]>,
    ) -> Option<PlayableTrack> {
        let resolve = |ids: &[String]| -> Vec<PlayableTrack> {
            ids.iter()
                .filter_map(|id| {
                    track_map
                        .get(id.as_str())
                        .map(|t| PlayableTrack::Local((*t).clone()))
                })
                .collect()
        };
        self.shuffle = state.shuffle;
        self.repeat = RepeatMode::from_i32(state.repeat_mode);
        self.hand = 0;
        self.unshuffled = if state.shuffle {
            original_queue_ids
                .map(resolve)
                .filter(|orig| !orig.is_empty())
        } else {
            None
        };
        self.tracks = Arc::new(resolve(queue_ids));

        if self.tracks.is_empty() {
            self.index = None;
            return None;
        }

        let matched = state
            .current_id
            .as_deref()
            .and_then(|cid| self.tracks.iter().position(|t| t.local_id() == Some(cid)))
            .or_else(|| {
                (state.index >= 0 && (state.index as usize) < self.tracks.len())
                    .then_some(state.index as usize)
            })
            .or(Some(0));
        self.index = matched;
        self.current().cloned()
    }

    /// The playback state alone (current track, position, shuffle, repeat), without the queue.
    ///
    /// When the current track is a YouTube Music stream, `current_id` is `None`, `index` is `-1`,
    /// and `position` is `0.0` so `native-session.json` never persists synthetic IDs or seeks a
    /// local track to a stream timestamp on next launch.
    pub(crate) fn session_state(&self, position_s: f64) -> SessionState {
        let Some(cur_idx) = self.index else {
            return SessionState {
                current_id: None,
                index: -1,
                position: 0.0,
                shuffle: self.shuffle,
                repeat_mode: self.repeat.as_i32(),
                extra: Default::default(),
            };
        };
        let Some(cur) = self.tracks.get(cur_idx) else {
            return SessionState {
                current_id: None,
                index: -1,
                position: 0.0,
                shuffle: self.shuffle,
                repeat_mode: self.repeat.as_i32(),
                extra: Default::default(),
            };
        };
        match cur.local_id() {
            Some(local_id) => {
                let local_idx = self.tracks[..cur_idx]
                    .iter()
                    .filter(|t| t.is_local())
                    .count() as i32;
                SessionState {
                    current_id: Some(local_id.to_owned()),
                    index: local_idx,
                    position: position_s.max(0.0),
                    shuffle: self.shuffle,
                    repeat_mode: self.repeat.as_i32(),
                    extra: Default::default(),
                }
            }
            None => SessionState {
                current_id: None,
                index: -1,
                position: 0.0,
                shuffle: self.shuffle,
                repeat_mode: self.repeat.as_i32(),
                extra: Default::default(),
            },
        }
    }

    /// `(state, play order ids, ids of the queue from before shuffle)`; only local track IDs are
    /// serialized to `native-queue*.json`.
    pub(crate) fn to_session(&self, position_s: f64) -> (SessionState, Vec<String>, Vec<String>) {
        let state = self.session_state(position_s);
        let active_ids = self
            .tracks
            .iter()
            .filter_map(|t| t.local_id().map(str::to_owned))
            .collect();
        let original_ids = self
            .unshuffled
            .iter()
            .flatten()
            .filter_map(|t| t.local_id().map(str::to_owned))
            .collect();
        (state, active_ids, original_ids)
    }
}
