//! Shuffle: scoped to the source, anchored on the current track, restored when turned off.
//! Ported from `legacy/android/rust/azurose-core/src/playback/tests.rs`.

use super::base::*;
use crate::protocol::types::QueueRef;
use crate::queue::PlaybackQueue;

fn album(ids: &[&str], name: &str) -> Vec<azurose_core::PlayableTrack> {
    ids.iter().map(|id| mk_track(id, name, 200.0)).collect()
}

#[test]
fn shuffle_keeps_the_source_scoped_and_restores_the_order() {
    let mut q = PlaybackQueue::default();
    q.set_source(
        Default::default(),
        album(&["/a/1", "/a/2", "/a/3", "/a/4"], "A"),
        Some(1),
        None,
    );
    assert_eq!(q.current().unwrap().runtime_key(), "/a/2");

    q.set_shuffle(true);
    assert_eq!(q.current_ref(), Some(QueueRef::Source(0)));
    assert_eq!(q.current().unwrap().runtime_key(), "/a/2");
    // Scoped to album A only: never pulls in another album.
    let mut all = ids(&q);
    all.sort_unstable();
    assert_eq!(all, vec!["/a/1", "/a/2", "/a/3", "/a/4"]);

    q.set_shuffle(false);
    assert_eq!(ids(&q), vec!["/a/1", "/a/2", "/a/3", "/a/4"]);
    assert_eq!(q.current_ref(), Some(QueueRef::Source(1)));
}

#[test]
fn play_in_shuffle_without_a_start_picks_a_random_first_track() {
    let mut q = PlaybackQueue::default();
    q.set_shuffle(true);
    q.set_source(
        Default::default(),
        album(&["/b/1", "/b/2", "/b/3"], "B"),
        None,
        None,
    );
    assert_eq!(q.current_ref(), Some(QueueRef::Source(0)));
    assert_eq!(q.source_len(), 3);
    let started = q.current().unwrap().runtime_key().to_owned();
    assert!(started.starts_with("/b/"), "{started}");

    let mut all = ids(&q);
    all.sort_unstable();
    assert_eq!(all, vec!["/b/1", "/b/2", "/b/3"]);

    q.set_shuffle(false);
    assert_eq!(ids(&q), vec!["/b/1", "/b/2", "/b/3"]);
    assert_eq!(q.current().unwrap().runtime_key(), started);
}

#[test]
fn play_in_shuffle_with_a_start_index_puts_the_chosen_track_first() {
    let mut q = PlaybackQueue::default();
    q.set_shuffle(true);
    q.set_source(
        Default::default(),
        album(&["/b/1", "/b/2", "/b/3"], "B"),
        Some(2),
        None,
    );
    assert_eq!(q.current().unwrap().runtime_key(), "/b/3");
    assert_eq!(
        q.track_at(QueueRef::Source(0)).unwrap().runtime_key(),
        "/b/3"
    );
    assert_eq!(q.source_len(), 3);
    q.set_shuffle(false);
    assert_eq!(ids(&q), vec!["/b/1", "/b/2", "/b/3"]);
    assert_eq!(q.current_ref(), Some(QueueRef::Source(2)));
}

#[test]
fn shuffle_cycles_keep_every_track_exactly_once() {
    let mut q = PlaybackQueue::default();
    q.set_source(
        Default::default(),
        album(&["/a/1", "/a/2", "/a/3", "/a/4", "/a/5"], "A"),
        Some(0),
        None,
    );
    q.set_shuffle(true);
    let mut seen = Vec::new();
    for _ in 0..5 {
        seen.push(q.current().unwrap().runtime_key().to_owned());
        q.step_next(false);
    }
    seen.sort_unstable();
    assert_eq!(seen, vec!["/a/1", "/a/2", "/a/3", "/a/4", "/a/5"]);
    assert_eq!(
        q.next_auto(),
        None,
        "the round ends after every track was heard"
    );
}
