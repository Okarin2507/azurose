use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::super::cover_extract::{FolderImageCache, find_and_save_cover, save_cover};
use super::super::*;
use super::quick;
use crate::library::{AlbumDto, LibraryStore, TrackDto};
use crate::paths::CoverPaths;
use crate::test_util::{Fixture, TestEnv, write_flac, write_png};

#[test]
fn resync_covers_clears_cache_and_reextracts_without_pruning() {
    let env = TestEnv::new("resync-covers");
    write_flac(
        &env.music.join("Alpha/01.flac"),
        &Fixture::new("One", "Artist X", "Alpha", 1).with_cover(),
    );
    Scanner::scan(std::slice::from_ref(&env.music), quick(), None, None).unwrap();

    let albums = LibraryStore::load().unwrap();
    let old_cover = albums[0].cover_full_path.as_deref().unwrap().to_owned();
    assert!(Path::new(&old_cover).is_file());

    // Simulate missing/cleared cached cover file on disk; resync_covers forces re-extraction.
    fs::remove_file(&old_cover).unwrap();
    assert!(!Path::new(&old_cover).exists());

    let res = Scanner::scan(
        std::slice::from_ref(&env.music),
        ScanOptions {
            resync_covers: true,
            ..quick()
        },
        None,
        None,
    )
    .unwrap();
    assert_eq!(res.covers, 1);
    assert_eq!(res.removed_tracks, 0);
    assert_eq!(res.missing_tracks, 0);
    assert!(Path::new(&old_cover).is_file());
}

#[test]
fn save_cover_rejects_garbage_without_writing_anything() {
    let _env = TestEnv::new("scanner-save-cover-garbage");
    fs::create_dir_all(CoverPaths::cover_dir()).unwrap();
    let mut cache = HashMap::new();
    assert!(save_cover(b"garbage", &mut cache).is_none());
    assert!(cache.is_empty());
    let names: Vec<String> = fs::read_dir(CoverPaths::cover_dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(names.is_empty(), "{names:?}");
}

#[test]
fn save_cover_keeps_small_png_and_webp_in_their_own_format() {
    let _env = TestEnv::new("scanner-cover-formats");
    fs::create_dir_all(CoverPaths::cover_dir()).unwrap();
    let mut cache = HashMap::new();

    let png_path = CoverPaths::cover_dir().join("tmp.png");
    write_png(&png_path, [12, 34, 56]);
    let png_bytes = fs::read(&png_path).unwrap();
    fs::remove_file(&png_path).unwrap();
    let (url_png, _) = save_cover(&png_bytes, &mut cache).expect("saved PNG");
    assert!(url_png.ends_with(".png"), "{url_png}");

    let mut webp_buf = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        4,
        4,
        image::Rgb([90, 120, 200]),
    ))
    .write_to(&mut webp_buf, image::ImageFormat::WebP)
    .expect("encode WebP");
    let (url_webp, _) = save_cover(&webp_buf.into_inner(), &mut cache).expect("saved WebP");
    assert!(url_webp.ends_with(".webp"), "{url_webp}");
}

/// A source that counts how often a folder is listed; it has no embedded pictures.
struct CountingSource {
    calls: AtomicUsize,
}

impl CountingSource {
    fn new() -> Self {
        Self {
            calls: AtomicUsize::new(0),
        }
    }
}

impl TrackSource for CountingSource {
    fn walk(&self, _cancel: &dyn Fn() -> bool) -> Walk {
        Walk::default()
    }

    fn key(&self, id: &str) -> String {
        id.to_lowercase()
    }

    fn play_uri(&self, _id: &str) -> Option<String> {
        None
    }

    fn open(&self, _id: &str) -> Option<fs::File> {
        None
    }

    fn confirm_gone(&self, _id: &str) -> Gone {
        Gone::Unknown
    }

    fn folder_images(&self, folder: &str) -> Option<Vec<PathBuf>> {
        assert_eq!(folder.to_lowercase(), "/music/album");
        self.calls.fetch_add(1, Ordering::Relaxed);
        Some(Vec::new())
    }

    fn owns(&self, id: &str) -> bool {
        id.starts_with('/')
    }

    fn is_under(&self, _id: &str, _root: &str) -> bool {
        false
    }
}

#[test]
fn one_folder_is_listed_once_per_scan_even_for_a_large_album() {
    let source = CountingSource::new();
    let sources: [&dyn TrackSource; 1] = [&source];
    let album = AlbumDto {
        name: Some("Album".to_owned()),
        tracks: Some(
            (1..=500)
                .map(|i| TrackDto {
                    file_path: Some(format!("/Music/Album/{i:03}.flac")),
                    ..TrackDto::default()
                })
                .collect(),
        ),
        ..AlbumDto::default()
    };
    let mut cover_cache = HashMap::new();
    let mut folder_cache = FolderImageCache::new();

    assert!(
        find_and_save_cover(&album, None, &sources, &mut cover_cache, &mut folder_cache).is_none()
    );
    assert_eq!(
        source.calls.load(Ordering::Relaxed),
        1,
        "500 tracks in one folder list it once, not once per track"
    );

    // A second album in the same folder reuses the scan-wide folder cache.
    assert!(
        find_and_save_cover(&album, None, &sources, &mut cover_cache, &mut folder_cache).is_none()
    );
    assert_eq!(
        source.calls.load(Ordering::Relaxed),
        1,
        "a folder is listed once per scan"
    );
}
