//! Two-section semantics (O-15): a new source keeps the user section, repeat and shuffle scope,
//! cross-section moves, empty-player inserts and prev/next across the section boundary.

use super::base::*;
use crate::protocol::types::{QueueRef, RepeatMode, SourceDescriptor, SourceKind};
use crate::queue::MoveResult;
use crate::queue::PlaybackQueue;

fn album(title: &str, ids: &[&str]) -> (SourceDescriptor, Vec<azurose_core::PlayableTrack>) {
    let descriptor = SourceDescriptor {
        kind: SourceKind::Album,
        title: Some(title.to_owned()),
        key: None,
    };
    (
        descriptor,
        ids.iter().map(|id| mk_track(id, title, 200.0)).collect(),
    )
}

#[test]
fn play_source_keeps_user_items_and_plays_them_after_the_start_track() {
    let mut q = PlaybackQueue::default();
    let (source_a, tracks_a) = album("A", &["a1", "a2", "a3"]);
    q.set_source(source_a, tracks_a, Some(0), None);
    q.insert_play_next(vec![mk_track("u1", "U", 200.0)]);
    q.insert_into_queue(vec![mk_track("u2", "U", 200.0)]);
    assert_eq!(upcoming(&q), vec!["u1", "u2", "a2", "a3"]);

    // Playing another album keeps the inserted tracks; the new start track plays immediately.
    let (source_b, tracks_b) = album("B", &["b1", "b2", "b3"]);
    q.set_source(source_b, tracks_b, Some(0), None);
    assert_eq!(q.current().unwrap().runtime_key(), "b1");
    assert_eq!(user_ids(&q), vec!["u1", "u2"]);
    assert_eq!(q.play_next_pos(), 0);
    assert_eq!(upcoming(&q), vec!["u1", "u2", "b2", "b3"]);
}

#[test]
fn repeat_one_loops_the_current_track_in_either_section() {
    let mut q = PlaybackQueue::default();
    q.set_source(
        SourceDescriptor::default(),
        vec![mk_track("a1", "A", 200.0), mk_track("a2", "A", 200.0)],
        Some(0),
        None,
    );
    q.insert_play_next(vec![mk_track("u1", "U", 200.0)]);
    q.set_repeat(RepeatMode::One);
    // The source track loops instead of moving on to the user item.
    assert_eq!(q.next_auto(), Some(QueueRef::Source(0)));
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "a1");

    // A manual skip ignores repeat-one and reaches the user item, which then loops too.
    assert_eq!(q.step_next(false).unwrap().runtime_key(), "u1");
    assert_eq!(q.next_auto(), Some(QueueRef::PlayNext(0)));
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "u1");
    assert_eq!(q.play_next_pos(), 1);

    // And the source still loops.
    q.jump_to(QueueRef::Source(1));
    assert_eq!(q.next_auto(), Some(QueueRef::Source(1)));
}

#[test]
fn repeat_all_wraps_the_source_and_never_replays_user_items() {
    let mut q = PlaybackQueue::default();
    q.set_source(
        SourceDescriptor::default(),
        vec![mk_track("a1", "A", 200.0), mk_track("a2", "A", 200.0)],
        Some(0),
        None,
    );
    q.insert_into_queue(vec![mk_track("u1", "U", 200.0)]);
    q.set_repeat(RepeatMode::All);
    assert_eq!(upcoming(&q), vec!["u1", "a2"]);
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "u1");
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "a2");
    assert_eq!(q.next_auto(), Some(QueueRef::Source(0)));
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "a1");
    // Around again, still never the user item.
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "a2");
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "a1");
}

