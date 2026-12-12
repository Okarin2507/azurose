use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;

use super::super::prune::{collect_missing, prune_tracks};
use super::super::*;
use super::{album_with, quick, saf, scan_one};
use crate::library::{LibraryMap, LibraryStore};
use crate::test_util::{DirOpener, Fixture, TempDir, TestEnv, write_flac};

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
