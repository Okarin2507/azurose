//! Handler integration tests that need a real coordinator: scan cancellation and the
//! single-sequencer guarantee for worker-originated events.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use azurose_core::AppSettings;
use azurose_engine::Engine;
#[path = "support/mock.rs"]
mod mock;
use mock::MockBackend;
use azurose_engine::engine_start_in_dir;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::library;
use azurose_engine::protocol::command::settings as settings_command;
use azurose_engine::protocol::event::EventKind;

static APP_DIR_LOCK: Mutex<()> = Mutex::new(());
static SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "azurose-engine-handlers-{label}-{}-{n}",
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

fn start_engine(dir: &TempDir) -> std::sync::Arc<Engine> {
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    let settings = AppSettings {
        enable_tray: false,
        enable_discord_rpc: false,
        watch_folders: false,
        scan_on_startup: false,
        ..AppSettings::default()
    };
    settings.save();
    let (backend, _handle) = MockBackend::new();
    engine_start_in_dir(dir.path().to_path_buf(), Box::new(backend))
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime")
        .block_on(future)
}

/// Drains events until the next `ScanFinished`; returns them plus its seq.
fn wait_scan_finished(engine: &Engine, timeout: Duration) -> (Vec<u64>, u64) {
    block_on(async {
        tokio::time::timeout(timeout, async {
            let mut seqs = Vec::new();
            while let Some(event) = engine.next_event().await {
                seqs.push(event.seq);
                if matches!(
                    event.kind,
                    EventKind::Library(
                        azurose_engine::protocol::event::library::Event::ScanFinished { .. }
                    )
                ) {
                    return (seqs.clone(), event.seq);
                }
            }
            panic!("event stream ended before ScanFinished");
        })
        .await
        .expect("timed out waiting for ScanFinished")
    })
}

fn shutdown(engine: &Engine) {
    assert!(engine.shutdown());
    let done = block_on(async {
        tokio::time::timeout(Duration::from_secs(20), async {
            while let Some(event) = engine.next_event().await {
                if matches!(
                    event.kind,
                    EventKind::Engine(
                        azurose_engine::protocol::event::engine::Event::ShutdownComplete
                    )
                ) {
                    return true;
                }
            }
            false
        })
        .await
        .unwrap_or(false)
    });
    assert!(done, "ShutdownComplete was not received");
}

#[test]
fn cancel_scan_stops_a_tempdir_scan_and_emits_scan_finished() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("cancel-scan");
    let engine = start_engine(&dir);

    // Startup always runs the cover-dedup pass and reports ScanFinished.
    let _ = wait_scan_finished(&engine, Duration::from_secs(15));

    let library = dir.path().join("library");
    std::fs::create_dir_all(&library).unwrap();
    let flac = minimal_flac_bytes();
    for i in 0..2500 {
        std::fs::write(library.join(format!("{i:05}.flac")), &flac).unwrap();
    }

    assert!(
        engine.send(Command::Library(library::Command::ScanFolders(vec![
            library.clone()
        ])))
    );
    assert!(engine.send(Command::Library(library::Command::CancelScan)));

    let cancelled = block_on(async {
        tokio::time::timeout(Duration::from_secs(30), async {
            while let Some(event) = engine.next_event().await {
                if let EventKind::Engine(azurose_engine::protocol::event::engine::Event::Notice {
                    text,
                    ..
                }) = event.kind
                    && text.starts_with("Scan cancelled")
                {
                    return true;
                }
            }
            false
        })
        .await
        .unwrap_or(false)
    });
    assert!(cancelled, "CancelScan did not produce a cancelled scan");

    shutdown(&engine);
}

