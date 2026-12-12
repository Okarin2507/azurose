//! Session mapping: the source round-trips exactly as the old flat files did; the user section is
//! not persisted yet (WP3.2 step 4).
//! Ported from `legacy/android/rust/azurose-core/src/playback/tests.rs` (session tests).

use std::collections::{HashMap, HashSet};

use azurose_core::{SessionState, Track};

use super::base::*;
use crate::protocol::types::{QueueRef, RepeatMode};
use crate::queue::PlaybackQueue;

/// Albums A (four tracks) and B (three tracks), as the Android fixtures had them.
fn library() -> Vec<Track> {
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

fn track_map(tracks: &[Track]) -> HashMap<&str, &Track> {
    tracks.iter().map(|t| (t.id.as_str(), t)).collect()
}

fn state(current_id: Option<&str>, index: i32, shuffle: bool, repeat: RepeatMode) -> SessionState {
    SessionState {
        current_id: current_id.map(str::to_owned),
        index,
        position: 0.0,
        shuffle,
        repeat_mode: repeat.as_i32(),
        extra: Default::default(),
    }
}

fn owned(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn restored_shuffled_session_keeps_the_order_and_restores_it_when_off() {
    let tracks = library();
    let map = track_map(&tracks);
    let saved = owned(&["/a/3", "/a/1", "/a/4", "/a/2"]);
    let orig = owned(&["/a/1", "/a/2", "/a/3", "/a/4"]);
    let mut q = PlaybackQueue::default();
    let restored = q
        .restore_session(
            &map,
            &state(Some("/a/3"), 0, true, RepeatMode::Off),
            &saved,
            Some(&orig),
        )
        .expect("restored current track");
    assert_eq!(restored.runtime_key(), "/a/3");
    assert_eq!(
        ids(&q),
        saved.iter().map(String::as_str).collect::<Vec<_>>()
    );
    assert!(q.play_next_len() == 0, "the user section starts empty");

    let (_, active, original) = q.to_session(12.0);
    assert_eq!(active, saved);
    assert_eq!(original, orig);

    q.set_shuffle(false);
    assert_eq!(ids(&q), orig.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(q.current_ref(), Some(QueueRef::Source(2)));
    // Not shuffling: no queue from before is saved.
    assert!(q.to_session(0.0).2.is_empty());

    // Without a saved original queue, turning shuffle off keeps the active tracks as they are.
    let mut q = PlaybackQueue::default();
    q.restore_session(
        &map,
        &state(Some("/a/3"), 0, true, RepeatMode::Off),
        &saved,
        None,
    );
    q.set_shuffle(false);
    assert_eq!(
        ids(&q),
        saved.iter().map(String::as_str).collect::<Vec<_>>()
    );
}

#[test]
fn restore_falls_back_to_the_saved_index_then_to_the_first_track() {
    let tracks = library();
    let map = track_map(&tracks);
    let saved = owned(&["/a/1", "/a/2", "/a/3"]);
    let mut q = PlaybackQueue::default();
    q.restore_session(
        &map,
        &state(Some("/gone"), 2, false, RepeatMode::All),
        &saved,
        None,
    );
    assert_eq!(q.current_ref(), Some(QueueRef::Source(2)));
    assert_eq!(q.repeat(), RepeatMode::All);

    let mut q = PlaybackQueue::default();
    q.restore_session(
        &map,
        &state(Some("/gone"), 99, false, RepeatMode::Off),
        &saved,
        None,
    );
    assert_eq!(q.current_ref(), Some(QueueRef::Source(0)));

    // Missing ids are skipped by the library reconcile, which is what the caller runs next.
    let mut q = PlaybackQueue::default();
    assert!(
        q.restore_session(&map, &state(None, -1, false, RepeatMode::Off), &[], None)
            .is_none()
    );
    assert_eq!(q.current_ref(), None);
}

#[test]
fn session_keeps_library_tracks_only_and_zeroes_a_streamed_current() {
    let mut q = PlaybackQueue::default();
    q.set_source(
        Default::default(),
        vec![
            ytm("aaaaaaaaaaa"),
            mk_track("/m/1.flac", "A", 200.0),
            ytm("bbbbbbbbbbb"),
            mk_track("/m/2.flac", "A", 200.0),
        ],
        Some(3),
        None,
    );
    let (state, active, original) = q.to_session(42.0);
    assert_eq!(active, ["/m/1.flac", "/m/2.flac"]);
    assert!(original.is_empty());
    assert_eq!(
        (state.current_id.as_deref(), state.index, state.position),
        (Some("/m/2.flac"), 1, 42.0)
    );
    assert!(q.all_track_ids().iter().all(|id| !id.starts_with("ytm:")));

    q.jump_to(QueueRef::Source(2));
    let state = q.session_state(42.0);
    assert_eq!(
        (state.current_id, state.index, state.position),
        (None, -1, 0.0)
    );
}

#[test]
fn all_track_ids_includes_tracks_only_in_the_original_order() {
    let tracks = library();
    let map = track_map(&tracks);
    // A restored shuffled session whose active order lost /a/2 while the order from before still
    // holds it.
    let active = owned(&["/a/3", "/a/1"]);
    let orig = owned(&["/a/1", "/a/2", "/a/3"]);
    let mut q = PlaybackQueue::default();
    q.restore_session(
        &map,
        &state(Some("/a/3"), 0, true, RepeatMode::Off),
        &active,
        Some(&orig),
    );
    assert!(ids(&q).iter().all(|t| *t != "/a/2"));
    assert_eq!(
        q.all_track_ids(),
        HashSet::from(["/a/1".to_owned(), "/a/2".to_owned(), "/a/3".to_owned()])
    );

    let drop: HashSet<String> = ["/a/2".to_owned()].into_iter().collect();
    let (changed, current_removed) = q.remove_tracks_by_id(&drop);
    assert!(changed && !current_removed);
    assert_eq!(
        q.all_track_ids(),
        HashSet::from(["/a/1".to_owned(), "/a/3".to_owned()])
    );
    q.set_shuffle(false);
    assert_eq!(ids(&q), vec!["/a/1", "/a/3"]);
}

#[test]
fn session_describes_the_source_while_a_user_item_plays() {
    let tracks = library();
    let map = track_map(&tracks);
    let album: Vec<_> = ["/a/1", "/a/2", "/a/3"]
        .iter()
        .map(|id| (*map.get(*id).unwrap()).clone())
        .map(azurose_core::PlayableTrack::Local)
        .collect();
    let mut q = PlaybackQueue::default();
    q.set_source(Default::default(), album, Some(0), None);
    q.insert_play_next(vec![mk_track("/u/1", "U", 200.0)]);
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "/u/1");

    // TODO(step4): the user section is not persisted yet; the source cursor stands in for it.
    let state = q.session_state(5.0);
    assert_eq!(state.current_id.as_deref(), Some("/a/1"));
    assert_eq!(state.index, 0);
    assert_eq!(state.position, 5.0);
    let (_, active, _) = q.to_session(5.0);
    assert_eq!(active, ["/a/1", "/a/2", "/a/3"]);
}
