//! Fixtures shared by the session tests: library lookups, fixture readers and a restore helper.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use azurose_core::{SessionState, Track};

use super::base::mk_track;
use crate::protocol::types::RepeatMode;
use crate::queue::PlaybackQueue;

/// Albums A (four tracks) and B (three tracks), as the Android fixtures had them.
pub(crate) fn library() -> Vec<Track> {
    ["/a/1", "/a/2", "/a/3", "/a/4", "/b/1", "/b/2", "/b/3"]
        .iter()
        .map(|id| {
            mk_track(id, id.get(1..2).unwrap(), 200.0)
                .local_track()
                .cloned()
                .unwrap()
        })
        .collect()
}

pub(crate) fn track_map(tracks: &[Track]) -> HashMap<&str, &Track> {
    tracks.iter().map(|t| (t.id.as_str(), t)).collect()
}

pub(crate) fn state(
    current_id: Option<&str>,
    index: i32,
    shuffle: bool,
    repeat: RepeatMode,
) -> SessionState {
    SessionState {
        current_id: current_id.map(str::to_owned),
        index,
        position: 0.0,
        shuffle,
        repeat_mode: repeat.as_i32(),
        ..SessionState::default()
    }
}

pub(crate) fn owned(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|s| (*s).to_owned()).collect()
}

pub(crate) fn fixture_dir(set: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../contracts/fixtures")
        .join(set)
}

pub(crate) fn fixture_text(set: &str, file: &str) -> String {
    let path = fixture_dir(set).join(file);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

pub(crate) fn fixture_ids(set: &str, file: &str) -> Vec<String> {
    serde_json::from_str(&fixture_text(set, file)).expect("fixture id list is JSON")
}

pub(crate) fn session_json(text: &str) -> SessionState {
    serde_json::from_str(text).expect("fixture session state is JSON")
}

pub(crate) fn fixture_state(set: &str) -> SessionState {
    session_json(&fixture_text(set, "app/native-session.json"))
}

/// One local track per fixture id, in fixture order (deduplicated).
pub(crate) fn tracks_for(ids: &[String]) -> Vec<Track> {
    let mut seen = HashSet::new();
    ids.iter()
        .filter(|id| seen.insert((*id).clone()))
        .map(|id| {
            mk_track(id, "Fixture", 200.0)
                .local_track()
                .cloned()
                .unwrap()
        })
        .collect()
}

pub(crate) fn restore(
    tracks: &[Track],
    state: &SessionState,
    source: &[String],
    original: Option<&[String]>,
    user: Option<&[String]>,
) -> (PlaybackQueue, Option<String>) {
    let map = track_map(tracks);
    let mut q = PlaybackQueue::default();
    let current = q.restore_session(&map, state, source, original, user);
    (q, current.map(|restored| restored.track.runtime_key().to_owned()))
}