/// A folder pick made while a scan is already running is persisted and its
/// scan queues behind the running one (WP5.13 review): the folders reach
/// the settings and their tracks are scanned once the first pass finishes.
#[test]
fn scan_folders_during_a_running_scan_persists_and_queues() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("scan-folders-queued");
    let engine = start_engine(&dir);
    let _ = wait_scan_finished(&engine, Duration::from_secs(15));

    let library_a = dir.path().join("library-a");
    std::fs::create_dir_all(&library_a).unwrap();
    let flac = minimal_flac_bytes();
    for i in 0..2500 {
        std::fs::write(library_a.join(format!("{i:05}.flac")), &flac).unwrap();
    }
    let library_b = dir.path().join("library-b");
    std::fs::create_dir_all(&library_b).unwrap();
    std::fs::write(library_b.join("only.flac"), &flac).unwrap();

    assert!(engine.send(Command::Library(library::Command::ScanFolders(vec![
        library_a.clone()
    ]))));
    // The first scan is running now (commands are handled in order), so this
    // pick must queue rather than be dropped.
    assert!(engine.send(Command::Library(library::Command::ScanFolders(vec![
        library_b.clone()
    ]))));

    // First pass finishes, then the queued full rescan (which includes B).
    let _ = wait_scan_finished(&engine, Duration::from_secs(30));
    let _ = wait_scan_finished(&engine, Duration::from_secs(30));

    let settings = block_on(async { engine.settings().await.expect("settings") });
    let folder_a = library_a.to_string_lossy().into_owned();
    let folder_b = library_b.to_string_lossy().into_owned();
    assert!(
        settings.library_folders.contains(&folder_a),
        "folder A was persisted: {:?}",
        settings.library_folders
    );
    assert!(
        settings.library_folders.contains(&folder_b),
        "the queued pick persisted folder B: {:?}",
        settings.library_folders
    );

    let snapshot = block_on(async { engine.snapshot().await.expect("snapshot") });
    assert!(
        snapshot.library.track_count > 2500,
        "folder B's track was scanned after the queue drained (got {})",
        snapshot.library.track_count
    );

    shutdown(&engine);
}

#[test]
fn worker_scan_event_arrives_with_a_higher_seq_than_events_before_it() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("worker-seq");
    let engine = start_engine(&dir);

    let (_startup_seqs, startup_seq) = wait_scan_finished(&engine, Duration::from_secs(15));

    let library = dir.path().join("library");
    std::fs::create_dir_all(&library).unwrap();
    let file = library.join("one.flac");
    std::fs::write(&file, minimal_flac_bytes()).unwrap();

    // An event emitted by the coordinator *before* the worker runs.
    assert!(engine.send(Command::Audio(
        azurose_engine::protocol::command::audio::Command::SetVolume(0.73)
    )));
    let pre_worker_seq = block_on(async {
        tokio::time::timeout(Duration::from_secs(10), async {
            while let Some(event) = engine.next_event().await {
                if matches!(event.kind, EventKind::Audio(_)) {
                    return event.seq;
                }
            }
            panic!("event stream ended");
        })
        .await
        .expect("no pre-worker audio event")
    });
    assert!(pre_worker_seq >= startup_seq);

    assert!(engine.send(Command::Library(library::Command::ScanFiles(vec![file]))));
    let (scan_seqs, scan_finished_seq) = wait_scan_finished(&engine, Duration::from_secs(20));
    assert!(
        scan_finished_seq > pre_worker_seq,
        "worker ScanFinished seq {scan_finished_seq} was not newer than {pre_worker_seq}"
    );
    let mut previous = pre_worker_seq;
    for seq in scan_seqs {
        assert!(seq > previous, "seq {seq} was not newer than {previous}");
        previous = seq;
    }

    shutdown(&engine);
}

/// A user-requested cancel must not immediately start the full rescans or prune queued behind it:
/// they stay queued and are picked up by a later drain (here: after an unrelated incremental scan).
#[test]
fn a_user_cancelled_scan_keeps_the_queued_full_rescan_for_later() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("cancel-keeps-rescan");
    let engine = start_engine(&dir);
    let _ = wait_scan_finished(&engine, Duration::from_secs(15));

    let library = dir.path().join("library");
    std::fs::create_dir_all(&library).unwrap();
    let flac = minimal_flac_bytes();
    for i in 0..2500 {
        std::fs::write(library.join(format!("{i:05}.flac")), &flac).unwrap();
    }

    assert!(engine.send(Command::Library(library::Command::ScanFolders(vec![
        library.clone()
    ]))));
    // Queue a full rescan while the scan runs, then cancel that scan.
    assert!(engine.send(Command::Library(library::Command::Rescan)));
    assert!(engine.send(Command::Library(library::Command::CancelScan)));

    let cancelled = block_on(async {
        tokio::time::timeout(Duration::from_secs(30), async {
            while let Some(event) = engine.next_event().await {
                if let EventKind::Engine(azurose_engine::protocol::event::engine::Event::Notice {
                    text,
                    ..
                }) = event.kind
                    && text.starts_with("Scan cancelled")
                {
                    return true;
                }
            }
            false
        })
        .await
        .unwrap_or(false)
    });
    assert!(cancelled, "CancelScan did not produce a cancelled scan");

    // The queued full rescan must not start on its own.
    let restarted = block_on(async {
        tokio::time::timeout(Duration::from_secs(2), async {
            while let Some(event) = engine.next_event().await {
                if let EventKind::Engine(azurose_engine::protocol::event::engine::Event::Notice {
                    text,
                    ..
                }) = event.kind
                    && text.starts_with("Scan started")
                {
                    return true;
                }
            }
            false
        })
        .await
        .unwrap_or(false)
    });
    assert!(
        !restarted,
        "the user-cancelled scan started its queued full rescan"
    );

    // It is kept, not dropped: an unrelated incremental scan's completion drains it.
    let extra = library.join("extra.flac");
    std::fs::write(&extra, &flac).unwrap();
    assert!(engine.send(Command::Library(library::Command::ScanFiles(vec![
        extra
    ]))));
    let drained = block_on(async {
        tokio::time::timeout(Duration::from_secs(60), async {
            let mut starts = 0;
            while let Some(event) = engine.next_event().await {
                if let EventKind::Engine(azurose_engine::protocol::event::engine::Event::Notice {
                    text,
                    ..
                }) = event.kind
                    && text.starts_with("Scan started")
                {
                    starts += 1;
                    if starts == 2 {
                        return true;
                    }
                }
            }
            false
        })
        .await
        .unwrap_or(false)
    });
    assert!(drained, "the queued full rescan was dropped");

    shutdown(&engine);
}