#[test]
fn shuffle_toggles_leave_the_user_section_untouched() {
    let mut q = PlaybackQueue::default();
    q.set_source(
        SourceDescriptor::default(),
        vec![
            mk_track("a1", "A", 200.0),
            mk_track("a2", "A", 200.0),
            mk_track("a3", "A", 200.0),
            mk_track("a4", "A", 200.0),
        ],
        Some(0),
        None,
    );
    q.insert_play_next(vec![mk_track("u1", "U", 200.0), mk_track("u2", "U", 200.0)]);
    q.step_next(true);
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));

    q.set_shuffle(true);
    assert_eq!(user_ids(&q), vec!["u1", "u2"]);
    assert_eq!(q.play_next_pos(), 1);
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));

    q.set_shuffle(false);
    assert_eq!(user_ids(&q), vec!["u1", "u2"]);
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    assert_eq!(order(&q), "a1 a2 a3 a4");
    // The source resumes right after the track the user section sits behind.
    assert_eq!(upcoming(&q), vec!["u2", "a2", "a3", "a4"]);
}

#[test]
fn a_source_item_dropped_into_play_next_becomes_a_user_item() {
    let mut q = PlaybackQueue::default();
    q.set_source(
        SourceDescriptor::default(),
        vec![
            mk_track("a1", "A", 200.0),
            mk_track("a2", "A", 200.0),
            mk_track("a3", "A", 200.0),
            mk_track("a4", "A", 200.0),
        ],
        Some(1),
        None,
    );
    q.insert_into_queue(vec![mk_track("u1", "U", 200.0), mk_track("u2", "U", 200.0)]);
    assert_eq!(upcoming(&q), vec!["u1", "u2", "a3", "a4"]);

    assert_eq!(
        q.move_in_queue(QueueRef::Source(3), QueueRef::PlayNext(1)),
        MoveResult::Moved
    );
    assert_eq!(order(&q), "a1 a2 a3");
    assert_eq!(user_ids(&q), vec!["u1", "a4", "u2"]);
    assert_eq!(q.current_ref(), Some(QueueRef::Source(1)));
    assert_eq!(q.play_next_pos(), 0);
    assert_eq!(upcoming(&q), vec!["u1", "a4", "u2", "a3"]);
}

#[test]
fn moving_the_current_source_item_into_play_next_keeps_it_current() {
    let mut q = queue_of(4, 1); // t2 playing
    q.insert_into_queue(vec![mk_track("u1", "U", 200.0)]);
    assert_eq!(
        q.move_in_queue(QueueRef::Source(1), QueueRef::PlayNext(0)),
        MoveResult::Moved
    );
    assert_eq!(order(&q), "t1 t3 t4");
    assert_eq!(user_ids(&q), vec!["t2", "u1"]);
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    assert_eq!(q.current().unwrap().runtime_key(), "t2");
    assert_eq!(q.play_next_pos(), 1);
    assert_eq!(q.next_auto(), Some(QueueRef::PlayNext(1)));
}

#[test]
fn a_play_next_item_dropped_into_the_source_joins_the_source_context() {
    let mut q = queue_of(3, 0); // t1 playing
    q.insert_play_next(vec![mk_track("u1", "U", 200.0), mk_track("u2", "U", 200.0)]);
    assert_eq!(q.play_next_pos(), 0);
    assert_eq!(upcoming(&q), vec!["u1", "u2", "t2", "t3"]);

    // Dropped after the user section's insertion gap: it becomes a source track there.
    assert_eq!(
        q.move_in_queue(QueueRef::PlayNext(1), QueueRef::Source(2)),
        MoveResult::Moved
    );
    assert_eq!(order(&q), "t1 t2 u2 t3");
    assert_eq!(user_ids(&q), vec!["u1"]);
    assert_eq!(q.current_ref(), Some(QueueRef::Source(0)));
    assert_eq!(q.next_auto(), Some(QueueRef::PlayNext(0)));
    assert_eq!(upcoming(&q), vec!["u1", "t2", "u2", "t3"]);

    // Dropped at the gap (index 1): the gap moves behind it, so it plays before the user items.
    assert_eq!(
        q.move_in_queue(QueueRef::PlayNext(0), QueueRef::Source(1)),
        MoveResult::Moved
    );
    assert_eq!(order(&q), "t1 u1 t2 u2 t3");
    assert_eq!(user_ids(&q), Vec::<&str>::new());
    assert_eq!(q.current_ref(), Some(QueueRef::Source(0)));
    assert_eq!(q.next_auto(), Some(QueueRef::Source(1)));
    assert_eq!(upcoming(&q), vec!["u1", "t2", "u2", "t3"]);
}

