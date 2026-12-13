//! Queue editing: reorder within a section, removal with duplicates, library reconciliation.
//! Ported from `legacy/android/rust/azurose-core/src/playback/tests.rs` where the scenario still
//! applies to the two-section model.

use std::collections::HashSet;

use super::base::*;
use super::session_base::{library, owned, restore, state};
use crate::protocol::types::{QueueRef, QueueScope, RepeatMode};
use crate::queue::MoveResult;
use crate::queue::PlaybackQueue;

#[test]
fn move_in_the_source_ignores_bad_or_noop_moves() {
    let mut q = queue_of(4, 1);
    assert_eq!(
        q.move_in_queue(QueueRef::Source(2), QueueRef::Source(2)),
        MoveResult::Unchanged
    );
    assert_eq!(
        q.move_in_queue(QueueRef::Source(9), QueueRef::Source(0)),
        MoveResult::OutOfRange
    );
    assert_eq!(
        q.move_in_queue(QueueRef::Source(0), QueueRef::Source(9)),
        MoveResult::OutOfRange
    );
    assert_eq!(order(&q), "t1 t2 t3 t4");
    assert_eq!(q.current_ref(), Some(QueueRef::Source(1)));
}

#[test]
fn move_keeps_the_playing_track_when_others_cross_it() {
    let mut q = queue_of(5, 2); // t3 playing
    assert_eq!(
        q.move_in_queue(QueueRef::Source(0), QueueRef::Source(4)),
        MoveResult::Moved
    );
    assert_eq!(order(&q), "t2 t3 t4 t5 t1");
    assert_eq!(q.current().unwrap().runtime_key(), "t3");
    assert_eq!(
        q.move_in_queue(QueueRef::Source(4), QueueRef::Source(0)),
        MoveResult::Moved
    );
    assert_eq!(order(&q), "t1 t2 t3 t4 t5");
    assert_eq!(q.current().unwrap().runtime_key(), "t3");
    assert_eq!(
        q.move_in_queue(QueueRef::Source(3), QueueRef::Source(1)),
        MoveResult::Moved
    );
    assert_eq!(order(&q), "t1 t4 t2 t3 t5");
    assert_eq!(q.current().unwrap().runtime_key(), "t3");
    assert_eq!(q.current_ref(), Some(QueueRef::Source(3)));
}

#[test]
fn moving_the_current_track_makes_the_current_follow_it() {
    let mut q = queue_of(4, 1);
    assert_eq!(
        q.move_in_queue(QueueRef::Source(1), QueueRef::Source(3)),
        MoveResult::Moved
    );
    assert_eq!(order(&q), "t1 t3 t4 t2");
    assert_eq!(q.current_ref(), Some(QueueRef::Source(3)));
    assert_eq!(q.current().unwrap().runtime_key(), "t2");
    assert_eq!(
        q.next_auto(),
        None,
        "nothing follows the track that was moved to the end"
    );
}

#[test]
fn the_next_track_follows_a_move_right_after_the_current_one() {
    let mut q = queue_of(5, 0);
    assert_eq!(
        q.move_in_queue(QueueRef::Source(3), QueueRef::Source(1)),
        MoveResult::Moved
    );
    assert_eq!(order(&q), "t1 t4 t2 t3 t5");
    assert_eq!(q.next_auto(), Some(QueueRef::Source(1)));
    assert_eq!(q.track_at(QueueRef::Source(1)).unwrap().runtime_key(), "t4");
}

