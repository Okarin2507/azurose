//! WP6.4 review findings 1–3: with a platform feed, full-scan roots come only from
//! `settings.library_folders` — never from stored track parents. The three scenarios
//! (permission loss keeps tracks; deleted folder still removes; files MediaStore excluded
//! are not imported) run as sequential rescans against one engine + feed.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use azurose_core::scanner::{ExternalFeed, RootStatus, ScanOptions};
use azurose_core::{AppSettings, CoverPaths, LibraryStore, Scanner};
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::library;
use azurose_engine::protocol::event::EventKind;
use azurose_engine::{Engine, EngineOptions, engine_start_in_dir_with};

#[path = "support/mock.rs"]
mod mock;
use mock::MockBackend;

static APP_DIR_LOCK: Mutex<()> = Mutex::new(());
static SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "azurose-engine-external-feed-{label}-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create engine test temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn lock_app_dir() -> MutexGuard<'static, ()> {
    APP_DIR_LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

/// The minimal FLAC core uses in its scanner tests: a valid STREAMINFO header only.
fn minimal_flac_bytes() -> Vec<u8> {
    let mut v = Vec::with_capacity(46);
    v.extend_from_slice(b"fLaC");
    v.extend_from_slice(&[0x80, 0x00, 0x00, 0x22]);
    v.extend_from_slice(&[0x10, 0x00, 0x10, 0x00]);
    v.extend_from_slice(&[0x00; 6]);
    v.extend_from_slice(&[0x0A, 0xC4, 0x42, 0xF0, 0x00, 0x00, 0xAC, 0x44]);
    v.extend_from_slice(&[0x00; 16]);
    v.extend_from_slice(&[0xFF, 0xF8, 0x00, 0x00]);
    v
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime")
        .block_on(future)
}

fn wait_scan_finished(engine: &Engine) {
    block_on(async {
        tokio::time::timeout(Duration::from_secs(20), async {
            while let Some(event) = engine.next_event().await {
                if matches!(
                    event.kind,
                    EventKind::Library(
                        azurose_engine::protocol::event::library::Event::ScanFinished { .. }
                    )
                ) {
                    return;
                }
            }
            panic!("event stream ended before ScanFinished");
        })
        .await
        .expect("timed out waiting for ScanFinished")
    })
}

fn library_track_paths() -> Vec<String> {
    LibraryStore::load()
        .unwrap()
        .iter()
        .flat_map(|a| a.tracks.iter().map(|t| t.file_path.clone()))
        .collect()
}

fn shutdown(engine: &Engine) {
    assert!(engine.shutdown());
    block_on(async {
        tokio::time::timeout(Duration::from_secs(20), async {
            while let Some(event) = engine.next_event().await {
                if matches!(
                    event.kind,
                    EventKind::Engine(
                        azurose_engine::protocol::event::engine::Event::ShutdownComplete
                    )
                ) {
                    return;
                }
            }
        })
        .await
        .expect("engine did not shut down");
    });
}

