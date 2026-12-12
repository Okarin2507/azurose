use std::collections::hash_map::RandomState;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::hash::{BuildHasher, Hasher};
use std::io::Read;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use azurose_core::{PlayStats, PlayableTrack, SessionState, Track};

use crate::playback::crossfade::CrossfadeMath;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepeatMode {
    #[default]
    Off = 0,
    All = 1,
    One = 2,
}

impl RepeatMode {
    pub(crate) fn from_i32(v: i32) -> Self {
        match v {
            1 => Self::All,
            2 => Self::One,
            _ => Self::Off,
        }
    }

    pub(crate) fn as_i32(self) -> i32 {
        self as i32
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }

    pub fn icon_name(self) -> &'static str {
        match self {
            Self::One => "repeat1",
            Self::Off | Self::All => "repeat",
        }
    }

    pub fn is_active(self) -> bool {
        self != Self::Off
    }

    pub fn mpris_loop_status(self) -> &'static str {
        match self {
            Self::Off => "None",
            Self::All => "Playlist",
            Self::One => "Track",
        }
    }

    pub fn from_mpris_loop_status(status: &str) -> Self {
        match status {
            "Playlist" => Self::All,
            "Track" => Self::One,
            _ => Self::Off,
        }
    }
}

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn from_os_entropy() -> Self {
        let mut buf = [0_u8; 8];
        let mut seed = if let Ok(mut f) = File::open("/dev/urandom")
            && f.read_exact(&mut buf).is_ok()
        {
            u64::from_le_bytes(buf)
        } else {
            0
        };
        if seed == 0 {
            let mut hasher = RandomState::new().build_hasher();
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos() as u64);
            hasher.write_u64(nanos);
            hasher.write_usize(buf.as_ptr() as usize);
            seed = hasher.finish();
        }
        if seed == 0 {
            seed = 0x9e37_79b9_7f4a_7c15;
        }
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn next_usize(&mut self, bound: usize) -> usize {
        debug_assert!(bound > 0);
        if bound <= 1 {
            return 0;
        }
        let bound_u64 = bound as u64;
        let limit = u64::MAX - (u64::MAX % bound_u64);
        loop {
            let v = self.next_u64();
            if v < limit {
                return (v % bound_u64) as usize;
            }
        }
    }
}

static SHUFFLE_RNG: LazyLock<Mutex<SplitMix64>> =
    LazyLock::new(|| Mutex::new(SplitMix64::from_os_entropy()));

fn next_rand_usize(bound: usize) -> usize {
    match SHUFFLE_RNG.lock() {
        Ok(mut rng) => rng.next_usize(bound),
        Err(poisoned) => poisoned.into_inner().next_usize(bound),
    }
}

fn shuffle_slice<T>(slice: &mut [T]) {
    let n = slice.len();
    for i in (1..n).rev() {
        let j = next_rand_usize(i + 1);
        slice.swap(i, j);
    }
}

/// The play queue.
///
/// `tracks` is the play order: what follows the current track is what plays next, in shuffle too.
/// Shuffle stays scoped to the current album or playlist: turning it on keeps the current track
/// first and shuffles the remaining tracks in the queue randomly; turning it off restores the
/// unshuffled queue order at the current track.
///
/// Tracks queued by hand form a line right after the current track: enqueueing adds to the end of
/// that line, play next inserts at its front. The line plays before the rest of the queue.
/// What [`PlaybackQueue::on_mpv_advanced`] found when mpv moved on into its queued file by itself.
#[derive(Debug, Clone)]
pub enum MpvAdvance {
    /// mpv entered the file it was handed: this track is now current and already playing.
    Followed(PlayableTrack),
    /// The queue was edited right at the boundary and mpv entered a file that is no longer next:
    /// the intended track is now current and has to be loaded.
    Reload(PlayableTrack),
    /// Nothing is meant to follow: stop.
    Stop,
}

#[derive(Debug, Default)]
pub struct PlaybackQueue {
    /// Shared with the UI ([`PlaybackQueue::shared_tracks`]): moving to another track only changes
    /// `index`, so sending the queue costs nothing; an edit copies it once (`Arc::make_mut`).
    tracks: Arc<Vec<PlayableTrack>>,
    /// The queue from before shuffle; `None` while not shuffling, or after a restart that did not
    /// keep it.
    unshuffled: Option<Vec<PlayableTrack>>,
    index: Option<usize>,
    shuffle: bool,
    repeat: RepeatMode,
    /// How many of the tracks right after the current one were queued by hand.
    hand: usize,
}