#[test]
fn moving_the_current_user_item_into_the_source_reanchors_the_user_section() {
    let mut q = queue_of(3, 0); // t1 playing
    q.insert_play_next(vec![mk_track("u1", "U", 200.0), mk_track("u2", "U", 200.0)]);
    q.step_next(false); // u1 current
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    assert_eq!(
        q.move_in_queue(QueueRef::PlayNext(0), QueueRef::Source(1)),
        MoveResult::Moved
    );
    assert_eq!(order(&q), "t1 u1 t2 t3");
    assert_eq!(user_ids(&q), vec!["u2"]);
    assert_eq!(q.current_ref(), Some(QueueRef::Source(1)));
    assert_eq!(q.current().unwrap().runtime_key(), "u1");
    assert_eq!(q.play_next_pos(), 0);
    // The remaining user items still play right behind the moved track.
    assert_eq!(q.next_auto(), Some(QueueRef::PlayNext(0)));
}

#[test]
fn cross_section_moves_reject_out_of_range_targets() {
    let mut q = queue_of(2, 0);
    q.insert_into_queue(vec![mk_track("u1", "U", 200.0)]);
    assert_eq!(
        q.move_in_queue(QueueRef::Source(5), QueueRef::PlayNext(0)),
        MoveResult::OutOfRange
    );
    assert_eq!(
        q.move_in_queue(QueueRef::Source(0), QueueRef::PlayNext(9)),
        MoveResult::OutOfRange
    );
    assert_eq!(
        q.move_in_queue(QueueRef::PlayNext(0), QueueRef::Source(9)),
        MoveResult::OutOfRange
    );
    // The destination may be the end of the target section (drop on empty space).
    assert_eq!(
        q.move_in_queue(QueueRef::Source(1), QueueRef::PlayNext(1)),
        MoveResult::Moved
    );
    assert_eq!(order(&q), "t1");
    assert_eq!(user_ids(&q), vec!["u1", "t2"]);
}

#[test]
fn inserting_into_an_empty_player_starts_the_first_user_item() {
    let mut q = PlaybackQueue::default();
    assert!(q.insert_into_queue(vec![mk_track("u1", "U", 200.0), mk_track("u2", "U", 200.0)]));
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    assert_eq!(q.play_next_len(), 2);
    assert_eq!(q.play_next_pos(), 1);
    assert!(q.source_tracks().is_empty());
    assert_eq!(q.next_auto(), Some(QueueRef::PlayNext(1)));

    let mut q = PlaybackQueue::default();
    assert!(q.insert_play_next(vec![mk_track("u1", "U", 200.0)]));
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    assert_eq!(q.source_len(), 0);
}

#[test]
fn play_next_inserts_at_the_front_of_the_unplayed_region() {
    let mut q = PlaybackQueue::default();
    q.set_source(
        SourceDescriptor::default(),
        vec![mk_track("a1", "A", 200.0)],
        Some(0),
        None,
    );
    q.insert_into_queue(vec![
        mk_track("u1", "U", 200.0),
        mk_track("u2", "U", 200.0),
        mk_track("u3", "U", 200.0),
    ]);
    q.step_next(true);
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    q.insert_play_next(vec![mk_track("x", "X", 200.0)]);
    assert_eq!(user_ids(&q), vec!["u1", "x", "u2", "u3"]);
    assert_eq!(q.play_next_pos(), 1);
    assert_eq!(upcoming(&q), vec!["x", "u2", "u3"]);
    q.insert_into_queue(vec![mk_track("y", "Y", 200.0)]);
    assert_eq!(user_ids(&q), vec!["u1", "x", "u2", "u3", "y"]);
}

