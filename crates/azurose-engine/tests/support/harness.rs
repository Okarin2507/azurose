//! Shared harness for the engine/backend integration tests: a temp app dir, a started engine
//! on a `MockBackend`, and small event/call waiters.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use azurose_core::{AppSettings, PlayableTrack, Track};
use azurose_engine::Engine;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::transport;
use azurose_engine::protocol::event::EventKind;
use azurose_engine::protocol::types::SourceDescriptor;

use crate::mock::{Call, MockBackend, MockHandle};

static APP_DIR_LOCK: Mutex<()> = Mutex::new(());
static SEQ: AtomicU64 = AtomicU64::new(0);

pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(label: &str) -> Self {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "azurose-engine-backend-{label}-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create backend test temp dir");
        let path = azurose_core::paths::canonicalize_clean(&path).unwrap_or(path);
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn lock_app_dir() -> MutexGuard<'static, ()> {
    APP_DIR_LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

pub fn track(id: &str, album: &str, duration: f64) -> PlayableTrack {
    PlayableTrack::Local(Track {
        id: id.to_owned(),
        title: id.to_owned(),
        artist: "Artist".to_owned(),
        album: album.to_owned(),
        duration,
        file_path: format!("/music/{id}.flac"),
        track_number: 1,
        disc_number: 1,
        codec: "FLAC".to_owned(),
        sample_rate: 44_100,
        bits_per_sample: 24,
        channels: 2,
        bitrate_kbps: 0,
        cover_thumb_path: None,
        cover_full_path: None,
        ..Track::default()
    })
}

/// Starts an engine with the mock backend and returns its handle.
pub fn start(dir: &TempDir, settings: AppSettings) -> (std::sync::Arc<Engine>, MockHandle) {
    start_with_undo_window(dir, settings, Duration::from_secs(8))
}

/// Starts an engine with a shortened undo window (expiry tests without an eight-second wait).
pub fn start_with_undo_window(
    dir: &TempDir,
    settings: AppSettings,
    window: Duration,
) -> (std::sync::Arc<Engine>, MockHandle) {
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    settings.save();
    let (backend, handle) = MockBackend::new();
    let engine = azurose_engine::engine_start_in_dir_with(
        dir.path().to_path_buf(),
        azurose_engine::EngineOptions::new(Box::new(backend)).with_undo_window(window),
    );
    (engine, handle)
}

pub fn base_settings() -> AppSettings {
    AppSettings {
        enable_tray: false,
        enable_discord_rpc: false,
        watch_folders: false,
        scan_on_startup: false,
        ..AppSettings::default()
    }
}

pub fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime")
        .block_on(future)
}

pub fn wait_for_call(
    handle: &MockHandle,
    pred: impl Fn(&Call) -> bool,
    timeout: Duration,
) -> Option<Call> {
    let deadline = std::time::Instant::now() + timeout;
    while std::time::Instant::now() < deadline {
        if let Some(call) = handle.calls().into_iter().find(|c| pred(c)) {
            return Some(call);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    None
}

pub fn wait_for_event(
    engine: &Engine,
    pred: impl Fn(&EventKind) -> bool,
    timeout: Duration,
) -> Option<EventKind> {
    block_on(async {
        tokio::time::timeout(timeout, async {
            while let Some(event) = engine.next_event().await {
                if pred(&event.kind) {
                    return Some(event.kind);
                }
            }
            None
        })
        .await
        .ok()
        .flatten()
    })
}

pub fn play(engine: &Engine, tracks: Vec<PlayableTrack>) {
    assert!(
        engine.send(Command::Transport(transport::Command::PlaySource {
            source: SourceDescriptor::default(),
            tracks,
            start: Some(0),
            shuffle: Some(false),
        }))
    );
}

pub fn shutdown(engine: &Engine) {
    assert!(engine.shutdown());
    let _ = wait_for_event(
        engine,
        |kind| {
            matches!(
                kind,
                EventKind::Engine(azurose_engine::protocol::event::engine::Event::ShutdownComplete)
            )
        },
        Duration::from_secs(15),
    );
}
