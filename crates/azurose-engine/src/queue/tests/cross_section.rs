//! Cross-section queue moves, stepped through as an end-of-track advance would play them.

use super::base::*;
use crate::protocol::types::QueueRef;
use crate::queue::model::Current;
use crate::queue::MoveResult;
use crate::queue::PlaybackQueue;

#[test]
fn cross_section_moves_play_in_the_expected_order() {
    // Source current, source row dropped into the pending user section.
    let mut q = queue_of(3, 0);
    q.insert_into_queue(vec![mk_track("u1", "U", 200.0)]);
    assert_eq!(
        q.move_in_queue(QueueRef::Source(2), QueueRef::PlayNext(0)),
        MoveResult::Moved
    );
    assert_eq!(play_order(q.clone()), ["t1", "t3", "u1", "t2"]);
    assert_eq!(user_ids(&q), vec!["t3", "u1"]);

    // Source current row moved into the user section keeps playing first.
    let mut q = queue_of(3, 0);
    q.insert_into_queue(vec![mk_track("u1", "U", 200.0)]);
    assert_eq!(
        q.move_in_queue(QueueRef::Source(0), QueueRef::PlayNext(0)),
        MoveResult::Moved
    );
    assert_eq!(play_order(q.clone()), ["t1", "u1", "t2", "t3"]);

    // User current moved into the source at the gap: it stays current, then the remaining user
    // items, then the source after it.
    let mut q = queue_of(3, 0);
    q.insert_into_queue(vec![mk_track("u1", "U", 200.0), mk_track("u2", "U", 200.0)]);
    q.step_next(true); // u1
    q.step_next(true); // u2
    assert_eq!(q.current().unwrap().runtime_key(), "u2");
    assert_eq!(
        q.move_in_queue(QueueRef::PlayNext(1), QueueRef::Source(1)),
        MoveResult::Moved
    );
    assert_eq!(play_order(q.clone()), ["u2", "t2", "t3"]);

    // A user item dropped *before* the gap is source history; the pending items still play next.
    let mut q = queue_of(3, 0);
    q.insert_into_queue(vec![mk_track("u1", "U", 200.0), mk_track("u2", "U", 200.0)]);
    assert_eq!(
        q.move_in_queue(QueueRef::PlayNext(0), QueueRef::Source(0)),
        MoveResult::Moved
    );
    assert_eq!(play_order(q.clone()), ["t1", "u2", "t2", "t3"]);

    // A source current with pending user items: a user row dropped at the gap plays after them.
    let mut q = queue_of(3, 0);
    q.insert_into_queue(vec![mk_track("u1", "U", 200.0), mk_track("u2", "U", 200.0)]);
    assert_eq!(
        q.move_in_queue(QueueRef::PlayNext(0), QueueRef::Source(1)),
        MoveResult::Moved
    );
    assert_eq!(play_order(q.clone()), ["t1", "u2", "u1", "t2", "t3"]);

    // User-only queue: moving the current row into the source keeps it playing.
    let mut q = PlaybackQueue::default();
    q.insert_into_queue(vec![mk_track("u1", "U", 200.0), mk_track("u2", "U", 200.0)]);
    q.step_next(true); // u2
    assert_eq!(
        q.move_in_queue(QueueRef::PlayNext(1), QueueRef::Source(0)),
        MoveResult::Moved
    );
    assert_eq!(play_order(q.clone()), ["u2"]);
}

#[test]
fn upcoming_source_start_follows_the_boundary_when_current_moves_to_user() {
    // k == 0: the playing t1 is dragged into "Play next" and keeps playing
    // there; the boundary re-anchors at 0, so upcoming source starts at the
    // t2/t3 that slid down — not cursor + 1 (the cursor fell back to 0 too,
    // which would wrongly hide t2).
    let mut q = queue_of(3, 0);
    q.insert_into_queue(vec![mk_track("u1", "U", 200.0)]);
    assert_eq!(q.upcoming_source_start(), 1);
    assert_eq!(
        q.move_in_queue(QueueRef::Source(0), QueueRef::PlayNext(0)),
        MoveResult::Moved
    );
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    assert_eq!(q.upcoming_source_start(), 0);
    assert_eq!(ids(&q), vec!["t2", "t3"]);

    // k > 0: playing t3 (index 2) dragged into "Play next"; upcoming source
    // resumes at t4, now sitting at the re-anchored boundary.
    let mut q = queue_of(4, 2);
    q.insert_into_queue(vec![mk_track("u1", "U", 200.0)]);
    assert_eq!(q.upcoming_source_start(), 3);
    assert_eq!(
        q.move_in_queue(QueueRef::Source(2), QueueRef::PlayNext(0)),
        MoveResult::Moved
    );
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    assert_eq!(q.upcoming_source_start(), 2);
    assert_eq!(ids(&q), vec!["t1", "t2", "t4"]);

    // A non-current source row moving keeps the cursor + 1 rule.
    let mut q = queue_of(3, 0);
    q.insert_into_queue(vec![mk_track("u1", "U", 200.0)]);
    assert_eq!(
        q.move_in_queue(QueueRef::Source(2), QueueRef::PlayNext(0)),
        MoveResult::Moved
    );
    assert_eq!(q.current_ref(), Some(QueueRef::Source(0)));
    assert_eq!(q.upcoming_source_start(), 1);
}

#[test]
fn upcoming_source_start_is_zero_when_nothing_is_playing() {
    // Removing the playing last source track leaves nothing current;
    // following() restarts at Source(0), so upcoming starts at 0 — the
    // clamped cursor (1) would hide t1, the track Next plays.
    let mut q = queue_of(3, 2); // t3 playing
    assert!(q.remove(QueueRef::Source(2)));
    assert_eq!(q.current_ref(), None);
    assert_eq!(q.following(), Some(Current::Source(0)));
    assert_eq!(q.upcoming_source_start(), 0);
    assert_eq!(ids(&q), vec!["t1", "t2"]);

    // Removing a playing middle track advances within the source, so the
    // cursor + 1 rule still applies.
    let mut q = queue_of(3, 1); // t2 playing
    assert!(q.remove(QueueRef::Source(1)));
    assert_eq!(q.current_ref(), Some(QueueRef::Source(1)));
    assert_eq!(q.upcoming_source_start(), 2);
}