#[test]
fn previous_crosses_the_section_boundary() {
    let mut q = PlaybackQueue::default();
    q.set_source(
        SourceDescriptor::default(),
        vec![
            mk_track("a1", "A", 200.0),
            mk_track("a2", "A", 200.0),
            mk_track("a3", "A", 200.0),
        ],
        Some(0),
        None,
    );
    q.insert_play_next(vec![mk_track("u1", "U", 200.0)]);
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "u1");
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "a2");
    assert_eq!(q.current_ref(), Some(QueueRef::Source(1)));
    // Back through the user item into the source.
    assert_eq!(q.step_prev().unwrap().runtime_key(), "u1");
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    assert_eq!(q.step_prev().unwrap().runtime_key(), "a1");
    assert_eq!(q.current_ref(), Some(QueueRef::Source(0)));
    // At the start of the queue the current track restarts.
    assert_eq!(q.step_prev().unwrap().runtime_key(), "a1");
}

#[test]
fn gapless_next_target_drains_user_items_first() {
    let mut q = PlaybackQueue::default();
    q.set_source(
        SourceDescriptor::default(),
        vec![
            mk_track("a1", "A", 200.0),
            mk_track("a2", "A", 200.0),
            mk_track("a3", "A", 200.0),
        ],
        Some(0),
        None,
    );
    q.insert_play_next(vec![mk_track("u1", "U", 200.0), mk_track("u2", "U", 200.0)]);
    assert_eq!(q.next_auto(), Some(QueueRef::PlayNext(0)));
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "u1");
    assert_eq!(q.next_auto(), Some(QueueRef::PlayNext(1)));
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "u2");
    assert_eq!(q.next_auto(), Some(QueueRef::Source(1)));
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "a2");
    assert_eq!(q.next_auto(), Some(QueueRef::Source(2)));
}

#[test]
fn on_mpv_advanced_reloads_when_the_user_edits_the_next_item_at_the_boundary() {
    let mut q = PlaybackQueue::default();
    q.set_source(
        SourceDescriptor::default(),
        vec![mk_track("A", "X", 100.0), mk_track("B", "X", 100.0)],
        Some(0),
        None,
    );
    let handed = q.next_auto();
    assert_eq!(handed, Some(QueueRef::Source(1)));
    q.insert_play_next(vec![mk_track("C", "Y", 100.0)]);
    // mpv already entered B, but C is the intended next track now.
    assert_eq!(q.next_auto(), Some(QueueRef::PlayNext(0)));
    match q.on_mpv_advanced("B", handed) {
        crate::queue::MpvAdvance::Reload(t) => assert_eq!(t.runtime_key(), "C"),
        other => panic!("expected a reload of C, got {other:?}"),
    }
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    assert_eq!(q.next_auto(), Some(QueueRef::Source(1)));

    // The normal case: mpv entered exactly what it was handed.
    match q.on_mpv_advanced("B", q.next_auto()) {
        crate::queue::MpvAdvance::Followed(t) => assert_eq!(t.runtime_key(), "B"),
        other => panic!("expected B to follow, got {other:?}"),
    }
    // Nothing follows the last track: mpv moving on means stop.
    assert!(matches!(
        q.on_mpv_advanced("Z", None),
        crate::queue::MpvAdvance::Stop
    ));
}

#[test]
fn jump_to_a_source_item_keeps_skipped_user_items_for_previous() {
    let mut q = PlaybackQueue::default();
    q.set_source(
        SourceDescriptor::default(),
        vec![
            mk_track("a1", "A", 200.0),
            mk_track("a2", "A", 200.0),
            mk_track("a3", "A", 200.0),
        ],
        Some(0),
        None,
    );
    q.insert_play_next(vec![mk_track("u1", "U", 200.0), mk_track("u2", "U", 200.0)]);
    q.jump_to(QueueRef::Source(2));
    assert_eq!(q.current_ref(), Some(QueueRef::Source(2)));
    assert_eq!(q.play_next_pos(), 2);
    assert_eq!(q.next_auto(), None);
    // Previous walks back through the skipped user items.
    assert_eq!(q.step_prev().unwrap().runtime_key(), "u2");
    assert_eq!(q.step_prev().unwrap().runtime_key(), "u1");
    assert_eq!(q.step_prev().unwrap().runtime_key(), "a2");
    // Forward again: the pending item, then back to where the jump went.
    assert_eq!(q.step_next(false).unwrap().runtime_key(), "u2");
    assert_eq!(q.step_next(false).unwrap().runtime_key(), "a3");
}

