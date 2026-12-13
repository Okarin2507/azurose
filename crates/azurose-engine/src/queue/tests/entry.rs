//! The current-entry flag (`take_entry_moved`): set by every method that moves the current row to
//! another row or removes/replaces it, and by none that only re-indexes the same row. The queue
//! undo generation is derived from it, so this table is the "no path is missed" check.

use std::collections::HashSet;

use super::base::*;
use crate::protocol::types::{QueueRef, QueueScope, RepeatMode, SourceDescriptor};
use crate::queue::PlaybackQueue;
use crate::queue::model::MpvAdvance;

/// A fresh queue of `n` source tracks at `start` with the flag already drained.
fn settled(n: usize, start: usize) -> PlaybackQueue {
    let mut q = queue_of(n, start);
    assert!(q.take_entry_moved(), "a new source is an entry move");
    q
}

fn moved(q: &mut PlaybackQueue) -> bool {
    q.take_entry_moved()
}

#[test]
fn navigation_to_another_row_moves_the_entry() {
    let mut q = settled(3, 0);
    q.step_next(false);
    assert!(moved(&mut q), "Next");
    q.step_prev();
    assert!(moved(&mut q), "Previous");
    q.jump_to(QueueRef::Source(2));
    assert!(moved(&mut q), "Jump");
    // At the very start Previous restarts the same row.
    let mut q = settled(3, 0);
    q.step_prev();
    assert!(!moved(&mut q), "Previous at the start restarts the row");
    q.jump_to(QueueRef::Source(0));
    assert!(!moved(&mut q), "a jump to the playing row replays it");
}

#[test]
fn a_replay_of_the_same_row_keeps_the_entry() {
    let mut q = settled(3, 1);
    q.set_repeat(RepeatMode::One);
    q.step_next(true);
    assert!(!moved(&mut q), "repeat one at EOF");
    let handed = q.next_auto();
    assert!(matches!(
        q.on_mpv_advanced("t2", handed),
        MpvAdvance::Followed(_)
    ));
    assert!(!moved(&mut q), "gapless repeat one");

    let mut q = settled(1, 0);
    q.set_repeat(RepeatMode::All);
    q.step_next(true);
    assert!(!moved(&mut q), "one-track repeat-all wrap");
    let handed = q.next_auto();
    assert!(matches!(
        q.on_mpv_advanced("t1", handed),
        MpvAdvance::Followed(_)
    ));
    assert!(!moved(&mut q), "gapless one-track repeat-all");
}

#[test]
fn duplicate_ids_are_different_entries() {
    let mut q = PlaybackQueue::default();
    q.set_source(
        SourceDescriptor::default(),
        vec![mk_track("a", "A", 200.0), mk_track("a", "B", 200.0)],
        Some(0),
        None,
    );
    q.take_entry_moved();
    let handed = q.next_auto();
    assert!(matches!(
        q.on_mpv_advanced("a", handed),
        MpvAdvance::Followed(_)
    ));
    assert!(moved(&mut q), "gapless into the second copy");
    assert_eq!(q.current_ref(), Some(QueueRef::Source(1)));
    // Crossfade swap: the hint names the first copy's slot.
    assert_eq!(
        q.jump_to_track_near(QueueRef::Source(0), "a"),
        Some(QueueRef::Source(0))
    );
    assert!(moved(&mut q), "crossfade swap into the other copy");
}

#[test]
fn a_reload_and_a_shuffle_round_move_the_entry() {
    let mut q = settled(3, 0);
    // The backend entered a file that is no longer next: the intended row becomes current.
    assert!(matches!(
        q.on_mpv_advanced("zz", None),
        MpvAdvance::Reload(_)
    ));
    assert!(moved(&mut q));

    let mut q = settled(3, 0);
    q.set_shuffle(true);
    assert!(!moved(&mut q), "a shuffle toggle re-indexes the row");
    q.set_repeat(RepeatMode::All);
    q.step_next(true);
    q.step_next(true);
    q.take_entry_moved();
    q.step_next(true); // deals a new round
    assert!(moved(&mut q), "a new shuffle round");
    q.set_shuffle(false);
    assert!(!moved(&mut q));
}

