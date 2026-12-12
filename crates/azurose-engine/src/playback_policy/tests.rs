use super::*;

#[test]
fn stale_time_pos_after_a_seek_is_ignored_until_the_target_is_reached() {
    let t0 = Instant::now();
    let mut guard = Some((120.0, t0));
    // The in-flight reply still says 3.5 s: ignored.
    assert!(stale_after_seek(
        &mut guard,
        3.5,
        t0 + Duration::from_millis(10)
    ));
    assert!(guard.is_some());
    // The first position near the target ends the guard.
    assert!(!stale_after_seek(
        &mut guard,
        120.02,
        t0 + Duration::from_millis(60)
    ));
    assert!(guard.is_none());
    assert!(!stale_after_seek(
        &mut guard,
        3.5,
        t0 + Duration::from_millis(70)
    ));
    // A seek mpv never honours does not freeze the position forever.
    let mut guard = Some((120.0, t0));
    assert!(!stale_after_seek(&mut guard, 5.0, t0 + SEEK_GUARD));
    assert!(guard.is_none());
}

#[test]
fn playback_tick_due_respects_active_unfocused_and_paused_modes() {
    let t0 = Instant::now();
    let last = Some((t0, 10_i64, true, 200.0));
    let at = |ms: u64| t0 + Duration::from_millis(ms);

    let cases = [
        (PlaybackTickMode::Active, None, t0, 0.0, true, 200.0, true),
        (
            PlaybackTickMode::Active,
            last,
            at(100),
            10.4,
            true,
            200.0,
            false,
        ),
        (
            PlaybackTickMode::Active,
            last,
            at(100),
            11.0,
            true,
            200.0,
            true,
        ),
        (
            PlaybackTickMode::Active,
            last,
            at(250),
            10.6,
            true,
            200.0,
            true,
        ),
        (
            PlaybackTickMode::Unfocused,
            last,
            at(300),
            10.6,
            true,
            200.0,
            false,
        ),
        (
            PlaybackTickMode::Unfocused,
            last,
            at(300),
            11.0,
            true,
            200.0,
            true,
        ),
        (PlaybackTickMode::Paused, None, t0, 0.0, true, 200.0, true),
        (
            PlaybackTickMode::Paused,
            last,
            at(5000),
            15.0,
            true,
            200.0,
            false,
        ),
        (
            PlaybackTickMode::Paused,
            last,
            at(10),
            10.1,
            false,
            200.0,
            true,
        ),
        (
            PlaybackTickMode::Paused,
            last,
            at(10),
            10.1,
            true,
            180.0,
            true,
        ),
    ];
    for (mode, prev, now, pos, playing, dur, want) in cases {
        assert_eq!(
            playback_tick_due(mode, prev, now, pos, playing, dur),
            want,
            "{mode:?} {pos}"
        );
    }
}

#[test]
fn tick_mode_change_emits_only_when_resuming_or_upgrading_while_playing() {
    use PlaybackTickMode::{Active, Paused, Unfocused};
    for (prev, next, playing, want) in [
        (Paused, Active, true, true),
        (Paused, Active, false, true),
        (Paused, Unfocused, true, true),
        (Paused, Unfocused, false, true),
        (Unfocused, Active, true, true),
        (Unfocused, Active, false, false),
        (Active, Unfocused, true, true),
        (Active, Unfocused, false, false),
        (Active, Paused, true, false),
        (Unfocused, Paused, true, false),
        (Active, Active, true, false),
    ] {
        assert_eq!(should_emit_on_tick_mode_change(prev, next, playing), want);
    }
}
