//! Tests for the ReplayGain batch planner and tag reading/writing.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::*;
use crate::models::{Album, Track, UNKNOWN_ALBUM, UNKNOWN_ARTIST};

fn make_track(path: &str, album: &str) -> Track {
    Track {
        id: path.to_owned(),
        title: "T".to_owned(),
        artist: "Artist".to_owned(),
        album: album.to_owned(),
        duration: 1.0,
        file_path: path.to_owned(),
        track_number: 1,
        disc_number: 1,
        codec: "FLAC".to_owned(),
        sample_rate: 44_100,
        bits_per_sample: 16,
        channels: 2,
        bitrate_kbps: 0,
        src: None,
        replay_gain: Default::default(),
        cover_thumb_path: None,
        cover_full_path: None,
    }
}

fn make_album(name: &str, paths: &[&str]) -> Album {
    Album {
        name: name.to_owned(),
        artist: UNKNOWN_ARTIST.to_owned(),
        cover_thumb_path: None,
        cover_full_path: None,
        year: 2024,
        added_at: 1,
        tracks: paths.iter().map(|p| make_track(p, name)).collect(),
    }
}

#[test]
fn supported_extensions_cover_rsgain_formats_and_reject_aac_alac() {
    for ok in [
        "/music/a.flac",
        "/music/b.MP3",
        "/music/c.opus",
        "/music/d.m4a",
        "/music/e.ogg",
        "/music/f.wav",
        "/music/g.wv",
    ] {
        assert!(is_rsgain_supported(Path::new(ok)), "{ok}");
    }
    for bad in [
        "/music/a.aac",
        "/music/b.alac",
        "/music/c.jpg",
        "/music/noext",
    ] {
        assert!(!is_rsgain_supported(Path::new(bad)), "{bad}");
    }
}

#[test]
fn planner_groups_albums_isolates_unknown_and_defers_active_playback() {
    let albums = vec![
        make_album("Real Album", &["/m/a/01.flac", "/m/a/02.flac"]),
        make_album("Playing Album", &["/m/p/01.flac", "/m/p/02.flac"]),
        make_album(
            UNKNOWN_ALBUM,
            &["/m/u/01.mp3", "/m/u/02.flac", "/m/u/03.aac"],
        ),
    ];
    let active = HashSet::from([PathBuf::from("/m/p/02.flac"), PathBuf::from("/m/u/01.mp3")]);

    // Full library plan
    let full = plan_replaygain_batches(&albums, None, &active);
    assert_eq!(full.unsupported_tracks, 1);
    assert_eq!(
        full.deferred_paths,
        vec![
            PathBuf::from("/m/p/01.flac"),
            PathBuf::from("/m/p/02.flac"),
            PathBuf::from("/m/u/01.mp3"),
        ]
    );
    assert_eq!(
        full.batches,
        vec![
            ReplayGainBatch {
                files: vec![PathBuf::from("/m/a/01.flac"), PathBuf::from("/m/a/02.flac")],
                album_mode: true,
            },
            ReplayGainBatch {
                files: vec![PathBuf::from("/m/u/02.flac")],
                album_mode: false,
            },
        ]
    );

    // Incremental target targeting just track 01 of Real Album expands to full album;
    // targeting unknown track 02 runs only track 02.
    let targets = HashSet::from([PathBuf::from("/m/a/01.flac"), PathBuf::from("/m/u/02.flac")]);
    let inc = plan_replaygain_batches(&albums, Some(&targets), &HashSet::new());
    assert_eq!(inc.unsupported_tracks, 0);
    assert!(inc.deferred_paths.is_empty());
    assert_eq!(
        inc.batches,
        vec![
            ReplayGainBatch {
                files: vec![PathBuf::from("/m/a/01.flac"), PathBuf::from("/m/a/02.flac")],
                album_mode: true,
            },
            ReplayGainBatch {
                files: vec![PathBuf::from("/m/u/02.flac")],
                album_mode: false,
            },
        ]
    );
}