#[test]
fn the_user_section_stays_behind_the_track_it_was_inserted_after() {
    let mut q = PlaybackQueue::default();
    q.set_source(
        SourceDescriptor::default(),
        vec![
            mk_track("a1", "A", 200.0),
            mk_track("a2", "A", 200.0),
            mk_track("a3", "A", 200.0),
        ],
        Some(1),
        None,
    );
    q.insert_play_next(vec![mk_track("u1", "U", 200.0)]);
    assert_eq!(q.next_auto(), Some(QueueRef::PlayNext(0)));
    // Going back before the insertion point keeps the source order, not the user item.
    assert_eq!(q.step_prev().unwrap().runtime_key(), "a1");
    assert_eq!(q.next_auto(), Some(QueueRef::Source(1)));
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "a2");
    assert_eq!(q.next_auto(), Some(QueueRef::PlayNext(0)));
}

#[test]
fn removing_the_current_item_moves_on_inside_its_section() {
    let mut q = PlaybackQueue::default();
    q.set_source(
        SourceDescriptor::default(),
        vec![
            mk_track("a1", "A", 200.0),
            mk_track("a2", "A", 200.0),
            mk_track("a3", "A", 200.0),
        ],
        Some(1),
        None,
    );
    assert!(q.remove(QueueRef::Source(1)));
    assert_eq!(order(&q), "a1 a3");
    assert_eq!(q.current_ref(), Some(QueueRef::Source(1)));
    assert_eq!(q.current().unwrap().runtime_key(), "a3");
    assert_eq!(q.next_auto(), None);

    // The last pending user item was current: playback returns to the source.
    let mut q = PlaybackQueue::default();
    q.set_source(
        SourceDescriptor::default(),
        vec![mk_track("a1", "A", 200.0), mk_track("a2", "A", 200.0)],
        Some(0),
        None,
    );
    q.insert_play_next(vec![mk_track("u1", "U", 200.0)]);
    q.step_next(true);
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    assert!(q.remove(QueueRef::PlayNext(0)));
    assert_eq!(q.current_ref(), Some(QueueRef::Source(1)));
    assert_eq!(q.current().unwrap().runtime_key(), "a2");
}

#[test]
fn clear_scopes_clear_one_section_and_idle_when_the_current_is_gone() {
    let mut q = PlaybackQueue::default();
    q.set_source(
        SourceDescriptor::default(),
        vec![mk_track("a1", "A", 200.0), mk_track("a2", "A", 200.0)],
        Some(0),
        None,
    );
    q.insert_play_next(vec![mk_track("u1", "U", 200.0)]);
    q.clear(crate::protocol::types::QueueScope::PlayNext);
    assert!(user_ids(&q).is_empty());
    assert_eq!(q.play_next_pos(), 0);
    assert_eq!(q.current_ref(), Some(QueueRef::Source(0)));
    q.clear(crate::protocol::types::QueueScope::Source);
    assert_eq!(q.source_len(), 0);
    assert_eq!(q.current_ref(), None);

    // Clearing the source while a user item plays keeps it playing.
    let mut q = PlaybackQueue::default();
    q.set_source(
        SourceDescriptor::default(),
        vec![mk_track("a1", "A", 200.0)],
        Some(0),
        None,
    );
    q.insert_into_queue(vec![mk_track("u1", "U", 200.0)]);
    q.step_next(true);
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    q.clear(crate::protocol::types::QueueScope::Source);
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    assert_eq!(q.next_auto(), None);
}

#[test]
fn a_new_source_drops_the_user_items_the_old_one_played_through() {
    let mut q = PlaybackQueue::default();
    // The insert into the idle player already makes X current.
    q.insert_play_next(vec![mk_track("x", "X", 200.0)]);
    assert_eq!(q.current().unwrap().runtime_key(), "x");
    assert_eq!(q.play_next_pos(), 1);

    let (source_a, tracks_a) = album("A", &["a1", "a2", "a3"]);
    q.set_source(source_a, tracks_a, Some(0), None);
    assert!(
        user_ids(&q).is_empty(),
        "the item played before this source stayed queued"
    );
    assert_eq!(q.play_next_pos(), 0);
    assert_eq!(q.current_ref(), Some(QueueRef::Source(0)));

    assert_eq!(q.step_next(true).unwrap().runtime_key(), "a2");
    // Previous goes back to A1, not to the stale item from before this source.
    assert_eq!(q.step_prev().unwrap().runtime_key(), "a1");
    assert_eq!(q.current_ref(), Some(QueueRef::Source(0)));
    // At the start the current track restarts.
    assert_eq!(q.step_prev().unwrap().runtime_key(), "a1");
}

