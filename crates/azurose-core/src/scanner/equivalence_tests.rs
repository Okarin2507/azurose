//! The key source test: one fixture tree scanned through a `DirectoryWalker` and through a
//! synthetic `ExternalFeed` must produce identical albums, track fields and covers.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use super::source::{ExternalFeed, RootStatus, TrackSource};
use super::*;
use crate::library::LibraryStore;
use crate::test_util::{Fixture, TempDir, write_flac};

fn quick() -> ScanOptions {
    ScanOptions {
        max_threads: Some(2),
        ..ScanOptions::default()
    }
}

fn scan_one(source: &dyn TrackSource, options: ScanOptions) -> ScanResult {
    Scanner::scan_sources(&[source], options, None, None).unwrap()
}

#[derive(Debug, PartialEq)]
struct AlbumShape {
    name: String,
    artist: String,
    year: i32,
    cover_file: Option<String>,
    tracks: Vec<TrackShape>,
}

#[derive(Debug, PartialEq)]
struct TrackShape {
    title: String,
    artist: String,
    album: String,
    duration_bits: u64,
    track_number: i32,
    disc_number: i32,
    codec: String,
    sample_rate: i32,
    bits_per_sample: i32,
    channels: i32,
    replay_gain: String,
    cover_file: Option<String>,
}

fn shape(albums: &[crate::models::Album]) -> Vec<AlbumShape> {
    let mut out: Vec<AlbumShape> = albums
        .iter()
        .map(|album| {
            let mut tracks: Vec<TrackShape> = album
                .tracks
                .iter()
                .map(|track| TrackShape {
                    title: track.title.clone(),
                    artist: track.artist.clone(),
                    album: track.album.clone(),
                    duration_bits: track.duration.to_bits(),
                    track_number: track.track_number,
                    disc_number: track.disc_number,
                    codec: track.codec.clone(),
                    sample_rate: track.sample_rate,
                    bits_per_sample: track.bits_per_sample,
                    channels: track.channels,
                    replay_gain: format!(
                        "{:?}/{:?}/{:?}/{:?}",
                        track.replay_gain.track_gain_db,
                        track.replay_gain.track_peak,
                        track.replay_gain.album_gain_db,
                        track.replay_gain.album_peak
                    ),
                    cover_file: track
                        .cover_full_path
                        .as_deref()
                        .and_then(Path::file_name)
                        .map(|name| name.to_string_lossy().into_owned()),
                })
                .collect();
            tracks.sort_by(|a, b| {
                (a.disc_number, a.track_number, &a.title).cmp(&(
                    b.disc_number,
                    b.track_number,
                    &b.title,
                ))
            });
            AlbumShape {
                name: album.name.clone(),
                artist: album.artist.clone(),
                year: album.year,
                cover_file: album
                    .cover_full_path
                    .as_deref()
                    .and_then(Path::file_name)
                    .map(|name| name.to_string_lossy().into_owned()),
                tracks,
            }
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn copy_dir(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap().flatten() {
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}

fn all_audio_files(root: &Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if Scanner::is_audio_file(&path) {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

#[test]
fn the_same_tree_scanned_through_a_walker_and_a_feed_produces_identical_albums() {
    let tree = TempDir::new("equivalence-tree");
    let music = tree.join("music");
    let fixtures =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts/fixtures/desktop-1.0.0/audio");
    copy_dir(&fixtures, &music);

    // Synthetic folders for the grouping rules: multi-disc, a split album in one folder, the same
    // album tag in two artist folders, a mixed-artist compilation, and tags differing only by case.
    write_flac(
        &music.join("Live/CD1/01.flac"),
        &Fixture::new("One", "Live Band", "Live", 1),
    );
    write_flac(
        &music.join("Live/CD2/01.flac"),
        &Fixture::new("Two", "Live Band", "Live", 2),
    );
    write_flac(
        &music.join("Split/01.flac"),
        &Fixture::new("A", "Artist A", "Split EP", 1),
    );
    write_flac(
        &music.join("Split/02.flac"),
        &Fixture::new("B", "Artist B", "Split EP", 2),
    );
    write_flac(
        &music.join("Artist A/Greatest Hits/01.flac"),
        &Fixture::new("C", "Artist A", "Greatest Hits", 1),
    );
    write_flac(
        &music.join("Artist B/Greatest Hits/01.flac"),
        &Fixture::new("D", "Artist B", "Greatest Hits", 1),
    );
    write_flac(
        &music.join("Compilation/01.flac"),
        &Fixture::new("E", "Comp One", "Hits", 1),
    );
    write_flac(
        &music.join("Compilation/02.flac"),
        &Fixture::new("F", "Comp Two", "Hits", 2),
    );
    // The same album and artist tag with a different case: one album, one artist spelling.
    write_flac(
        &music.join("Case/01.flac"),
        &Fixture::new("G", "The Band", "Case", 1),
    );
    write_flac(
        &music.join("Case/02.flac"),
        &Fixture::new("H", "the band", "Case", 2),
    );

    let dir_app = TempDir::new("equivalence-dir-app");
    let feed_app = TempDir::new("equivalence-feed-app");

    let dir_albums = crate::paths::with_test_app_dir(&dir_app, || {
        let res = Scanner::scan(std::slice::from_ref(&music), quick(), None, None).unwrap();
        assert!(res.added_tracks > 0, "{res:?}");
        assert_eq!(res.missing_tracks, 0);
        assert_eq!(res.suspect_tracks, 0);
        LibraryStore::load().unwrap()
    });

    let feed_albums = crate::paths::with_test_app_dir(&feed_app, || {
        let mut feed = ExternalFeed::new();
        feed.add_files(all_audio_files(&music));
        feed.add_volume_root(music.to_string_lossy(), RootStatus::Complete);
        let res = scan_one(&feed, quick());
        assert!(res.added_tracks > 0, "{res:?}");
        LibraryStore::load().unwrap()
    });

    let dir_shape = shape(&dir_albums);
    let feed_shape = shape(&feed_albums);
    assert_eq!(
        dir_shape, feed_shape,
        "the same tree must group identically through both sources"
    );

    // The fixture set really exercised the grouping rules (multi-disc + compilation + collision).
    let names: HashSet<&str> = dir_shape.iter().map(|album| album.name.as_str()).collect();
    assert!(names.contains("Live"), "{names:?}");
    assert!(names.contains("Hits"), "{names:?}");
    assert!(names.contains("Greatest Hits"), "{names:?}");
    assert!(
        names.iter().any(|name| name.starts_with("Greatest Hits (")),
        "a name collision gets a suffixed key: {names:?}"
    );
    assert!(
        dir_shape
            .iter()
            .find(|album| album.name == "Live")
            .is_some_and(|album| album.tracks.len() == 2),
        "both disc folders are one album"
    );
}