#[test]
fn moving_a_pending_user_item_before_the_current_skips_it() {
    let mut q = PlaybackQueue::default();
    q.set_source(
        Default::default(),
        vec![mk_track("a1", "A", 200.0), mk_track("a2", "A", 200.0)],
        Some(0),
        None,
    );
    q.insert_into_queue(vec![
        mk_track("u1", "U", 200.0),
        mk_track("u2", "U", 200.0),
        mk_track("u3", "U", 200.0),
    ]);
    q.step_next(true); // u1
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    assert_eq!(q.play_next_pos(), 1);

    // Dragged from the pending region to before the current item: it joins the played region.
    assert_eq!(
        q.move_in_queue(QueueRef::PlayNext(2), QueueRef::PlayNext(0)),
        MoveResult::Moved
    );
    assert_eq!(user_ids(&q), vec!["u3", "u1", "u2"]);
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(1)));
    assert_eq!(q.current().unwrap().runtime_key(), "u1");
    assert_eq!(q.play_next_pos(), 2);
    assert_eq!(q.next_auto(), Some(QueueRef::PlayNext(2)));

    // And dropping a played item back into the pending region makes it play again.
    assert_eq!(
        q.move_in_queue(QueueRef::PlayNext(0), QueueRef::PlayNext(2)),
        MoveResult::Moved
    );
    assert_eq!(user_ids(&q), vec!["u1", "u2", "u3"]);
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    assert_eq!(q.play_next_pos(), 1);
}

#[test]
fn reordering_the_user_section_while_the_source_plays_keeps_every_item_pending() {
    let mut q = queue_of(3, 0);
    q.insert_into_queue(vec![
        mk_track("u1", "U", 200.0),
        mk_track("u2", "U", 200.0),
        mk_track("u3", "U", 200.0),
    ]);
    assert_eq!(q.play_next_pos(), 0);
    assert_eq!(
        q.move_in_queue(QueueRef::PlayNext(2), QueueRef::PlayNext(0)),
        MoveResult::Moved
    );
    assert_eq!(user_ids(&q), vec!["u3", "u1", "u2"]);
    assert_eq!(q.play_next_pos(), 0);
    assert_eq!(q.next_auto(), Some(QueueRef::PlayNext(0)));
}

