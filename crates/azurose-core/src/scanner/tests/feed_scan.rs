use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use super::super::*;
use super::{quick, saf, scan_one};
use crate::library::LibraryStore;
use crate::test_util::{DirOpener, Fixture, TestEnv, write_flac};

#[test]
fn explicit_files_with_roots_report_and_prune_missing() {
    let env = TestEnv::new("roots");
    let a = env.music.join("Alpha/01.flac");
    let b = env.music.join("Alpha/02.flac");
    write_flac(&a, &Fixture::new("One", "X", "Alpha", 1));
    write_flac(&b, &Fixture::new("Two", "X", "Alpha", 2));

    let mut feed = ExternalFeed::new();
    feed.add_files(vec![a.clone(), b.clone()]);
    feed.add_volume_root(env.music.to_string_lossy(), RootStatus::Complete);
    let res = scan_one(&feed, quick());
    assert_eq!(res.added_tracks, 2);
    assert_eq!(res.new_albums, 1);

    // `b` disappears from storage and from the MediaStore listing.
    fs::remove_file(&b).unwrap();
    let mut feed = ExternalFeed::new();
    feed.add_file(a.clone());
    feed.add_volume_root(env.music.to_string_lossy(), RootStatus::Complete);
    let res = scan_one(&feed, quick());
    assert_eq!(res.missing_tracks, 1, "reported, not dropped");
    assert_eq!(res.suspect_tracks, 0);
    assert_eq!(res.removed_tracks, 0);
    assert_eq!(LibraryStore::load().unwrap()[0].tracks.len(), 2);

    let prune = ScanOptions {
        prune: PrunePolicy::Safe,
        ..quick()
    };
    let res = scan_one(&feed, prune);
    assert_eq!(res.removed_tracks, 1);
    assert_eq!(res.suspect_tracks, 0);
    assert_eq!(LibraryStore::load().unwrap()[0].tracks.len(), 1);
}

#[test]
fn explicit_files_without_roots_never_report_missing() {
    let env = TestEnv::new("no-roots");
    let a = env.music.join("01.flac");
    write_flac(&a, &Fixture::new("One", "X", "Alpha", 1));
    let mut feed = ExternalFeed::new();
    feed.add_file(a.clone());
    scan_one(&feed, quick());
    fs::remove_file(&a).unwrap();
    let empty = ExternalFeed::new();
    let res = scan_one(&empty, quick());
    assert_eq!(res.missing_tracks, 0);
    assert_eq!(res.suspect_tracks, 0);
}

#[test]
fn saf_documents_scan_through_opener_with_logical_ids() {
    let env = TestEnv::new("saf");
    write_flac(
        &env.music.join("s1.flac"),
        &Fixture::new("S One", "Z", "Saf Album", 1).with_cover(),
    );
    write_flac(
        &env.music.join("s2.flac"),
        &Fixture::new("S Two", "Z", "Saf Album", 2),
    );
    let opener = Arc::new(DirOpener(env.music.clone()));

    let mut feed = ExternalFeed::new();
    feed.set_opener(opener.clone());
    feed.add_saf_file(saf("primary:Music/Saf Album/01.flac", "s1.flac", &env));
    feed.add_saf_file(saf("primary:Music/Saf Album/02.flac", "s2.flac", &env));
    feed.add_saf_root("primary:Music", RootStatus::Complete);

    let res = scan_one(&feed, quick());
    assert_eq!(res.added_tracks, 2);
    assert_eq!(res.new_albums, 1);
    assert_eq!(res.covers, 1, "embedded art read through the opener");

    let albums = LibraryStore::load().unwrap();
    assert!(
        albums[0]
            .cover_full_path
            .as_deref()
            .is_some_and(|p| Path::new(p).exists())
    );
    let t = &albums[0].tracks[0];
    assert!(is_saf_path(&t.file_path), "{}", t.file_path);
    assert_eq!(t.file_path, "/saf/primary:Music/Saf Album/01.flac");
    assert_eq!(t.id, t.file_path);
    assert_eq!(t.src.as_deref(), Some("test://s1.flac"));
    assert_eq!(t.play_uri(), "test://s1.flac");

    // Same mtime/size from SAF => untouched on rescan.
    let again = scan_one(&feed, quick());
    assert!(!again.changed(), "{again:?}");

    // A document that left the tree is reported missing (its logical path is under the root).
    let mut feed = ExternalFeed::new();
    feed.set_opener(opener);
    feed.add_saf_file(saf("primary:Music/Saf Album/02.flac", "s2.flac", &env));
    feed.add_saf_root("primary:Music", RootStatus::Complete);
    let res = scan_one(&feed, quick());
    assert_eq!(res.missing_tracks, 1);
}

