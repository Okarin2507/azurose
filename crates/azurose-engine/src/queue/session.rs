//! Session mapping: restoring `native-session.json` + `native-queue*.json` and saving them back.
//!
//! 2.0 splits the old flat queue into the user "Play next" section (`native-queue-user.json`) and
//! the source (`native-queue.json`, pre-shuffle order in `native-queue-original.json`). The state
//! file keeps the 1.0 keys and gains optional split keys; every new key is skipped when absent, so
//! a session that an old build wrote loads and saves back unchanged.
//!
//! `Index` keeps its 1.0 meaning (non-YouTube-Music tracks before the source cursor) so an old
//! build reading a 2.0 session still resumes at the source track. `CurrentId` names the real
//! current track, whichever section holds it.

use std::collections::HashMap;
use std::sync::Arc;

use azurose_core::{PlayableTrack, SessionState, Track};

use super::model::{Current, PlaybackQueue};
use crate::protocol::types::{RepeatMode, SourceDescriptor, SourceKind};

const SECTION_USER: &str = "user";
const SECTION_SOURCE: &str = "source";

/// What a restore resumed: the current track and the position to resume it at.
pub(crate) struct RestoredSession {
    pub track: PlayableTrack,
    /// `state.position`, or `0.0` when the saved current was a user item that is gone and the
    /// restore fell back to the source cursor track (that track never played to that position).
    pub position_s: f64,
}

/// Everything one session save writes: `native-session.json`, the source order, the order from
/// before shuffle and the user "Play next" order. Only local track IDs are serialized; YouTube
/// Music streams stay RAM-only.
pub(crate) struct SavedSession {
    pub state: SessionState,
    pub source_ids: Vec<String>,
    pub original_ids: Vec<String>,
    pub user_ids: Vec<String>,
}

/// The on-disk name of a source kind. Kept stable: a future build reads these strings.
fn source_kind_name(kind: SourceKind) -> &'static str {
    match kind {
        SourceKind::Album => "album",
        SourceKind::Playlist => "playlist",
        SourceKind::Artist => "artist",
        SourceKind::Liked => "liked",
        SourceKind::SmartPlaylist => "smart-playlist",
        SourceKind::Search => "search",
        SourceKind::Library => "library",
        SourceKind::Radio => "radio",
        SourceKind::Ytm => "ytm",
        SourceKind::Unknown => "unknown",
    }
}

fn source_kind_from_name(name: &str) -> SourceKind {
    match name {
        "album" => SourceKind::Album,
        "playlist" => SourceKind::Playlist,
        "artist" => SourceKind::Artist,
        "liked" => SourceKind::Liked,
        "smart-playlist" => SourceKind::SmartPlaylist,
        "search" => SourceKind::Search,
        "library" => SourceKind::Library,
        "radio" => SourceKind::Radio,
        "ytm" => SourceKind::Ytm,
        _ => SourceKind::Unknown,
    }
}

