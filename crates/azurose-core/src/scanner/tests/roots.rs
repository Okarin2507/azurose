//! iOS `root:` IDs (ADR 0002): resolving them, scanning them and renaming older absolute paths.
//!
//! The open roots are shared by the whole process, so every test uses root IDs of its own.

use std::fs;
use std::path::{Path, PathBuf};

use super::super::source::TrackSource;
use super::super::*;
use super::quick;
use crate::library::LibraryStore;
use crate::models::Track;
use crate::playlist_io::{MapOutcome, TrackPathMapper};
use crate::test_util::{Fixture, TestEnv, write_flac, write_png};

/// An open root that closes with the test.
struct Root(&'static str);

impl Root {
    fn open(id: &'static str, folder: &Path) -> Self {
        assert!(TrackLocator::open_root(id, folder));
        Self(id)
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        TrackLocator::close_root(self.0);
    }
}

fn paths(ids: &[&str]) -> Vec<PathBuf> {
    ids.iter().map(PathBuf::from).collect()
}

fn scan(ids: &[&str]) -> ScanResult {
    let options = ScanOptions {
        prune: PrunePolicy::Safe,
        ..quick()
    };
    Scanner::scan(&paths(ids), options, None, None).unwrap()
}

fn tracks() -> Vec<Track> {
    LibraryStore::load()
        .unwrap()
        .into_iter()
        .flat_map(|album| album.tracks)
        .collect()
}

fn track_ids() -> Vec<String> {
    let mut ids: Vec<String> = tracks().into_iter().map(|track| track.id).collect();
    ids.sort();
    ids
}

#[test]
fn an_id_resolves_only_inside_its_open_root() {
    let env = TestEnv::new("root-locate");
    let id = "locate:Nhạc";
    assert_eq!(TrackLocator::locate("root:locate:Nhạc/a.flac"), None, "not open yet");
    {
        let _root = Root::open(id, &env.music);
        assert_eq!(TrackLocator::locate("root:locate:Nhạc"), Some(env.music.clone()));
        assert_eq!(
            TrackLocator::locate("root:locate:Nhạc/Đĩa 1/a.flac"),
            Some(env.music.join("Đĩa 1/a.flac"))
        );
        for outside in ["root:locate:Nhạc/../app/x", "root:locate:Nhạc//etc/passwd"] {
            assert_eq!(TrackLocator::locate(outside), None, "{outside}");
        }
    }
    assert_eq!(TrackLocator::locate("root:locate:Nhạc/a.flac"), None, "closed again");

    // Desktop and Android IDs are not this module's business.
    for id in ["/music/a.flac", "/saf/primary:Music/a.flac"] {
        assert_eq!(TrackLocator::locate(id), Some(PathBuf::from(id)));
        assert_eq!(TrackLocator::path(id), PathBuf::from(id));
    }
    for bad in ["", "a/b", "a\\b"] {
        assert!(!TrackLocator::open_root(bad, &env.music), "{bad:?}");
    }
    assert_eq!(root_of("root:a/b/c.flac"), Some("root:a"));
    assert_eq!(root_of("root:a"), Some("root:a"));
    assert_eq!(root_of("root:"), None);
    assert_eq!(root_of("/music/a.flac"), None);
}

#[test]
fn a_root_scan_stores_ids_that_survive_a_moved_folder() {
    let env = TestEnv::new("root-scan");
    let first = env.root.join("first");
    write_flac(
        &first.join("Alpha/01.flac"),
        &Fixture::new("One", "Artist X", "Alpha", 1),
    );
    write_png(&first.join("Alpha/cover.png"), [10, 20, 30]);
    let _root = Root::open("scan", &first);

    let res = scan(&["root:scan"]);
    assert_eq!((res.added_tracks, res.covers), (1, 1), "{res:?}");
    assert_eq!(track_ids(), ["root:scan/Alpha/01.flac"]);
    assert_eq!(res.added_ids, ["root:scan/Alpha/01.flac"]);
    let track = &tracks()[0];
    assert_eq!(track.src, None, "a stored URL would go stale");
    assert_eq!(track.local_path(), first.join("Alpha/01.flac"));
    assert!(track.play_uri().ends_with("/first/Alpha/01.flac"));

    // The next run finds the same folder somewhere else.
    let second = env.root.join("second");
    fs::rename(&first, &second).unwrap();
    assert!(TrackLocator::open_root("scan", &second));
    assert!(!scan(&["root:scan"]).changed());
    assert_eq!(tracks()[0].local_path(), second.join("Alpha/01.flac"));
}

#[test]
fn a_deleted_file_goes_and_a_closed_root_keeps_its_tracks() {
    let env = TestEnv::new("root-prune");
    for n in [1, 2] {
        write_flac(
            &env.music.join(format!("0{n}.flac")),
            &Fixture::new("T", "A", "Alb", n),
        );
    }
    {
        let _root = Root::open("prune", &env.music);
        assert_eq!(scan(&["root:prune"]).added_tracks, 2);
        fs::remove_file(env.music.join("02.flac")).unwrap();
        assert_eq!(scan(&["root:prune"]).removed_tracks, 1);
        assert_eq!(track_ids(), ["root:prune/01.flac"]);
    }

    // A bookmark that does not open says nothing about the files behind it.
    let res = scan(&["root:prune"]);
    assert_eq!((res.missing_tracks, res.suspect_tracks), (0, 0), "{res:?}");
    assert_eq!(track_ids(), ["root:prune/01.flac"]);
}

#[test]
fn a_file_in_two_roots_is_stored_once() {
    let env = TestEnv::new("root-nested");
    write_flac(&env.music.join("a.flac"), &Fixture::new("A", "X", "Outer", 1));
    write_flac(&env.music.join("In/b.flac"), &Fixture::new("B", "X", "Inner", 1));
    let _inner = Root::open("nest-in", &env.music.join("In"));
    let _outer = Root::open("nest-out", &env.music);

    // The deeper folder owns the shared file, in any order.
    scan(&["root:nest-out", "root:nest-in"]);
    assert_eq!(track_ids(), ["root:nest-in/b.flac", "root:nest-out/a.flac"]);

    // Scanning only the outer folder recognises the file it finds again.
    assert!(!scan(&["root:nest-out"]).changed());
    assert_eq!(track_ids().len(), 2);

    // A track stored through the outer folder is not added again through the inner one.
    write_flac(&env.music.join("In/c.flac"), &Fixture::new("C", "X", "Inner", 2));
    scan(&["root:nest-out"]);
    assert!(track_ids().contains(&"root:nest-out/In/c.flac".to_owned()));
    assert!(!scan(&["root:nest-in", "root:nest-out"]).changed());
    assert_eq!(track_ids().len(), 3);
}

#[test]
fn absolute_paths_of_the_previous_install_become_root_ids() {
    let env = TestEnv::new("root-adopt");
    let containers = env.root.join("Containers/Data/Application");
    let old = containers.join("AAAA/Documents");
    write_flac(&old.join("Alpha/01.flac"), &Fixture::new("One", "X", "Alpha", 1));
    write_flac(&old.join("02.flac"), &Fixture::new("Two", "X", "Beta", 1));
    let old_ids = {
        // What earlier iOS builds did: a plain folder scan.
        Scanner::scan(std::slice::from_ref(&old), quick(), None, None).unwrap();
        track_ids()
    };
    assert!(
        old_ids
            .iter()
            .all(|id| id.replace('\\', "/").contains("/AAAA/Documents/"))
    );
    let added_at: Vec<i64> = LibraryStore::load().unwrap().iter().map(|a| a.added_at).collect();

    // A new build is installed: the same files, in a new container.
    fs::rename(containers.join("AAAA"), containers.join("BBBB")).unwrap();
    let _root = Root::open("adopt-documents", &containers.join("BBBB/Documents"));
    let res = scan(&["root:adopt-documents"]);
    assert_eq!(res.renamed_tracks, 2, "{res:?}");
    assert_eq!((res.added_tracks, res.updated_tracks, res.removed_tracks), (0, 0, 0));
    assert!(res.changed(), "the renamed tracks must be saved and announced");
    assert_eq!(
        track_ids(),
        ["root:adopt-documents/02.flac", "root:adopt-documents/Alpha/01.flac"]
    );
    let albums = LibraryStore::load().unwrap();
    assert_eq!(albums.iter().map(|a| a.added_at).collect::<Vec<_>>(), added_at);
    assert!(albums.iter().flat_map(|a| &a.tracks).all(|t| t.local_path().is_file()));

    // Likes, playlists and stats find their way through the same rule, even without a common folder
    // name or two trailing segments.
    let mapper = TrackPathMapper::from_albums(&albums, &[]);
    let old_two = old_ids.iter().find(|id| id.ends_with("02.flac")).unwrap();
    assert_eq!(
        mapper.map_id(old_two),
        MapOutcome::Exact("root:adopt-documents/02.flac".to_owned())
    );
    assert!(!scan(&["root:adopt-documents"]).changed(), "nothing left to rename");
}

#[test]
fn a_track_stored_under_both_names_keeps_one_entry() {
    let env = TestEnv::new("root-adopt-twice");
    write_flac(&env.music.join("01.flac"), &Fixture::new("One", "X", "Alpha", 1));
    Scanner::scan(std::slice::from_ref(&env.music), quick(), None, None).unwrap();
    let mut library = LibraryStore::load_raw().unwrap();
    let mut twin = library.values().next().unwrap().clone();
    for track in twin.tracks.iter_mut().flatten() {
        track.id = Some("root:twice/01.flac".to_owned());
        track.file_path = track.id.clone();
    }
    library.insert("Twin".to_owned(), twin);
    LibraryStore::save_raw(&library).unwrap();

    let _root = Root::open("twice", &env.music);
    scan(&["root:twice"]);
    assert_eq!(track_ids(), ["root:twice/01.flac"]);
}

#[test]
fn two_app_containers_are_told_apart_by_the_file() {
    let env = TestEnv::new("root-two-apps");
    let containers = env.root.join("Containers/Data/Application");
    for (app, file) in [("MINE", "mine.flac"), ("OTHER", "other.flac")] {
        write_flac(
            &containers.join(app).join("Documents").join(file),
            &Fixture::new("T", "X", "Alb", 1),
        );
    }
    let _mine = Root::open("apps-mine", &containers.join("MINE/Documents"));
    let _other = Root::open("apps-other", &containers.join("OTHER/Documents"));
    let stored = |file: &str| {
        containers
            .join("GONE/Documents")
            .join(file)
            .to_string_lossy()
            .into_owned()
    };
    assert_eq!(
        TrackLocator::id_for(&stored("mine.flac")).as_deref(),
        Some("root:apps-mine/mine.flac")
    );
    assert_eq!(
        TrackLocator::id_for(&stored("other.flac")).as_deref(),
        Some("root:apps-other/other.flac")
    );
    assert_eq!(TrackLocator::id_for("/somewhere/else.flac"), None);
}

#[test]
fn the_root_walker_answers_only_for_root_ids() {
    let env = TestEnv::new("root-owner");
    let _root = Root::open("owner", &env.music);
    let walker = RootWalker::new(&paths(&["/music", "root:owner"]));
    assert!(walker.owns("root:owner/a.flac") && walker.owns("root:owner"));
    assert!(!walker.owns("/music/a.flac"));
    assert!(walker.is_under("root:owner/a.flac", "root:owner"));
    assert!(!walker.is_under("root:owner2/a.flac", "root:owner"));
    assert!(!walker.is_under("root:owner", "root:owner"));
    assert_eq!(walker.confirm_gone("root:owner/a.flac"), Gone::Gone);
    assert_eq!(walker.confirm_gone("root:other/a.flac"), Gone::Unknown);

    // The desktop walker leaves `root:` folders alone.
    let directory = DirectoryWalker::new(paths(&["root:owner"]));
    let walk = directory.walk(&|| false);
    assert!(walk.entries.is_empty() && walk.roots.is_empty(), "{walk:?}");
}
