#![cfg(feature = "rg-scan")]

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use azurose_core::library::{AlbumDto, LibraryMap, TrackDto};
use azurose_core::{
    LibraryStore, ReplayGainBatch, ReplayGainTags, TagEdit, TagWriter, read_replaygain_tags,
};

use super::*;
use crate::test_util::app_dir;

const PI: f64 = std::f64::consts::PI;

fn write_s16_wav(path: &Path, sample_rate: u32, channels: u16, seconds: f64, amplitude: f64) {
    let frames = (f64::from(sample_rate) * seconds) as usize;
    let mut data = Vec::with_capacity(frames * usize::from(channels) * 2);
    for frame in 0..frames {
        let t = frame as f64 / f64::from(sample_rate);
        let sample = (2.0 * PI * 440.0 * t).sin() * amplitude;
        let value = (sample * 32_767.0).round() as i16;
        for _ in 0..channels {
            data.extend_from_slice(&value.to_le_bytes());
        }
    }
    let block_align = channels * 2;
    let byte_rate = sample_rate * u32::from(block_align);
    let mut wav = Vec::with_capacity(44 + data.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&channels.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&block_align.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
    wav.extend_from_slice(&data);
    std::fs::write(path, wav).unwrap();
}

/// (c) The in-process scan measures a synthetic fixture and writes gain tags through core's
/// apply pipeline.
#[test]
fn in_process_scan_writes_gains_through_the_apply_pipeline() {
    let (_guard, dir) = app_dir("rg-scan");
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).unwrap();
    let path = music.join("tone.wav");
    write_s16_wav(&path, 44_100, 2, 1.5, 0.3);
    let id = path.to_string_lossy().into_owned();

    let mut library = LibraryMap::new();
    library.insert(
        "Test Album".to_owned(),
        AlbumDto {
            name: Some("Test Album".to_owned()),
            artist: Some("Test Artist".to_owned()),
            tracks: Some(vec![TrackDto {
                id: Some(id.clone()),
                title: Some("Tone".to_owned()),
                artist: Some("Test Artist".to_owned()),
                album: Some("Test Album".to_owned()),
                duration: 1.5,
                file_path: Some(id.clone()),
                ..Default::default()
            }]),
            ..Default::default()
        },
    );
    LibraryStore::save_raw(&library).unwrap();

    let batches = vec![ReplayGainBatch {
        files: vec![path.clone()],
        album_mode: true,
    }];
    let cancel = AtomicBool::new(false);
    let outcome = run_replay_gain_batches(&batches, &cancel, HashSet::new, |_, _| {});

    assert!(!outcome.cancelled, "scan was cancelled");
    assert_eq!(outcome.tagged, 1, "errors: {:?}", outcome.errors);
    assert_eq!(outcome.failed, 0, "errors: {:?}", outcome.errors);

    let tags = read_replaygain_tags(&path);
    assert!(tags.track_gain_db.is_some(), "no track gain tag: {tags:?}");
    assert!(tags.album_gain_db.is_some(), "no album gain tag: {tags:?}");

    // The apply pipeline caches the gain in library.json in the same call.
    let raw = LibraryStore::load_raw().unwrap();
    let album = raw.get("Test Album").expect("album row");
    let track = album
        .tracks
        .as_ref()
        .and_then(|tracks| tracks.first())
        .expect("track row");
    let cached = track
        .extra
        .get(azurose_core::REPLAY_GAIN_KEY)
        .expect("cached replay gain");
    assert!(
        cached.get("trackGain").is_some() && cached.get("albumGain").is_some(),
        "unexpected cache shape: {cached}"
    );
}

