//! Engine-level tests: clean shutdown without libmpv, and the single-sequencer `seq` guarantee.
//!
//! Both tests start a real engine. The app dir is process-global in `azurose-core`
//! (`CoverPaths::set_app_dir`), so they serialise on a mutex and only ever point it at a scratch
//! tempdir — never `~/.azurose`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use azurose_core::AppSettings;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::audio;
use azurose_engine::protocol::command::settings;
use azurose_engine::protocol::command::transport;
use azurose_engine::protocol::event::EventKind;
use azurose_engine::protocol::types::PlaybackTickMode;
#[path = "support/mock.rs"]
mod mock;
use mock::MockBackend;
use azurose_engine::{Engine, engine_start_in_dir};

static APP_DIR_LOCK: Mutex<()> = Mutex::new(());
static SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "azurose-engine-test-{label}-{}-{n}",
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

/// Starts an engine in `dir` with tray/Discord off, so no desktop session is required.
fn start_engine(dir: &TempDir) -> std::sync::Arc<Engine> {
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    let settings = AppSettings {
        enable_tray: false,
        enable_discord_rpc: false,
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

#[test]
fn engine_shuts_down_cleanly_without_libmpv() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("shutdown");
    let engine = start_engine(&dir);

    // No libmpv is required: startup logs the failure as a Notice and keeps running.
    assert!(engine.send(Command::Engine(
        azurose_engine::protocol::command::engine::Command::Shutdown
    )));

    let saw_shutdown = block_on(async {
        tokio::time::timeout(Duration::from_secs(15), async {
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
    assert!(saw_shutdown, "ShutdownComplete was not received");
}

#[test]
fn event_seq_is_strictly_increasing_across_handlers() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("seq");
    let engine = start_engine(&dir);

    // One command per handler domain, then shutdown.
    assert!(
        engine.send(Command::Transport(transport::Command::SetTickMode(
            PlaybackTickMode::Unfocused
        )))
    );
    assert!(engine.send(Command::Audio(audio::Command::SetVolume(0.73))));
    assert!(engine.send(Command::Audio(audio::Command::SetCrossfadeSeconds(2))));
    assert!(engine.send(Command::Transport(transport::Command::SeekSeconds(5.0))));
    assert!(
        engine.send(Command::Settings(settings::Command::Update(Box::new(
            AppSettings {
                enable_tray: false,
                enable_discord_rpc: false,
                ..AppSettings::default()
            }
        ))))
    );
    assert!(engine.send(Command::Engine(
        azurose_engine::protocol::command::engine::Command::Shutdown
    )));

    let events = block_on(async {
        tokio::time::timeout(Duration::from_secs(15), async {
            let mut events = Vec::new();
            while let Some(event) = engine.next_event().await {
                let last = matches!(
                    event.kind,
                    EventKind::Engine(
                        azurose_engine::protocol::event::engine::Event::ShutdownComplete
                    )
                );
                events.push(event);
                if last {
                    break;
                }
            }
            events
        })
        .await
        .expect("event stream did not finish")
    });

    assert!(!events.is_empty(), "no events were emitted");
    for pair in events.windows(2) {
        assert!(
            pair[0].seq < pair[1].seq,
            "seq {} followed by {}",
            pair[0].seq,
            pair[1].seq
        );
    }
    assert_eq!(events.first().map(|e| e.seq), Some(1));
    assert!(events.last().unwrap().seq >= events.len() as u64);

    let mut audio_events = 0;
    let mut settings_events = 0;
    let mut transport_events = 0;
    for event in &events {
        match event.kind {
            EventKind::Audio(_) => audio_events += 1,
            EventKind::Settings(_) => settings_events += 1,
            EventKind::Transport(_) => transport_events += 1,
            _ => {}
        }
    }
    assert!(audio_events > 0, "no audio handler event");
    assert!(settings_events > 0, "no settings handler event");
    assert!(transport_events > 0, "no transport handler event");
}
