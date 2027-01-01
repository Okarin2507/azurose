//! WP6.4 review round 3: the missing-tracks prompt and its confirmation on a feed host.
//!
//! - Finding 1: a `PruneMissing` confirmation never walks a feed volume root with the
//!   folder walker (that would import every file MediaStore excluded).
//! - Finding 2: an ejected card's tracks are suspect, not safe-missing; a manual scan
//!   still emits `MissingTracks` with the count a confirmation removes, and confirming
//!   removes them.
//! - Finding 3: before the first feed push, an empty configured folder never prunes.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use azurose_core::scanner::{ExternalFeed, PrunePolicy, RootStatus, ScanOptions};
use azurose_core::{AppSettings, CoverPaths, LibraryStore, Scanner};
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::library;
use azurose_engine::protocol::event::{self as event, EventKind};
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
            "azurose-engine-feed-prune-{label}-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create engine test temp dir");
        let path = azurose_core::paths::canonicalize_clean(&path).unwrap_or(path);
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

fn scan_options() -> ScanOptions {
    ScanOptions {
        prune: PrunePolicy::Never,
        max_threads: Some(1),
        force: false,
        resync_covers: false,
    }
}

fn wait_scan_finished(engine: &Engine) {
    block_on(async {
        tokio::time::timeout(Duration::from_secs(20), async {
            while let Some(ev) = engine.next_event().await {
                if matches!(
                    ev.kind,
                    EventKind::Library(event::library::Event::ScanFinished { .. })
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

/// Waits for `MissingTracks` and returns its payload plus the notices of that scan.
fn wait_missing_tracks(engine: &Engine) -> (usize, Vec<PathBuf>, Vec<String>) {
    block_on(async {
        let mut notices = Vec::new();
        tokio::time::timeout(Duration::from_secs(20), async {
            while let Some(ev) = engine.next_event().await {
                match ev.kind {
                    EventKind::Library(event::library::Event::MissingTracks { count, roots }) => {
                        return (count, roots, std::mem::take(&mut notices));
                    }
                    // Only the notices of the scan that prompts: reset at each start.
                    EventKind::Engine(event::engine::Event::Notice { text, .. }) => {
                        if text.starts_with("Scan started") {
                            notices.clear();
                        }
                        notices.push(text);
                    }
                    _ => {}
                }
            }
            panic!("event stream ended before MissingTracks");
        })
        .await
        .unwrap_or_else(|_| panic!("timed out waiting for MissingTracks; notices {notices:?}"))
    })
}

fn library_track_paths() -> Vec<String> {
    let mut paths: Vec<String> = LibraryStore::load()
        .unwrap()
        .iter()
        .flat_map(|a| a.tracks.iter().map(|t| t.file_path.clone()))
        .collect();
    paths.sort();
    paths
}

fn shutdown(engine: &Engine) {
    assert!(engine.shutdown());
    block_on(async {
        tokio::time::timeout(Duration::from_secs(20), async {
            while let Some(ev) = engine.next_event().await {
                if matches!(
                    ev.kind,
                    EventKind::Engine(event::engine::Event::ShutdownComplete)
                ) {
                    return;
                }
            }
        })
        .await
        .expect("engine did not shut down");
    });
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

fn start_feed_engine(dir: &TempDir, settings: AppSettings) -> Arc<Engine> {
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

/// Two volumes: internal storage (a song MediaStore lists plus a ringtone it excludes)
/// and an SD card (one song). The library is seeded from the feed alone.
struct TwoVolumes {
    internal: PathBuf,
    card: PathBuf,
    song: PathBuf,
    ringtone: PathBuf,
    card_song: PathBuf,
}

impl TwoVolumes {
    fn seed(dir: &TempDir) -> Self {
        let internal = dir.path().join("internal");
        let card = dir.path().join("card");
        std::fs::create_dir_all(internal.join("Music")).unwrap();
        std::fs::create_dir_all(internal.join("Ringtones")).unwrap();
        std::fs::create_dir_all(card.join("Music")).unwrap();
        let song = internal.join("Music").join("a.flac");
        let ringtone = internal.join("Ringtones").join("ring.flac");
        let card_song = card.join("Music").join("c.flac");
        for f in [&song, &ringtone, &card_song] {
            std::fs::write(f, minimal_flac_bytes()).unwrap();
        }
        CoverPaths::set_app_dir(dir.path().to_path_buf());
        let v = Self {
            internal,
            card,
            song,
            ringtone,
            card_song,
        };
        Scanner::scan_sources(&[&v.feed(true)], scan_options(), None, None).unwrap();
        assert_eq!(library_track_paths(), v.ids(&[&v.song, &v.card_song]));
        v
    }

    /// The MediaStore view: the ringtone is never listed; the card only while mounted.
    fn feed(&self, card_mounted: bool) -> ExternalFeed {
        let mut feed = ExternalFeed::new();
        feed.add_file(self.song.clone());
        feed.add_volume_root(
            self.internal.to_string_lossy().into_owned(),
            RootStatus::Complete,
        );
        if card_mounted {
            feed.add_file(self.card_song.clone());
            feed.add_volume_root(
                self.card.to_string_lossy().into_owned(),
                RootStatus::Complete,
            );
        }
        feed
    }

    fn ids(&self, files: &[&PathBuf]) -> Vec<String> {
        let mut ids: Vec<String> = files
            .iter()
            .map(|f| f.to_string_lossy().into_owned())
            .collect();
        ids.sort();
        ids
    }
}

fn push_feed(engine: &Engine, feed: ExternalFeed) {
    assert!(
        engine.send(Command::Library(library::Command::SetExternalFeed(
            library::ExternalFeedUpdate(feed),
        )))
    );
}

/// Finding 1: confirming with the feed's volume roots must remove the ejected card's
/// track but never walk internal storage with the folder walker (the ringtone that
/// MediaStore excluded must stay out of the library).
#[test]
fn prune_missing_never_walks_feed_volume_roots() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("no-volume-walk");
    let v = TwoVolumes::seed(&dir);
    let engine = start_feed_engine(&dir, plain_settings());

    // Card ejected: its directory is gone; the stale feed still says Complete, which
    // core downgrades to Absent at walk time (a vanished volume counts as absent).
    std::fs::remove_dir_all(&v.card).unwrap();
    let mut feed = v.feed(false);
    feed.add_volume_root(v.card.to_string_lossy().into_owned(), RootStatus::Complete);
    push_feed(&engine, feed);
    assert!(
        engine.send(Command::Library(library::Command::PruneMissing {
            roots: vec![v.internal.clone(), v.card.clone()],
        }))
    );
    wait_scan_finished(&engine);

    assert_eq!(
        library_track_paths(),
        v.ids(&[&v.song]),
        "the card track is removed and the excluded ringtone {:?} is not imported",
        v.ringtone
    );
    shutdown(&engine);
}

/// Finding 2: eject the card, rescan → `MissingTracks` fires (suspect tracks count on a
/// feed host) with the card's volume root; confirming removes the card's track only.
#[test]
fn ejected_card_prompts_and_confirm_removes_its_tracks() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("eject-prompt");
    let v = TwoVolumes::seed(&dir);
    let engine = start_feed_engine(&dir, plain_settings());

    // First push with the card mounted: the engine remembers both volume roots.
    push_feed(&engine, v.feed(true));
    assert!(engine.send(Command::Library(library::Command::Rescan)));
    wait_scan_finished(&engine);

    // Eject: the card vanishes from MediaStore and from disk.
    std::fs::remove_dir_all(&v.card).unwrap();
    push_feed(&engine, v.feed(false));
    assert!(engine.send(Command::Library(library::Command::Rescan)));
    let (count, roots, notices) = wait_missing_tracks(&engine);
    assert_eq!(
        count, 1,
        "the card's suspect track is what confirming removes"
    );
    assert!(
        roots.contains(&v.card),
        "MissingTracks roots must include the card volume {:?}, got {roots:?}",
        v.card
    );
    assert!(
        !notices.iter().any(|n| n == "Scan complete · no changes"),
        "no 'no changes' notice alongside the prompt, got {notices:?}"
    );
    assert_eq!(
        library_track_paths(),
        v.ids(&[&v.song, &v.card_song]),
        "a Safe rescan keeps the ejected card's track"
    );

    assert!(engine.send(Command::Library(library::Command::PruneMissing { roots })));
    wait_scan_finished(&engine);
    assert_eq!(
        library_track_paths(),
        v.ids(&[&v.song]),
        "confirming removes the card track and imports nothing else"
    );
    shutdown(&engine);
}

/// Finding 2 (counter-case): a track deleted under a Complete volume is safe-missing and
/// the Safe rescan already removed it, so there is nothing left to confirm.
#[test]
fn safe_missing_track_is_pruned_without_a_prompt() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("safe-missing");
    let v = TwoVolumes::seed(&dir);
    let engine = start_feed_engine(&dir, plain_settings());

    std::fs::remove_file(&v.card_song).unwrap();
    let mut feed = v.feed(false);
    feed.add_volume_root(v.card.to_string_lossy().into_owned(), RootStatus::Complete);
    push_feed(&engine, feed);
    assert!(engine.send(Command::Library(library::Command::Rescan)));

    // `report_scan` emits after ScanFinished; a second Rescan's ScanFinished comes after
    // the first scan's report, so any prompt from it is seen before then.
    let prompted = block_on(async {
        tokio::time::timeout(Duration::from_secs(20), async {
            let mut prompted = false;
            let mut finished = 0;
            while let Some(ev) = engine.next_event().await {
                match ev.kind {
                    EventKind::Library(event::library::Event::MissingTracks { .. }) => {
                        prompted = true;
                    }
                    EventKind::Library(event::library::Event::ScanFinished { .. }) => {
                        finished += 1;
                        if finished == 1 {
                            assert!(engine.send(Command::Library(library::Command::Rescan)));
                        } else {
                            return prompted;
                        }
                    }
                    _ => {}
                }
            }
            panic!("event stream ended before the second scan finished");
        })
        .await
        .expect("timed out waiting for the scans")
    });
    assert!(!prompted, "nothing is left to confirm after a Safe prune");
    assert_eq!(library_track_paths(), v.ids(&[&v.song]));
    shutdown(&engine);
}

/// Finding 3: a feed-expected engine scanning at start-up before any feed push (no
/// snapshot) must not let an empty configured folder prune its tracks.
#[test]
fn startup_scan_without_feed_snapshot_keeps_empty_folder_tracks() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("no-snapshot");
    let external = dir.path().join("external");
    std::fs::create_dir_all(&external).unwrap();
    let song = external.join("a.flac");
    std::fs::write(&song, minimal_flac_bytes()).unwrap();
    CoverPaths::set_app_dir(dir.path().to_path_buf());
    Scanner::scan(std::slice::from_ref(&external), scan_options(), None, None).unwrap();
    let song_id = song.to_string_lossy().into_owned();
    assert_eq!(library_track_paths(), vec![song_id.clone()]);

    // No media permission: the folder lists but shows no audio files.
    std::fs::remove_file(&song).unwrap();
    let mut settings = plain_settings();
    settings.scan_on_startup = true;
    settings.library_folders = vec![external.to_string_lossy().into_owned()];
    let engine = start_feed_engine(&dir, settings);

    assert_eq!(
        library_track_paths(),
        vec![song_id],
        "an empty configured folder must not prune before the first feed push"
    );
    shutdown(&engine);
}

/// Finding 1 (exception): a volume root the user configured as a library folder is walked
/// by regular scans, so the confirmation walks it too — same import set, no surprise.
#[test]
fn prune_missing_still_walks_a_configured_volume_root() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("configured-volume");
    let v = TwoVolumes::seed(&dir);
    let mut settings = plain_settings();
    settings.library_folders = vec![v.internal.to_string_lossy().into_owned()];
    let engine = start_feed_engine(&dir, settings);

    std::fs::remove_dir_all(&v.card).unwrap();
    let mut feed = v.feed(false);
    feed.add_volume_root(v.card.to_string_lossy().into_owned(), RootStatus::Complete);
    push_feed(&engine, feed);
    assert!(
        engine.send(Command::Library(library::Command::PruneMissing {
            roots: vec![v.internal.clone(), v.card.clone()],
        }))
    );
    wait_scan_finished(&engine);

    assert_eq!(
        library_track_paths(),
        v.ids(&[&v.song, &v.ringtone]),
        "a configured volume root is walked like in a regular scan"
    );
    shutdown(&engine);
}