/// An iOS `root:` ID (ADR 0002) is measured and tagged through the file it names.
#[test]
fn a_root_id_is_measured_and_tagged_through_its_file() {
    let (_guard, dir) = app_dir("rg-root");
    let path = synth(dir.path(), "tone.wav", 0.3);
    assert!(azurose_core::TrackLocator::open_root("rg-root", dir.path()));
    let id = Path::new("root:rg-root/tone.wav");
    save_library(&[("Album", id)]);

    let run = || {
        run_replay_gain_batches(&[batch(&[id], true)], &AtomicBool::new(false), HashSet::new, |_, _| {})
    };
    let first = run();
    assert_eq!((first.tagged, first.failed), (1, 0), "{:?}", first.errors);
    assert_eq!(first.modified_paths, [id]);
    assert!(read_replaygain_tags(&path).album_gain_db.is_some());
    let raw = LibraryStore::load_raw().unwrap();
    let stored = &raw["Album"].tracks.as_ref().unwrap()[0];
    assert!(stored.size.is_some(), "the stamp of the written file is kept");
    assert_eq!(run().skipped, 1, "the tags are found again");
    azurose_core::TrackLocator::close_root("rg-root");
}

// ---- batch pipeline: album/track mode, cancel, deferral and the write gate -------------------

fn synth(dir: &Path, name: &str, amplitude: f64) -> PathBuf {
    let path = dir.join(name);
    write_s16_wav(&path, 44_100, 2, 1.5, amplitude);
    path
}

fn save_library(rows: &[(&str, &Path)]) {
    let mut library = LibraryMap::new();
    for (album, path) in rows {
        let id = path.to_string_lossy().into_owned();
        let entry = library
            .entry((*album).to_owned())
            .or_insert_with(|| AlbumDto {
                name: Some((*album).to_owned()),
                artist: Some("Test Artist".to_owned()),
                ..Default::default()
            });
        entry.tracks.get_or_insert_with(Vec::new).push(TrackDto {
            id: Some(id.clone()),
            title: Some(
                path.file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or("Tone")
                    .to_owned(),
            ),
            artist: Some("Test Artist".to_owned()),
            album: Some((*album).to_owned()),
            duration: 1.5,
            file_path: Some(id),
            ..Default::default()
        });
    }
    LibraryStore::save_raw(&library).unwrap();
}

fn batch(files: &[&Path], album_mode: bool) -> ReplayGainBatch {
    ReplayGainBatch {
        files: files.iter().map(|path| (*path).to_path_buf()).collect(),
        album_mode,
    }
}

fn close(actual: Option<f64>, expected: Option<f64>) -> bool {
    match (actual, expected) {
        (Some(actual), Some(expected)) => (actual - expected).abs() <= 0.001,
        _ => false,
    }
}

/// A partly tagged album is not skipped: every track is measured and written so the pooled album
/// gain/peak covers the whole album (rsgain's whole-batch skip check).
#[test]
fn a_partially_tagged_album_is_measured_as_a_whole() {
    let (_guard, dir) = app_dir("rg-partial-album");
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).unwrap();
    let a = synth(&music, "a.wav", 0.3);
    let b = synth(&music, "b.wav", 0.6);
    save_library(&[("Test Album", &a), ("Test Album", &b)]);

    // An older scan left complete values in one file.
    TagWriter::write(
        &a,
        &TagEdit {
            replay_gain: Some(ReplayGainTags {
                track_gain_db: Some(9.0),
                track_peak: Some(0.9),
                album_gain_db: Some(8.0),
                album_peak: Some(0.8),
            }),
            ..TagEdit::default()
        },
    )
    .unwrap();

    let cancel = AtomicBool::new(false);
    let outcome = run_replay_gain_batches(
        &[batch(&[&a, &b], true)],
        &cancel,
        HashSet::new,
        |_, _| {},
    );

    assert!(!outcome.cancelled, "errors: {:?}", outcome.errors);
    assert_eq!(outcome.skipped, 0, "the album must not be skipped");
    assert_eq!(outcome.tagged, 2, "errors: {:?}", outcome.errors);
    let tags_a = read_replaygain_tags(&a);
    let tags_b = read_replaygain_tags(&b);
    assert!(
        !close(tags_a.track_gain_db, Some(9.0)),
        "the tagged file was not re-measured: {tags_a:?}"
    );
    assert!(
        close(tags_a.album_gain_db, tags_b.album_gain_db)
            && close(tags_a.album_peak, tags_b.album_peak),
        "the pool did not cover the whole album: {tags_a:?} vs {tags_b:?}"
    );
}

