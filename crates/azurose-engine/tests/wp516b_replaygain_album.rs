//! WP5.16b GAP-E7: an album-scoped ReplayGain scan measures and writes only the named album,
//! through the same progress and completion events as the library-wide scan.
#![cfg(feature = "rg-scan")]

use std::f64::consts::PI;
use std::path::Path;
use std::time::Duration;

use azurose_core::read_replaygain_tags;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::library as library_command;
use azurose_engine::protocol::event::EventKind;

#[path = "support/mock.rs"]
mod mock;

#[path = "support/harness.rs"]
mod harness;

const PI2: f64 = PI;

fn write_s16_wav(path: &Path, sample_rate: u32, seconds: f64, amplitude: f64) {
    let frames = (f64::from(sample_rate) * seconds) as usize;
    let mut data = Vec::with_capacity(frames * 4);
    for frame in 0..frames {
        let t = frame as f64 / f64::from(sample_rate);
        let sample = (2.0 * PI2 * 440.0 * t).sin() * amplitude;
        let value = (sample * 32_767.0).round() as i16;
        data.extend_from_slice(&value.to_le_bytes());
        data.extend_from_slice(&value.to_le_bytes());
    }
    let block_align = 4u16;
    let byte_rate = sample_rate * u32::from(block_align);
    let mut wav = Vec::with_capacity(44 + data.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&block_align.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
    wav.extend_from_slice(&data);
    std::fs::write(path, wav).expect("write wav");
}

fn seed(dir: &Path) -> (String, String, String) {
    let music = dir.join("music");
    std::fs::create_dir_all(&music).expect("music dir");
    let album_path = music.join("album.wav");
    let other_path = music.join("other.wav");
    write_s16_wav(&album_path, 44_100, 1.5, 0.3);
    write_s16_wav(&other_path, 44_100, 1.5, 0.2);
    let album_track = album_path.to_string_lossy().into_owned();
    let other_track = other_path.to_string_lossy().into_owned();
    let json = serde_json::json!({
        "Album Target": {
            "name": "Album Target",
            "artist": "Artist A",
            "year": 2020,
            "addedAt": 1,
            "tracks": [{
                "id": album_track,
                "title": "Target",
                "artist": "Artist A",
                "album": "Album Target",
                "filePath": album_track,
                "duration": 1.5
            }]
        },
        "Album Other": {
            "name": "Album Other",
            "artist": "Artist B",
            "year": 2021,
            "addedAt": 2,
            "tracks": [{
                "id": other_track,
                "title": "Other",
                "artist": "Artist B",
                "album": "Album Other",
                "filePath": other_track,
                "duration": 1.5
            }]
        }
    });
    std::fs::write(
        dir.join("library.json"),
        serde_json::to_vec(&json).expect("library json"),
    )
    .expect("write library.json");
    (
        album_track,
        other_track,
        "Album Target\u{1f}Artist A".to_owned(),
    )
}

#[test]
fn album_scoped_scan_tags_only_that_album_with_the_usual_events() {
    let _guard = harness::lock_app_dir();
    let dir = harness::TempDir::new("wp516b-rg-album");
    let (album_track, other_track, album_key) = seed(dir.path());
    let (engine, _handle) = harness::start(&dir, harness::base_settings());
    // The startup load is answered by the actor before this snapshot resolves.
    assert_eq!(
        harness::block_on(engine.snapshot())
            .expect("snapshot")
            .library
            .album_count,
        2
    );

    let mut stream = engine.subscribe();
    assert!(engine.send(Command::Library(
        library_command::Command::ScanReplayGainAlbum(album_key)
    )));
    let saw_progress = std::cell::Cell::new(false);
    let finished = harness::block_on(async {
        tokio::time::timeout(Duration::from_secs(30), async {
            loop {
                let event = stream.recv().await.expect("event stream");
                match &event.kind {
                    EventKind::Library(azurose_engine::protocol::event::library::Event::ScanProgress {
                        phase,
                        ..
                    }) if phase == "replaygain" => saw_progress.set(true),
                    EventKind::Library(
                        azurose_engine::protocol::event::library::Event::ScanFinished { .. },
                    ) if saw_progress.get() => return event.kind,
                    _ => {}
                }
            }
        })
        .await
        .expect("album scan finished within 30 s")
    });
    assert!(saw_progress.get(), "no replaygain progress event");
    let EventKind::Library(azurose_engine::protocol::event::library::Event::ScanFinished {
        cancelled,
    }) = finished
    else {
        unreachable!()
    };
    assert!(!cancelled);

    let target = read_replaygain_tags(Path::new(&album_track));
    assert!(
        target.track_gain_db.is_some() && target.album_gain_db.is_some(),
        "target album got no gain tags: {target:?}"
    );
    let other = read_replaygain_tags(Path::new(&other_track));
    assert!(
        other.track_gain_db.is_none() && other.album_gain_db.is_none(),
        "the scan touched another album: {other:?}"
    );

    // An unknown key is a notice, not a scan.
    let mut stream = engine.subscribe();
    assert!(engine.send(Command::Library(
        library_command::Command::ScanReplayGainAlbum("Nope\u{1f}Nobody".to_owned())
    )));
    let notice = harness::block_on(async {
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let event = stream.recv().await.expect("event stream");
                if let EventKind::Engine(azurose_engine::protocol::event::engine::Event::Notice {
                    text,
                    ..
                }) = &event.kind
                {
                    // The album scan's own completion notice follows its ScanFinished, so it
                    // can still arrive on this fresh subscription: skip it.
                    if text.starts_with("ReplayGain complete") {
                        continue;
                    }
                    return text.clone();
                }
            }
        })
        .await
        .expect("notice within 5 s")
    });
    assert!(notice.contains("album not found"), "{notice}");

    harness::shutdown(&engine);
}