#[test]
fn moving_the_anchor_takes_the_user_section_with_it() {
    let mut q = PlaybackQueue::default();
    q.set_source(
        Default::default(),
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
    // Dragging the track the user section sits behind keeps the section right behind it.
    assert_eq!(
        q.move_in_queue(QueueRef::Source(1), QueueRef::Source(0)),
        MoveResult::Moved
    );
    assert_eq!(order(&q), "a2 a1 a3");
    assert_eq!(q.current_ref(), Some(QueueRef::Source(0)));
    assert_eq!(q.next_auto(), Some(QueueRef::PlayNext(0)));
}

#[test]
fn moves_never_touch_the_source_from_before_shuffle() {
    let mut q = PlaybackQueue::default();
    let album: Vec<_> = ["/a/1", "/a/2", "/a/3", "/a/4"]
        .iter()
        .map(|id| mk_track(id, "A", 200.0))
        .collect();
    q.set_source(Default::default(), album.clone(), Some(0), None);
    q.set_shuffle(true);
    let before = q.to_session(0.0).original_ids;
    assert_eq!(
        q.move_in_queue(QueueRef::Source(3), QueueRef::Source(1)),
        MoveResult::Moved
    );
    assert_eq!(q.to_session(0.0).original_ids, before);
    assert_eq!(q.current_ref(), Some(QueueRef::Source(0)));
    q.set_shuffle(false);
    assert_eq!(
        ids(&q),
        vec!["/a/1", "/a/2", "/a/3", "/a/4"],
        "back to the album order, whatever was dragged around meanwhile"
    );
}

#[test]
fn remove_handles_duplicate_ids_and_prunes_the_original_order() {
    let dup = mk_track("/d/1", "D", 200.0);
    let a1 = mk_track("/a/1", "A", 200.0);
    let a2 = mk_track("/a/2", "A", 200.0);
    let mut q = PlaybackQueue::default();
    q.set_source(
        Default::default(),
        vec![a1.clone(), dup.clone(), a2.clone(), dup.clone()],
        Some(0),
        None,
    );
    // Removing the second copy keeps the first one where it is.
    assert!(q.remove(QueueRef::Source(3)));
    assert_eq!(ids(&q), vec!["/a/1", "/d/1", "/a/2"]);

    // In shuffle, the order from before keeps as many copies as the play order still has.
    let mut q = PlaybackQueue::default();
    q.set_source(
        Default::default(),
        vec![a1, dup.clone(), a2, dup.clone()],
        Some(0),
        None,
    );
    q.set_shuffle(true);
    let first_dup = q
        .source_tracks()
        .iter()
        .position(|t| t.runtime_key() == "/d/1")
        .unwrap();
    assert!(q.remove(QueueRef::Source(first_dup as u32)));
    q.set_shuffle(false);
    assert_eq!(ids(&q), vec!["/a/1", "/d/1", "/a/2"]);

    // Removing a user item shortens the pending region.
    let mut q = queue_of(4, 0);
    q.insert_into_queue(vec![
        mk_track("/x/1", "X", 200.0),
        mk_track("/x/2", "X", 200.0),
    ]);
    assert!(q.remove(QueueRef::PlayNext(0)));
    assert_eq!(user_ids(&q), vec!["/x/2"]);
    assert_eq!(q.play_next_pos(), 0);
    assert!(!q.remove(QueueRef::PlayNext(99)));
}

#[test]
fn remove_tracks_by_id_keeps_the_current_or_reports_it_removed() {
    let mut q = PlaybackQueue::default();
    let tracks: Vec<_> = (0..5)
        .map(|i| mk_track(&format!("t{i}"), "X", 100.0))
        .collect();
    q.set_source(Default::default(), tracks, Some(1), None);
    q.insert_into_queue(vec![mk_track("t3", "Y", 100.0), mk_track("h2", "Y", 100.0)]);
    // Remove t0 (before the current t1) and t3 (in the user section): t1 stays current.
    let drop: HashSet<String> = ["t0", "t3"].iter().map(|s| (*s).to_owned()).collect();
    let (changed, cur_removed) = q.remove_tracks_by_id(&drop);
    assert!(changed && !cur_removed);
    assert_eq!(q.current().unwrap().runtime_key(), "t1");
    assert_eq!(q.current_ref(), Some(QueueRef::Source(0)));
    assert_eq!(user_ids(&q), vec!["h2"]);
    assert_eq!(
        q.track_at(QueueRef::PlayNext(0)).unwrap().runtime_key(),
        "h2"
    );

    let drop_cur: HashSet<String> = ["t1".to_owned()].into_iter().collect();
    let (changed2, cur_removed2) = q.remove_tracks_by_id(&drop_cur);
    assert!(changed2 && cur_removed2);
    assert_eq!(q.current_ref(), None);
}

#[test]
fn remove_ytm_tracks_keeps_a_library_current_or_reports_it_removed() {
    let mut q = PlaybackQueue::default();
    q.set_source(
        Default::default(),
        vec![
            ytm("aaaaaaaaaaa"),
            mk_track("/m/1.flac", "A", 200.0),
            ytm("bbbbbbbbbbb"),
        ],
        Some(1),
        None,
    );
    assert_eq!(q.remove_ytm_tracks(), (true, false));
    assert_eq!(ids(&q), vec!["/m/1.flac"]);
    assert_eq!(
        q.current().map(|t| t.runtime_key()),
        Some("/m/1.flac"),
        "the local current survives"
    );

    let mut q = PlaybackQueue::default();
    q.set_source(
        Default::default(),
        vec![mk_track("/m/1.flac", "A", 200.0), ytm("aaaaaaaaaaa")],
        Some(1),
        None,
    );
    assert_eq!(q.remove_ytm_tracks(), (true, true));
    assert_eq!(q.remove_ytm_tracks(), (false, false));
}

#[test]
fn radio_appends_after_everything_and_starts_an_empty_queue() {
    let mut q = PlaybackQueue::default();
    assert!(q.append_auto(vec![ytm("aaaaaaaaaaa"), ytm("bbbbbbbbbbb")]));
    assert_eq!(
        q.current().map(|t| t.runtime_key()),
        Some("ytm:aaaaaaaaaaa")
    );
    assert!(!q.append_auto(vec![ytm("ccccccccccc")]));
    assert_eq!(
        ids(&q),
        vec!["ytm:aaaaaaaaaaa", "ytm:bbbbbbbbbbb", "ytm:ccccccccccc"]
    );
    assert!(!q.append_auto(Vec::new()));

    // Radio appends to the source, not to the user section.
    let mut q = queue_of(2, 0);
    q.insert_into_queue(vec![ytm("ddddddddddd")]);
    q.append_auto(vec![ytm("eeeeeeeeeee")]);
    assert_eq!(user_ids(&q), vec!["ytm:ddddddddddd"]);
    assert_eq!(q.source_len(), 3);
}

#[test]
fn moving_a_user_item_inside_the_played_region_keeps_the_boundary() {
    // A restored session can resume a source track with part of the user section already played,
    // so the played region is a count the move must preserve.
    let (mut q, _) = restored_source_current(2);
    assert_eq!(q.current_ref(), Some(QueueRef::Source(1)));
    assert_eq!(q.play_next_pos(), 2);

    // u1 moves one slot down but stays a played item: the boundary must not shrink.
    assert_eq!(
        q.move_in_queue(QueueRef::PlayNext(0), QueueRef::PlayNext(1)),
        MoveResult::Moved
    );
    assert_eq!(user_ids(&q), vec!["/b/2", "/b/1", "/b/3"]);
    assert_eq!(q.play_next_pos(), 2, "both played items keep their status");
    assert_eq!(q.step_prev().unwrap().runtime_key(), "/b/1");
    assert_eq!(q.step_prev().unwrap().runtime_key(), "/b/2");

    // A played item dragged into the unplayed region becomes unplayed (one fewer played item).
    let (mut q, _) = restored_source_current(2);
    assert_eq!(
        q.move_in_queue(QueueRef::PlayNext(0), QueueRef::PlayNext(2)),
        MoveResult::Moved
    );
    assert_eq!(user_ids(&q), vec!["/b/2", "/b/3", "/b/1"]);
    assert_eq!(q.play_next_pos(), 1);

    // And an unplayed one dragged up becomes played.
    assert_eq!(
        q.move_in_queue(QueueRef::PlayNext(2), QueueRef::PlayNext(0)),
        MoveResult::Moved
    );
    assert_eq!(user_ids(&q), vec!["/b/1", "/b/2", "/b/3"]);
    assert_eq!(q.play_next_pos(), 2);
}

#[test]
fn moving_a_user_item_inside_the_unplayed_region_keeps_the_boundary() {
    let (mut q, _) = restored_source_current(1);
    assert_eq!(q.play_next_pos(), 1);

    assert_eq!(
        q.move_in_queue(QueueRef::PlayNext(2), QueueRef::PlayNext(1)),
        MoveResult::Moved
    );
    assert_eq!(user_ids(&q), vec!["/b/1", "/b/3", "/b/2"]);
    assert_eq!(q.play_next_pos(), 1, "both unplayed items stay unplayed");
}

/// A 2.0 session resuming `/a/2`, with `user_pos` items already played from the user section.
fn restored_source_current(user_pos: u32) -> (PlaybackQueue, Option<String>) {
    let tracks = library();
    let ids = owned(&["/a/1", "/a/2", "/a/3"]);
    let user = owned(&["/b/1", "/b/2", "/b/3"]);
    let mut saved = state(Some("/a/2"), 1, false, RepeatMode::Off);
    saved.current_section = Some("source".to_owned());
    saved.source_cursor = Some(1);
    saved.source_boundary = Some(1);
    saved.user_pos = Some(user_pos);
    restore(&tracks, &saved, &ids, None, Some(&user))
}

#[test]
fn reordering_around_a_playing_user_item_keeps_each_items_status() {
    let mut q = queue_of(2, 0);
    q.insert_into_queue(vec![
        mk_track("u1", "U", 200.0),
        mk_track("u2", "U", 200.0),
        mk_track("u3", "U", 200.0),
        mk_track("u4", "U", 200.0),
    ]);
    q.step_next(true); // u1
    q.step_next(true); // u2
    q.step_next(true); // u3, the current user item
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(2)));
    assert_eq!(q.play_next_pos(), 3);

    // A played item moved within the played region before the current keeps its status.
    assert_eq!(
        q.move_in_queue(QueueRef::PlayNext(0), QueueRef::PlayNext(1)),
        MoveResult::Moved
    );
    assert_eq!(user_ids(&q), vec!["u2", "u1", "u3", "u4"]);
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(2)));
    assert_eq!(q.play_next_pos(), 3);

    // A played item dragged below the current leaves the played region.
    assert_eq!(
        q.move_in_queue(QueueRef::PlayNext(0), QueueRef::PlayNext(2)),
        MoveResult::Moved
    );
    assert_eq!(user_ids(&q), vec!["u1", "u3", "u2", "u4"]);
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(1)));
    assert_eq!(q.play_next_pos(), 2);

    // An unplayed item dragged above the current joins the played region.
    assert_eq!(
        q.move_in_queue(QueueRef::PlayNext(3), QueueRef::PlayNext(1)),
        MoveResult::Moved
    );
    assert_eq!(user_ids(&q), vec!["u1", "u4", "u3", "u2"]);
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(2)));
    assert_eq!(q.play_next_pos(), 3);
}