impl PlaybackQueue {
    /// Restores a saved session into both sections.
    ///
    /// 1.0 files (no split keys, no user queue) become a source context with an empty user
    /// section: the cursor follows `CurrentId`, then `Index`, then 0. 2.0 files restore both
    /// sections; ids missing from the library are skipped, and a missing current user item falls
    /// back to the source cursor.
    pub(crate) fn restore_session(
        &mut self,
        track_map: &HashMap<&str, &Track>,
        state: &SessionState,
        queue_ids: &[String],
        original_queue_ids: Option<&[String]>,
        user_queue_ids: Option<&[String]>,
    ) -> Option<RestoredSession> {
        // Share one `Arc<PlayableTrack>` per track id across `original`, `order`, and `play_next`
        // so restoring a shuffled session clones each `Track` only once.
        let mut cache: HashMap<&str, Arc<PlayableTrack>> = HashMap::new();
        let mut resolve = |ids: &[String]| -> Vec<Arc<PlayableTrack>> {
            ids.iter()
                .filter_map(|id| {
                    let (&key, &track) = track_map.get_key_value(id.as_str())?;
                    let arc = cache
                        .entry(key)
                        .or_insert_with(|| Arc::new(PlayableTrack::Local(track.clone())));
                    Some(Arc::clone(arc))
                })
                .collect()
        };

        self.repeat = RepeatMode::from_i32(state.repeat_mode);
        self.source.shuffle = state.shuffle;
        self.source.descriptor = SourceDescriptor {
            kind: state
                .source_kind
                .as_deref()
                .map(source_kind_from_name)
                .unwrap_or_default(),
            title: state.source_title.clone(),
            key: state.source_key.clone(),
        };
        self.source.original = if state.shuffle {
            original_queue_ids
                .map(&mut resolve)
                .filter(|orig| !orig.is_empty())
        } else {
            None
        };
        self.source.order = resolve(queue_ids);
        let user_ids = user_queue_ids.unwrap_or_default();
        self.play_next = resolve(user_ids);
        // `UserPos` counts the saved `native-queue-user.json` ids: map it through the library
        // check so a removed user track does not shift the resume point.
        self.play_next_pos = state
            .user_pos
            .map(|pos| self.resolved_user_pos(user_ids, pos as usize))
            .unwrap_or(0);
        self.source.cursor = 0;
        self.source.user_boundary = 0;
        self.current = None;
        // A restored session replaces the whole queue.
        self.mark_entry_moved();

        let source_len = self.source.order.len();
        if source_len == 0 && self.play_next.is_empty() {
            return None;
        }

        let source_cursor = self.resolve_source_cursor(state, queue_ids);
        self.source.cursor = source_cursor;

        // `CurrentSection = user` makes the user id current; anything else resumes the source.
        let user_current = (state.current_section.as_deref() == Some(SECTION_USER))
            .then(|| self.resolve_user_current(state))
            .flatten();
        let mut reset_position = false;

        if let Some(index) = user_current {
            self.set_current(Current::PlayNext(index));
        } else if source_len > 0 {
            self.set_current(Current::Source(source_cursor));
            // The saved current was a user item whose id is gone: the source track never played to
            // the saved position, so it starts at 0.0 instead of seeking to a stranger's offset.
            reset_position = state.current_section.as_deref() == Some(SECTION_USER);
        } else if !self.play_next.is_empty() {
            // A user-only queue lost its current id (a removed file or a streamed track):
            // resume the last played user item, else the first one.
            let index = self.play_next_pos.saturating_sub(1).min(self.play_next.len() - 1);
            self.set_current(Current::PlayNext(index));
        }

        let default_boundary = (source_cursor + 1).min(source_len);
        self.source.user_boundary = match state.source_boundary {
            Some(boundary) if boundary >= 0 => self
                .resolved_source_index(queue_ids, boundary as usize)
                .min(source_len),
            Some(_) => 0,
            None => default_boundary,
        };
        self.source.cursor = source_cursor;
        let track = self.current().cloned()?;
        Some(RestoredSession {
            track,
            position_s: if reset_position { 0.0 } else { state.position },
        })
    }

    /// The source slot the file points at: the resolved `CurrentId` (a source current only), else
    /// the explicit 2.0 cursor, else the 1.0 `Index -> 0` chain. Out-of-range values are clamped.
    ///
    /// With duplicate ids the explicit cursor wins when its slot still holds `CurrentId`: it names
    /// the copy that actually played, while the id search would take the first one. A 1.0 session
    /// has no cursor and keeps the `CurrentId`-first chain.
    fn resolve_source_cursor(&self, state: &SessionState, queue_ids: &[String]) -> usize {
        let len = self.source.order.len();
        if len == 0 {
            return 0;
        }
        let source_current = state.current_section.as_deref() != Some(SECTION_USER);
        if let Some(cursor) = state.source_cursor {
            let resolved = self.clamped_source_index(queue_ids, cursor);
            if source_current
                && state
                    .current_id
                    .as_deref()
                    .is_some_and(|cid| self.source.order[resolved].local_id() == Some(cid))
            {
                return resolved;
            }
        }
        if source_current
            && let Some(found) = state
                .current_id
                .as_deref()
                .and_then(|cid| self.source.order.iter().position(|t| t.local_id() == Some(cid)))
        {
            return found;
        }
        if let Some(cursor) = state.source_cursor {
            return self.clamped_source_index(queue_ids, cursor);
        }
        if state.index >= 0 && (state.index as usize) < len {
            return state.index as usize;
        }
        0
    }

    /// An explicit saved cursor mapped to the surviving order and clamped into range.
    fn clamped_source_index(&self, queue_ids: &[String], cursor: i32) -> usize {
        if cursor < 0 {
            0
        } else {
            self.resolved_source_index(queue_ids, cursor as usize)
                .min(self.source.order.len().saturating_sub(1))
        }
    }

    /// Maps an index in the saved `native-queue.json` order to the order that survived the
    /// library check, so a track removed before the cursor does not shift the resume point.
    fn resolved_source_index(&self, queue_ids: &[String], saved_index: usize) -> usize {
        queue_ids
            .iter()
            .take(saved_index)
            .filter(|id| {
                self.source
                    .order
                    .iter()
                    .any(|t| t.local_id() == Some(id.as_str()))
            })
            .count()
    }

