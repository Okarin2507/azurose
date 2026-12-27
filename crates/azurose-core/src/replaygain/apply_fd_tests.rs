//! Descriptor-backend, Opus R128 and silence ReplayGain apply tests (split from `apply_tests`).

use std::fs;
use std::path::Path;

use lofty::file::TaggedFileExt;
use lofty::probe::Probe;
use lofty::tag::ItemKey;

use super::apply_tests::{
    apply_one, close, raw_track, result, scan, silent_result, track_by_path, write_failed, Gate,
};
#[cfg(feature = "fd-io")]
use super::apply_tests::{only_raw_track, quick, saf_feed, LogicalGate};
use super::*;
use crate::library::REPLAY_GAIN_KEY;
use crate::r128::album_gain_with_clip_prevention;
#[cfg(feature = "fd-io")]
use crate::scanner::{file_stamp, is_saf_path, Scanner};
#[cfg(feature = "fd-io")]
use crate::tag_writer::fault::{self, Point};
use crate::test_util::{write_flac, Fixture, TestEnv};

#[cfg(feature = "fd-io")]
#[test]
fn the_fd_backend_writes_tags_when_the_gate_supplies_a_descriptor() {
    let env = TestEnv::new("rg-fd-backend");
    let a = env.music.join("Album/01.flac");
    write_flac(&a, &Fixture::new("One", "Artist", "Album", 1));
    scan(&env, false);
    let id = track_by_path(&a).id;
    let scratch = env.root.join("fd-scratch");
    let gate = Gate::writable(scratch.clone()).with_fd();

    let report = apply_one(&id, -6.0, 0.5, &gate);
    assert_eq!(report.written, 1, "{report:?}");
    assert_eq!(gate.open_count(), 1);
    assert!(close(read_replaygain_tags(&a).track_gain_db.unwrap(), -6.0));
    let leftovers: Vec<_> = fs::read_dir(&scratch).unwrap().collect();
    assert!(
        leftovers.is_empty(),
        "the backup and work copies are removed"
    );
}

#[test]
fn opus_gets_r128_tags_only_through_apply() {
    let env = TestEnv::new("rg-opus");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../contracts/fixtures/desktop-1.0.0/audio/Noise Lab/Opus Sampler/01 - Quiet Carrier.opus",
    );
    let song = env.music.join("song.opus");
    fs::create_dir_all(&env.music).unwrap();
    fs::copy(&fixture, &song).unwrap();
    scan(&env, false);
    let id = track_by_path(&song).id;
    let gate = Gate::writable(env.root.join("scratch"));

    let measured = result(-6.5, 0.9, 0.1);
    let (album_gain, _) = album_gain_with_clip_prevention([&measured]);
    let report = apply_replay_gain_results(
        &[RgAlbumJob::album(vec![RgTrackMeasure::measured(
            id, measured,
        )])],
        &gate,
        false,
    )
    .unwrap();
    assert_eq!(report.written, 1, "{report:?}");

    let tagged = Probe::open(&song).unwrap().read().unwrap();
    let tag = tagged.primary_tag().unwrap();
    assert!(tag.get_string(ItemKey::R128TrackGain).is_some());
    assert!(tag.get_string(ItemKey::R128AlbumGain).is_some());
    for key in [
        ItemKey::ReplayGainTrackGain,
        ItemKey::ReplayGainTrackPeak,
        ItemKey::ReplayGainAlbumGain,
        ItemKey::ReplayGainAlbumPeak,
    ] {
        assert!(tag.get_string(key).is_none(), "{key:?} left in Opus");
    }

    let tags = read_replaygain_tags(&song);
    assert!(close(tags.track_gain_db.unwrap(), -6.5), "{tags:?}");
    assert!(close(tags.album_gain_db.unwrap(), album_gain), "{tags:?}");
    assert_eq!(tags.track_peak, None, "R128 has no peak tag");
    assert_eq!(track_by_path(&song).replay_gain.track_gain_db, Some(-6.5));
}

