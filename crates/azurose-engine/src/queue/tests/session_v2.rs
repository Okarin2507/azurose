//! 2.0 session format: the hand-written `session-v2` fixture round trip and the tolerant loader
//! (missing ids, a missing user current, out-of-range values).

use std::fs;

use azurose_core::SessionStore;

use super::base::*;
use super::session_base::*;
use crate::protocol::types::{QueueRef, RepeatMode, SourceDescriptor, SourceKind};
use crate::queue::PlaybackQueue;
use crate::test_util;

const SESSION_V2: &str = "session-v2";

#[test]
fn session_v2_fixture_restores_the_two_sections_and_re_saves_byte_identically() {
    let ids = fixture_ids(SESSION_V2, "native-queue.json");
    let orig = fixture_ids(SESSION_V2, "native-queue-original.json");
    let user = fixture_ids(SESSION_V2, "native-queue-user.json");
    let state = session_json(&fixture_text(SESSION_V2, "native-session.json"));
    let mut all = ids.clone();
    all.extend(orig.iter().cloned());
    all.extend(user.iter().cloned());
    let tracks = tracks_for(&all);

    let (q, current) = restore(&tracks, &state, &ids, Some(&orig), Some(&user));
    assert_eq!(current.as_deref(), Some(user[1].as_str()));
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(1)));
    assert_eq!(q.play_next_pos(), 2);
    assert_eq!(q.source.cursor, 1);
    assert_eq!(q.source.user_boundary, 2);
    assert_eq!(q.source_len(), 3);
    assert_eq!(
        user_ids(&q),
        user.iter().map(String::as_str).collect::<Vec<_>>()
    );
    assert!(q.shuffle());
    assert_eq!(q.repeat(), RepeatMode::One);
    assert_eq!(
        q.source_descriptor(),
        &SourceDescriptor {
            kind: SourceKind::Album,
            title: Some("Square Roots".to_owned()),
            key: Some("square-roots".to_owned()),
        }
    );

    let (_guard, dir) = test_util::app_dir("session-v2-roundtrip");
    let saved = q.to_session(state.position);
    SessionStore::save_queue(&saved.source_ids);
    SessionStore::save_original_queue(&saved.original_ids);
    SessionStore::save_user_queue(&saved.user_ids);
    SessionStore::save_state(&saved.state);

    // Field order is controlled by `SessionState`, so the whole set is byte-identical.
    assert_eq!(
        fs::read_to_string(SessionStore::state_path()).unwrap(),
        fixture_text(SESSION_V2, "native-session.json")
    );
    assert_eq!(
        fs::read_to_string(SessionStore::queue_path()).unwrap(),
        fixture_text(SESSION_V2, "native-queue.json")
    );
    assert_eq!(
        fs::read_to_string(SessionStore::original_queue_path()).unwrap(),
        fixture_text(SESSION_V2, "native-queue-original.json")
    );
    assert_eq!(
        fs::read_to_string(SessionStore::user_queue_path()).unwrap(),
        fixture_text(SESSION_V2, "native-queue-user.json")
    );

    // The written files restore to the same two-section state.
    let (reloaded, reloaded_ids) = SessionStore::load().expect("re-saved session");
    let reloaded_orig = SessionStore::load_original_queue();
    let reloaded_user = SessionStore::load_user_queue();
    let (q2, current2) = restore(
        &tracks,
        &reloaded,
        &reloaded_ids,
        reloaded_orig.as_deref(),
        reloaded_user.as_deref(),
    );
    assert_eq!(current2, current);
    assert_eq!(q2.current_ref(), q.current_ref());
    assert_eq!(q2.play_next_pos(), q.play_next_pos());
    assert_eq!(q2.source.cursor, q.source.cursor);
    assert_eq!(q2.source.user_boundary, q.source.user_boundary);
    assert_eq!(q2.repeat(), q.repeat());
    assert_eq!(
        serde_json::to_string(&q2.to_session(state.position).state).unwrap(),
        serde_json::to_string(&saved.state).unwrap()
    );
    drop(dir);
}

