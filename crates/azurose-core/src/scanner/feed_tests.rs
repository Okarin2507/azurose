//! End-to-end tests for the source-owned scan: explicit files, SAF documents, root evidence and
//! ADR 0001 C2 prune classification.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;

use super::prune::{collect_missing, prune_tracks};
use super::source::{DirectoryWalker, ExternalFeed, FeedRoot, KeyCase, SafFile, TrackSource};
use super::*;
use crate::library::{AlbumDto, LibraryMap, LibraryStore, TrackDto};
use crate::test_util::{DirOpener, Fixture, TempDir, TestEnv, write_flac};

fn quick() -> ScanOptions {
    ScanOptions {
        max_threads: Some(2),
        ..ScanOptions::default()
    }
}

fn album_with(paths: &[&str]) -> AlbumDto {
    AlbumDto {
        tracks: Some(
            paths
                .iter()
                .map(|p| TrackDto {
                    file_path: Some((*p).to_owned()),
                    ..TrackDto::default()
                })
                .collect(),
        ),
        ..AlbumDto::default()
    }
}

fn scan_one(source: &dyn TrackSource, options: ScanOptions) -> ScanResult {
    Scanner::scan_sources(&[source], options, None, None).unwrap()
}

fn saf(doc_id: &str, name: &str, env: &TestEnv) -> SafFile {
    let meta = fs::metadata(env.music.join(name)).unwrap();
    SafFile {
        document_id: doc_id.to_owned(),
        uri: format!("test://{name}"),
        mtime_ms: 1_700_000_000_000,
        size: meta.len() as i64,
    }
}