/// An album whose every file already carries album tags is skipped as a batch.
#[test]
fn an_album_with_every_file_tagged_is_skipped() {
    let (_guard, dir) = app_dir("rg-fully-tagged-album");
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).unwrap();
    let a = synth(&music, "a.wav", 0.3);
    let b = synth(&music, "b.wav", 0.6);
    save_library(&[("Test Album", &a), ("Test Album", &b)]);
    let complete = ReplayGainTags {
        track_gain_db: Some(-6.0),
        track_peak: Some(0.5),
        album_gain_db: Some(-5.0),
        album_peak: Some(0.6),
    };
    for path in [&a, &b] {
        TagWriter::write(
            path,
            &TagEdit {
                replay_gain: Some(complete),
                ..TagEdit::default()
            },
        )
        .unwrap();
    }

    let cancel = AtomicBool::new(false);
    let outcome = run_replay_gain_batches(
        &[batch(&[&a, &b], true)],
        &cancel,
        HashSet::new,
        |_, _| {},
    );
    assert!(!outcome.cancelled);
    assert_eq!(outcome.skipped, 2, "{:?}", outcome.errors);
    assert_eq!(outcome.tagged, 0);
    assert!(close(
        read_replaygain_tags(&a).track_gain_db,
        Some(-6.0)
    ));
}

/// `Unknown Album` batches write track values only and keep no album tags (and no album cache).
#[test]
fn unknown_album_tracks_write_track_tags_only() {
    let (_guard, dir) = app_dir("rg-track-only");
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).unwrap();
    let path = synth(&music, "loose.wav", 0.4);
    save_library(&[("Unknown Album", &path)]);

    let cancel = AtomicBool::new(false);
    let outcome = run_replay_gain_batches(
        &[batch(&[&path], false)],
        &cancel,
        HashSet::new,
        |_, _| {},
    );

    assert!(!outcome.cancelled, "errors: {:?}", outcome.errors);
    assert_eq!(outcome.tagged, 1, "errors: {:?}", outcome.errors);
    let tags = read_replaygain_tags(&path);
    assert!(tags.track_gain_db.is_some(), "{tags:?}");
    assert!(tags.track_peak.is_some(), "{tags:?}");
    assert_eq!(tags.album_gain_db, None, "track-only wrote an album gain");
    assert_eq!(tags.album_peak, None, "track-only wrote an album peak");

    let raw = LibraryStore::load_raw().unwrap();
    let track = raw
        .get("Unknown Album")
        .and_then(|album| album.tracks.as_ref())
        .and_then(|tracks| tracks.first())
        .expect("track row");
    let cached = track
        .extra
        .get(azurose_core::REPLAY_GAIN_KEY)
        .expect("cached replay gain");
    assert!(cached.get("trackGain").is_some(), "{cached}");
    assert!(cached.get("albumGain").is_none(), "{cached}");
}

/// A cancel between batches stops before the next one and keeps what was already written.
#[test]
fn a_cancel_between_batches_keeps_the_batches_already_written() {
    let (_guard, dir) = app_dir("rg-cancel-partial");
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).unwrap();
    let a = synth(&music, "a.wav", 0.3);
    let b = synth(&music, "b.wav", 0.6);
    save_library(&[("Album A", &a), ("Album B", &b)]);

    let cancel = AtomicBool::new(false);
    let outcome = run_replay_gain_batches(
        &[batch(&[&a], true), batch(&[&b], true)],
        &cancel,
        HashSet::new,
        |completed, _| {
            if completed >= 1 {
                cancel.store(true, Ordering::Relaxed);
            }
        },
    );

    assert!(outcome.cancelled, "the scan was not cancelled");
    assert_eq!(outcome.tagged, 1, "the first batch must be kept");
    assert!(
        read_replaygain_tags(&a).track_gain_db.is_some(),
        "the first batch was not written before the cancel"
    );
    assert_eq!(
        read_replaygain_tags(&b).track_gain_db,
        None,
        "the cancelled batch was written"
    );
}

