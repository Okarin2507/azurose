use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use lofty::file::FileType;

use super::cover_extract::save_cover;
use super::grouping::merge_split_albums;
use super::metadata::codec_name;
use super::prune::{collect_missing, prune_tracks};
use super::source::{DirectoryWalker, KeyCase, TrackSource};
use super::*;
use crate::library::{
    AlbumDto, LibraryMap, LibraryStore, REPLAY_GAIN_KEY, SCAN_SCHEMA, SCAN_SCHEMA_KEY, TrackDto,
};
use crate::paths::CoverPaths;
use crate::test_util::{Fixture, TempDir, TestEnv, set_replaygain, write_flac, write_png};

fn quick() -> ScanOptions {
    ScanOptions {
        max_threads: Some(2),
        ..ScanOptions::default()
    }
}

#[test]
fn directory_scan_writes_library_and_covers() {
    let env = TestEnv::new("dir-scan");
    write_flac(
        &env.music.join("Alpha/01.flac"),
        &Fixture::new("One", "Artist X", "Alpha", 1).with_cover(),
    );
    write_flac(
        &env.music.join("Alpha/02.flac"),
        &Fixture::new("Two", "Artist X", "Alpha", 2),
    );
    write_flac(
        &env.music.join("Beta/01.flac"),
        &Fixture::new("Solo", "Artist Y", "Beta", 1),
    );

    let res = Scanner::scan(std::slice::from_ref(&env.music), quick(), None, None).unwrap();
    assert_eq!(res.added_tracks, 3);
    assert_eq!(res.new_albums, 2);
    assert_eq!(res.covers, 1, "only Alpha has artwork");
    assert!(!res.cancelled);

    assert!(
        LibraryStore::library_path().exists(),
        "library.json written"
    );

    let albums = LibraryStore::load().unwrap();
    let alpha = albums.iter().find(|a| a.name == "Alpha").expect("Alpha");
    let beta = albums.iter().find(|a| a.name == "Beta").expect("Beta");
    assert_eq!(alpha.tracks.len(), 2);
    assert_eq!(alpha.tracks[0].title, "One");
    assert_eq!(alpha.tracks[1].track_number, 2);
    assert_eq!(alpha.year, 2021);
    assert_eq!(alpha.tracks[0].sample_rate, 44100);
    assert!(alpha.tracks[0].play_uri().starts_with("file://"));
    let thumb = alpha
        .cover_thumb_path
        .as_deref()
        .expect("Alpha thumb cover");
    let full = alpha.cover_full_path.as_deref().expect("Alpha full cover");
    assert_eq!(thumb, full, "single content-addressed cover file");
    assert!(thumb.exists(), "thumb cover exists on disk");
    assert!(
        CoverPaths::is_content_cover_file(thumb),
        "content-addressed cover name: {}",
        thumb.display()
    );
    assert!(beta.cover_thumb_path.is_none());

    // Every freshly parsed track carries the current scan schema.
    let raw = LibraryStore::load_raw().unwrap();
    for album in raw.values() {
        for t in album.tracks.iter().flatten() {
            assert_eq!(
                t.extra.get(SCAN_SCHEMA_KEY).and_then(|v| v.as_u64()),
                Some(SCAN_SCHEMA),
                "{}",
                t.file_path.as_deref().unwrap_or("?")
            );
        }
    }

    // Unchanged files are not re-parsed or re-added.
    let again = Scanner::scan(std::slice::from_ref(&env.music), quick(), None, None).unwrap();
    assert!(!again.changed(), "{again:?}");
}

#[test]
fn progress_reports_counts() {
    let env = TestEnv::new("progress");
    for i in 1..=4 {
        write_flac(
            &env.music.join(format!("A/{i:02}.flac")),
            &Fixture::new(&format!("T{i}"), "X", "A", i),
        );
    }
    let mut events = Vec::new();
    let mut cb = |p: ScanProgress| events.push((p.phase, p.scanned, p.total));
    Scanner::scan(
        std::slice::from_ref(&env.music),
        quick(),
        None,
        Some(&mut cb),
    )
    .unwrap();
    assert!(events.contains(&(ScanPhase::Scanning, 4, 4)), "{events:?}");
}

