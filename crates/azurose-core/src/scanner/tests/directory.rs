use std::sync::atomic::AtomicBool;

use super::super::*;
use super::quick;
use crate::library::{LibraryStore, SCAN_SCHEMA, SCAN_SCHEMA_KEY};
use crate::paths::CoverPaths;
use crate::test_util::{Fixture, TestEnv, write_flac};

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

#[cfg(feature = "dsd")]
#[test]
fn dsd_files_scan_with_id3_tags_diin_text_and_embedded_cover() {
    use std::fs;

    use crate::dsd_file::fixtures::{dff, dsf, id3_tag_with_cover};
    use crate::test_util::write_png;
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