#[test]
fn saf_without_opener_skips_files_instead_of_failing() {
    let env = TestEnv::new("saf-no-opener");
    write_flac(
        &env.music.join("s1.flac"),
        &Fixture::new("S One", "Z", "Saf Album", 1),
    );
    let mut feed = ExternalFeed::new();
    feed.add_saf_file(saf("primary:Music/01.flac", "s1.flac", &env));
    let res = scan_one(&feed, quick());
    assert_eq!(res.added_tracks, 0);
}

#[test]
fn saf_volume_root_tree_detects_missing_tracks() {
    // Picking a volume root gives the tree id "primary:", whose children are "primary:Music/..".
    let env = TestEnv::new("saf-volume-root");
    write_flac(
        &env.music.join("s1.flac"),
        &Fixture::new("S One", "Z", "Saf", 1),
    );
    write_flac(
        &env.music.join("s2.flac"),
        &Fixture::new("S Two", "Z", "Saf", 2),
    );
    let opener = Arc::new(DirOpener(env.music.clone()));
    let mut feed = ExternalFeed::new();
    feed.set_opener(opener.clone());
    feed.add_saf_file(saf("primary:Music/Saf/01.flac", "s1.flac", &env));
    feed.add_saf_file(saf("primary:Music/Saf/02.flac", "s2.flac", &env));
    feed.add_saf_root("primary:", RootStatus::Complete);
    scan_one(&feed, quick());

    let mut feed = ExternalFeed::new();
    feed.set_opener(opener);
    feed.add_saf_file(saf("primary:Music/Saf/02.flac", "s2.flac", &env));
    feed.add_saf_root("primary:", RootStatus::Complete);
    let res = scan_one(&feed, quick());
    assert_eq!(res.missing_tracks, 1);
}

#[test]
fn files_that_could_not_be_opened_are_retried_but_corrupt_ones_are_not() {
    let env = TestEnv::new("unavailable");
    write_flac(
        &env.music.join("s1.flac"),
        &Fixture::new("S One", "Z", "Saf", 1),
    );
    let opener = Arc::new(DirOpener(env.music.clone()));
    let mut granted = ExternalFeed::new();
    granted.set_opener(opener.clone());
    granted.add_saf_file(saf("primary:Music/01.flac", "s1.flac", &env));
    granted.add_saf_root("primary:Music", RootStatus::Complete);
    scan_one(&granted, quick());

    // An old library entry (no schema marker) is due for a re-parse, but the provider fails to open
    // the document this time: nothing may be recorded, so the next scan tries again.
    let path = LibraryStore::library_path();
    let mut json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    for album in json.as_object_mut().unwrap().values_mut() {
        for t in album["tracks"].as_array_mut().unwrap() {
            t.as_object_mut().unwrap().remove("scanSchema");
        }
    }
    fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();

    let mut denied = ExternalFeed::new();
    denied.add_saf_file(saf("primary:Music/01.flac", "s1.flac", &env));
    denied.add_saf_root("primary:Music", RootStatus::Complete);
    let res = scan_one(&denied, quick());
    assert_eq!(res.updated_tracks, 0);
    let res = scan_one(&granted, quick());
    assert_eq!(
        res.updated_tracks, 1,
        "the retry succeeds once the document opens: {res:?}"
    );
}