impl PlaybackQueue {
    pub fn tracks(&self) -> &[PlayableTrack] {
        &self.tracks
    }

    /// The play order, shared (no copy) for the UI.
    pub fn shared_tracks(&self) -> Arc<Vec<PlayableTrack>> {
        Arc::clone(&self.tracks)
    }

    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    pub fn index(&self) -> Option<usize> {
        self.index
    }

    pub fn current(&self) -> Option<&PlayableTrack> {
        self.index.and_then(|i| self.tracks.get(i))
    }

    pub fn shuffle(&self) -> bool {
        self.shuffle
    }

    pub fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    /// How many upcoming tracks were queued by hand (they sit right after the current one).
    pub fn hand_len(&self) -> usize {
        self.hand
    }

    pub fn set_repeat(&mut self, repeat: RepeatMode) {
        self.repeat = repeat;
    }

    pub fn can_go_next(&self) -> bool {
        match self.index {
            Some(i) => {
                i + 1 < self.tracks.len()
                    || (self.repeat == RepeatMode::All && !self.tracks.is_empty())
            }
            None => !self.tracks.is_empty(),
        }
    }

    pub fn can_go_previous(&self) -> bool {
        match self.index {
            Some(i) => i > 0 || (self.repeat == RepeatMode::All && self.tracks.len() > 1),
            None => false,
        }
    }