/// A file that started playing while the scan ran is deferred at write time, like the plan does.
#[test]
fn a_file_that_starts_playing_before_its_batch_is_written_is_deferred() {
    let (_guard, dir) = app_dir("rg-defer-at-write");
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).unwrap();
    let a = synth(&music, "a.wav", 0.3);
    let b = synth(&music, "b.wav", 0.6);
    save_library(&[("Album A", &a), ("Album B", &b)]);

    let started = std::cell::Cell::new(false);
    let cancel = AtomicBool::new(false);
    let outcome = run_replay_gain_batches(
        &[batch(&[&a], true), batch(&[&b], true)],
        &cancel,
        || {
            if started.get() {
                HashSet::from([b.clone()])
            } else {
                HashSet::new()
            }
        },
        |completed, _| {
            if completed >= 1 {
                started.set(true);
            }
        },
    );

    assert!(!outcome.cancelled, "errors: {:?}", outcome.errors);
    assert_eq!(outcome.tagged, 1, "errors: {:?}", outcome.errors);
    assert_eq!(outcome.deferred_paths, vec![b.clone()]);
    assert!(read_replaygain_tags(&a).track_gain_db.is_some());
    assert_eq!(
        read_replaygain_tags(&b).track_gain_db,
        None,
        "the playing file was rewritten"
    );
}

/// The write gate is respected: a read-only file is reported and left byte-identical.
#[test]
fn a_read_only_file_is_reported_as_failed_and_left_untouched() {
    let (_guard, dir) = app_dir("rg-read-only");
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).unwrap();
    let path = synth(&music, "locked.wav", 0.3);
    save_library(&[("Test Album", &path)]);
    let before = std::fs::read(&path).unwrap();
    let mut perms = std::fs::metadata(&path).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&path, perms).unwrap();

    let cancel = AtomicBool::new(false);
    let outcome = run_replay_gain_batches(
        &[batch(&[&path], true)],
        &cancel,
        HashSet::new,
        |_, _| {},
    );

    assert_eq!(outcome.failed, 1, "{:?}", outcome.errors);
    assert!(
        outcome.errors.iter().any(|error| error.contains("read-only")),
        "{:?}",
        outcome.errors
    );
    assert_eq!(std::fs::read(&path).unwrap(), before, "the file changed");
    assert_eq!(outcome.tagged, 0);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    }
    #[cfg(not(unix))]
    {
        let mut perms = std::fs::metadata(&path).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        std::fs::set_permissions(&path, perms).unwrap();
    }
}

#[test]
fn an_album_scan_queues_behind_a_running_scan_or_tag_write() {
    use super::{AlbumScanAction, album_scan_action};

    // A library scan or tag write queues the album for the drain instead of dropping it.
    assert_eq!(
        album_scan_action(true, false, true, false, true, false),
        AlbumScanAction::Queue
    );
    assert_eq!(
        album_scan_action(true, false, true, false, false, true),
        AlbumScanAction::Queue
    );
    // Idle starts now, and a running ReplayGain pass reports "in progress" (no second worker).
    assert_eq!(
        album_scan_action(true, false, true, false, false, false),
        AlbumScanAction::Start
    );
    assert_eq!(
        album_scan_action(true, false, true, true, false, false),
        AlbumScanAction::Running
    );
    assert_eq!(
        album_scan_action(false, false, true, false, false, false),
        AlbumScanAction::Missing
    );
    assert_eq!(
        album_scan_action(true, true, true, false, false, false),
        AlbumScanAction::Empty
    );
    assert_eq!(
        album_scan_action(true, false, false, false, false, false),
        AlbumScanAction::Unavailable
    );
}

#[test]
fn queued_album_targets_are_deduplicated_for_the_drain() {
    use std::path::PathBuf;

    let mut state = super::ReplayGainState::new();
    super::queue_manual_paths(
        &mut state,
        [PathBuf::from("/m/a.wav"), PathBuf::from("/m/a.wav")],
    );
    super::queue_manual_paths(&mut state, [PathBuf::from("/m/a.wav")]);
    assert_eq!(state.pending_manual_paths, [PathBuf::from("/m/a.wav")]);
}