#[test]
fn an_explicit_source_boundary_round_trips_when_it_differs_from_the_default() {
    let tracks = library();
    let ids = owned(&["/a/1", "/a/2", "/a/3"]);
    let user = owned(&["/b/1", "/b/2"]);
    let mut state = state(Some("/a/3"), 2, false, RepeatMode::Off);
    state.current_section = Some("source".to_owned());
    state.source_cursor = Some(2);
    state.source_boundary = Some(1);
    state.user_pos = Some(2);

    let (q, current) = restore(&tracks, &state, &ids, None, Some(&user));
    assert_eq!(current.as_deref(), Some("/a/3"));
    assert_eq!(q.current_ref(), Some(QueueRef::Source(2)));
    assert_eq!(q.play_next_pos(), 2);
    assert_eq!(q.source.user_boundary, 1);

    let saved = q.to_session(0.0);
    assert_eq!(saved.state.source_boundary, Some(1));
    assert_eq!(saved.state.current_section.as_deref(), Some("source"));
    assert_eq!(saved.state.user_pos, Some(2));

    // Restoring the re-saved state keeps the user section behind the cursor.
    let (q2, _) = restore(&tracks, &saved.state, &ids, None, Some(&user));
    assert_eq!(q2.source.user_boundary, 1);
    assert_eq!(q2.current_ref(), Some(QueueRef::Source(2)));
}

#[test]
fn a_missing_user_current_falls_back_to_the_source_cursor() {
    let tracks = library();
    let ids = owned(&["/a/1", "/a/2", "/a/3"]);
    let user = owned(&["/b/1"]);
    let mut state = state(Some("/b/1"), 1, false, RepeatMode::Off);
    state.current_section = Some("user".to_owned());
    state.source_cursor = Some(1);
    state.user_pos = Some(1);

    // The saved user id is no longer in the library: the source cursor decides.
    state.current_id = Some("/gone".to_owned());
    let (q, current) = restore(&tracks, &state, &ids, None, Some(&user));
    assert_eq!(current.as_deref(), Some("/a/2"));
    assert_eq!(q.current_ref(), Some(QueueRef::Source(1)));
    // The user item is still queued and counts as already played.
    assert_eq!(q.play_next_len(), 1);
    assert_eq!(q.play_next_pos(), 1);

    // A missing user file is an empty user section, even with `CurrentSection = user`.
    let (q, current) = restore(&tracks, &state, &ids, None, None);
    assert_eq!(current.as_deref(), Some("/a/2"));
    assert_eq!(q.play_next_len(), 0);
}

#[test]
fn missing_source_ids_are_skipped_and_the_cursor_follows_the_current_id() {
    let tracks = library();
    let queue_ids = owned(&["/a/1", "/gone", "/a/3"]);
    let state = state(Some("/a/3"), 1, false, RepeatMode::Off);
    let (q, current) = restore(&tracks, &state, &queue_ids, None, None);
    assert_eq!(current.as_deref(), Some("/a/3"));
    assert_eq!(ids(&q), vec!["/a/1", "/a/3"]);
    assert_eq!(q.source.cursor, 1);
}

#[test]
fn a_user_current_that_also_sits_in_the_source_does_not_move_the_source_cursor() {
    let tracks = library();
    let queue_ids = owned(&["/a/1", "/a/2"]);
    let user = owned(&["/a/1"]);
    let mut saved = state(Some("/a/1"), 1, false, RepeatMode::Off);
    saved.current_section = Some("user".to_owned());
    saved.source_cursor = Some(1);
    saved.user_pos = Some(1);

    let (q, current) = restore(&tracks, &saved, &queue_ids, None, Some(&user));
    assert_eq!(current.as_deref(), Some("/a/1"));
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    // The copy in the user section is current; the source stays on /a/2.
    assert_eq!(q.source.cursor, 1);
}

#[test]
fn a_removed_source_track_before_the_cursor_shifts_the_saved_indices() {
    let tracks: Vec<_> = library().into_iter().filter(|t| t.id != "/a/1").collect();
    let queue_ids = owned(&["/a/1", "/a/2", "/a/3", "/a/4"]);
    let user = owned(&["/b/1"]);
    let mut saved = state(Some("/b/1"), 2, false, RepeatMode::Off);
    saved.current_section = Some("user".to_owned());
    saved.source_cursor = Some(2);
    saved.source_boundary = Some(3);
    saved.user_pos = Some(1);

    let (q, current) = restore(&tracks, &saved, &queue_ids, None, Some(&user));
    assert_eq!(current.as_deref(), Some("/b/1"));
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    assert_eq!(ids(&q), vec!["/a/2", "/a/3", "/a/4"]);
    // Saved slot 2 was /a/3; one removed id before it moves it to slot 1.
    assert_eq!(q.source.cursor, 1);
    assert_eq!(q.source.user_boundary, 2);
}

