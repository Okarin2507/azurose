//! Session mapping: restoring `native-session.json` + `native-queue*.json` and saving them back.
//!
//! TODO(step4): the user "Play next" section is not persisted yet. Until `native-queue-user.json`
//! and the optional `SessionState` keys land (WP3.2 step 4), the files describe the source exactly
//! as the old flat files did: play order, pre-shuffle order and the source cursor.

use std::collections::HashMap;

use azurose_core::{PlayableTrack, SessionState, Track};

use super::model::{Current, PlaybackQueue};
use crate::protocol::types::RepeatMode;

impl PlaybackQueue {
    /// Restores a saved session into the source section; the user section starts empty.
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
        self.repeat = RepeatMode::from_i32(state.repeat_mode);
        self.source.shuffle = state.shuffle;
        // A 1.0 session records no source descriptor.
        self.source.descriptor = Default::default();
        self.source.original = if state.shuffle {
            original_queue_ids
                .map(resolve)
                .filter(|orig| !orig.is_empty())
        } else {
            None
        };
        self.play_next.clear();
        self.play_next_pos = 0;
        self.current = None;
        self.source.order = resolve(queue_ids);
        self.source.cursor = 0;

        if self.source.order.is_empty() {
            return None;
        }

        let matched = state
            .current_id
            .as_deref()
            .and_then(|cid| {
                self.source
                    .order
                    .iter()
                    .position(|t| t.local_id() == Some(cid))
            })
            .or_else(|| {
                (state.index >= 0 && (state.index as usize) < self.source.order.len())
                    .then_some(state.index as usize)
            })
            .unwrap_or(0);
        self.set_current(Current::Source(matched));
        self.current().cloned()
    }

    /// The playback state alone (current track, position, shuffle, repeat), without the queues.
    ///
    /// The cursor track stands in for the current one while a user item plays: the user section is
    /// not persisted yet (TODO(step4)).
    ///
    /// When that track is a YouTube Music stream, `current_id` is `None`, `index` is `-1`, and
    /// `position` is `0.0` so `native-session.json` never persists synthetic IDs or seeks a local
    /// track to a stream timestamp on next launch.
    pub(crate) fn session_state(&self, position_s: f64) -> SessionState {
        let empty = SessionState {
            current_id: None,
            index: -1,
            position: 0.0,
            shuffle: self.source.shuffle,
            repeat_mode: self.repeat.as_i32(),
            extra: Default::default(),
        };
        let cur_idx = match self.current {
            Some(Current::Source(i)) => i,
            _ if self.source.order.is_empty() => return empty,
            _ => self.source.cursor,
        };
        let Some(cur) = self.source.order.get(cur_idx) else {
            return empty;
        };
        let local_count_before = self.source.order[..cur_idx]
            .iter()
            .filter(|t| t.is_local())
            .count() as i32;
        match cur.local_id() {
            Some(local_id) => SessionState {
                current_id: Some(local_id.to_owned()),
                index: local_count_before,
                position: position_s.max(0.0),
                shuffle: self.source.shuffle,
                repeat_mode: self.repeat.as_i32(),
                extra: Default::default(),
            },
            None => empty,
        }
    }

    /// `(state, source play order ids, ids of the source from before shuffle)`; only local track
    /// IDs are serialized to `native-queue*.json`.
    pub(crate) fn to_session(&self, position_s: f64) -> (SessionState, Vec<String>, Vec<String>) {
        let state = self.session_state(position_s);
        let active_ids = self
            .source
            .order
            .iter()
            .filter_map(|t| t.local_id().map(str::to_owned))
            .collect();
        let original_ids = self
            .source
            .original
            .iter()
            .flatten()
            .filter_map(|t| t.local_id().map(str::to_owned))
            .collect();
        (state, active_ids, original_ids)
    }
}
