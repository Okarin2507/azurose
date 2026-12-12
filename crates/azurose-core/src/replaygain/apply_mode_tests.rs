//! Track-only apply mode: an `Unknown Album` track writes and caches track values only, and any
//! album tags already in the file stay untouched (rsgain track mode). Album jobs are unchanged.

use std::fs::File;
use std::path::Path;

use super::*;
use crate::library::{LibraryStore, REPLAY_GAIN_KEY};
use crate::models::UNKNOWN_ALBUM;
use crate::r128::{R128TrackResult, album_gain_with_clip_prevention};
use crate::scanner::{PrunePolicy, ScanOptions, Scanner};
use crate::tag_writer::{TagEdit, TagWriter};
use crate::test_util::{Fixture, TestEnv, write_flac};

/// A gate that allows every write through the path backend.
struct Writable;

impl RgWriteAccess for Writable {
    fn check(&self, _id: &str) -> RgAccess {
        RgAccess::Writable
    }

    fn open_rw(&self, _id: &str) -> Option<File> {
        None
    }
}

fn result(gain_db: f32, peak: f32) -> R128TrackResult {
    R128TrackResult {
        gain_db,
        peak,
        integrated_lufs: -18.0 - gain_db,
        block_energies: vec![0.1],
    }
}

fn close(actual: Option<f64>, expected: f32) -> bool {
    actual.is_some_and(|value| (value - f64::from(expected)).abs() <= 0.0051)
}

fn scan(env: &TestEnv) {
    Scanner::scan(
        std::slice::from_ref(&env.music),
        ScanOptions {
            prune: PrunePolicy::Safe,
            max_threads: Some(1),
            ..Default::default()
        },
        None,
        None,
    )
    .unwrap();
}

fn track_id(path: &Path) -> String {
    LibraryStore::load()
        .unwrap()
        .into_iter()
        .flat_map(|album| album.tracks)
        .find(|track| Path::new(&track.file_path) == path)
        .unwrap_or_else(|| panic!("track not in library: {}", path.display()))
        .id
}

fn cached_gain(path: &Path) -> serde_json::Value {
    LibraryStore::load_raw()
        .unwrap()
        .into_values()
        .flat_map(|album| album.tracks.unwrap_or_default())
        .find(|track| track.file_path.as_deref() == Some(path.to_string_lossy().as_ref()))
        .unwrap_or_else(|| panic!("track not in library.json: {}", path.display()))
        .extra
        .get(REPLAY_GAIN_KEY)
        .cloned()
        .unwrap_or_default()
}

#[test]
fn a_track_only_job_writes_no_album_tags_and_keeps_the_existing_ones() {
    let env = TestEnv::new("rg-track-only");
    let song = env.music.join("Loose/01.flac");
    write_flac(
        &song,
        &Fixture::new("One", "Artist", UNKNOWN_ALBUM, 1),
    );
    scan(&env);
    let id = track_id(&song);

    // An older album scan left album values in this file.
    TagWriter::write(
        &song,
        &TagEdit {
            replay_gain: Some(ReplayGainTags {
                track_gain_db: Some(1.0),
                track_peak: Some(0.5),
                album_gain_db: Some(2.0),
                album_peak: Some(0.75),
            }),
            ..TagEdit::default()
        },
    )
    .unwrap();

    let report = apply_replay_gain_results(
        &[RgAlbumJob::track_only(vec![RgTrackMeasure::measured(
            id,
            result(-6.0, 0.4),
        )])],
        &Writable,
        false,
    )
    .unwrap();

    assert_eq!(report.written, 1, "{report:?}");
    let tags = read_replaygain_tags(&song);
    assert!(close(tags.track_gain_db, -6.0), "{tags:?}");
    assert!(close(tags.track_peak, 0.4), "{tags:?}");
    assert!(
        close(tags.album_gain_db, 2.0) && close(tags.album_peak, 0.75),
        "track-only mode touched the existing album tags: {tags:?}"
    );

    let cached = cached_gain(&song);
    assert!(cached.get("trackGain").is_some(), "{cached}");
    assert!(cached.get("trackPeak").is_some(), "{cached}");
    assert!(
        cached.get("albumGain").is_none() && cached.get("albumPeak").is_none(),
        "track-only mode cached album values: {cached}"
    );
}

#[test]
fn an_album_job_still_writes_and_caches_the_pooled_album_values() {
    let env = TestEnv::new("rg-album-mode");
    let a = env.music.join("Album/01.flac");
    let b = env.music.join("Album/02.flac");
    write_flac(&a, &Fixture::new("One", "Artist", "Album", 1));
    write_flac(&b, &Fixture::new("Two", "Artist", "Album", 2));
    scan(&env);
    let id_a = track_id(&a);
    let id_b = track_id(&b);

    let r_a = result(-6.0, 0.5);
    let r_b = result(-3.0, 0.8);
    let (album_gain, album_peak) = album_gain_with_clip_prevention([&r_a, &r_b]);
    let report = apply_replay_gain_results(
        &[RgAlbumJob::album(vec![
            RgTrackMeasure::measured(id_a, r_a),
            RgTrackMeasure::measured(id_b, r_b),
        ])],
        &Writable,
        false,
    )
    .unwrap();

    assert_eq!(report.written, 2, "{report:?}");
    for path in [&a, &b] {
        let tags = read_replaygain_tags(path);
        assert!(close(tags.album_gain_db, album_gain), "{tags:?}");
        assert!(close(tags.album_peak, album_peak), "{tags:?}");
        let cached = cached_gain(path);
        assert!(cached.get("albumGain").is_some(), "{cached}");
    }
}
