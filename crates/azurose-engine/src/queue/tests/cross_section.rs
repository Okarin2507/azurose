//! Cross-section queue moves, stepped through as an end-of-track advance would play them.

use super::base::*;
use crate::protocol::types::QueueRef;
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