#[test]
fn removing_the_current_row_moves_the_entry_even_at_the_same_index() {
    let mut q = settled(3, 1);
    assert!(q.remove(QueueRef::Source(1)));
    assert_eq!(
        q.current_ref(),
        Some(QueueRef::Source(1)),
        "t3 slid into the index"
    );
    assert!(moved(&mut q));

    let mut q = settled(3, 1);
    assert!(q.remove(QueueRef::Source(0)));
    assert_eq!(q.current_ref(), Some(QueueRef::Source(0)), "re-indexed");
    assert!(!moved(&mut q), "removing an earlier row keeps the entry");
    assert!(q.remove(QueueRef::Source(1)));
    assert!(!moved(&mut q), "removing a later row keeps the entry");

    let mut q = settled(2, 0);
    q.insert_play_next(vec![mk_track("u1", "U", 200.0), mk_track("u2", "U", 200.0)]);
    q.step_next(false);
    q.take_entry_moved();
    assert!(q.remove(QueueRef::PlayNext(0)));
    assert!(moved(&mut q), "removing the playing user item");
}

#[test]
fn clearing_moves_the_entry_only_when_the_current_row_goes() {
    let mut q = settled(3, 1);
    q.insert_play_next(vec![mk_track("u1", "U", 200.0)]);
    q.clear(QueueScope::PlayNext);
    assert!(!moved(&mut q));
    q.clear(QueueScope::Upcoming);
    assert!(!moved(&mut q));
    q.clear(QueueScope::Source);
    assert!(moved(&mut q));

    let mut q = settled(3, 1);
    q.clear(QueueScope::All);
    assert!(moved(&mut q));
}

#[test]
fn moves_and_shuffle_never_move_the_entry() {
    let mut q = settled(4, 1);
    q.insert_into_queue(vec![mk_track("u1", "U", 200.0)]);
    assert!(!moved(&mut q), "an insert while playing");
    q.move_in_queue(QueueRef::Source(1), QueueRef::Source(3));
    q.move_in_queue(QueueRef::Source(0), QueueRef::Source(2));
    q.move_in_queue(QueueRef::Source(0), QueueRef::PlayNext(0));
    let current = q.current_ref().expect("current");
    q.move_in_queue(current, QueueRef::PlayNext(0));
    q.move_in_queue(QueueRef::PlayNext(0), QueueRef::Source(0));
    assert!(!moved(&mut q), "drags re-index the playing row");
    q.set_shuffle(true);
    q.set_shuffle(false);
    assert!(!moved(&mut q));
    let at = q.current_ref().expect("current");
    q.adopt_current(at);
    assert!(!moved(&mut q));
}

#[test]
fn library_removal_moves_the_entry_only_for_the_current_row() {
    let mut q = settled(3, 1);
    let (changed, current_removed) = q.remove_tracks_by_id(&HashSet::from(["t1".to_owned()]));
    assert!(changed && !current_removed);
    assert!(!moved(&mut q));
    let (_, current_removed) = q.remove_tracks_by_id(&HashSet::from(["t2".to_owned()]));
    assert!(current_removed);
    assert!(moved(&mut q));
}

#[test]
fn starting_from_idle_moves_the_entry() {
    let mut q = PlaybackQueue::default();
    assert!(q.insert_play_next(vec![mk_track("u1", "U", 200.0)]));
    assert!(moved(&mut q), "an insert into an idle queue starts a row");

    let mut q = PlaybackQueue::default();
    assert!(q.append_auto(vec![ytm("abcdefghijk")]));
    assert!(moved(&mut q), "radio into an idle queue");
    assert!(!q.append_auto(vec![ytm("bcdefghijkl")]));
    assert!(!moved(&mut q), "radio appended behind a playing row");
}
