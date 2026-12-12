#![cfg(feature = "rg-scan")]

use std::path::Path;
use std::sync::atomic::AtomicBool;

use azurose_core::library::{AlbumDto, LibraryMap, TrackDto};
use azurose_core::{LibraryStore, ReplayGainBatch, read_replaygain_tags};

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
/// apply pipeline with the `rsgain` feature off.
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
    let outcome = run_replay_gain_batches(&batches, &cancel, |_, _| {});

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
