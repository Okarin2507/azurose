//! Navigation: repeat wrap, single loop, gapless reconciliation and crossfade policy.
//! Ported from `legacy/android/rust/azurose-core/src/playback/tests.rs`.

use super::base::*;
use crate::protocol::types::{QueueRef, RepeatMode};
use crate::queue::MpvAdvance;
use crate::queue::PlaybackQueue;

#[test]
fn repeat_modes_handle_wrap_and_single_loop() {
    let mut q = PlaybackQueue::default();
    let tracks = vec![
        mk_track("/m/1.flac", "A", 100.0),
        mk_track("/m/2.flac", "B", 100.0),
    ];
    q.set_source(Default::default(), tracks, Some(1), None);
    assert_eq!(q.next_auto(), None);
    assert!(q.step_next(true).is_none());

    q.set_repeat(RepeatMode::All);
    assert_eq!(q.next_auto(), Some(QueueRef::Source(0)));
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "/m/1.flac");

    // Repeat one: the same track follows itself (preloaded for gapless).
    q.set_repeat(RepeatMode::One);
    assert_eq!(q.next_auto(), Some(QueueRef::Source(0)));
    assert_eq!(q.step_next(true).unwrap().runtime_key(), "/m/1.flac");
    assert!(matches!(
        q.on_mpv_advanced("/m/1.flac", Some(QueueRef::Source(0))),
        MpvAdvance::Followed(t) if t.runtime_key() == "/m/1.flac"
    ));
    assert_eq!(q.current_ref(), Some(QueueRef::Source(0)));
    assert!(!q.crossfade_applies(QueueRef::Source(0), 5, false));
}

#[test]
fn gapless_wrap_of_a_repeating_shuffled_source_deals_a_new_round() {
    let album: Vec<_> = ["/a/1", "/a/2", "/a/3", "/a/4"]
        .iter()
        .map(|id| mk_track(id, "A", 200.0))
        .collect();
    let mut q = PlaybackQueue::default();
    q.set_source(Default::default(), album, Some(0), None);
    q.set_shuffle(true);
    q.set_repeat(RepeatMode::All);
    let mut before: Vec<String> = ids(&q).into_iter().map(str::to_owned).collect();
    before.sort_unstable();
    let last = q.source_len() - 1;
    q.jump_to(QueueRef::Source(last as u32));
    let first = q
        .track_at(QueueRef::Source(0))
        .unwrap()
        .runtime_key()
        .to_owned();
    // mpv wrapped into the slot-0 file it was handed: that track keeps playing, the rest is
    // re-dealt.
    match q.on_mpv_advanced(&first, q.next_auto()) {
        MpvAdvance::Followed(t) => assert_eq!(t.runtime_key(), first),
        other => panic!("expected Followed, got {other:?}"),
    }
    assert_eq!(q.current_ref(), Some(QueueRef::Source(0)));
    assert_eq!(
        q.track_at(QueueRef::Source(0)).unwrap().runtime_key(),
        first
    );
    let mut after: Vec<String> = ids(&q).into_iter().map(str::to_owned).collect();
    after.sort_unstable();
    assert_eq!(after, before, "nothing is lost or duplicated");

    // Without shuffle the order is untouched on a wrap.
    let mut plain = queue_of(4, 3);
    plain.set_repeat(RepeatMode::All);
    let order_before = order(&plain);
    assert_eq!(plain.step_next(true).unwrap().runtime_key(), "t1");
    assert_eq!(order(&plain), order_before);
}

#[test]
fn shuffled_wrap_deals_a_round_that_does_not_open_with_the_last_track() {
    let mut q = queue_of(5, 0);
    q.set_shuffle(true);
    q.set_repeat(RepeatMode::All);
    for _ in 0..10 {
        let last = q
            .track_at(QueueRef::Source(4))
            .unwrap()
            .runtime_key()
            .to_owned();
        let mut before: Vec<String> = ids(&q).into_iter().map(str::to_owned).collect();
        before.sort_unstable();
        q.jump_to(QueueRef::Source(4));
        q.step_next(true);
        assert_eq!(q.current_ref(), Some(QueueRef::Source(0)));
        assert_eq!(q.source_len(), 5);
        assert_ne!(
            q.current().unwrap().runtime_key(),
            last,
            "a new round never opens with the track just played"
        );
        let mut now: Vec<String> = ids(&q).into_iter().map(str::to_owned).collect();
        now.sort_unstable();
        assert_eq!(now, before, "the round keeps every track exactly once");
    }
}

#[test]
fn crossfade_needs_two_different_slots_and_repeat_off() {
    let a1 = mk_track("/m/1.flac", "Same Album", 180.0);
    let b1 = mk_track("/m/3.flac", "Other Album", 180.0);
    let mut q = PlaybackQueue::default();
    q.set_source(
        Default::default(),
        vec![a1.clone(), b1.clone()],
        Some(0),
        None,
    );
    assert!(q.crossfade_applies(QueueRef::Source(1), 5, false));
    assert!(!q.crossfade_applies(QueueRef::Source(0), 5, false));
    assert!(!q.crossfade_applies(QueueRef::Source(7), 5, false));

    // The user section fades across the boundary.
    q.insert_play_next(vec![mk_track("/x/1.flac", "X", 180.0)]);
    assert!(q.crossfade_applies(QueueRef::PlayNext(0), 5, false));
    // Repeat one never fades.
    q.set_repeat(RepeatMode::One);
    assert!(!q.crossfade_applies(QueueRef::PlayNext(0), 5, false));
}