#[test]
fn feed_expected_scan_roots_never_use_track_parents() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("feed-roots");
    let music = dir.path().join("music");
    let album_dir = music.join("album");
    std::fs::create_dir_all(&album_dir).unwrap();
    let song = album_dir.join("a.flac");
    let ringtone = album_dir.join("ringtone.flac");
    std::fs::write(&song, minimal_flac_bytes()).unwrap();
    std::fs::write(&ringtone, minimal_flac_bytes()).unwrap();
    let volume = music.to_string_lossy().into_owned();
    let song_id = song.to_string_lossy().into_owned();

    // Seed the library from the feed alone (MediaStore lists only the song).
    CoverPaths::set_app_dir(dir.path().to_path_buf());
    let mut seed = ExternalFeed::new();
    seed.add_file(song.clone());
    seed.add_volume_root(volume.clone(), RootStatus::Complete);
    Scanner::scan_sources(
        &[&seed],
        ScanOptions {
            prune: azurose_core::scanner::PrunePolicy::Never,
            max_threads: Some(1),
            force: false,
            resync_covers: false,
        },
        None,
        None,
    )
    .unwrap();
    assert_eq!(library_track_paths(), vec![song_id.clone()]);

    let settings = AppSettings {
        enable_tray: false,
        enable_discord_rpc: false,
        watch_folders: false,
        scan_on_startup: false,
        ..AppSettings::default()
    };
    let (backend, _handle) = MockBackend::new();
    let engine = engine_start_in_dir_with(
        dir.path().to_path_buf(),
        EngineOptions::new(Box::new(backend))
            .with_settings(settings)
            .with_external_feed_expected(true),
    );
    wait_scan_finished(&engine);

    let push_and_rescan = |feed: ExternalFeed| {
        assert!(engine.send(Command::Library(library::Command::SetExternalFeed(
            library::ExternalFeedUpdate(feed),
        ))));
        assert!(engine.send(Command::Library(library::Command::Rescan)));
        wait_scan_finished(&engine);
    };

    // Scenario (3): MediaStore excluded the ringtone; a parent-folder walk would add it.
    let mut feed = ExternalFeed::new();
    feed.add_file(song.clone());
    feed.add_volume_root(volume.clone(), RootStatus::Complete);
    push_and_rescan(feed);
    assert_eq!(
        library_track_paths(),
        vec![song_id.clone()],
        "excluded files must not be imported by a folder walk"
    );

    // Scenario (1): permission revoked — the feed reports no roots and no files, while
    // the file is invisible on disk. Nothing may be pruned.
    std::fs::remove_file(&song).unwrap();
    push_and_rescan(ExternalFeed::new());
    assert_eq!(
        library_track_paths(),
        vec![song_id.clone()],
        "permission loss (no root evidence) must keep tracks"
    );

    // Scenario (2): the folder really is gone (round-2 finding 4: remove the whole
    // album dir, not just the file — with the dir present this scenario passed even
    // without the round-1 scan-roots fix) but MediaStore (Complete volume) confirms
    // it — the track is safe-missing and Safe prune removes it.
    std::fs::remove_dir_all(&album_dir).unwrap();
    let mut feed = ExternalFeed::new();
    feed.add_volume_root(volume.clone(), RootStatus::Complete);
    push_and_rescan(feed);
    assert!(
        library_track_paths().is_empty(),
        "deleted folder under a Complete volume must be pruned, got {:?}",
        library_track_paths()
    );

    shutdown(&engine);
}

fn seed_one_song(dir: &TempDir) -> (PathBuf, PathBuf, String, String) {
    let music = dir.path().join("music");
    let album_dir = music.join("album");
    std::fs::create_dir_all(&album_dir).unwrap();
    let song = album_dir.join("a.flac");
    std::fs::write(&song, minimal_flac_bytes()).unwrap();
    let volume = music.to_string_lossy().into_owned();
    let song_id = song.to_string_lossy().into_owned();
    CoverPaths::set_app_dir(dir.path().to_path_buf());
    let mut seed = ExternalFeed::new();
    seed.add_file(song.clone());
    seed.add_volume_root(volume.clone(), RootStatus::Complete);
    Scanner::scan_sources(
        &[&seed],
        ScanOptions {
            prune: azurose_core::scanner::PrunePolicy::Never,
            max_threads: Some(1),
            force: false,
            resync_covers: false,
        },
        None,
        None,
    )
    .unwrap();
    assert_eq!(library_track_paths(), vec![song_id.clone()]);
    (music, song, volume, song_id)
}

fn start_feed_engine(dir: &TempDir, settings: AppSettings) -> std::sync::Arc<Engine> {
    let (backend, _handle) = MockBackend::new();
    let engine = engine_start_in_dir_with(
        dir.path().to_path_buf(),
        EngineOptions::new(Box::new(backend))
            .with_settings(settings)
            .with_external_feed_expected(true),
    );
    wait_scan_finished(&engine);
    engine
}

fn plain_settings() -> AppSettings {
    AppSettings {
        enable_tray: false,
        enable_discord_rpc: false,
        watch_folders: false,
        scan_on_startup: false,
        ..AppSettings::default()
    }
}

