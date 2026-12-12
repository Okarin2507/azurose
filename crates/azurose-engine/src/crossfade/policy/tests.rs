use super::*;
use azurose_core::{Track, YtmTrack};

fn track(album: &str, duration: f64) -> PlayableTrack {
    PlayableTrack::Local(Track {
        id: album.to_owned(),
        title: String::new(),
        artist: "Artist".to_owned(),
        album: album.to_owned(),
        duration,
        file_path: String::new(),
        track_number: 1,
        disc_number: 1,
        codec: "FLAC".to_owned(),
        sample_rate: 44100,
        bits_per_sample: 16,
        channels: 2,
        bitrate_kbps: 0,
        cover_thumb_path: None,
        cover_full_path: None,
        ..Track::default()
    })
}

#[test]
fn crossfade_rules_and_equal_power_curve() {
    let a1 = track("Same Album", 180.0);
    let a2 = track("Same Album", 180.0);
    let a2_case = track("same album", 180.0);
    let b1 = track("Other Album", 180.0);
    let no_album = track("", 180.0);
    let ytm = PlayableTrack::YouTubeMusic(YtmTrack::new(
        "dQw4w9WgXcQ",
        "YTM",
        "Artist",
        "Other Album",
        180.0,
        None,
        None,
        None,
        None,
    ));
    let f = CrossfadeMath::should_crossfade;

    assert!(!f(5, RepeatMode::Off, false, false, &a1, &a2));
    assert!(f(5, RepeatMode::Off, false, true, &a1, &a2));
    assert!(f(5, RepeatMode::Off, false, false, &a1, &a2_case));
    assert!(f(5, RepeatMode::Off, false, false, &no_album, &no_album));
    assert!(f(5, RepeatMode::Off, false, false, &a1, &b1));
    assert!(!f(5, RepeatMode::Off, false, false, &a1, &ytm));
    assert!(!f(5, RepeatMode::Off, false, false, &ytm, &b1));
    assert!(!f(0, RepeatMode::Off, false, false, &a1, &b1));
    assert!(!f(5, RepeatMode::One, false, false, &a1, &b1));
    assert!(!f(5, RepeatMode::Off, true, false, &a1, &b1));
    assert!(!f(5, RepeatMode::Off, false, false, &track("S", 11.0), &b1));
    assert!(f(5, RepeatMode::Off, false, false, &track("E", 12.0), &b1));
    assert!(f(5, RepeatMode::Off, false, false, &track("U", 0.0), &b1));

    let (out0, in0) = CrossfadeMath::equal_power_gains(0.0, 0.8);
    let (out_mid, in_mid) = CrossfadeMath::equal_power_gains(0.5, 0.8);
    let (out1, in1) = CrossfadeMath::equal_power_gains(1.0, 0.8);
    assert!((out0 - 0.8).abs() < 1e-6 && in0.abs() < 1e-6);
    assert!((out_mid - in_mid).abs() < 1e-6 && out_mid > 0.5 * 0.8);
    assert!(out1.abs() < 1e-4 && (in1 - 0.8).abs() < 1e-6);
}