#[test]
fn safe_prune_removes_deleted_online_tracks_while_protecting_offline_roots() {
    let base = TempDir::new("prune");
    let emptied_local = base.join("local-music");
    fs::create_dir_all(&emptied_local).unwrap();
    let emptied_local = fs::canonicalize(&emptied_local).unwrap();
    let absent = base.join("gone-parent/music");
    let healthy = base.join("ok");
    fs::create_dir_all(&healthy).unwrap();
    let healthy = fs::canonicalize(&healthy).unwrap();
    let present = healthy.join("01.flac");
    let deleted_ok = healthy.join("02-deleted.flac");
    fs::write(&present, b"").unwrap();

    let local_gone = emptied_local.join("Album/01.flac");
    let absent_track = absent.join("Album/02.flac");
    let elsewhere = base.join("not-scanned/03.flac");
    let unmounted = base.join("unmounted-usb");
    let unmounted_track = unmounted.join("Album/04.flac");
    let s = |p: &Path| p.to_string_lossy().into_owned();
    let mut library = LibraryMap::new();
    library.insert("LocalEmptied".to_owned(), album_with(&[&s(&local_gone)]));
    library.insert("Absent".to_owned(), album_with(&[&s(&absent_track)]));
    library.insert(
        "Ok".to_owned(),
        album_with(&[&s(&present), &s(&deleted_ok)]),
    );
    library.insert("Elsewhere".to_owned(), album_with(&[&s(&elsewhere)]));
    library.insert("USB".to_owned(), album_with(&[&s(&unmounted_track)]));

    let walker =
        DirectoryWalker::with_key_case(vec![emptied_local, absent, healthy], KeyCase::Sensitive);
    let mut feed = ExternalFeed::new();
    feed.add_volume_root(unmounted.to_string_lossy(), RootStatus::EmptySuspect);
    let walks = [walker.walk(&|| false), feed.walk(&|| false)];
    let sources: [&dyn TrackSource; 2] = [&walker, &feed];

    let by_path: HashMap<String, (String, usize)> = library
        .iter()
        .flat_map(|(key, album)| {
            album
                .tracks
                .iter()
                .flatten()
                .enumerate()
                .filter_map(|(idx, t)| {
                    Some((walker.key(t.file_path.as_deref()?), (key.clone(), idx)))
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let seen: HashSet<String> = walks[0]
        .entries
        .iter()
        .map(|entry| walker.key(&entry.id))
        .collect();

    let missing_res = collect_missing(&library, &by_path, &sources, &walks, &seen);
    let mut safe_gone = missing_res.safe;
    let mut suspect_gone = missing_res.suspect;
    safe_gone.sort();
    suspect_gone.sort();
    assert_eq!(
        safe_gone
            .iter()
            .map(|(_, k)| k.as_str())
            .collect::<Vec<_>>(),
        vec!["LocalEmptied", "Ok"]
    );
    assert_eq!(
        suspect_gone
            .iter()
            .map(|(_, k)| k.as_str())
            .collect::<Vec<_>>(),
        vec!["Absent", "USB"]
    );

    let mut touched = HashSet::new();
    let key_of = |id: &str| walker.key(id);
    assert_eq!(
        prune_tracks(&mut library, &safe_gone, &mut touched, &key_of),
        2
    );
    assert!(library["LocalEmptied"].tracks.as_ref().unwrap().is_empty());
    assert_eq!(library["Ok"].tracks.as_ref().unwrap().len(), 1);
    assert_eq!(library["Absent"].tracks.as_ref().unwrap().len(), 1);
    assert_eq!(library["USB"].tracks.as_ref().unwrap().len(), 1);
    assert_eq!(library["Elsewhere"].tracks.as_ref().unwrap().len(), 1);

    assert_eq!(
        prune_tracks(&mut library, &suspect_gone, &mut touched, &key_of),
        2
    );
    assert!(library["Absent"].tracks.as_ref().unwrap().is_empty());
    assert!(library["USB"].tracks.as_ref().unwrap().is_empty());
}

#[cfg(unix)]
#[test]
fn symlinked_root_protects_nested_unreadable_subdirs() {
    use std::os::unix::fs::PermissionsExt;

    let base = TempDir::new("sym-unreadable");
    let real_root = base.join("real");
    let unreadable_sub = real_root.join("LockedAlbum");
    let link_root = base.join("link_music");
    fs::create_dir_all(&unreadable_sub).unwrap();
    std::os::unix::fs::symlink(&real_root, &link_root).unwrap();

    fs::set_permissions(&unreadable_sub, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read_dir(&unreadable_sub).is_err() {
        let walker = DirectoryWalker::with_key_case(vec![link_root.clone()], KeyCase::Sensitive);
        let walks = [walker.walk(&|| false)];
        let sources: [&dyn TrackSource; 1] = [&walker];
        assert!(
            walks[0].roots.iter().any(|evidence| {
                Path::new(&evidence.root) == link_root && evidence.status == RootStatus::Partial
            }),
            "the symlinked root is partial: {:?}",
            walks[0].roots
        );

        let s_raw = link_root
            .join("LockedAlbum/01.flac")
            .to_string_lossy()
            .into_owned();
        let mut lib = LibraryMap::new();
        lib.insert("Locked".to_owned(), album_with(&[&s_raw]));
        let mut by_path = HashMap::new();
        by_path.insert(walker.key(&s_raw), ("Locked".to_owned(), 0));
        let missing = collect_missing(&lib, &by_path, &sources, &walks, &HashSet::new());
        assert!(
            missing.safe.is_empty() && missing.suspect.is_empty(),
            "a track under an unreadable folder is kept"
        );
    }
    let _ = fs::set_permissions(&unreadable_sub, fs::Permissions::from_mode(0o755));
}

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
    let walked = env.music.join("Walked/01.flac");
    write_flac(&walked, &Fixture::new("One", "X", "Walked", 1));
    let explicit = env.music.join("Fed/01.flac");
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
fn offline_roots_report_missing_tracks_and_prune_only_on_request() {
    let env = TestEnv::new("offline-roots");
    let healthy = env.music.join("healthy");
    fs::create_dir_all(&healthy).unwrap();
    let present = healthy.join("01.flac");
    write_flac(&present, &Fixture::new("One", "X", "Healthy", 1));
    let deleted = healthy.join("02-deleted.flac");
    let absent = env.music.join("gone-parent/music");
    let absent_track = absent.join("Album/02.flac");
    let ejected_root = env.root.join("sdcard");
    let ejected_track = ejected_root.join("Album/03.flac");
    let elsewhere = env.root.join("not-scanned/04.flac");
    let s = |p: &Path| p.to_string_lossy().into_owned();

    let mut library = LibraryMap::new();
    library.insert(
        "Healthy".to_owned(),
        album_with(&[&s(&present), &s(&deleted)]),
    );
    library.insert("Absent".to_owned(), album_with(&[&s(&absent_track)]));
    library.insert("Ejected".to_owned(), album_with(&[&s(&ejected_track)]));
    library.insert("Elsewhere".to_owned(), album_with(&[&s(&elsewhere)]));
    LibraryStore::save_raw(&library).unwrap();

    // The healthy folder is walked normally; the platform feed reports the ejected card as absent
    // (owner decision 9), and a root that is gone entirely is absent too.
    let walker = DirectoryWalker::with_key_case(vec![healthy, absent], KeyCase::Sensitive);
    let mut feed = ExternalFeed::new();
    feed.add_volume_root(ejected_root.to_string_lossy(), RootStatus::Absent);
    let sources: [&dyn TrackSource; 2] = [&walker, &feed];

    let res = Scanner::scan_sources(&sources, quick(), None, None).unwrap();
    assert_eq!(
        res.missing_tracks, 1,
        "the deleted file under a completely walked root"
    );
    assert_eq!(
        res.suspect_tracks, 2,
        "the absent root and the ejected volume"
    );
    assert_eq!(res.removed_tracks, 0);
    let raw = LibraryStore::load_raw().unwrap();
    assert_eq!(raw["Healthy"].tracks.as_ref().unwrap().len(), 2);
    assert_eq!(raw["Absent"].tracks.as_ref().unwrap().len(), 1);
    assert_eq!(raw["Ejected"].tracks.as_ref().unwrap().len(), 1);

    let safe = ScanOptions {
        prune: PrunePolicy::Safe,
        ..quick()
    };
    let res = Scanner::scan_sources(&sources, safe, None, None).unwrap();
    assert_eq!(res.removed_tracks, 1, "only the safe-missing track");
    assert_eq!(res.suspect_tracks, 2, "suspects are still reported");
    let raw = LibraryStore::load_raw().unwrap();
    assert_eq!(raw["Healthy"].tracks.as_ref().unwrap().len(), 1);
    assert_eq!(raw["Absent"].tracks.as_ref().unwrap().len(), 1);
    assert_eq!(raw["Ejected"].tracks.as_ref().unwrap().len(), 1);

    let force = ScanOptions {
        prune: PrunePolicy::ForceAll,
        ..quick()
    };
    let res = Scanner::scan_sources(&sources, force, None, None).unwrap();
    assert_eq!(res.removed_tracks, 2, "the one-off forced removal");
    let raw = LibraryStore::load_raw().unwrap();
    assert!(!raw.contains_key("Absent") && !raw.contains_key("Ejected"));
    assert!(raw.contains_key("Healthy"));
    assert!(raw.contains_key("Elsewhere"), "never a root of this scan");
}

#[cfg(unix)]
#[test]
fn a_partial_root_keeps_its_tracks() {
    use std::os::unix::fs::PermissionsExt;

    let env = TestEnv::new("partial-root");
    let locked = env.music.join("Locked");
    fs::create_dir_all(&locked).unwrap();
    let present = env.music.join("Other/01.flac");
    write_flac(&present, &Fixture::new("One", "X", "Other", 1));
    let deleted = env.music.join("Album/02.flac");
    let mut library = LibraryMap::new();
    library.insert("Gone".to_owned(), album_with(&[&deleted.to_string_lossy()]));
    LibraryStore::save_raw(&library).unwrap();

    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let unreadable = fs::read_dir(&locked).is_err();
    if unreadable {
        let walker = DirectoryWalker::with_key_case(vec![env.music.clone()], KeyCase::Sensitive);
        let safe = ScanOptions {
            prune: PrunePolicy::Safe,
            ..quick()
        };
        let res = scan_one(&walker, safe);
        assert_eq!(res.missing_tracks, 0, "nothing is safely missing");
        assert_eq!(res.suspect_tracks, 0);
        assert_eq!(res.removed_tracks, 0);
        let raw = LibraryStore::load_raw().unwrap();
        assert_eq!(raw["Gone"].tracks.as_ref().unwrap().len(), 1);
    }
    let _ = fs::set_permissions(&locked, fs::Permissions::from_mode(0o755));
}

#[test]
fn present_or_unknown_ids_are_kept_even_under_a_complete_root() {
    let env = TestEnv::new("keep-present");
    let present = env.music.join("01.flac");
    write_flac(&present, &Fixture::new("One", "X", "Album", 1));
    let unknown = "root:abc/track.flac";
    let mut library = LibraryMap::new();
    library.insert(
        "Present".to_owned(),
        album_with(&[&present.to_string_lossy()]),
    );
    library.insert("Unknown".to_owned(), album_with(&[unknown]));
    LibraryStore::save_raw(&library).unwrap();

    // The provider skipped a file that is still on disk, and an iOS-style `root:` ID has no
    // resolver here: neither is gone, so both stay.
    let mut feed = ExternalFeed::new();
    feed.add_volume_root(env.music.to_string_lossy(), RootStatus::Complete);
    feed.add_volume_root("root:abc", RootStatus::Complete);
    let res = scan_one(&feed, quick());
    assert_eq!(res.missing_tracks, 0);
    assert_eq!(res.suspect_tracks, 0);
    assert_eq!(res.removed_tracks, 0);
    let raw = LibraryStore::load_raw().unwrap();
    assert_eq!(raw["Present"].tracks.as_ref().unwrap().len(), 1);
    assert_eq!(raw["Unknown"].tracks.as_ref().unwrap().len(), 1);
}

#[test]
fn an_unreadable_saf_tree_keeps_its_tracks() {
    let env = TestEnv::new("saf-revoked");
    write_flac(
        &env.music.join("s1.flac"),
        &Fixture::new("S One", "Z", "Saf", 1),
    );
    let opener = Arc::new(DirOpener(env.music.clone()));
    let mut granted = ExternalFeed::new();
    granted.set_opener(opener);
    granted.add_saf_file(saf("primary:Music/Saf/01.flac", "s1.flac", &env));
    granted.add_saf_root("primary:Music", RootStatus::Complete);
    scan_one(&granted, quick());

    // The grant was revoked: the platform reports the tree unreadable, not absent.
    let mut revoked = ExternalFeed::new();
    revoked.add_saf_root("primary:Music", RootStatus::Unreadable);
    let safe = ScanOptions {
        prune: PrunePolicy::Safe,
        ..quick()
    };
    let res = scan_one(&revoked, safe);
    assert_eq!(res.missing_tracks, 0);
    assert_eq!(res.suspect_tracks, 0);
    assert_eq!(res.removed_tracks, 0);
    let total: usize = LibraryStore::load()
        .unwrap()
        .iter()
        .map(|album| album.tracks.len())
        .sum();
    assert_eq!(total, 1);
}

#[test]
fn an_absent_remembered_volume_marks_tracks_suspect_and_force_all_removes() {
    let env = TestEnv::new("remembered-volume");
    let a = env.music.join("Album/01.flac");
    write_flac(&a, &Fixture::new("One", "X", "Album", 1));
    let root = env.music.to_string_lossy().into_owned();

    let mut settings = crate::settings::AppSettings::default();
    settings.extra.insert(
        crate::settings::KEY_KNOWN_VOLUME_ROOTS.to_owned(),
        serde_json::json!([root.clone()]),
    );
    let mut feed = ExternalFeed::new();
    feed.add_file(a.clone());
    feed.add_volume_root(root.clone(), RootStatus::Complete);
    scan_one(&feed, quick());

    // The card is ejected: the query sees no volume, and the helper names the vanished root.
    fs::remove_dir_all(&env.music).unwrap();
    let absent = remember_volume_roots(&mut settings, &[]);
    assert_eq!(
        absent,
        vec![FeedRoot::new(root.clone(), RootStatus::Absent)]
    );
    let mut ejected = ExternalFeed::new();
    for evidence in &absent {
        ejected.add_volume_root(evidence.root.clone(), evidence.status);
    }
    let res = scan_one(&ejected, quick());
    assert_eq!(res.missing_tracks, 0);
    assert_eq!(res.suspect_tracks, 1, "an ejected card is suspect");
    assert_eq!(res.removed_tracks, 0);
    assert_eq!(LibraryStore::load().unwrap()[0].tracks.len(), 1);

    let force = ScanOptions {
        prune: PrunePolicy::ForceAll,
        ..quick()
    };
    let res = scan_one(&ejected, force);
    assert_eq!(res.removed_tracks, 1);
    assert!(LibraryStore::load().unwrap().is_empty());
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