#[cfg(feature = "fd-io")]
#[test]
fn a_saf_fd_write_refreshes_stamps_and_clears_the_marker() {
    let env = TestEnv::new("rg-saf-fd");
    let file = env.music.join("s1.flac");
    write_flac(&file, &Fixture::new("One", "Artist", "Saf Album", 1));
    let doc = "primary:Music/Saf Album/01.flac";
    let initial = file_stamp(&file).unwrap();
    let feed = saf_feed(&env, doc, "s1.flac", initial);
    let first = Scanner::scan_sources(&[&feed], quick(), None, None).unwrap();
    assert_eq!(first.added_tracks, 1, "{first:?}");

    let raw = only_raw_track();
    let id = raw.id.clone().expect("track id");
    assert!(is_saf_path(&id), "{id}");
    assert_eq!((raw.mtime, raw.size), (Some(initial.0), Some(initial.1)));

    let gate = LogicalGate {
        id: id.clone(),
        file: file.clone(),
        scratch: env.root.join("scratch"),
    };
    let before = fs::read(&file).unwrap();

    // The fd backend fails before writing back: bytes and stamps unchanged, marker set.
    fault::arm(Some(Point::BeforeSave));
    let report = apply_one(&id, -6.0, 0.5, &gate);
    assert_eq!(report.write_failed, 1, "{report:?}");
    assert_eq!(fs::read(&file).unwrap(), before, "the file is untouched");
    let raw = only_raw_track();
    assert!(write_failed(&raw), "the marker is set");
    assert_eq!(
        (raw.mtime, raw.size),
        (Some(initial.0), Some(initial.1)),
        "a failed write keeps the stamps"
    );

    // A successful fd write must clear the marker and take the stamp from the descriptor, since
    // the logical `/saf/...` id has no real path to stat.
    let report = apply_one(&id, -6.0, 0.5, &gate);
    assert_eq!(report.written, 1, "{report:?}");
    let raw = only_raw_track();
    assert!(!write_failed(&raw), "the successful write clears it");
    let written = file_stamp(&file).unwrap();
    assert_eq!(
        (raw.mtime, raw.size),
        (Some(written.0), Some(written.1)),
        "the stamps are refreshed from the written descriptor"
    );
    assert_ne!(written, initial, "the tag write changed the file");
    assert!(close(
        read_replaygain_tags(&file).track_gain_db.unwrap(),
        -6.0
    ));

    // A non-forced rescan with the stored SAF stamps has nothing to re-parse.
    let feed = saf_feed(&env, doc, "s1.flac", written);
    let again = Scanner::scan_sources(&[&feed], quick(), None, None).unwrap();
    assert_eq!(again.updated_tracks, 0, "{again:?}");
    assert!(again.updated_ids.is_empty(), "{again:?}");
}

#[cfg(feature = "fd-io")]
#[test]
fn an_fd_write_failure_keeps_the_file_and_sets_the_marker() {
    let env = TestEnv::new("rg-fd-fault");
    let a = env.music.join("Album/01.flac");
    write_flac(&a, &Fixture::new("One", "Artist", "Album", 1));
    scan(&env, false);
    let id = track_by_path(&a).id;
    let gate = Gate::writable(env.root.join("scratch")).with_fd();
    let before = fs::read(&a).unwrap();

    fault::arm(Some(Point::BeforeSave));
    let report = apply_one(&id, -6.0, 0.5, &gate);
    assert_eq!(report.write_failed, 1, "{report:?}");
    assert_eq!(fs::read(&a).unwrap(), before, "the file is untouched");
    assert_eq!(read_replaygain_tags(&a).track_gain_db, None);
    assert!(write_failed(&raw_track(&a)), "the marker is set");

    let report = apply_one(&id, -6.0, 0.5, &gate);
    assert_eq!(report.written, 1, "{report:?}");
    assert!(!write_failed(&raw_track(&a)));
    assert!(close(read_replaygain_tags(&a).track_gain_db.unwrap(), -6.0));
}