/// Waits for the next `Settings::Saved` and returns the settings it carried.
fn wait_saved_settings(engine: &Engine, timeout: Duration) -> AppSettings {
    block_on(async {
        tokio::time::timeout(timeout, async {
            while let Some(event) = engine.next_event().await {
                if let EventKind::Settings(
                    azurose_engine::protocol::event::settings::Event::Saved(settings),
                ) = event.kind
                {
                    return *settings;
                }
            }
            panic!("event stream ended before Settings::Saved");
        })
        .await
        .expect("timed out waiting for Settings::Saved")
    })
}

#[test]
fn a_settings_update_keeps_unknown_keys_and_peq_profiles() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("settings-extra");
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    // A file written by a newer build: an unknown top-level key and a custom PEQ profile that
    // this build does not edit. Both must survive a save from a host that does not carry them.
    let seeded = serde_json::json!({
        "Volume": 0.4,
        "FutureKey": {"nested": [1, 2, 3]},
        "FutureFlag": true,
        "PeqProfiles": [{
            "Name": "My room",
            "Preamp": -2.0,
            "AutoPreamp": false,
            "Bands": [{
                "Enabled": true,
                "FilterType": "PK",
                "Freq": 100.0,
                "Gain": 3.0,
                "Q": 1.0
            }]
        }]
    });
    std::fs::write(
        dir.path().join("native-settings.json"),
        serde_json::to_vec(&seeded).expect("seeded settings"),
    )
    .expect("write native-settings.json");
    let loaded = AppSettings::load();
    assert!(loaded.extra.contains_key("FutureKey"));
    assert_eq!(loaded.peq_profiles.len(), 1);

    let (backend, _handle) = MockBackend::new();
    let engine = engine_start_in_dir(dir.path().to_path_buf(), Box::new(backend));
    assert_eq!(
        block_on(engine.snapshot()).expect("snapshot").audio.volume,
        0.4
    );

    // The bridge sends a settings struct built from defaults: no `extra`, no PEQ profiles, and a
    // stale volume (engine-owned, so it must keep the live value).
    let next = AppSettings {
        sidebar_visible: false,
        volume: 0.9,
        ..AppSettings::default()
    };
    assert!(next.extra.is_empty());
    assert!(next.peq_profiles.is_empty());
    assert!(engine.send(Command::Settings(settings_command::Command::Update(
        Box::new(next)
    ))));

    let saved = wait_saved_settings(&engine, Duration::from_secs(10));
    assert!(!saved.sidebar_visible);
    assert_eq!(saved.volume, 0.4, "volume is engine-owned");
    assert_eq!(
        saved.peq_profiles.len(),
        1,
        "PEQ profiles are engine-owned"
    );
    assert_eq!(saved.peq_profiles[0].name, "My room");
    assert!(saved.extra.contains_key("FutureKey"));
    assert!(saved.extra.contains_key("FutureFlag"));

    // The save is asynchronous; shutdown flushes the persist worker before ShutdownComplete.
    shutdown(&engine);
    let persisted = AppSettings::load();
    assert!(!persisted.sidebar_visible);
    assert_eq!(persisted.volume, 0.4);
    assert_eq!(persisted.peq_profiles.len(), 1);
    assert_eq!(persisted.peq_profiles[0].name, "My room");
    assert_eq!(
        persisted.extra.get("FutureKey"),
        Some(&serde_json::json!({"nested": [1, 2, 3]}))
    );
    assert_eq!(persisted.extra.get("FutureFlag"), Some(&serde_json::json!(true)));
}