/// Round-2 blocker probe: feed pushed with the SD volume Complete; the card is ejected
/// while the process lives; a bare Rescan reuses the stored feed. The stale Complete
/// must not prune (core downgrades a vanished volume dir to Absent at walk time).
#[test]
fn ejected_volume_with_stale_feed_keeps_tracks() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("feed-ejected");
    let (music, song, volume, song_id) = seed_one_song(&dir);
    let engine = start_feed_engine(&dir, plain_settings());

    let mut feed = ExternalFeed::new();
    feed.add_file(song.clone());
    feed.add_volume_root(volume.clone(), RootStatus::Complete);
    assert!(engine.send(Command::Library(library::Command::SetExternalFeed(
        library::ExternalFeedUpdate(feed),
    ))));
    assert!(engine.send(Command::Library(library::Command::Rescan)));
    wait_scan_finished(&engine);
    assert_eq!(library_track_paths(), vec![song_id.clone()]);

    std::fs::remove_dir_all(&music).unwrap();
    assert!(engine.send(Command::Library(library::Command::Rescan)));
    wait_scan_finished(&engine);
    assert_eq!(
        library_track_paths(),
        vec![song_id],
        "ejected volume under a stale Complete feed must keep its tracks"
    );
    shutdown(&engine);
}

/// Round-2 finding 2: the MissingTracks event must carry the feed's volume roots (the
/// decisive evidence), not just the scan roots — otherwise PruneMissing scans nothing
/// on a feed host and the tracks can never be pruned by the user.
#[test]
fn missing_tracks_event_carries_feed_volume_roots() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("feed-missing-roots");
    let (_music, song, volume, _song_id) = seed_one_song(&dir);
    let engine = start_feed_engine(&dir, plain_settings());

    std::fs::remove_file(&song).unwrap();
    let mut feed = ExternalFeed::new();
    feed.add_volume_root(volume.clone(), RootStatus::Complete);
    assert!(engine.send(Command::Library(library::Command::SetExternalFeed(
        library::ExternalFeedUpdate(feed),
    ))));
    assert!(engine.send(Command::Library(library::Command::Rescan)));

    let roots = block_on(async {
        tokio::time::timeout(Duration::from_secs(20), async {
            while let Some(event) = engine.next_event().await {
                if let EventKind::Library(
                    azurose_engine::protocol::event::library::Event::MissingTracks { roots, .. },
                ) = event.kind
                {
                    return roots;
                }
            }
            panic!("event stream ended before MissingTracks");
        })
        .await
        .expect("timed out waiting for MissingTracks")
    });
    assert!(
        roots.contains(&PathBuf::from(&volume)),
        "MissingTracks roots must include the feed volume {volume}, got {roots:?}"
    );
    shutdown(&engine);
}

/// Round-2 finding 3: on a feed host, a configured folder that now lists but shows no
/// audio files (no media permission on Android 11+) must not be decisive evidence.
#[test]
fn feed_host_empty_configured_folder_never_prunes() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("feed-empty-folder");
    let external = dir.path().join("external");
    std::fs::create_dir_all(&external).unwrap();
    let song = external.join("a.flac");
    std::fs::write(&song, minimal_flac_bytes()).unwrap();

    CoverPaths::set_app_dir(dir.path().to_path_buf());
    Scanner::scan(
        std::slice::from_ref(&external),
        ScanOptions {
            prune: azurose_core::scanner::PrunePolicy::Never,
            max_threads: Some(1),
            force: false,
            resync_covers: false,
        },
        None,
        None,
    )
    .unwrap();
    let song_id = song.to_string_lossy().into_owned();
    assert_eq!(library_track_paths(), vec![song_id.clone()]);

    let mut settings = plain_settings();
    settings.library_folders = vec![external.to_string_lossy().into_owned()];
    let engine = start_feed_engine(&dir, settings);

    std::fs::remove_file(&song).unwrap();
    assert!(engine.send(Command::Library(library::Command::SetExternalFeed(
        library::ExternalFeedUpdate(ExternalFeed::new()),
    ))));
    assert!(engine.send(Command::Library(library::Command::Rescan)));
    wait_scan_finished(&engine);
    assert_eq!(
        library_track_paths(),
        vec![song_id],
        "an empty configured folder on a feed host must not prune"
    );
    shutdown(&engine);
}
