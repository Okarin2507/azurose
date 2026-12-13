//! Dragging the playing source row into "Play next" re-anchors the user section where that row
//! was: what followed it still plays after the user section, and Previous goes to what preceded it.

use super::base::*;
use crate::protocol::types::QueueRef;
use crate::queue::MoveResult;

#[test]
fn a_current_row_dragged_past_the_start_continues_after_itself() {
    // [t1 t2 t3 t4], Next twice: t3 plays, the cursor is past where playback started.
    let mut q = queue_of(4, 0);
    q.step_next(false);
    q.step_next(false);
    assert_eq!(q.current().unwrap().runtime_key(), "t3");
    assert_eq!(
        q.move_in_queue(QueueRef::Source(2), QueueRef::PlayNext(0)),
        MoveResult::Moved
    );
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    assert_eq!(play_order(q.clone()), ["t3", "t4"]);
    // Previous goes back to the track that played before t3.
    let mut back = q.clone();
    assert_eq!(back.step_prev().unwrap().runtime_key(), "t2");
}

#[test]
fn a_current_row_dragged_ahead_of_waiting_items_keeps_the_source_line() {
    // u1 waits behind t3; Previous goes back to t2, which is then dragged into "Play next".
    let mut q = queue_of(4, 0);
    q.step_next(false);
    q.step_next(false);
    q.insert_into_queue(vec![mk_track("u1", "U", 200.0)]);
    assert_eq!(q.step_prev().unwrap().runtime_key(), "t2");
    assert_eq!(
        q.move_in_queue(QueueRef::Source(1), QueueRef::PlayNext(0)),
        MoveResult::Moved
    );
    assert_eq!(user_ids(&q), ["t2", "u1"]);
    // Nothing is skipped: t3 (which followed t2) plays after the user section.
    assert_eq!(play_order(q.clone()), ["t2", "u1", "t3", "t4"]);
    let mut back = q.clone();
    assert_eq!(back.step_prev().unwrap().runtime_key(), "t1");
}

#[test]
fn the_first_row_dragged_into_play_next_has_no_source_history() {
    let mut q = queue_of(3, 0);
    assert_eq!(
        q.move_in_queue(QueueRef::Source(0), QueueRef::PlayNext(0)),
        MoveResult::Moved
    );
    assert_eq!(play_order(q.clone()), ["t1", "t2", "t3"]);
    assert!(!q.can_go_previous());
}

#[test]
fn shuffling_after_the_first_row_moved_keeps_every_source_track() {
    let mut q = queue_of(3, 0);
    q.move_in_queue(QueueRef::Source(0), QueueRef::PlayNext(0));
    q.set_shuffle(true);
    let mut rest = play_order(q.clone());
    assert_eq!(rest.remove(0), "t1");
    rest.sort();
    assert_eq!(
        rest,
        ["t2", "t3"],
        "no unplayed source track may be skipped"
    );
    q.set_shuffle(false);
    assert_eq!(play_order(q), ["t1", "t2", "t3"]);
}