#[test]
fn inserting_after_a_source_track_drops_the_played_user_prefix() {
    let mut q = PlaybackQueue::default();
    let (source_b, tracks_b) = album("B", &["b0", "b1", "b2"]);
    q.set_source(source_b, tracks_b, Some(0), None);
    q.insert_play_next(vec![mk_track("u1", "U", 200.0)]);
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "u1");
    // Natural advance: the just-played item stays for Previous.
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "b1");
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "b2");
    assert_eq!(q.play_next_pos(), 1);

    q.insert_play_next(vec![mk_track("u2", "U", 200.0)]);
    assert_eq!(user_ids(&q), vec!["u2"], "u1 must be pruned");
    assert_eq!(q.play_next_pos(), 0);
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "u2");
    // Previous from the new item returns to the source track it was queued after.
    assert_eq!(q.step_prev().unwrap().runtime_key(), "b2");
}

#[test]
fn a_jump_to_the_source_drops_only_the_played_user_items() {
    let mut q = PlaybackQueue::default();
    let (source, tracks) = album("A", &["a1", "a2", "a3"]);
    q.set_source(source, tracks, Some(0), None);
    q.insert_play_next(vec![mk_track("u1", "U", 200.0)]);
    q.insert_into_queue(vec![mk_track("u2", "U", 200.0)]);
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "u1");
    assert_eq!(q.play_next_pos(), 1);

    q.jump_to(QueueRef::Source(2));
    assert_eq!(user_ids(&q), vec!["u2"], "u1 played before the jump");
    assert_eq!(q.play_next_pos(), 1, "u2 stays skipped for Previous");
    assert_eq!(q.step_prev().unwrap().runtime_key(), "u2");
    assert_eq!(q.step_prev().unwrap().runtime_key(), "a2");
}

#[test]
fn a_session_saved_after_pruning_keeps_no_played_user_items() {
    let mut q = PlaybackQueue::default();
    q.insert_play_next(vec![mk_track("x", "X", 200.0)]);
    assert_eq!(q.play_next_pos(), 1);

    let (source, tracks) = album("A", &["a1", "a2"]);
    q.set_source(source, tracks, Some(0), None);
    q.insert_play_next(vec![mk_track("u2", "U", 200.0)]);
    assert_eq!(q.play_next_pos(), 0);

    let saved = q.to_session(0.0);
    assert_eq!(saved.user_ids, vec!["u2"], "only the unplayed item is saved");
    assert_eq!(saved.state.user_pos, Some(0));
    assert_eq!(saved.state.current_section.as_deref(), Some("source"));
}

/// Android `playback/tests.rs::hand_queue_in_shuffle_also_lands_in_the_queue_from_before`, adapted
/// to O-15: inserted tracks live in the user section, so turning shuffle off restores the source
/// order while both inserts keep their place in front of it.
#[test]
fn inserts_made_under_shuffle_keep_their_place_when_shuffle_turns_off() {
    let mut q = PlaybackQueue::default();
    let (source, tracks) = album("A", &["a1", "a2", "a3"]);
    q.set_source(source, tracks, Some(0), Some(true));
    q.insert_into_queue(vec![mk_track("x1", "X", 200.0)]);
    q.insert_play_next(vec![mk_track("y1", "Y", 200.0)]);
    assert_eq!(&upcoming(&q)[..2], &["y1", "x1"]);

    q.set_shuffle(false);
    assert_eq!(user_ids(&q), vec!["y1", "x1"]);
    assert_eq!(order(&q), "a1 a2 a3");
    assert_eq!(upcoming(&q), vec!["y1", "x1", "a2", "a3"]);
}
