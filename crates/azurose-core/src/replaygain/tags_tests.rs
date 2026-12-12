//! Tests for ReplayGain / R128 tag parsing and reading.

use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::{ItemKey, ItemValue, Tag, TagItem};

use super::tags::{parse_peak, parse_r128_gain_db};
use super::*;
use crate::test_util::{TempDir, minimal_flac_bytes};

#[test]
fn has_replaygain_tags_checks_track_and_album_requirements() {
    let dir = TempDir::new("rg-tags");
    let path = dir.join("01.flac");
    std::fs::write(&path, minimal_flac_bytes()).unwrap();
    assert!(!has_replaygain_tags(&path, false));
    assert!(!has_replaygain_tags(&path, true));

    let mut tagged = Probe::open(&path).unwrap().read().unwrap();
    let tt = tagged.primary_tag_type();
    if tagged.primary_tag().is_none() {
        tagged.insert_tag(Tag::new(tt));
    }
    let tag = tagged.primary_tag_mut().unwrap();
    tag.insert(TagItem::new(
        ItemKey::ReplayGainTrackGain,
        ItemValue::Text("-6.50 dB".to_owned()),
    ));
    tagged
        .save_to_path(&path, lofty::config::WriteOptions::default())
        .unwrap();

    assert!(has_replaygain_tags(&path, false));
    assert!(!has_replaygain_tags(&path, true));

    let mut tagged = Probe::open(&path).unwrap().read().unwrap();
    tagged.primary_tag_mut().unwrap().insert(TagItem::new(
        ItemKey::ReplayGainAlbumGain,
        ItemValue::Text("-7.10 dB".to_owned()),
    ));
    tagged
        .save_to_path(&path, lofty::config::WriteOptions::default())
        .unwrap();

    assert!(has_replaygain_tags(&path, false));
    assert!(has_replaygain_tags(&path, true));
}

#[test]
fn gain_and_peak_parsers() {
    assert_eq!(parse_gain_db("-6.54 dB"), Some(-6.54));
    assert_eq!(parse_gain_db("+1.20 dB"), Some(1.2));
    assert_eq!(parse_gain_db("-6.54"), Some(-6.54));
    assert_eq!(parse_gain_db(" -3,5 dB"), Some(-3.5));
    assert_eq!(parse_gain_db("2.0 db"), Some(2.0));
    assert_eq!(parse_gain_db("abc"), None);
    assert_eq!(parse_gain_db(""), None);
    assert_eq!(parse_gain_db("dB"), None);
    assert_eq!(parse_gain_db("NaN dB"), None);
    assert_eq!(parse_gain_db("inf"), None);
    assert_eq!(parse_peak("0.988525"), Some(0.988525));
    assert_eq!(parse_peak("-0.1"), None);
    assert_eq!(parse_peak("nan"), None);
    assert_eq!(parse_peak("x"), None);
    assert_eq!(parse_r128_gain_db("-1280"), Some(0.0));
    assert_eq!(parse_r128_gain_db("0"), Some(5.0));
    assert_eq!(parse_r128_gain_db("x"), None);
    // RFC 7845: signed 16-bit Q7.8. Values outside i16 are corrupt and ignored.
    assert_eq!(parse_r128_gain_db("99999"), None);
    assert_eq!(parse_r128_gain_db("-99999"), None);
    assert_eq!(parse_r128_gain_db("-1280.5"), None);
}