    /// The current user index: the last played one (`UserPos - 1`) when it still carries the saved
    /// id, else the first copy of that id. `None` when the id is gone from the library.
    fn resolve_user_current(&self, state: &SessionState) -> Option<usize> {
        let len = self.play_next.len();
        if len == 0 {
            return None;
        }
        let current_id = state.current_id.as_deref()?;
        let hint = self.play_next_pos.saturating_sub(1).min(len - 1);
        if self.play_next[hint].local_id() == Some(current_id) {
            return Some(hint);
        }
        self.play_next
            .iter()
            .position(|t| t.local_id() == Some(current_id))
    }

    /// Maps a `UserPos` in the saved `native-queue-user.json` order to the user section that
    /// survived the library check, so a user track removed before the position does not shift the
    /// resume point (the same mapping as `SourceCursor`/`SourceBoundary`).
    fn resolved_user_pos(&self, user_ids: &[String], saved_pos: usize) -> usize {
        user_ids
            .iter()
            .take(saved_pos)
            .filter(|id| self.play_next.iter().any(|t| t.local_id() == Some(id.as_str())))
            .count()
            .min(self.play_next.len())
    }

    /// The playback state alone (current track, position, shuffle, repeat, and the split keys when
    /// the queue needs them), without the queues.
    ///
    /// A state that a 1.0 build could have written (empty user section, source current, unknown
    /// source, default boundary) carries no 2.0 key, so the old file round-trips exactly.
    ///
    /// When the current track is a YouTube Music stream, `current_id` is `None`, `index` is `-1`,
    /// and `position` is `0.0` so `native-session.json` never persists synthetic IDs or seeks a
    /// local track to a stream timestamp on next launch.
    pub(crate) fn session_state(&self, position_s: f64) -> SessionState {
        let source_len = self.source.order.len();
        let cursor = self.source.cursor.min(source_len.saturating_sub(1));
        let local_before_cursor = self
            .source
            .order
            .get(..cursor.min(source_len))
            .unwrap_or_default()
            .iter()
            .filter(|t| t.is_local())
            .count() as i32;
        let local_source_len = self.source.order.iter().filter(|t| t.is_local()).count() as i32;
        // The boundary in the saved (local-only) order: YouTube Music streams are RAM-only.
        let saved_boundary = self
            .source
            .order
            .get(..self.source.user_boundary.min(source_len))
            .unwrap_or_default()
            .iter()
            .filter(|t| t.is_local())
            .count() as i32;
        // `UserPos` counts the saved `native-queue-user.json` items, which are local-only too.
        let saved_user_pos = self
            .play_next
            .get(..self.play_next_pos.min(self.play_next.len()))
            .unwrap_or_default()
            .iter()
            .filter(|t| t.is_local())
            .count() as u32;

        let current = self.current();
        let current_id = current.and_then(|t| t.local_id()).map(str::to_owned);
        let position = if current_id.is_some() {
            position_s.max(0.0)
        } else {
            0.0
        };
        let index = match current {
            Some(t) if t.is_local() => local_before_cursor,
            _ => -1,
        };
        let section = match self.current {
            Some(Current::PlayNext(_)) => SECTION_USER,
            _ => SECTION_SOURCE,
        };

        // A queue that fits 1.0 exactly must not grow a key, so old files stay byte-identical.
        let default_boundary = (local_before_cursor + 1).min(local_source_len);
        let needs_split = !self.play_next.is_empty()
            || self.play_next_pos > 0
            || matches!(self.current, Some(Current::PlayNext(_)))
            || self.source.descriptor != SourceDescriptor::default()
            || saved_boundary != default_boundary;

        let mut state = SessionState {
            current_id,
            index,
            position,
            shuffle: self.source.shuffle,
            repeat_mode: self.repeat.as_i32(),
            ..SessionState::default()
        };
        if needs_split {
            state.current_section = Some(section.to_owned());
            state.source_cursor = Some(local_before_cursor);
            state.user_pos = Some(saved_user_pos);
            state.source_boundary = (saved_boundary != default_boundary).then_some(saved_boundary);
            if self.source.descriptor.kind != SourceKind::Unknown {
                state.source_kind = Some(source_kind_name(self.source.descriptor.kind).to_owned());
            }
            state.source_title = self.source.descriptor.title.clone();
            state.source_key = self.source.descriptor.key.clone();
        }
        state
    }

    /// The state plus the three id lists; only local track IDs are serialized to
    /// `native-queue*.json`.
    pub(crate) fn to_session(&self, position_s: f64) -> SavedSession {
        let state = self.session_state(position_s);
        let source_ids = self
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
        let user_ids = self
            .play_next
            .iter()
            .filter_map(|t| t.local_id().map(str::to_owned))
            .collect();
        SavedSession {
            state,
            source_ids,
            original_ids,
            user_ids,
        }
    }
}
