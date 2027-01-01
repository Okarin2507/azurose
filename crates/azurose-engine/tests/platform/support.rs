//! Shared harness for the `PlatformServices` integration tests: a temp app dir, a recording
//! `MockPlatform`, and event helpers.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use azurose_core::AppSettings;
use azurose_core::platform::{
    MediaSession, PlatformEvent, PlatformEventSender, PlatformServices, PlatformStartup,
    TrayToggles,
};
use azurose_core::{PlayableTrack, Track};
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::transport as transport_command;
use azurose_engine::protocol::event::EventKind;
use azurose_engine::protocol::types::{SourceDescriptor, SourceKind};
use azurose_engine::backend::SilentBackend;
use azurose_engine::backend::PlaybackBackend;
use crate::mock::{MockBackend, MockHandle};
use azurose_engine::{Engine, EngineOptions, engine_start_in_dir_with};

static APP_DIR_LOCK: Mutex<()> = Mutex::new(());
static SEQ: AtomicU64 = AtomicU64::new(0);

pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(label: &str) -> Self {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "azurose-engine-platform-{label}-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create platform test temp dir");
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

pub fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime")
        .block_on(future)
}

#[derive(Default)]
pub struct MockState {
    pub started: Mutex<Option<PlatformEventSender>>,
    pub tray_at_start: Mutex<Option<bool>>,
    pub sessions: Mutex<Vec<MediaSession>>,
    pub positions: Mutex<Vec<i64>>,
    pub seeks: Mutex<Vec<i64>>,
    pub tray_titles: Mutex<Vec<String>>,
    pub tray_toggles: Mutex<Vec<TrayToggles>>,
    pub tray_enabled: Mutex<Vec<bool>>,
    pub shutdowns: AtomicUsize,
    /// Sent during `start`, before the engine's loop drains anything: a platform's first event.
    pub inject_at_start: Mutex<Option<PlatformEvent>>,
    /// Simulates slow platform teardown so a test can prove `ShutdownComplete` waits for it.
    pub shutdown_delay: Mutex<Option<Duration>>,
}

impl MockState {
    pub fn sender(&self) -> PlatformEventSender {
        self.started
            .lock()
            .expect("mock lock")
            .clone()
            .expect("platform.start was not called")
    }

    pub fn inject(&self, event: PlatformEvent) {
        self.sender().send(event);
    }

    /// Queues an event to send from inside `PlatformServices::start`.
    pub fn inject_at_start(&self, event: PlatformEvent) {
        *self.inject_at_start.lock().expect("mock lock") = Some(event);
    }

    pub fn delay_shutdown(&self, delay: Duration) {
        *self.shutdown_delay.lock().expect("mock lock") = Some(delay);
    }

    pub fn session_with_track(&self, track_id: &str) -> Option<MediaSession> {
        self.sessions
            .lock()
            .expect("mock lock")
            .iter()
            .find(|s| s.track_id.as_deref() == Some(track_id))
            .cloned()
    }

    pub fn last_tray_toggles(&self) -> Option<TrayToggles> {
        self.tray_toggles.lock().expect("mock lock").last().copied()
    }
}

/// Records every publish call and stores the engine's event sender for injection.
pub struct MockPlatform(pub Arc<MockState>);

impl Default for MockPlatform {
    fn default() -> Self {
        Self(Arc::new(MockState::default()))
    }
}

impl PlatformServices for MockPlatform {
    fn start(&mut self, startup: PlatformStartup) {
        let sender = startup.events;
        *self.0.started.lock().expect("mock lock") = Some(sender.clone());
        *self.0.tray_at_start.lock().expect("mock lock") = Some(startup.enable_tray);
        if let Some(event) = self.0.inject_at_start.lock().expect("mock lock").take() {
            sender.send(event);
        }
    }

    fn publish_media_session(&self, session: MediaSession) {
        self.0.sessions.lock().expect("mock lock").push(session);
    }

    fn publish_position(&self, position_us: i64) {
        self.0
            .positions
            .lock()
            .expect("mock lock")
            .push(position_us);
    }

    fn publish_seek(&self, position_us: i64) {
        self.0.seeks.lock().expect("mock lock").push(position_us);
    }

    fn publish_tray_title(&self, title: String) {
        self.0.tray_titles.lock().expect("mock lock").push(title);
    }

    fn publish_tray_toggles(&self, toggles: TrayToggles) {
        self.0.tray_toggles.lock().expect("mock lock").push(toggles);
    }

    fn set_tray_enabled(&self, enabled: bool) {
        self.0.tray_enabled.lock().expect("mock lock").push(enabled);
    }