#[test]
fn cancelled_scan_saves_nothing() {
    let env = TestEnv::new("cancel");
    write_flac(
        &env.music.join("A/01.flac"),
        &Fixture::new("T", "X", "A", 1),
    );
    let cancel = AtomicBool::new(true);
    let res = Scanner::scan(
        std::slice::from_ref(&env.music),
        quick(),
        Some(&cancel),
        None,
    )
    .unwrap();
    assert!(res.cancelled);
    assert!(!res.changed());
    assert!(
        !LibraryStore::library_path().exists(),
        "cancelled scan saves nothing"
    );
}

#[test]
fn cancelling_during_covers_keeps_parsed_tracks() {
    let env = TestEnv::new("cancel-covers");
    write_flac(
        &env.music.join("A/01.flac"),
        &Fixture::new("T", "X", "A", 1).with_cover(),
    );
    write_flac(
        &env.music.join("B/01.flac"),
        &Fixture::new("U", "Y", "B", 1).with_cover(),
    );

    let cancel = AtomicBool::new(false);
    let mut cb = |p: ScanProgress| {
        if p.phase == ScanPhase::Covers {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    };
    let res = Scanner::scan(
        std::slice::from_ref(&env.music),
        quick(),
        Some(&cancel),
        Some(&mut cb),
    )
    .unwrap();
    assert!(res.cancelled);
    assert_eq!(res.added_tracks, 2, "the parsed tracks are kept: {res:?}");
    assert_eq!(res.covers, 1, "only the cover already in flight: {res:?}");
    assert!(LibraryStore::library_path().exists(), "tracks were saved");
    let total: usize = LibraryStore::load()
        .unwrap()
        .iter()
        .map(|a| a.tracks.len())
        .sum();
    assert_eq!(total, 2);
}

#[test]
fn poisoned_library_lock_does_not_block_later_scans() {
    let env = TestEnv::new("poison");
    write_flac(
        &env.music.join("01.flac"),
        &Fixture::new("One", "X", "Alpha", 1),
    );
    let _ = std::thread::spawn(|| {
        let _g = LibraryStore::write_lock()
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        panic!("simulated tag-parser panic");
    })
    .join();
    assert!(LibraryStore::write_lock().is_poisoned());
    let res = Scanner::scan(std::slice::from_ref(&env.music), quick(), None, None).unwrap();
    assert_eq!(res.added_tracks, 1);
    // Recovery verified: un-poison the process-global lock so later tests see a clean mutex.
    LibraryStore::write_lock().clear_poison();
}

#[test]
fn overlapping_inputs_parse_each_file_once() {
    let env = TestEnv::new("overlap");
    let a = env.music.join("Alpha/01.flac");
    write_flac(&a, &Fixture::new("One", "X", "Alpha", 1));
    write_flac(
        &env.music.join("Alpha/02.flac"),
        &Fixture::new("Two", "X", "Alpha", 2),
    );

    let mut totals = Vec::new();
    let mut cb = |p: ScanProgress| {
        if p.phase == ScanPhase::Scanning {
            totals.push(p.total);
        }
    };
    let inputs = [env.music.clone(), env.music.join("Alpha"), a.clone(), a];
    let res = Scanner::scan(&inputs, quick(), None, Some(&mut cb)).unwrap();
    assert_eq!(res.added_tracks, 2);
    assert!(totals.iter().all(|&t| t == 2), "{totals:?}");
    let total: usize = LibraryStore::load()
        .unwrap()
        .iter()
        .map(|a| a.tracks.len())
        .sum();
    assert_eq!(total, 2);
}

#[test]
fn replaygain_tags_are_scanned_and_old_libraries_are_reparsed_once() {
    let env = TestEnv::new("replaygain");
    let a = env.music.join("Alpha/01.flac");
    write_flac(&a, &Fixture::new("One", "X", "Alpha", 1));
    set_replaygain(&a, ("-6.54 dB", "0.987654"), Some(("-8.10 dB", "1.000000")));
    write_flac(
        &env.music.join("Alpha/02.flac"),
        &Fixture::new("Two", "X", "Alpha", 2),
    );

    let res = Scanner::scan(std::slice::from_ref(&env.music), quick(), None, None).unwrap();
    assert_eq!(res.added_tracks, 2);
    let albums = LibraryStore::load().unwrap();
    let t1 = &albums[0].tracks[0];
    assert_eq!(t1.replay_gain.track_gain_db, Some(-6.54));
    assert_eq!(t1.replay_gain.track_peak, Some(0.987654));
    assert_eq!(t1.replay_gain.album_gain_db, Some(-8.10));
    assert!(
        albums[0].tracks[1].replay_gain.is_empty(),
        "untagged track has no gain"
    );
    let raw = LibraryStore::load_raw().unwrap();
    let stored = &raw["Alpha"].tracks.as_ref().unwrap()[0];
    let rg = stored.extra.get(REPLAY_GAIN_KEY).expect("replayGain extra");
    assert_eq!(rg["trackGain"], serde_json::json!(-6.54_f32));

    // A library written before the scanner read ReplayGain: no schema marker, no gain.
    let path = LibraryStore::library_path();
    let mut json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    for album in json.as_object_mut().unwrap().values_mut() {
        for t in album["tracks"].as_array_mut().unwrap() {
            let o = t.as_object_mut().unwrap();
            o.remove("scanSchema");
            o.remove("replayGain");
        }
    }
    fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
    assert!(
        LibraryStore::load().unwrap()[0].tracks[0]
            .replay_gain
            .is_empty()
    );

    let res = Scanner::scan(std::slice::from_ref(&env.music), quick(), None, None).unwrap();
    assert_eq!(res.updated_tracks, 2, "both tracks re-parsed once: {res:?}");
    assert_eq!(res.added_tracks, 0);
    let albums = LibraryStore::load().unwrap();
    assert_eq!(
        albums[0].tracks.len(),
        2,
        "no duplicates after the re-parse"
    );
    assert_eq!(albums[0].tracks[0].replay_gain.track_gain_db, Some(-6.54));

    let again = Scanner::scan(std::slice::from_ref(&env.music), quick(), None, None).unwrap();
    assert!(
        !again.changed(),
        "the marker stops further re-parsing: {again:?}"
    );
}

#[test]
fn r128_gain_is_scanned_and_out_of_range_values_are_ignored() {
    let env = TestEnv::new("r128");
    let a = env.music.join("Alpha/01.flac");
    write_flac(&a, &Fixture::new("One", "X", "Alpha", 1));
    set_r128(&a, "-512", Some("-1280"));
    let b = env.music.join("Alpha/02.flac");
    write_flac(&b, &Fixture::new("Two", "X", "Alpha", 2));
    set_r128(&b, "99999", None);

    Scanner::scan(std::slice::from_ref(&env.music), quick(), None, None).unwrap();
    let raw = LibraryStore::load_raw().unwrap();
    let tracks = raw["Alpha"].tracks.as_ref().unwrap();
    let one = &tracks[0].extra[REPLAY_GAIN_KEY];
    assert_eq!(one["trackGain"], serde_json::json!(3.0_f32));
    assert_eq!(one["albumGain"], serde_json::json!(0.0_f32));
    assert!(
        !tracks[1].extra.contains_key(REPLAY_GAIN_KEY),
        "an R128 value outside i16 is corrupt and ignored"
    );
}

fn set_r128(path: &Path, track_gain: &str, album_gain: Option<&str>) {
    use lofty::config::WriteOptions;
    use lofty::file::TaggedFileExt;
    use lofty::probe::Probe;
    use lofty::tag::{ItemKey, TagExt};

    let mut tagged = Probe::open(path).expect("open").read().expect("read");
    let tag = tagged.primary_tag_mut().expect("tag");
    tag.insert_text(ItemKey::R128TrackGain, track_gain.to_owned());
    if let Some(album_gain) = album_gain {
        tag.insert_text(ItemKey::R128AlbumGain, album_gain.to_owned());
    }
    tag.save_to_path(path, WriteOptions::default())
        .expect("save");
}

#[test]
fn unparseable_files_are_not_retried_until_they_change() {
    let env = TestEnv::new("unparseable");
    let a = env.music.join("Alpha/01.flac");
    write_flac(&a, &Fixture::new("One", "X", "Alpha", 1));
    Scanner::scan(std::slice::from_ref(&env.music), quick(), None, None).unwrap();

    // The file is overwritten with junk (new size/mtime), so a re-parse is due but cannot work.
    fs::write(&a, b"definitely not audio").unwrap();
    let phases = |env: &TestEnv| {
        let mut seen = Vec::new();
        let mut cb = |p: ScanProgress| seen.push(p.phase);
        Scanner::scan(
            std::slice::from_ref(&env.music),
            quick(),
            None,
            Some(&mut cb),
        )
        .unwrap();
        seen
    };
    assert!(
        phases(&env).contains(&ScanPhase::Scanning),
        "the first scan tries to parse it"
    );
    let stamp = file_stamp(&a).expect("stamp");
    let raw = LibraryStore::load_raw().unwrap();
    let stored = raw["Alpha"]
        .tracks
        .as_ref()
        .unwrap()
        .iter()
        .find(|t| {
            t.file_path
                .as_deref()
                .is_some_and(|p| p.ends_with("01.flac"))
        })
        .expect("old entry kept");
    assert_eq!(
        (stored.mtime, stored.size),
        (Some(stamp.0), Some(stamp.1)),
        "the failed parse records the stamp"
    );
    assert_eq!(
        stored.extra.get(SCAN_SCHEMA_KEY).and_then(|v| v.as_u64()),
        Some(SCAN_SCHEMA),
        "the failed parse records the schema"
    );
    assert!(
        !phases(&env).contains(&ScanPhase::Scanning),
        "the second scan leaves it alone"
    );
    // `force` still retries it, even though the stamp and schema are recorded.
    let mut forced = Vec::new();
    let mut cb = |p: ScanProgress| forced.push(p.phase);
    Scanner::scan(
        std::slice::from_ref(&env.music),
        ScanOptions {
            force: true,
            ..quick()
        },
        None,
        Some(&mut cb),
    )
    .unwrap();
    assert!(
        forced.contains(&ScanPhase::Scanning),
        "force re-parses an unparseable track"
    );
    assert_eq!(
        LibraryStore::load().unwrap()[0].tracks.len(),
        1,
        "its old entry is kept"
    );

    // Fixing the file makes it eligible again.
    write_flac(&a, &Fixture::new("One (fixed)", "X", "Alpha", 1));
    assert!(phases(&env).contains(&ScanPhase::Scanning));
    assert_eq!(
        LibraryStore::load().unwrap()[0].tracks[0].title,
        "One (fixed)"
    );
}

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
fn album_level_year_and_artist_follow_parsed_tags_after_the_batch() {
    let env = TestEnv::new("album-edit");
    let a = env.music.join("Album/01.flac");
    let b = env.music.join("Album/02.flac");
    let mut first = Fixture::new("One", "Artist", "Album", 1);
    first.album_artist = Some("AlbAA");
    let mut second = Fixture::new("Two", "Artist", "Album", 2);
    second.album_artist = Some("AlbAA");
    write_flac(&a, &first);
    write_flac(&b, &second);
    Scanner::scan(std::slice::from_ref(&env.music), quick(), None, None).unwrap();

    // Edit only track 1: its year and AlbumArtist change; the album updates after the batch.
    let mut edited = Fixture::new("One (edited)", "Artist", "Album", 1);
    edited.album_artist = Some("Other AA");
    edited.year = 2023;
    write_flac(&a, &edited);
    let res = Scanner::scan(std::slice::from_ref(&env.music), quick(), None, None).unwrap();
    assert_eq!(res.updated_tracks, 1, "{res:?}");

    let raw = LibraryStore::load_raw().unwrap();
    let album = &raw["Album"];
    assert_eq!(album.year, 2023, "album year follows the edited tag");
    assert_eq!(
        album.album_artist, None,
        "a disagreeing AlbumArtist makes the album mixed"
    );
    assert_eq!(album.artist.as_deref(), Some("Artist"));
    let tracks = album.tracks.as_ref().unwrap();
    assert_eq!(tracks[0].title.as_deref(), Some("One (edited)"));
    assert_eq!(
        tracks[1].title.as_deref(),
        Some("Two"),
        "the re-parsed track keeps its slot"
    );
}

#[test]
fn an_extra_key_survives_a_reparse_and_scanner_keys_are_overwritten() {
    let env = TestEnv::new("extra-preserved");
    let a = env.music.join("Alpha/01.flac");
    write_flac(&a, &Fixture::new("One", "X", "Alpha", 1));
    Scanner::scan(std::slice::from_ref(&env.music), quick(), None, None).unwrap();

    let mut raw = LibraryStore::load_raw().unwrap();
    let stored = &mut raw["Alpha"].tracks.as_mut().unwrap()[0];
    stored.extra.insert(
        "unknownToTheScanner".to_owned(),
        serde_json::json!({"keep": true}),
    );
    stored.extra.insert(
        REPLAY_GAIN_KEY.to_owned(),
        serde_json::json!({"trackGain": -99.0}),
    );
    LibraryStore::save_raw(&raw).unwrap();

    write_flac(&a, &Fixture::new("One (edited)", "X", "Alpha", 1));
    Scanner::scan(std::slice::from_ref(&env.music), quick(), None, None).unwrap();

    let raw = LibraryStore::load_raw().unwrap();
    let stored = &raw["Alpha"].tracks.as_ref().unwrap()[0];
    assert_eq!(
        stored.extra.get("unknownToTheScanner"),
        Some(&serde_json::json!({"keep": true}))
    );
    assert!(
        !stored.extra.contains_key(REPLAY_GAIN_KEY),
        "the scanner owns replayGain: an untagged file clears it"
    );
    assert_eq!(
        stored.extra.get(SCAN_SCHEMA_KEY).and_then(|v| v.as_u64()),
        Some(SCAN_SCHEMA)
    );
}

#[test]
fn collision_album_key_is_kept_on_a_force_rescan() {
    let env = TestEnv::new("album-key-stability");
    let path = env.music.join("Album/01.flac");
    write_flac(&path, &Fixture::new("One", "Artist", "Album", 1));
    let path_str = path.to_string_lossy().into_owned();

    // A 1.x library that had to use `Album (Artist)` for a name collision.
    let mut library = LibraryMap::new();
    library.insert(
        "Album (Artist)".to_owned(),
        AlbumDto {
            name: Some("Album (Artist)".to_owned()),
            artist: Some("Artist".to_owned()),
            album_artist: Some("Artist".to_owned()),
            tracks: Some(vec![TrackDto {
                id: Some(path_str.clone()),
                title: Some("One".to_owned()),
                artist: Some("Artist".to_owned()),
                album: Some("Album (Artist)".to_owned()),
                file_path: Some(path_str.clone()),
                ..TrackDto::default()
            }]),
            ..AlbumDto::default()
        },
    );
    LibraryStore::save_raw(&library).unwrap();

    let res = Scanner::scan(
        std::slice::from_ref(&env.music),
        ScanOptions {
            force: true,
            ..quick()
        },
        None,
        None,
    )
    .unwrap();
    assert_eq!(res.updated_tracks, 1, "{res:?}");

    let raw = LibraryStore::load_raw().unwrap();
    assert!(
        raw.contains_key("Album (Artist)"),
        "the 1.x collision key is kept: {:?}",
        raw.keys().collect::<Vec<_>>()
    );
    assert!(!raw.contains_key("Album"), "no second album is created");
    let track = &raw["Album (Artist)"].tracks.as_ref().unwrap()[0];
    assert_eq!(track.album.as_deref(), Some("Album (Artist)"));
    assert_eq!(
        track.file_path.as_deref(),
        Some(path_str.as_str()),
        "the track is not duplicated"
    );
}

#[test]
fn prune_removes_each_gone_track_once_per_album() {
    let mut library: LibraryMap = serde_json::from_str(
        r#"{"A":{"name":"A","tracks":[{"filePath":"/m/1.flac"},{"filePath":"/m/2.flac"},{"filePath":"/m/3.flac"}]},
            "B":{"name":"B","tracks":[{"filePath":"/m/9.flac"}]}}"#,
    )
    .unwrap();
    let gone = vec![
        ("/m/1.flac".to_owned(), "A".to_owned()),
        ("/m/3.flac".to_owned(), "A".to_owned()),
        ("/m/nope.flac".to_owned(), "Missing".to_owned()),
    ];
    let mut touched = HashSet::new();
    assert_eq!(
        prune_tracks(&mut library, &gone, &mut touched, &|id: &str| id.to_owned()),
        2
    );
    assert_eq!(library["A"].tracks.as_ref().unwrap().len(), 1);
    assert_eq!(library["B"].tracks.as_ref().unwrap().len(), 1);
    assert_eq!(touched, HashSet::from(["A".to_owned()]));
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

#[test]
fn alac_in_an_m4a_is_told_apart_from_aac() {
    let m4a = Path::new("/m/song.m4a");
    assert_eq!(codec_name(FileType::Mp4, m4a, Some(16)), "ALAC");
    assert_eq!(codec_name(FileType::Mp4, m4a, Some(24)), "ALAC");
    assert_eq!(
        codec_name(FileType::Mp4, m4a, Some(0)),
        "AAC",
        "bit_depth > 0 is the ALAC signal"
    );
    assert_eq!(codec_name(FileType::Mp4, m4a, None), "AAC");
    assert_eq!(
        codec_name(FileType::Mp4, Path::new("/m/song.alac"), None),
        "ALAC"
    );
    assert_eq!(codec_name(FileType::Flac, m4a, Some(16)), "FLAC");
    assert_eq!(
        codec_name(FileType::Aac, Path::new("/m/a.aac"), None),
        "AAC"
    );
    assert_eq!(
        codec_name(FileType::Aiff, Path::new("/m/a.aiff"), Some(16)),
        "AIFF"
    );
    assert_eq!(
        crate::models::normalize_codec("ALAC", "/m/song.m4a"),
        "ALAC"
    );
}

#[test]
fn merge_split_albums_still_merges_within_one_folder() {
    let mut lib = LibraryMap::new();
    for (key, artist, path) in [
        ("EP", "Artist A", "/music/ep/01.flac"),
        ("EP (Artist B)", "Artist B", "/music/ep/02.flac"),
    ] {
        lib.insert(
            key.to_owned(),
            AlbumDto {
                name: Some(key.to_owned()),
                artist: Some(artist.to_owned()),
                album_artist: Some(artist.to_owned()),
                tracks: Some(vec![TrackDto {
                    file_path: Some(path.to_owned()),
                    artist: Some(artist.to_owned()),
                    ..TrackDto::default()
                }]),
                ..AlbumDto::default()
            },
        );
    }
    let mut touched = HashSet::new();
    let mut mixed = HashSet::new();
    let mut detached = Vec::new();
    assert_eq!(
        merge_split_albums(&mut lib, &mut touched, &mut mixed, &mut detached),
        1
    );
    assert!(lib.contains_key("EP") && !lib.contains_key("EP (Artist B)"));
    assert_eq!(lib["EP"].tracks.as_ref().unwrap().len(), 2);
    assert!(mixed.contains("EP"));
}

#[test]
fn missing_collection_ignores_unscanned_roots() {
    let base = TempDir::new("missing-unscanned");
    let root = base.join("music");
    fs::create_dir_all(&root).unwrap();
    let seen_path = root.join("01.flac");
    fs::write(&seen_path, b"").unwrap();
    let gone_path = root.join("02.flac");
    let outside = base.join("elsewhere/03.flac");

    let mut library = LibraryMap::new();
    library.insert(
        "A".to_owned(),
        AlbumDto {
            tracks: Some(vec![TrackDto {
                file_path: Some(gone_path.to_string_lossy().into_owned()),
                ..TrackDto::default()
            }]),
            ..AlbumDto::default()
        },
    );
    library.insert(
        "Outside".to_owned(),
        AlbumDto {
            tracks: Some(vec![TrackDto {
                file_path: Some(outside.to_string_lossy().into_owned()),
                ..TrackDto::default()
            }]),
            ..AlbumDto::default()
        },
    );
    let walker = DirectoryWalker::with_key_case(vec![root], KeyCase::Sensitive);
    let walks = [walker.walk(&|| false)];
    let sources: [&dyn TrackSource; 1] = [&walker];
    let by_path: HashMap<String, (String, usize)> = library
        .iter()
        .flat_map(|(key, album)| {
            album
                .tracks
                .iter()
                .flatten()
                .enumerate()
                .filter_map(|(idx, t)| {
                    let fp = t.file_path.as_deref()?;
                    Some((walker.key(fp), (key.clone(), idx)))
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let seen: HashSet<String> = walks[0]
        .entries
        .iter()
        .map(|entry| walker.key(&entry.id))
        .collect();
    let missing = collect_missing(&library, &by_path, &sources, &walks, &seen);
    assert_eq!(
        missing
            .safe
            .iter()
            .map(|(_, k)| k.as_str())
            .collect::<Vec<_>>(),
        vec!["A"]
    );
    assert!(missing.suspect.is_empty());
}

#[cfg(feature = "dsd")]
#[test]
fn dsd_files_scan_with_id3_tags_diin_text_and_embedded_cover() {
    use crate::dsd_file::fixtures::{dff, dsf, id3_tag_with_cover};
    let env = TestEnv::new("dsd-scan");
    let png_path = env.root.join("cover.png");
    write_png(&png_path, [200, 100, 50]);
    let png = fs::read(&png_path).unwrap();

    // DSD64 stereo, exactly 1 s, with ID3 title / artist / album and an APIC cover.
    let tag = id3_tag_with_cover("Dsf Song", "Dsd Artist", Some("Dsd Album"), Some(&png));
    let samples = 2_822_400u64;
    let groups = samples.div_ceil(4096 * 8);
    let bytes = dsf(2_822_400, 2, samples, 4096, groups, Some(&tag));
    let dsf_path = env.music.join("Dsd Album/01.DSF");
    fs::create_dir_all(dsf_path.parent().unwrap()).unwrap();
    fs::write(&dsf_path, bytes).unwrap();
    // DSD128 DFF, no ID3: title / artist come from DIIN.
    let dff_path = env.music.join("Other/02.dff");
    fs::create_dir_all(dff_path.parent().unwrap()).unwrap();
    fs::write(
        &dff_path,
        dff(
            5_644_800,
            2,
            b"DSD ",
            4000,
            None,
            Some(("Dff Song", "Dff Artist")),
        ),
    )
    .unwrap();
    // A DST-compressed DFF is not a track.
    fs::write(
        env.music.join("Other/03.dff"),
        dff(2_822_400, 2, b"DST ", 100, None, None),
    )
    .unwrap();

    let res = Scanner::scan(std::slice::from_ref(&env.music), quick(), None, None).unwrap();
    assert_eq!(res.added_tracks, 2, "{res:?}");
    assert_eq!(res.covers, 1, "APIC read from the DSF's ID3 tag");

    let albums = LibraryStore::load().unwrap();
    let album = albums
        .iter()
        .find(|a| a.name == "Dsd Album")
        .expect("DSF album");
    let t = &album.tracks[0];
    assert_eq!(
        (t.title.as_str(), t.artist.as_str()),
        ("Dsf Song", "Dsd Artist")
    );
    assert_eq!(t.codec, "DSD64");
    assert_eq!(
        (t.sample_rate, t.bits_per_sample, t.channels),
        (2_822_400, 1, 2)
    );
    assert!((t.duration - 1.0).abs() < 1e-9, "{}", t.duration);
    assert!(
        album
            .cover_full_path
            .as_deref()
            .is_some_and(|p| p.is_file())
    );

    let t = albums
        .iter()
        .flat_map(|a| &a.tracks)
        .find(|t| t.file_path.ends_with("02.dff"))
        .expect("DFF track");
    assert_eq!(
        (t.title.as_str(), t.artist.as_str()),
        ("Dff Song", "Dff Artist")
    );
    assert_eq!(t.codec, "DSD128");
    assert_eq!(
        (t.sample_rate, t.bits_per_sample, t.channels),
        (5_644_800, 1, 2)
    );
    assert!((t.duration - 4000.0 / 2.0 * 8.0 / 5_644_800.0).abs() < 1e-12);

    // Unchanged DSD files are not re-parsed.
    let again = Scanner::scan(std::slice::from_ref(&env.music), quick(), None, None).unwrap();
    assert!(!again.changed(), "{again:?}");
}