#[test]
fn gain_db_modes_fallback_and_clip() {
    let t = ReplayGainTags {
        track_gain_db: Some(-5.0),
        track_peak: Some(0.5),
        album_gain_db: Some(-7.0),
        album_peak: Some(0.8),
    };
    assert_eq!(t.gain_db("track"), -5.0);
    assert_eq!(t.gain_db("album"), -7.0);
    assert_eq!(t.gain_db("off"), 0.0);
    assert_eq!(t.gain_db(""), 0.0);

    let only_track = ReplayGainTags {
        track_gain_db: Some(-4.0),
        ..Default::default()
    };
    assert_eq!(only_track.gain_db("track"), -4.0);
    assert_eq!(only_track.gain_db("album"), -4.0);
    // Album-only tags: no track gain means no ReplayGain at all, in both modes.
    let only_album = ReplayGainTags {
        album_gain_db: Some(-4.0),
        album_peak: Some(0.5),
        ..Default::default()
    };
    assert_eq!(only_album.gain_db("track"), 0.0);
    assert_eq!(only_album.gain_db("album"), 0.0);
    assert_eq!(ReplayGainTags::default().gain_db("album"), 0.0);

    // Album mode falls back to track gain AND track peak (album gain absent).
    let fallback = ReplayGainTags {
        track_gain_db: Some(6.0),
        track_peak: Some(0.5),
        album_peak: Some(0.1),
        ..Default::default()
    };
    assert!((fallback.gain_db("album") - 6.0).abs() < 0.001);

    // Missing peak counts as 1.0: positive gain is capped at 0 dB.
    let no_peak = ReplayGainTags {
        track_gain_db: Some(6.0),
        album_gain_db: Some(3.0),
        ..Default::default()
    };
    assert_eq!(no_peak.gain_db("track"), 0.0);
    assert_eq!(no_peak.gain_db("album"), 0.0);
    let neg_no_peak = ReplayGainTags {
        track_gain_db: Some(-6.0),
        ..Default::default()
    };
    assert_eq!(neg_no_peak.gain_db("track"), -6.0);

    let clip = ReplayGainTags {
        track_gain_db: Some(6.0),
        track_peak: Some(0.9),
        ..Default::default()
    };
    assert!((clip.gain_db("track") - 0.915).abs() < 0.001);

    // Clamp to [-60, 30]; peak below 1 lets large gain through up to the clamp.
    let extreme = ReplayGainTags {
        track_gain_db: Some(100.0),
        track_peak: Some(0.001),
        ..Default::default()
    };
    assert_eq!(extreme.gain_db("track"), 30.0);
    let very_quiet = ReplayGainTags {
        track_gain_db: Some(-100.0),
        ..Default::default()
    };
    assert_eq!(very_quiet.gain_db("track"), -60.0);
}

#[test]
fn read_replaygain_tags_reads_rg_and_r128() {
    let dir = TempDir::new("rg-read");
    let path = dir.join("01.flac");
    std::fs::write(&path, minimal_flac_bytes()).unwrap();
    assert_eq!(read_replaygain_tags(&path), ReplayGainTags::default());
    assert_eq!(
        read_replaygain_tags(&dir.join("missing.flac")),
        ReplayGainTags::default()
    );

    let mut tagged = Probe::open(&path).unwrap().read().unwrap();
    let tt = tagged.primary_tag_type();
    if tagged.primary_tag().is_none() {
        tagged.insert_tag(Tag::new(tt));
    }
    let tag = tagged.primary_tag_mut().unwrap();
    for (k, v) in [
        (ItemKey::ReplayGainTrackGain, "-6.54 dB"),
        (ItemKey::ReplayGainTrackPeak, "0.988525"),
        (ItemKey::R128AlbumGain, "-1280"),
    ] {
        tag.insert(TagItem::new(k, ItemValue::Text(v.to_owned())));
    }
    tagged
        .save_to_path(&path, lofty::config::WriteOptions::default())
        .unwrap();

    let r = read_replaygain_tags(&path);
    assert_eq!(r.track_gain_db, Some(-6.54));
    assert_eq!(r.track_peak, Some(0.988525));
    // RG track gain present: R128 album gain must not be mixed in.
    assert_eq!(r.album_gain_db, None);
    assert_eq!(r.album_peak, None);

    // R128-only file: track + album from R128, no peaks.
    let path2 = dir.join("02.flac");
    std::fs::write(&path2, minimal_flac_bytes()).unwrap();
    let mut tagged = Probe::open(&path2).unwrap().read().unwrap();
    let tt = tagged.primary_tag_type();
    if tagged.primary_tag().is_none() {
        tagged.insert_tag(Tag::new(tt));
    }
    let tag = tagged.primary_tag_mut().unwrap();
    for (k, v) in [
        (ItemKey::R128TrackGain, "-512"),
        (ItemKey::R128AlbumGain, "-1280"),
    ] {
        tag.insert(TagItem::new(k, ItemValue::Text(v.to_owned())));
    }
    tagged
        .save_to_path(&path2, lofty::config::WriteOptions::default())
        .unwrap();
    let r = read_replaygain_tags(&path2);
    assert_eq!(r.track_gain_db, Some(3.0));
    assert_eq!(r.album_gain_db, Some(0.0));
    assert_eq!(r.track_peak, None);
    assert_eq!(r.album_peak, None);
}