#[test]
fn a_short_track_gets_zero_track_tags_and_the_pooled_album_tags() {
    let env = TestEnv::new("rg-short-mixed");
    let a = env.music.join("Album/01.flac");
    let b = env.music.join("Album/02.flac");
    write_flac(&a, &Fixture::new("One", "Artist", "Album", 1));
    write_flac(&b, &Fixture::new("Two", "Artist", "Album", 2));
    scan(&env, false);
    let id_a = track_by_path(&a).id;
    let id_b = track_by_path(&b).id;

    let r_a = result(-6.0, 0.5, 0.1);
    let (album_gain, album_peak) = album_gain_with_clip_prevention([&r_a]);
    let gate = Gate::writable(env.root.join("scratch"));
    let report = apply_replay_gain_results(
        &[RgAlbumJob::album(vec![
            RgTrackMeasure::measured(id_a, r_a),
            RgTrackMeasure::measured(id_b.clone(), silent_result()),
        ])],
        &gate,
        false,
    )
    .unwrap();

    assert_eq!(report.written, 2, "{report:?}");
    assert_eq!(report.skipped, 0, "{report:?}");
    let tags = read_replaygain_tags(&b);
    assert_eq!(tags.track_gain_db, Some(0.0), "{tags:?}");
    assert_eq!(tags.track_peak, Some(0.0), "{tags:?}");
    assert!(close(tags.album_gain_db.unwrap(), album_gain), "{tags:?}");
    assert!(close(tags.album_peak.unwrap(), album_peak), "{tags:?}");

    let raw = raw_track(&b);
    assert_eq!(
        raw.extra[REPLAY_GAIN_KEY]["trackGain"],
        serde_json::json!(0.0_f32)
    );
    assert_eq!(
        raw.extra[REPLAY_GAIN_KEY]["trackPeak"],
        serde_json::json!(0.0_f32)
    );
    assert!(close(
        raw.extra[REPLAY_GAIN_KEY]["albumGain"].as_f64().unwrap(),
        album_gain
    ));
    assert!(!write_failed(&raw));
}

#[test]
fn an_all_silent_album_writes_zero_track_and_album_tags() {
    let env = TestEnv::new("rg-all-silent");
    let a = env.music.join("Album/01.flac");
    let b = env.music.join("Album/02.flac");
    write_flac(&a, &Fixture::new("One", "Artist", "Album", 1));
    write_flac(&b, &Fixture::new("Two", "Artist", "Album", 2));
    scan(&env, false);
    let id_a = track_by_path(&a).id;
    let id_b = track_by_path(&b).id;

    let gate = Gate::writable(env.root.join("scratch"));
    let report = apply_replay_gain_results(
        &[RgAlbumJob::album(vec![
            RgTrackMeasure::measured(id_a, silent_result()),
            RgTrackMeasure::measured(id_b, silent_result()),
        ])],
        &gate,
        false,
    )
    .unwrap();

    assert_eq!(report.written, 2, "{report:?}");
    assert_eq!(report.skipped, 0, "{report:?}");
    for path in [&a, &b] {
        let tags = read_replaygain_tags(path);
        assert_eq!(tags.track_gain_db, Some(0.0), "{tags:?}");
        assert_eq!(tags.track_peak, Some(0.0), "{tags:?}");
        assert_eq!(tags.album_gain_db, Some(0.0), "{tags:?}");
        assert_eq!(tags.album_peak, Some(0.0), "{tags:?}");
        let raw = raw_track(path);
        for (key, value) in [
            ("trackGain", 0.0),
            ("trackPeak", 0.0),
            ("albumGain", 0.0),
            ("albumPeak", 0.0),
        ] {
            assert_eq!(
                raw.extra[REPLAY_GAIN_KEY][key],
                serde_json::json!(value),
                "{key} for {}",
                path.display()
            );
        }
        assert!(!write_failed(&raw));
    }
}
