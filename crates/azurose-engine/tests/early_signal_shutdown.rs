//! WP5.16a: an early SIGTERM still shuts the engine down in order, saves the session and serves
//! the closed attach contract.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use azurose_core::backend::SilentBackend;
use azurose_core::{AppSettings, CoverPaths, SessionState, SessionStore};
use azurose_engine::{engine_start_in_dir, install_early_shutdown_latch};

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "azurose-engine-early-signal-{label}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create early-signal test dir");
    dir
}

fn seed_library(dir: &Path) {
    let json = serde_json::json!({
        "Album": {
            "name": "Album",
            "artist": "Artist",
            "year": 2001,
            "addedAt": 1,
            "tracks": [
                {
                    "id": "a",
                    "title": "a",
                    "artist": "Artist",
                    "album": "Album",
                    "filePath": "/music/a.flac",
                    "duration": 180.0
                },
                {
                    "id": "b",
                    "title": "b",
                    "artist": "Artist",
                    "album": "Album",
                    "filePath": "/music/b.flac",
                    "duration": 181.0
                }
            ]
        }
    });
    std::fs::write(
        dir.join("library.json"),
        serde_json::to_vec(&json).expect("library json"),
    )
    .expect("write library.json");
}

#[test]
fn a_latched_sigterm_shuts_down_in_order_and_keeps_the_session() {
    let dir = temp_dir("shutdown");
    CoverPaths::set_app_dir(dir.clone());
    seed_library(&dir);
    AppSettings {
        enable_tray: false,
        enable_discord_rpc: false,
        watch_folders: false,
        scan_on_startup: false,
        ..AppSettings::default()
    }
    .save();
    let state = SessionState {
        current_id: Some("a".to_owned()),
        position: 42.0,
        source_cursor: Some(0),
        ..SessionState::default()
    };
    SessionStore::save_state(&state);
    SessionStore::save_queue(&["a".to_owned(), "b".to_owned()]);
    SessionStore::save_user_queue(&[]);

    // The signal lands before `engine_start_in_dir` installs Tokio's handlers.
    install_early_shutdown_latch();
    // SAFETY: see the test above.
    assert_eq!(unsafe { libc::raise(libc::SIGTERM) }, 0);
    let engine = engine_start_in_dir(dir.clone(), Box::new(SilentBackend::new()));
    let deadline = Instant::now() + Duration::from_secs(15);
    while !engine.is_closed() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        engine.is_closed(),
        "the latched SIGTERM must shut the engine down instead of killing the process"
    );
    // A host that attaches after the early shutdown gets the engine's Closed contract; the bridge
    // turns that into its terminal `engineStopped` item instead of an error.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime");
    assert!(matches!(
        runtime.block_on(engine.attach()),
        Err(azurose_engine::AttachError::Closed)
    ));
    let (saved, queue) = SessionStore::load().expect("the session survived the early shutdown");
    assert_eq!(queue, ["a", "b"]);
    assert_eq!(saved.current_id.as_deref(), Some("a"));
    assert!(
        (saved.position - 42.0).abs() < 0.01,
        "the restored position is saved back, got {}",
        saved.position
    );
    let _ = std::fs::remove_dir_all(&dir);
}