#[test]
fn clear_upcoming_keeps_a_source_current_and_drops_everything_after_it() {
    let mut q = queue_of(4, 1); // t2 playing
    q.insert_into_queue(vec![mk_track("u1", "U", 200.0), mk_track("u2", "U", 200.0)]);
    assert_eq!(upcoming(&q), vec!["u1", "u2", "t3", "t4"]);

    q.clear(QueueScope::Upcoming);
    assert_eq!(order(&q), "t1 t2");
    assert_eq!(user_ids(&q), Vec::<&str>::new());
    assert_eq!(q.current_ref(), Some(QueueRef::Source(1)));
    assert_eq!(q.current().unwrap().runtime_key(), "t2");
    assert_eq!(q.source_cursor(), 1);
    assert_eq!(q.next_auto(), None);
}

#[test]
fn clear_upcoming_keeps_a_user_current_and_its_played_prefix() {
    let mut q = queue_of(4, 0); // t1 playing
    q.insert_play_next(vec![mk_track("u1", "U", 200.0), mk_track("u2", "U", 200.0)]);
    q.step_next(false); // u1 current
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    assert_eq!(q.play_next_pos(), 1);

    q.clear(QueueScope::Upcoming);
    assert_eq!(order(&q), "t1");
    assert_eq!(user_ids(&q), vec!["u1"]);
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(0)));
    assert_eq!(q.play_next_pos(), 1);
    assert_eq!(q.next_auto(), None);
}