#[test]
fn out_of_range_cursor_user_pos_and_boundary_are_clamped() {
    let tracks = library();
    let ids = owned(&["/a/1", "/a/2", "/a/3"]);
    let user = owned(&["/b/1", "/b/2"]);
    let mut saved = state(None, 99, false, RepeatMode::Off);
    saved.source_cursor = Some(99);
    saved.source_boundary = Some(99);
    saved.user_pos = Some(99);

    let (q, current) = restore(&tracks, &saved, &ids, None, Some(&user));
    assert_eq!(current.as_deref(), Some("/a/3"));
    assert_eq!(q.current_ref(), Some(QueueRef::Source(2)));
    assert_eq!(q.play_next_pos(), 2);
    assert_eq!(q.source.user_boundary, 3);

    let mut saved = state(None, -3, false, RepeatMode::Off);
    saved.source_cursor = Some(-3);
    saved.source_boundary = Some(-1);
    saved.user_pos = Some(0);
    let (q, current) = restore(&tracks, &saved, &ids, None, Some(&user));
    assert_eq!(current.as_deref(), Some("/a/1"));
    assert_eq!(q.source.user_boundary, 0);
    assert_eq!(q.play_next_pos(), 0);
}

#[test]
fn an_explicit_source_cursor_wins_over_a_duplicate_current_id() {
    let tracks = library();
    // The same track sits at slot 0 and slot 2 of the saved source order.
    let ids = owned(&["/a/1", "/a/2", "/a/1"]);
    let mut saved = state(Some("/a/1"), 0, false, RepeatMode::Off);
    saved.current_section = Some("source".to_owned());
    saved.source_cursor = Some(2);

    let (q, current) = restore(&tracks, &saved, &ids, None, None);
    assert_eq!(q.source.cursor, 2, "the explicit cursor names the copy");
    assert_eq!(q.current_ref(), Some(QueueRef::Source(2)));
    assert_eq!(current.as_deref(), Some("/a/1"));

    // A 1.0 session has no cursor: `CurrentId` first keeps the first copy.
    saved.source_cursor = None;
    let (q, _) = restore(&tracks, &saved, &ids, None, None);
    assert_eq!(q.source.cursor, 0);
}

#[test]
fn a_removed_user_track_before_the_position_shifts_user_pos() {
    let tracks = library();
    let ids = owned(&["/a/1", "/a/2", "/a/3"]);
    // The played user item is gone from the library; the surviving ones are still unplayed.
    let user = owned(&["/gone", "/b/1", "/b/2"]);
    let mut saved = state(Some("/a/2"), 1, false, RepeatMode::Off);
    saved.current_section = Some("source".to_owned());
    saved.source_cursor = Some(1);
    saved.source_boundary = Some(2);
    saved.user_pos = Some(1);

    let (q, current) = restore(&tracks, &saved, &ids, None, Some(&user));
    assert_eq!(current.as_deref(), Some("/a/2"));
    assert_eq!(user_ids(&q), vec!["/b/1", "/b/2"]);
    // The missing played item does not mark the surviving first one as played.
    assert_eq!(q.play_next_pos(), 0);
    assert_eq!(q.next_auto(), Some(QueueRef::PlayNext(0)));
}

#[test]
fn a_missing_user_current_resumes_the_source_track_from_zero() {
    let tracks = library();
    let ids = owned(&["/a/1", "/a/2", "/a/3"]);
    let user = owned(&["/b/1"]);
    let mut saved = state(Some("/b/1"), 1, false, RepeatMode::Off);
    saved.current_section = Some("user".to_owned());
    saved.source_cursor = Some(1);
    saved.user_pos = Some(1);
    saved.position = 42.0;

    // The saved user current is gone: the fallback source track starts at 0.0, not at the
    // missing item's position.
    saved.current_id = Some("/gone".to_owned());
    let map = track_map(&tracks);
    let mut q = PlaybackQueue::default();
    let restored = q
        .restore_session(&map, &saved, &ids, None, Some(&user))
        .expect("source fallback");
    assert_eq!(restored.track.runtime_key(), "/a/2");
    assert_eq!(restored.position_s, 0.0);

    // A source current keeps its saved position.
    saved.current_section = Some("source".to_owned());
    saved.current_id = Some("/a/2".to_owned());
    let mut q = PlaybackQueue::default();
    let restored = q
        .restore_session(&map, &saved, &ids, None, Some(&user))
        .expect("source current");
    assert_eq!(restored.track.runtime_key(), "/a/2");
    assert_eq!(restored.position_s, 42.0);
}
