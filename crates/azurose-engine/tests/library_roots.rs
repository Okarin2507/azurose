//! iOS library folders (ADR 0002): `root:<rootId>/<relPath>` IDs through the running engine.
//!
//! The engine is started like on iOS: a feed is declared but never pushed, the platform opens the
//! folders in `TrackLocator`, and the settings hold them as `root:<rootId>`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use azurose_core::backend::MediaSource;
use azurose_core::collections::{CollectionsData, CollectionsStore};
use azurose_core::{
    AppSettings, CoverPaths, LibraryStore, PlayableTrack, ScanOptions, Scanner, TagEdit, Track,
    TrackLocator,
};
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::{library, tags};
use azurose_engine::protocol::event::{self as event, EventKind};
use azurose_engine::{Engine, EngineOptions, engine_start_in_dir_with};

#[path = "support/harness.rs"]
mod harness;
#[path = "support/mock.rs"]
mod mock;
use harness::{TempDir, base_settings, lock_app_dir, play, shutdown, wait_for_call, wait_for_event};
use mock::{Call, MockBackend, MockHandle};

const WAIT: Duration = Duration::from_secs(20);

/// A valid STREAMINFO header only, like core's scanner tests.
fn write_flac(path: &Path) {
    let mut bytes = b"fLaC\x80\x00\x00\x22\x10\x00\x10\x00".to_vec();
    bytes.extend_from_slice(&[0; 6]);
    bytes.extend_from_slice(&[0x0A, 0xC4, 0x42, 0xF0, 0x00, 0x00, 0xAC, 0x44]);
    bytes.extend_from_slice(&[0; 16]);
    bytes.extend_from_slice(&[0xFF, 0xF8, 0x00, 0x00]);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn start_ios_engine(dir: &TempDir, folders: &[&str]) -> (Arc<Engine>, MockHandle) {
    CoverPaths::set_app_dir(dir.path().to_path_buf());
    let settings = AppSettings {
        library_folders: folders.iter().map(|f| (*f).to_owned()).collect(),
        ..base_settings()
    };
    let (backend, handle) = MockBackend::new();
    let engine = engine_start_in_dir_with(
        dir.path().to_path_buf(),
        EngineOptions::new(Box::new(backend))
            .with_settings(settings)
            .with_external_feed_expected(true),
    );
    wait_scan(&engine);
    (engine, handle)
}

fn wait_scan(engine: &Engine) {
    let finished = |kind: &EventKind| {
        matches!(
            kind,
            EventKind::Library(event::library::Event::ScanFinished { .. })
        )
    };
    wait_for_event(engine, finished, WAIT).expect("the scan finished");
}

fn scan(engine: &Engine, folders: &[&str]) {
    let folders = folders.iter().map(PathBuf::from).collect();
    assert!(engine.send(Command::Library(library::Command::ScanFolders(folders))));
    wait_scan(engine);
}

/// Waits until `check` holds: the engine writes its stores behind the events.
fn eventually(what: &str, check: impl Fn() -> bool) {
    let deadline = std::time::Instant::now() + WAIT;
    while !check() {
        assert!(std::time::Instant::now() < deadline, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn tracks() -> Vec<Track> {
    let albums = LibraryStore::load().unwrap();
    let mut tracks: Vec<Track> = albums.into_iter().flat_map(|a| a.tracks).collect();
    tracks.sort_by(|a, b| a.id.cmp(&b.id));
    tracks
}

fn track_ids() -> Vec<String> {
    tracks().into_iter().map(|track| track.id).collect()
}

/// A new build is installed over one that stored absolute paths: the folder, the tracks and the likes
/// all move to `root:` IDs, and nothing is added twice.
#[test]
fn a_library_of_absolute_paths_moves_to_root_ids() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("roots-adopt");
    let containers = dir.path().join("Containers/Data/Application");
    let old = containers.join("AAAA/Documents");
    write_flac(&old.join("Alpha/01.flac"));
    write_flac(&old.join("loose.flac"));
    CoverPaths::set_app_dir(dir.path().to_path_buf());
    Scanner::scan(std::slice::from_ref(&old), ScanOptions::default(), None, None).unwrap();
    let old_ids = track_ids();
    CollectionsStore::save(&CollectionsData {
        liked: old_ids.clone(),
        ..CollectionsData::default()
    });

    std::fs::rename(containers.join("AAAA"), containers.join("BBBB")).unwrap();
    let new = containers.join("BBBB/Documents");
    assert!(TrackLocator::open_root("e-documents", &new));
    let (engine, handle) = start_ios_engine(&dir, &[&old.to_string_lossy()]);
    scan(&engine, &["root:e-documents"]);

    let ids = ["root:e-documents/Alpha/01.flac", "root:e-documents/loose.flac"];
    eventually("the tracks were renamed", || track_ids() == ids);
    eventually("the likes followed", || {
        let mut liked = CollectionsStore::load().liked;
        liked.sort();
        liked == ids
    });
    eventually("the folder was renamed", || {
        AppSettings::load().library_folders == ["root:e-documents"]
    });

    // The player gets the file of this install.
    let track = tracks().remove(0);
    play(&engine, vec![PlayableTrack::Local(track)]);
    let real = azurose_core::paths::canonicalize_clean(&new.join("Alpha").join("01.flac")).unwrap();
    let loaded = |call: &Call| {
        matches!(call, Call::Load { item, .. }
            if item.key == ids[0] && item.source == MediaSource::LocalFile(real.clone()))
    };
    assert!(wait_for_call(&handle, loaded, WAIT).is_some(), "{:?}", handle.calls());
    shutdown(&engine);
    TrackLocator::close_root("e-documents");
}

/// iOS cannot open a folder the user removed, so its tracks go with it. A folder that only fails to
/// open right now keeps them.
#[test]
fn a_removed_folder_takes_its_tracks_along() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("roots-remove");
    let (keep, gone) = (dir.path().join("keep"), dir.path().join("gone"));
    write_flac(&keep.join("a.flac"));
    write_flac(&gone.join("b.flac"));
    assert!(TrackLocator::open_root("e-keep", &keep));
    assert!(TrackLocator::open_root("e-gone", &gone));
    let (engine, _handle) = start_ios_engine(&dir, &[]);
    scan(&engine, &["root:e-keep", "root:e-gone"]);
    assert_eq!(track_ids(), ["root:e-gone/b.flac", "root:e-keep/a.flac"]);

    // The bookmark does not resolve in this run (an unplugged drive, a signed-out cloud).
    TrackLocator::close_root("e-gone");
    assert!(engine.send(Command::Library(library::Command::Rescan)));
    wait_scan(&engine);
    assert_eq!(track_ids().len(), 2, "a folder that does not open keeps its tracks");

    assert!(TrackLocator::open_root("e-gone", &gone));
    let remove = library::Command::RemoveFolder("root:e-gone".to_owned());
    assert!(engine.send(Command::Library(remove)));
    wait_scan(&engine);
    assert_eq!(track_ids(), ["root:e-keep/a.flac"]);
    assert_eq!(TrackLocator::locate("root:e-gone/b.flac"), None, "the root is closed");
    assert!(gone.join("b.flac").is_file(), "the file itself is never touched");
    shutdown(&engine);
    TrackLocator::close_root("e-keep");
}

/// The tag editor names tracks by ID; the write reaches the real file and the track is read again.
#[test]
fn tags_are_written_to_the_file_behind_a_root_id() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("roots-tags");
    let music = dir.path().join("music");
    write_flac(&music.join("a.flac"));
    assert!(TrackLocator::open_root("e-tags", &music));
    let (engine, _handle) = start_ios_engine(&dir, &[]);
    scan(&engine, &["root:e-tags"]);

    let save = |path: &str| {
        let edit = TagEdit {
            title: Some("Bài hát".to_owned()),
            ..TagEdit::default()
        };
        assert!(engine.send(Command::Tags(tags::Command::Save {
            paths: vec![PathBuf::from(path)],
            album_key: None,
            edit,
        })));
        let saved =
            |kind: &EventKind| matches!(kind, EventKind::Tags(event::tags::Event::Saved { .. }));
        match wait_for_event(&engine, saved, WAIT) {
            Some(EventKind::Tags(event::tags::Event::Saved { written, failed, .. })) => {
                (written, failed)
            }
            other => panic!("no Saved event: {other:?}"),
        }
    };
    assert_eq!(save("root:e-tags/a.flac"), (1, Vec::new()));
    let track = tracks().remove(0);
    assert_eq!((track.id.as_str(), track.title.as_str()), ("root:e-tags/a.flac", "Bài hát"));

    let (written, failed) = save("root:e-tags/missing.flac");
    assert_eq!(written, 0);
    assert!(failed[0].starts_with("missing.flac: "), "{failed:?}");
    shutdown(&engine);
    TrackLocator::close_root("e-tags");
}