    /// A new current track: moving on to the next track in order uses up one hand-queued track;
    /// repeating the current track (`new_index == index`) preserves the hand-queued line; a jump
    /// anywhere else ends the line (what it skipped stays as ordinary tracks).
    fn note_track_change(&mut self, new_index: usize) {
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

    fn set_index(&mut self, new_index: usize) {
        self.note_track_change(new_index);
        self.index = Some(new_index);
    }

    /// Sets the active queue from an album or playlist. When shuffle is enabled:
    /// - `Some(idx)` keeps that track first and shuffles the remaining tracks in `tracks`.
    /// - `None` shuffles all tracks in `tracks` and starts from a random track at index `0`.
    pub fn set_queue(&mut self, tracks: Vec<PlayableTrack>, start_index: Option<usize>) {
        self.set_queue_with_shuffle(tracks, start_index, None);
    }

    /// Like [`PlaybackQueue::set_queue`], optionally forcing shuffle on or off for the new queue.
    pub fn set_queue_with_shuffle(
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

    pub fn jump_to(&mut self, idx: usize) -> Option<PlayableTrack> {
        if idx < self.tracks.len() {
            self.set_index(idx);
            self.tracks.get(idx).cloned()
        } else {
            None
        }
    }

    pub fn find_track_near(&self, hint: usize, track_key: &str) -> Option<usize> {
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

    pub fn jump_to_track_near(&mut self, hint: usize, track_key: &str) -> Option<usize> {
        let idx = self.find_track_near(hint, track_key)?;
        self.set_index(idx);
        Some(idx)
    }

    pub fn set_shuffle(&mut self, enabled: bool) {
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

    /// Returns the track index that should play next automatically (gapless / EOF), the current
    /// one on `RepeatMode::One`.
    pub fn auto_next_index(&self) -> Option<usize> {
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
    pub fn crossfade_applies(&self, next: usize, crossfade_seconds: i32, is_direct: bool) -> bool {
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

    pub fn step_next(&mut self, from_eof: bool) -> Option<PlayableTrack> {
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
                let tracks = Arc::make_mut(&mut self.tracks);
                shuffle_slice(tracks.as_mut_slice());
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
    pub fn reshuffle_after_wrap(&mut self) {
        if self.shuffle && self.repeat == RepeatMode::All && self.tracks.len() > 1 {
            shuffle_slice(&mut Arc::make_mut(&mut self.tracks)[1..]);
        }
    }

    pub fn step_prev(&mut self) -> Option<PlayableTrack> {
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
    pub fn on_mpv_advanced(&mut self, runtime_key: &str, expected: Option<usize>) -> MpvAdvance {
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

    /// Play next: right after the current track, ahead of the tracks queued before. Returns `true`
    /// when nothing was queued and this started a new queue (the caller starts playback).
    pub fn play_next(&mut self, tracks: Vec<PlayableTrack>) -> bool {
        self.enqueue_by_hand(tracks, true)
    }

    /// Add to queue: after the current track and the tracks queued by hand before it, without
    /// interrupting playback. Returns `true` when this started a new queue.
    pub fn enqueue(&mut self, tracks: Vec<PlayableTrack>) -> bool {
        self.enqueue_by_hand(tracks, false)
    }

    /// Appends auto-generated tracks (e.g. Radio / Autoplay) strictly at the end of the queue
    /// without marking them as hand-queued or splicing before existing upcoming tracks.
    #[cfg_attr(not(feature = "youtube-music"), allow(dead_code))]
    pub fn append_auto(&mut self, list: Vec<PlayableTrack>) -> bool {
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

    pub fn remove_at(&mut self, idx: usize) -> bool {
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

    pub fn clear(&mut self) {
        self.unshuffled = None;
        self.tracks = Arc::default();
        self.index = None;
        self.hand = 0;
    }

    /// Returns all **local** track IDs in the queue (never returns synthetic `ytm:` keys).
    pub fn all_track_ids(&self) -> HashSet<String> {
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

    /// Drops all tracks whose `runtime_key` is in `ids`, keeping `index` and `hand` consistent
    /// when the current track survives, or clearing playback state (`current_was_removed = true`).
    /// Returns `(queue_changed, current_was_removed)`.
    pub fn remove_tracks_by_id(&mut self, ids: &HashSet<String>) -> (bool, bool) {
        if ids.is_empty() {
            return (false, false);
        }
        self.retain_tracks(|t| !ids.contains(t.runtime_key()))
    }

    /// Drops all YouTube Music tracks from the queue (used when `ytm_enabled` is turned off).
    /// Returns `(queue_changed, current_was_removed)`.
    pub fn remove_ytm_tracks(&mut self) -> (bool, bool) {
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

    pub fn refresh_from_library(&mut self, track_map: &HashMap<&str, &Track>) {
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

    /// Restores a saved queue. A shuffled queue keeps its saved order; the queue from before
    /// comes from `original_queue_ids` when it was saved.
    pub fn restore_session(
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
            .and_then(|cid| {
                self.tracks
                    .iter()
                    .position(|t| t.local_id() == Some(cid))
            })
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
    pub fn session_state(&self, position_s: f64) -> SessionState {
        let Some(cur_idx) = self.index else {
            return SessionState {
                current_id: None,
                index: -1,
                position: 0.0,
                shuffle: self.shuffle,
                repeat_mode: self.repeat.as_i32(),
            };
        };
        let Some(cur) = self.tracks.get(cur_idx) else {
            return SessionState {
                current_id: None,
                index: -1,
                position: 0.0,
                shuffle: self.shuffle,
                repeat_mode: self.repeat.as_i32(),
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
                }
            }
            None => SessionState {
                current_id: None,
                index: -1,
                position: 0.0,
                shuffle: self.shuffle,
                repeat_mode: self.repeat.as_i32(),
            },
        }
    }

    /// `(state, play order ids, ids of the queue from before shuffle)`; only local track IDs are
    /// serialized to `native-queue*.json`.
    pub fn to_session(&self, position_s: f64) -> (SessionState, Vec<String>, Vec<String>) {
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

#[derive(Debug, Default)]
pub struct PlayTracker {
    track_id: Option<String>,
    heard_seconds: f64,
    last_pos: Option<f64>,
    recorded: bool,
    /// The finished listen of this play was handed out by [`PlayTracker::take_finished`].
    taken: bool,
}

impl PlayTracker {
    pub fn reset(&mut self, track_id: Option<String>) {
        self.reset_at(track_id, 0.0, 0.0);
    }

    pub fn reset_at(&mut self, track_id: Option<String>, start_pos: f64, initial_heard: f64) {
        self.track_id = track_id;
        self.heard_seconds = initial_heard.max(0.0);
        // Track playback from `start_pos` so resuming mid-track does not credit `0..start_pos`,
        // while a crossfade overlap can carry its initial heard credit forward.
        self.last_pos = Some(start_pos.max(0.0));
        self.recorded = false;
        self.taken = false;
    }

    #[cfg_attr(not(feature = "youtube-music"), allow(dead_code))]
    pub fn snapshot_for_resume(&self, key: &str) -> Option<(f64, bool)> {
        if self.track_id.as_deref() == Some(key) && !self.taken {
            Some((self.heard_seconds, self.recorded))
        } else {
            None
        }
    }

    #[cfg_attr(not(feature = "youtube-music"), allow(dead_code))]
    pub fn restore_at(&mut self, track_id: String, start_pos: f64, heard: f64, recorded: bool) {
        self.track_id = Some(track_id);
        self.heard_seconds = heard.max(0.0);
        self.last_pos = Some(start_pos.max(0.0));
        self.recorded = recorded;
        self.taken = false;
    }

    /// Listening time needed: the play threshold less one poll gap, since the polls never land
    /// exactly on the end (short tracks have to be heard in full, which the summed poll deltas never
    /// reach).
    fn needed(duration: f64) -> f64 {
        let full = PlayStats::threshold(duration);
        (full - Self::POLL_SLACK_S).max(full * 0.5)
    }

    /// The longest position poll interval (power-saver tier).
    const POLL_SLACK_S: f64 = 1.0;

    /// Accumulates active listening time without letting seeks trigger spurious play counts.
    pub fn on_time_pos(&mut self, pos: f64, duration: f64, is_playing: bool) -> Option<String> {
        let id = self.track_id.as_ref()?;
        if !is_playing {
            self.last_pos = Some(pos);
            return None;
        }
        // Keep accumulating after the play was counted: the listen history wants the full time.
        if let Some(prev) = self.last_pos {
            let delta = pos - prev;
            if delta > 0.0 && delta <= 2.5 {
                self.heard_seconds += delta;
            }
        }
        self.last_pos = Some(pos);
        if !self.recorded && self.heard_seconds >= Self::needed(duration) {
            self.recorded = true;
            Some(id.clone())
        } else {
            None
        }
    }

    /// `(track_id, heard_seconds)` of the current play iff it was counted and not yet taken.
    pub fn take_finished(&mut self) -> Option<(String, f64)> {
        if !self.recorded || self.taken {
            return None;
        }
        self.taken = true;
        Some((self.track_id.clone()?, self.heard_seconds))
    }
}

#[cfg(test)]
mod play_tracker_tests {
    use super::*;

    /// Plays `secs` seconds of a 100 s track in 1 s polls, returning how often a play was counted.
    fn play(t: &mut PlayTracker, from: f64, secs: u32) -> usize {
        let mut counted = 0;
        for i in 1..=secs {
            if t.on_time_pos(from + i as f64, 100.0, true).is_some() {
                counted += 1;
            }
        }
        counted
    }

    #[test]
    fn counts_once_and_keeps_accumulating() {
        let mut t = PlayTracker::default();
        t.reset(Some("/a.flac".into()));
        assert!(t.take_finished().is_none());
        assert_eq!(play(&mut t, 0.0, 80), 1);
        let (id, heard) = t.take_finished().unwrap();
        assert_eq!(id, "/a.flac");
        assert!((heard - 80.0).abs() < 1e-6);
        // Already taken.
        assert!(t.take_finished().is_none());
        // Time after the count still accumulates, but the play is not counted again.
        assert_eq!(play(&mut t, 80.0, 10), 0);
    }

    #[test]
    fn heard_includes_time_after_count_and_ignores_pause_and_seek() {
        let mut t = PlayTracker::default();
        t.reset(Some("/a.flac".into()));
        assert_eq!(play(&mut t, 0.0, 60), 1);
        assert!(t.on_time_pos(61.0, 100.0, false).is_none());
        // Seek (large jump) adds nothing; then 4 s more.
        t.on_time_pos(10.0, 100.0, true);
        play(&mut t, 10.0, 4);
        let (_, heard) = t.take_finished().unwrap();
        assert!((heard - 64.0).abs() < 1e-6, "heard {heard}");
    }

    #[test]
    fn reset_clears_taken_and_unrecorded_play_is_not_finished() {
        let mut t = PlayTracker::default();
        t.reset(Some("/a.flac".into()));
        play(&mut t, 0.0, 5);
        assert!(t.take_finished().is_none());
        play(&mut t, 5.0, 75);
        assert!(t.take_finished().is_some());
        t.reset(Some("/b.flac".into()));
        play(&mut t, 0.0, 80);
        assert_eq!(t.take_finished().unwrap().0, "/b.flac");
    }
}

#[cfg(test)]
mod queue_isolation_tests {
    use super::*;
    use azurose_core::YtmTrack;

    fn local(id: &str) -> PlayableTrack {
        PlayableTrack::Local(Track {
            id: id.to_owned(),
            title: id.to_owned(),
            artist: "Artist".to_owned(),
            album: "Album".to_owned(),
            duration: 180.0,
            file_path: id.to_owned(),
            track_number: 1,
            disc_number: 1,
            codec: "FLAC".to_owned(),
            sample_rate: 44100,
            bits_per_sample: 16,
            channels: 2,
            bitrate_kbps: 0,
            cover_thumb_path: None,
            cover_full_path: None,
        })
    }

    fn ytm(vid: &str) -> PlayableTrack {
        PlayableTrack::YouTubeMusic(YtmTrack::new(
            vid, "YTM", "Artist", "Album", 200.0, None, None, None, None,
        ))
    }

    #[test]
    fn session_serialization_strips_ytm_and_zeros_position_when_ytm_current() {
        let mut q = PlaybackQueue::default();
        q.set_queue(
            vec![
                local("/m/1.flac"),
                ytm("dQw4w9WgXcQ"),
                local("/m/2.flac"),
            ],
            Some(1),
        );

        assert!(q.all_track_ids().iter().all(|id| !id.starts_with("ytm:")));
        assert_eq!(q.all_track_ids().len(), 2);

        let (state, active, orig) = q.to_session(87.5);
        assert_eq!(state.current_id, None);
        assert_eq!(state.index, -1);
        assert_eq!(state.position, 0.0);
        assert_eq!(active, vec!["/m/1.flac", "/m/2.flac"]);
        assert!(orig.is_empty());

        // Switching to the second local track stores local-only index (1, not 2).
        q.jump_to(2);
        let state_local = q.session_state(42.0);
        assert_eq!(state_local.current_id.as_deref(), Some("/m/2.flac"));
        assert_eq!(state_local.index, 1);
        assert_eq!(state_local.position, 42.0);
    }

    #[test]
    fn remove_ytm_tracks_preserves_local_current_or_reports_removed() {
        let mut q = PlaybackQueue::default();
        q.set_queue(
            vec![
                ytm("aaaaaaaaaaa"),
                local("/m/1.flac"),
                ytm("bbbbbbbbbbb"),
                local("/m/2.flac"),
            ],
            Some(3),
        );
        let (changed, cur_removed) = q.remove_ytm_tracks();
        assert!(changed && !cur_removed);
        assert_eq!(q.tracks().len(), 2);
        assert_eq!(q.index(), Some(1));
        assert_eq!(q.current().unwrap().local_id(), Some("/m/2.flac"));

        let mut q2 = PlaybackQueue::default();
        q2.set_queue(vec![local("/m/1.flac"), ytm("aaaaaaaaaaa")], Some(1));
        let (changed2, cur_removed2) = q2.remove_ytm_tracks();
        assert!(changed2 && cur_removed2);
        assert_eq!(q2.tracks().len(), 1);
        assert_eq!(q2.index(), None);
    }

    #[test]
    fn append_auto_adds_at_tail_without_marking_hand_queued() {
        let mut q = PlaybackQueue::default();
        q.set_queue(
            vec![
                ytm("aaaaaaaaaaa"),
                ytm("bbbbbbbbbbb"),
                ytm("ccccccccccc"),
            ],
            Some(1),
        );
        assert!(!q.append_auto(vec![ytm("ddddddddddd"), ytm("eeeeeeeeeee")]));
        assert_eq!(q.hand_len(), 0);
        let vids: Vec<&str> = q
            .tracks()
            .iter()
            .map(|t| t.ytm_track().unwrap().video_id.as_str())
            .collect();
        assert_eq!(
            vids,
            vec![
                "aaaaaaaaaaa",
                "bbbbbbbbbbb",
                "ccccccccccc",
                "ddddddddddd",
                "eeeeeeeeeee"
            ]
        );
    }
}
