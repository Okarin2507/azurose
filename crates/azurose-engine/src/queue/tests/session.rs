//! Session mapping: 1.0 migration and the two-section save/restore mapping.
//! Ported from `legacy/android/rust/azurose-core/src/playback/tests.rs` (session tests), extended
//! for `native-queue-user.json` (WP3.2 step 4). The 2.0 fixture and tolerance tests live in
//! `session_v2.rs`.

use std::collections::HashSet;
use std::fs;

use azurose_core::{PlayableTrack, SessionStore};

use super::base::*;
use super::session_base::*;
use crate::protocol::types::{QueueRef, RepeatMode, SourceDescriptor};
use crate::queue::PlaybackQueue;
use crate::test_util;

const DESKTOP: &str = "desktop-1.0.0";
const ANDROID: &str = "android-1.0.1";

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
            None,
        )
        .expect("restored current track");
    assert_eq!(restored.track.runtime_key(), "/a/3");
    assert_eq!(
        ids(&q),
        saved.iter().map(String::as_str).collect::<Vec<_>>()
    );
    assert!(q.play_next_len() == 0, "the user section starts empty");

    let saved_session = q.to_session(12.0);
    assert_eq!(saved_session.source_ids, saved);
    assert_eq!(saved_session.original_ids, orig);
    assert!(saved_session.user_ids.is_empty());

    q.set_shuffle(false);
    assert_eq!(ids(&q), orig.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(q.current_ref(), Some(QueueRef::Source(2)));
    // Not shuffling: no queue from before is saved.
    assert!(q.to_session(0.0).original_ids.is_empty());

    // Without a saved original queue, turning shuffle off keeps the active tracks as they are.
    let mut q = PlaybackQueue::default();
    q.restore_session(
        &map,
        &state(Some("/a/3"), 0, true, RepeatMode::Off),
        &saved,
        None,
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
        None,
    );
    assert_eq!(q.current_ref(), Some(QueueRef::Source(0)));

    // Missing ids are skipped by the library reconcile, which is what the caller runs next.
    let mut q = PlaybackQueue::default();
    assert!(
        q.restore_session(&map, &state(None, -1, false, RepeatMode::Off), &[], None, None)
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
    let saved = q.to_session(42.0);
    assert_eq!(saved.source_ids, ["/m/1.flac", "/m/2.flac"]);
    assert!(saved.original_ids.is_empty());
    assert!(saved.user_ids.is_empty());
    assert_eq!(
        (
            saved.state.current_id.as_deref(),
            saved.state.index,
            saved.state.position
        ),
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
        None,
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
fn a_user_current_is_saved_with_its_section_and_the_source_cursor() {
    let tracks = library();
    let map = track_map(&tracks);
    let album: Vec<_> = ["/a/1", "/a/2", "/a/3"]
        .iter()
        .map(|id| (*map.get(*id).unwrap()).clone())
        .map(PlayableTrack::Local)
        .collect();
    let mut q = PlaybackQueue::default();
    q.set_source(Default::default(), album, Some(0), None);
    q.insert_play_next(vec![mk_track("/u/1", "U", 200.0)]);
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "/u/1");

    let state = q.session_state(5.0);
    assert_eq!(state.current_id.as_deref(), Some("/u/1"));
    assert_eq!(state.current_section.as_deref(), Some("user"));
    assert_eq!(state.source_cursor, Some(0));
    assert_eq!(state.user_pos, Some(1));
    assert_eq!(state.index, 0);
    assert_eq!(state.position, 5.0);

    let saved = q.to_session(5.0);
    assert_eq!(saved.source_ids, ["/a/1", "/a/2", "/a/3"]);
    assert_eq!(saved.user_ids, ["/u/1"]);
}

// ---------------------------------------------------------------------------------------------
// 1.0 migration
// ---------------------------------------------------------------------------------------------

#[test]
fn desktop_1_0_fixture_migrates_to_the_source_with_an_empty_user_section() {
    let ids = fixture_ids(DESKTOP, "app/native-queue.json");
    let orig = fixture_ids(DESKTOP, "app/native-queue-original.json");
    let state = fixture_state(DESKTOP);
    let tracks = tracks_for(&ids);
    let (q, current) = restore(&tracks, &state, &ids, Some(&orig), None);

    assert_eq!(q.source_len(), 11);
    assert_eq!(q.play_next_len(), 0);
    assert_eq!(q.current_ref(), Some(QueueRef::Source(3)));
    assert_eq!(current.as_deref(), state.current_id.as_deref());
    assert_eq!(q.source.cursor, 3);
    assert!(q.shuffle());
    assert_eq!(q.repeat(), RepeatMode::All);
    assert_eq!(q.source_descriptor(), &SourceDescriptor::default());

    let saved = q.to_session(state.position);
    assert_eq!(saved.source_ids, ids);
    assert_eq!(saved.original_ids, orig);
    assert!(saved.user_ids.is_empty());
    assert_eq!(saved.state.index, 3);
    // A session a 1.0 build could have written carries no 2.0 key.
    assert_eq!(saved.state.current_section, None);
    assert_eq!(saved.state.source_cursor, None);
    assert_eq!(saved.state.user_pos, None);
    assert_eq!(saved.state.source_kind, None);
    assert_eq!(saved.state.source_title, None);
    assert_eq!(saved.state.source_key, None);
    assert_eq!(saved.state.source_boundary, None);
}

#[test]
fn android_1_0_fixture_migrates_to_the_source_with_an_empty_user_section() {
    let ids = fixture_ids(ANDROID, "app/native-queue.json");
    let orig = fixture_ids(ANDROID, "app/native-queue-original.json");
    let state = fixture_state(ANDROID);
    // The frozen app saved `Index: 1` while `CurrentId` sits at slot 3 of the saved order. Its
    // restore follows `CurrentId` first (`queue.rs:759-771`), so in-place upgrade resumes the same
    // track; the expected number here is 3, not the fixture's Index.
    assert_eq!(state.index, 1);
    let tracks = tracks_for(&ids);
    let (q, _) = restore(&tracks, &state, &ids, Some(&orig), None);
    assert_eq!(q.source_len(), 4);
    assert_eq!(q.play_next_len(), 0);
    assert_eq!(q.current_ref(), Some(QueueRef::Source(3)));
    assert_eq!(q.source.cursor, 3);
    assert!(q.shuffle());
    assert_eq!(q.repeat(), RepeatMode::All);

    // With the current id gone (a removed file), the 1.0 `Index` fallback is what remains: 1.
    let mut lost = state.clone();
    lost.current_id = Some("/gone".to_owned());
    let (q, _) = restore(&tracks, &lost, &ids, Some(&orig), None);
    assert_eq!(q.current_ref(), Some(QueueRef::Source(1)));
    assert_eq!(q.play_next_len(), 0);
}

#[test]
fn legacy_session_round_trips_through_a_save_as_exactly_1_0() {
    let (_guard, dir) = test_util::app_dir("session-legacy-idempotent");
    let ids = fixture_ids(DESKTOP, "app/native-queue.json");
    let orig = fixture_ids(DESKTOP, "app/native-queue-original.json");
    let state = fixture_state(DESKTOP);
    let tracks = tracks_for(&ids);

    let (q, _) = restore(&tracks, &state, &ids, Some(&orig), None);
    let first = q.to_session(state.position);
    SessionStore::save_queue(&first.source_ids);
    SessionStore::save_original_queue(&first.original_ids);
    SessionStore::save_user_queue(&first.user_ids);
    SessionStore::save_state(&first.state);

    // The new build writes the old files back byte for byte, plus an empty user queue.
    assert_eq!(
        fs::read_to_string(SessionStore::state_path()).unwrap(),
        fixture_text(DESKTOP, "app/native-session.json")
    );
    assert_eq!(
        fs::read_to_string(SessionStore::queue_path()).unwrap(),
        fixture_text(DESKTOP, "app/native-queue.json")
    );
    assert_eq!(
        fs::read_to_string(SessionStore::original_queue_path()).unwrap(),
        fixture_text(DESKTOP, "app/native-queue-original.json")
    );
    assert_eq!(
        fs::read_to_string(SessionStore::user_queue_path()).unwrap(),
        "[]"
    );

    // Reload and restore again: the same state comes back (idempotent migration).
    let (reloaded, reloaded_ids) = SessionStore::load().expect("re-saved session");
    let reloaded_orig = SessionStore::load_original_queue();
    let reloaded_user = SessionStore::load_user_queue();
    let (q2, current) = restore(
        &tracks,
        &reloaded,
        &reloaded_ids,
        reloaded_orig.as_deref(),
        reloaded_user.as_deref(),
    );
    assert_eq!(current.as_deref(), state.current_id.as_deref());
    assert_eq!(q2.current_ref(), Some(QueueRef::Source(3)));
    assert_eq!(q2.source_len(), 11);
    assert_eq!(q2.play_next_len(), 0);
    let second = q2.to_session(state.position);
    assert_eq!(
        serde_json::to_string(&second.state).unwrap(),
        serde_json::to_string(&first.state).unwrap()
    );
    assert_eq!(second.source_ids, first.source_ids);
    assert_eq!(second.original_ids, first.original_ids);
    assert_eq!(second.user_ids, first.user_ids);
    drop(dir);
}