#[test]
fn clear_upcoming_keeps_played_user_items_as_history() {
    let mut q = queue_of(2, 0);
    q.insert_into_queue(vec![
        mk_track("u1", "U", 200.0),
        mk_track("u2", "U", 200.0),
        mk_track("u3", "U", 200.0),
    ]);
    q.step_next(false); // u1
    q.step_next(false); // u2
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(1)));
    assert_eq!(upcoming(&q), vec!["u3", "t2"]);

    q.clear(QueueScope::Upcoming);
    assert_eq!(user_ids(&q), vec!["u1", "u2"]);
    assert_eq!(q.play_next_pos(), 2);
    assert_eq!(order(&q), "t1");
    assert_eq!(q.current_ref(), Some(QueueRef::PlayNext(1)));
    assert_eq!(q.next_auto(), None);
    // Previous still walks the played history.
    assert!(q.can_go_previous());
}

#[test]
fn clear_upcoming_with_nothing_playing_clears_everything() {
    let mut q = queue_of(3, 0);
    q.insert_into_queue(vec![mk_track("u1", "U", 200.0)]);
    q.clear(QueueScope::All);
    // `All` leaves nothing; the `Upcoming` scope on the idle queue is the same no-op.
    q.clear(QueueScope::Upcoming);
    assert!(q.is_empty());
    assert_eq!(q.current_ref(), None);
}
