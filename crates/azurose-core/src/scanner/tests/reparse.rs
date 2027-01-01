use std::fs;
use std::path::Path;

use super::super::*;
use super::quick;
use crate::library::{
    AlbumDto, LibraryMap, LibraryStore, REPLAY_GAIN_KEY, REPLAY_GAIN_WRITE_FAILED_KEY,
    SCAN_SCHEMA, SCAN_SCHEMA_KEY, TrackDto,
};
use crate::test_util::{Fixture, TestEnv, set_replaygain, write_flac};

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
    assert_eq!(
        stored.extra.get(REPLAY_GAIN_KEY),
        Some(&serde_json::json!({"trackGain": -99.0})),
        "an untagged re-parse keeps the cached replayGain"
    );
    assert_eq!(
        stored.extra.get(SCAN_SCHEMA_KEY).and_then(|v| v.as_u64()),
        Some(SCAN_SCHEMA)
    );
}

#[test]
fn collision_album_key_is_kept_on_a_force_rescan() {
    let env = TestEnv::new("album-key-stability");
    let path = env.music.join("Album").join("01.flac");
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
fn a_reparse_keeps_a_cached_replay_gain_when_the_file_has_no_tag() {
    let env = TestEnv::new("rg-cache");
    let a = env.music.join("Alpha/01.flac");
    let b = env.music.join("Alpha/02.flac");
    write_flac(&a, &Fixture::new("One", "X", "Alpha", 1));
    write_flac(&b, &Fixture::new("Two", "X", "Alpha", 2));
    Scanner::scan(std::slice::from_ref(&env.music), quick(), None, None).unwrap();

    // An Android-shaped library entry (scanSchema 1) whose computed gains live only in
    // library.json: the file carries no ReplayGain tag.
    let mut raw = LibraryStore::load_raw().unwrap();
    for album in raw.values_mut() {
        for track in album.tracks.iter_mut().flatten() {
            track
                .extra
                .insert(SCAN_SCHEMA_KEY.to_owned(), serde_json::json!(1));
            track.extra.insert(
                REPLAY_GAIN_KEY.to_owned(),
                serde_json::json!({"trackGain": -7.0, "albumGain": -5.0}),
            );
        }
    }
    LibraryStore::save_raw(&raw).unwrap();
    // Track Two now carries ReplayGain tags; track One still has none.
    set_replaygain(&b, ("-6.54 dB", "0.987654"), Some(("-8.10 dB", "1.000000")));

    let res = Scanner::scan(std::slice::from_ref(&env.music), quick(), None, None).unwrap();
    assert_eq!(
        res.updated_tracks, 2,
        "both stale entries are re-parsed: {res:?}"
    );

    let raw = LibraryStore::load_raw().unwrap();
    let tracks = raw["Alpha"].tracks.as_ref().unwrap();
    let by_name = |name: &str| {
        tracks
            .iter()
            .find(|t| t.file_path.as_deref().is_some_and(|p| p.ends_with(name)))
            .unwrap_or_else(|| panic!("missing {name}"))
    };
    assert_eq!(
        by_name("01.flac").extra[REPLAY_GAIN_KEY]["trackGain"],
        serde_json::json!(-7.0_f32),
        "no tag: the cached gain survives the re-parse"
    );
    let tagged = &by_name("02.flac").extra[REPLAY_GAIN_KEY];
    assert_eq!(tagged["trackGain"], serde_json::json!(-6.54_f32));
    assert_eq!(tagged["trackPeak"], serde_json::json!(0.987654_f32));
    assert_eq!(tagged["albumGain"], serde_json::json!(-8.1_f32));
}

#[test]
fn a_write_failed_reparse_keeps_the_cached_gain_over_the_stale_tag() {
    let env = TestEnv::new("rg-write-failed-cache");
    let a = env.music.join("Alpha/01.flac");
    write_flac(&a, &Fixture::new("One", "X", "Alpha", 1));
    Scanner::scan(std::slice::from_ref(&env.music), quick(), None, None).unwrap();

    // A failed ReplayGain tag write left a stale tag in the file; the cache is newer.
    set_replaygain(&a, ("-2.00 dB", "0.900000"), None);
    let mut raw = LibraryStore::load_raw().unwrap();
    for album in raw.values_mut() {
        for track in album.tracks.iter_mut().flatten() {
            track.extra.insert(
                REPLAY_GAIN_KEY.to_owned(),
                serde_json::json!({"trackGain": -7.0, "albumGain": -6.0}),
            );
            track
                .extra
                .insert(REPLAY_GAIN_WRITE_FAILED_KEY.to_owned(), serde_json::json!(true));
        }
    }
    {
        let _guard = LibraryStore::write_lock().lock().unwrap();
        LibraryStore::save_raw(&raw).unwrap();
    }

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
    let track = &raw["Alpha"].tracks.as_ref().unwrap()[0];
    assert_eq!(
        track.extra[REPLAY_GAIN_KEY]["trackGain"],
        serde_json::json!(-7.0_f32),
        "the stale tag must not replace the cached value"
    );
    assert_eq!(
        track.extra[REPLAY_GAIN_WRITE_FAILED_KEY],
        serde_json::json!(true),
        "the marker stays until a write succeeds"
    );
}

#[test]
fn a_five_thousand_track_reparse_batch_finishes_quickly_and_keeps_slots() {
    use std::collections::{HashMap, HashSet};
    use std::time::{Duration, Instant};

    use super::super::album_refresh::AlbumObservations;
    use super::super::apply::{ApplyContext, apply_parsed};
    use super::super::metadata::Parsed;
    use super::super::source::key_of;

    // A stale `scanSchema` reaches the apply stage as `changed` + one parsed result per file; this
    // drives that stage directly so the test does not need 5,000 real audio files.
    let sources: [&dyn TrackSource; 0] = [];
    let album_key = "Big";
    let mut library = LibraryMap::new();
    let mut by_path = HashMap::new();
    let mut changed = HashSet::new();
    let mut stamps = HashMap::new();
    let mut known_paths = HashSet::new();
    let mut parsed = Vec::new();
    let mut tracks = Vec::new();
    for i in 0..5_000 {
        let id = format!("/music/Big/{i:05}.flac");
        let key = key_of(&sources, &id);
        changed.insert(key.clone());
        stamps.insert(key.clone(), (1_700_000_000_000, 123));
        known_paths.insert(key.clone());
        by_path.insert(key.clone(), (album_key.to_owned(), i));
        tracks.push(TrackDto {
            file_path: Some(id.clone()),
            title: Some(format!("T{i}")),
            ..TrackDto::default()
        });
        parsed.push(Parsed {
            id,
            key,
            album: album_key.to_owned(),
            title: format!("T{i}"),
            artist: "Artist".to_owned(),
            track_number: i as i32,
            ..Parsed::default()
        });
    }
    library.insert(
        album_key.to_owned(),
        AlbumDto {
            name: Some(album_key.to_owned()),
            tracks: Some(tracks),
            ..AlbumDto::default()
        },
    );

    let mut folder_cache = HashMap::new();
    let mut touched = HashSet::new();
    let mut in_scan = HashSet::new();
    let mut observations = AlbumObservations::default();
    let mut picture_source = HashMap::new();
    let started = Instant::now();
    let applied = apply_parsed(
        ApplyContext {
            library: &mut library,
            folder_cache: &mut folder_cache,
            by_path: &by_path,
            changed: &changed,
            stamps: &stamps,
            sources: &sources,
            now_ms: 0,
            touched: &mut touched,
            in_scan: &mut in_scan,
            known_paths: &mut known_paths,
            observations: &mut observations,
            picture_source: &mut picture_source,
        },
        parsed,
    );
    let elapsed = started.elapsed();

    assert_eq!(applied.updated, 5_000);
    assert_eq!(applied.added, 0);
    assert_eq!(applied.updated_ids.len(), 5_000);
    assert!(
        elapsed < Duration::from_secs(5),
        "a 5,000-track re-parse apply took {elapsed:?}"
    );
    let stored = library[album_key].tracks.as_ref().unwrap();
    assert_eq!(stored.len(), 5_000, "no duplicates");
    for (i, track) in stored.iter().enumerate() {
        assert_eq!(
            track.id.as_deref(),
            Some(format!("/music/Big/{i:05}.flac").as_str()),
            "the re-parsed track keeps its slot"
        );
    }
}
