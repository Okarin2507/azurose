use super::PlayTracker;

/// Plays `secs` seconds of a 100 s track in 1 s polls, returning how often a play was counted.
fn play(t: &mut PlayTracker, from: f64, secs: u32) -> usize {
    let mut counted = 0;
    for i in 1..=secs {
        if t.on_time_pos(from + i as f64, 100.0, true).is_some() {
            counted += 1;
        }
    }
    counted
}

#[test]
fn counts_once_and_keeps_accumulating() {
    let mut t = PlayTracker::default();
    t.reset(Some("/a.flac".into()));
    assert!(t.take_finished().is_none());
    assert_eq!(play(&mut t, 0.0, 80), 1);
    let (id, heard) = t.take_finished().unwrap();
    assert_eq!(id, "/a.flac");
    assert!((heard - 80.0).abs() < 1e-6);
    // Already taken.
    assert!(t.take_finished().is_none());
    // Time after the count still accumulates, but the play is not counted again.
    assert_eq!(play(&mut t, 80.0, 10), 0);
}

#[test]
fn heard_includes_time_after_count_and_ignores_pause_and_seek() {
    let mut t = PlayTracker::default();
    t.reset(Some("/a.flac".into()));
    assert_eq!(play(&mut t, 0.0, 60), 1);
    assert!(t.on_time_pos(61.0, 100.0, false).is_none());
    // Seek (large jump) adds nothing; then 4 s more.
    t.on_time_pos(10.0, 100.0, true);
    play(&mut t, 10.0, 4);
    let (_, heard) = t.take_finished().unwrap();
    assert!((heard - 64.0).abs() < 1e-6, "heard {heard}");
}

#[test]
fn reset_clears_taken_and_unrecorded_play_is_not_finished() {
    let mut t = PlayTracker::default();
    t.reset(Some("/a.flac".into()));
    play(&mut t, 0.0, 5);
    assert!(t.take_finished().is_none());
    play(&mut t, 5.0, 75);
    assert!(t.take_finished().is_some());
    t.reset(Some("/b.flac".into()));
    play(&mut t, 0.0, 80);
    assert_eq!(t.take_finished().unwrap().0, "/b.flac");
}

#[test]
fn counts_a_short_track_heard_in_full() {
    // A 10 s track has to be heard in full (its threshold is 10 s); polls never land exactly on
    // the end, so the tracker needs the poll slack to count it.
    for step in [0.2, 0.5, 1.0] {
        let mut t = PlayTracker::default();
        t.reset(Some("/m/short.flac".to_owned()));
        let mut fired = false;
        let mut pos = 0.3_f64.min(step);
        while pos < 10.0 {
            fired |= t.on_time_pos(pos, 10.0, true).is_some();
            pos += step;
        }
        assert!(fired, "poll step {step}");
    }
    // Half of it is not enough.
    let mut t = PlayTracker::default();
    t.reset(Some("/m/short.flac".to_owned()));
    let mut pos = 0.0;
    while pos < 5.0 {
        assert!(t.on_time_pos(pos, 10.0, true).is_none());
        pos += 0.5;
    }
}