#[test]
fn overlapping_saf_sources_parse_each_file_once() {
    let env = TestEnv::new("overlap-saf");
    write_flac(
        &env.music.join("s1.flac"),
        &Fixture::new("S One", "Z", "Saf", 1),
    );
    let a = env.music.join("Alpha/01.flac");
    write_flac(&a, &Fixture::new("One", "X", "Alpha", 1));
    let opener = Arc::new(DirOpener(env.music.clone()));
    let doc = saf("primary:Music/Saf/01.flac", "s1.flac", &env);
    // The same document reached through two nested trees, and a real file given twice.
    let mut feed = ExternalFeed::new();
    feed.set_opener(opener);
    feed.add_file(a.clone());
    feed.add_file(a);
    feed.add_saf_file(doc.clone());
    feed.add_saf_file(doc);
    feed.add_saf_root("primary:Music", RootStatus::Complete);
    feed.add_saf_root("primary:Music/Saf", RootStatus::Complete);

    let mut totals = Vec::new();
    let mut cb = |p: ScanProgress| {
        if p.phase == ScanPhase::Scanning {
            totals.push(p.total);
        }
    };
    let res = Scanner::scan_sources(&[&feed], quick(), None, Some(&mut cb)).unwrap();
    assert_eq!(res.added_tracks, 2);
    assert!(totals.iter().all(|&t| t == 2), "{totals:?}");
    let total: usize = LibraryStore::load()
        .unwrap()
        .iter()
        .map(|album| album.tracks.len())
        .sum();
    assert_eq!(total, 2);
}

#[test]
fn mixed_directories_and_feed_scan_once() {
    let env = TestEnv::new("mixed-sources");
    let walked = env.music.join("Walked").join("01.flac");
    write_flac(&walked, &Fixture::new("One", "X", "Walked", 1));
    let explicit = env.music.join("Fed").join("01.flac");
    write_flac(&explicit, &Fixture::new("Two", "Y", "Fed", 1));

    let walker = DirectoryWalker::with_key_case(vec![env.music.join("Walked")], KeyCase::Sensitive);
    let mut feed = ExternalFeed::new();
    feed.add_file(explicit.clone());
    // The same walked file is also listed by the feed: it must parse once.
    feed.add_file(walked.clone());
    feed.add_volume_root(env.music.to_string_lossy(), RootStatus::Complete);

    let sources: [&dyn TrackSource; 2] = [&walker, &feed];
    let mut totals = Vec::new();
    let mut cb = |p: ScanProgress| {
        if p.phase == ScanPhase::Scanning {
            totals.push(p.total);
        }
    };
    let res = Scanner::scan_sources(&sources, quick(), None, Some(&mut cb)).unwrap();
    assert_eq!(res.added_tracks, 2, "{res:?}");
    assert!(totals.iter().all(|&t| t == 2), "{totals:?}");
    let albums = LibraryStore::load().unwrap();
    let ids: HashSet<&str> = albums
        .iter()
        .flat_map(|album| album.tracks.iter())
        .map(|track| track.file_path.as_str())
        .collect();
    assert!(ids.contains(walked.to_string_lossy().as_ref()));
    assert!(ids.contains(explicit.to_string_lossy().as_ref()));

    let again = Scanner::scan_sources(&sources, quick(), None, None).unwrap();
    assert!(!again.changed(), "{again:?}");
}

#[test]
fn the_sources_composite_owns_several_sources_for_one_scan() {
    let env = TestEnv::new("composite");
    write_flac(
        &env.music.join("Dir/01.flac"),
        &Fixture::new("One", "X", "Dir", 1),
    );
    let fed = env.root.join("fed/01.flac");
    write_flac(&fed, &Fixture::new("Two", "Y", "Fed", 1));

    let mut sources = Sources::new();
    sources.push(DirectoryWalker::with_key_case(
        vec![env.music.join("Dir")],
        KeyCase::Sensitive,
    ));
    let mut feed = ExternalFeed::new();
    feed.add_file(fed);
    feed.add_volume_root(env.root.to_string_lossy(), RootStatus::Complete);
    sources.push(feed);

    assert_eq!(sources.len(), 2);
    assert!(!sources.is_empty());
    let res = sources.scan(quick(), None, None).unwrap();
    assert_eq!(res.added_tracks, 2, "{res:?}");
    let albums = LibraryStore::load().unwrap();
    let names: HashSet<&str> = albums.iter().map(|album| album.name.as_str()).collect();
    assert!(names.contains("Dir") && names.contains("Fed"), "{names:?}");

    let again = sources.scan(quick(), None, None).unwrap();
    assert!(!again.changed(), "{again:?}");
}