    fn shutdown(&mut self) {
        if let Some(delay) = *self.0.shutdown_delay.lock().expect("mock lock") {
            std::thread::sleep(delay);
        }
        self.0.shutdowns.fetch_add(1, Ordering::Relaxed);
    }
}

pub fn lock_app_dir() -> MutexGuard<'static, ()> {
    APP_DIR_LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

pub fn test_settings() -> AppSettings {
    AppSettings {
        enable_tray: false,
        enable_discord_rpc: false,
        watch_folders: false,
        scan_on_startup: false,
        // Tests run on `SilentBackend`/`MockBackend`; a neutral saved output keeps startup
        // deterministic in CI.
        audio_device: "null".to_owned(),
        ..AppSettings::default()
    }
}

/// Starts an engine on the given platform and the no-op audio backend.
pub fn start_engine(dir: &TempDir, platform: &MockPlatform) -> Arc<Engine> {
    start_engine_with_backend(dir, platform, Box::new(SilentBackend::new()))
}

/// Starts an engine on a recording [`MockBackend`] and returns its test handle, so a test can
/// push backend events (for example a playhead position) the way a real backend would.
pub fn start_engine_with_mock(dir: &TempDir, platform: &MockPlatform) -> (Arc<Engine>, MockHandle) {
    let (backend, handle) = MockBackend::new();
    (
        start_engine_with_backend(dir, platform, Box::new(backend)),
        handle,
    )
}

fn start_engine_with_backend(
    dir: &TempDir,
    platform: &MockPlatform,
    backend: Box<dyn PlaybackBackend>,
) -> Arc<Engine> {
    let settings = test_settings();
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    settings.save();
    let engine = engine_start_in_dir_with(
        dir.path().to_path_buf(),
        EngineOptions::new(backend)
            .with_settings(settings)
            .with_platform(Box::new(MockPlatform(Arc::clone(&platform.0)))),
    );
    wait_until(Duration::from_secs(15), "platform.start", || {
        platform.0.started.lock().expect("mock lock").is_some()
    });
    engine
}

pub fn shutdown(engine: &Engine) {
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

pub fn wait_until(timeout: Duration, what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("timed out waiting for {what}");
}

pub fn wait_event(
    engine: &Engine,
    timeout: Duration,
    what: &str,
    mut matches: impl FnMut(&EventKind) -> bool,
) -> EventKind {
    block_on(async {
        tokio::time::timeout(timeout, async {
            while let Some(event) = engine.next_event().await {
                if matches(&event.kind) {
                    return event.kind;
                }
            }
            panic!("event stream ended before {what}");
        })
        .await
        .unwrap_or_else(|_| panic!("timed out waiting for {what}"))
    })
}

/// A valid 8-bit mono WAV long enough that playback does not end during a test.
fn write_wav(path: &Path) {
    let sample_rate = 8_000u32;
    let samples = sample_rate * 30;
    let mut bytes = Vec::with_capacity(44 + samples as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + samples).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&8u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&samples.to_le_bytes());
    bytes.resize(44 + samples as usize, 128u8);
    std::fs::write(path, bytes).expect("write test wav");
}

fn local_track(path: &Path, title: &str, artist: &str, album: &str) -> PlayableTrack {
    let id = path.to_string_lossy().into_owned();
    PlayableTrack::Local(Track {
        id: id.clone(),
        title: title.to_owned(),
        artist: artist.to_owned(),
        album: album.to_owned(),
        duration: 30.0,
        file_path: id,
        track_number: 1,
        disc_number: 1,
        codec: "WAV".to_owned(),
        sample_rate: 8_000,
        bits_per_sample: 8,
        channels: 1,
        bitrate_kbps: 0,
        ..Track::default()
    })
}

pub fn play_tracks(engine: &Engine, dir: &TempDir, count: usize) -> Vec<PlayableTrack> {
    let tracks: Vec<PlayableTrack> = (1..=count)
        .map(|i| {
            let path = dir.path().join(format!("track{i}.wav"));
            write_wav(&path);
            local_track(
                &path,
                &format!("Song {i}"),
                &format!("Artist {i}"),
                &format!("Album {i}"),
            )
        })
        .collect();
    assert!(
        engine.send(Command::Transport(transport_command::Command::PlaySource {
            source: SourceDescriptor {
                kind: SourceKind::Album,
                title: Some("Test Album".to_owned()),
                key: Some("test-album".to_owned()),
            },
            tracks: tracks.clone(),
            start: None,
            shuffle: None,
        }))
    );
    tracks
}

pub fn track_id(track: &PlayableTrack) -> &str {
    track.runtime_key()
}
