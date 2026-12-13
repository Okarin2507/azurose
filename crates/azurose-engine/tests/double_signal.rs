//! WP5.16a review fix: a second SIGTERM during an early shutdown force-exits through the one
//! signal-shutdown path (143). This lives in its own binary so the child process can be re-run
//! without disturbing other engine tests.
#![cfg(unix)]

#[path = "support/mock.rs"]
mod mock;

use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use azurose_core::backend::SilentBackend;
use azurose_core::platform::{MediaSession, PlatformServices, PlatformStartup, TrayToggles};
use azurose_core::{AppSettings, CoverPaths};
use azurose_engine::{EngineOptions, engine_start_in_dir_with, install_early_shutdown_latch};
use mock::MockBackend;

const DOUBLE_ENV: &str = "AZUROSE_WP516A_DOUBLE_SIGNAL_CHILD";
const STARTUP_ENV: &str = "AZUROSE_WP516A_STARTUP_SIGNAL_CHILD";

#[test]
fn early_double_signal_child() {
    if std::env::var_os(DOUBLE_ENV).is_none() {
        return;
    }
    let dir = std::env::temp_dir().join(format!(
        "azurose-wp516a-double-signal-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create child app dir");
    CoverPaths::set_app_dir(dir.clone());
    AppSettings {
        enable_tray: false,
        enable_discord_rpc: false,
        watch_folders: false,
        scan_on_startup: false,
        ..AppSettings::default()
    }
    .save();

    // The first signal lands before Engine::start installs Tokio's handlers: the early latch
    // makes it a clean shutdown, and the engine disarms that latch as it takes over.
    install_early_shutdown_latch();
    // SAFETY: the latch handler only uses atomics; `raise` is async-signal-safe.
    assert_eq!(unsafe { libc::raise(libc::SIGTERM) }, 0);

    let (backend, handle) = MockBackend::new();
    let (entered, release) = handle.block_shutdown();
    let _engine = engine_start_in_dir_with(dir, EngineOptions::new(Box::new(backend)));
    entered
        .recv_timeout(Duration::from_secs(10))
        .expect("the early shutdown reached the backend");

    // The shutdown is now blocked in the backend. A second signal must take the documented
    // force-exit path (143), not be swallowed by the disarmed early latch.
    assert_eq!(unsafe { libc::raise(libc::SIGTERM) }, 0);
    std::thread::sleep(Duration::from_secs(5));
    drop(release);
    std::process::exit(99);
}

#[test]
fn a_second_signal_during_an_early_shutdown_exits_143() {
    if std::env::var_os(DOUBLE_ENV).is_some() || std::env::var_os(STARTUP_ENV).is_some() {
        return;
    }
    let child = Command::new(std::env::current_exe().expect("test binary path"))
        .args(["--exact", "early_double_signal_child", "--nocapture"])
        .env(DOUBLE_ENV, "1")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("run the child");
    let child_pid = child.id();
    let output = child.wait_with_output().expect("wait for the child");
    // The child force-exits from the signal handler, so it cannot clean up itself.
    let _ = std::fs::remove_dir_all(
        std::env::temp_dir().join(format!("azurose-wp516a-double-signal-{child_pid}")),
    );
    assert_eq!(
        output.status.code(),
        Some(143),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A platform whose `start` blocks, so a signal can land during engine startup.
struct BlockingStartPlatform {
    entered: std::sync::mpsc::Sender<()>,
    release: Arc<Mutex<std::sync::mpsc::Receiver<()>>>,
}

impl PlatformServices for BlockingStartPlatform {
    fn start(&mut self, _startup: PlatformStartup) {
        let _ = self.entered.send(());
        let _ = self
            .release
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .recv();
    }

    fn publish_media_session(&self, _session: MediaSession) {}
    fn publish_position(&self, _position_us: i64) {}
    fn publish_seek(&self, _position_us: i64) {}
    fn publish_tray_title(&self, _title: String) {}
    fn publish_tray_toggles(&self, _toggles: TrayToggles) {}
    fn set_tray_enabled(&self, _enabled: bool) {}
    fn shutdown(&mut self) {}
}

#[test]
fn startup_second_signal_child() {
    if std::env::var_os(STARTUP_ENV).is_none() {
        return;
    }
    let dir = std::env::temp_dir().join(format!(
        "azurose-wp516a-startup-signal-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create child app dir");
    CoverPaths::set_app_dir(dir.clone());
    AppSettings {
        enable_tray: false,
        enable_discord_rpc: false,
        watch_folders: false,
        scan_on_startup: false,
        ..AppSettings::default()
    }
    .save();

    // First signal before Tokio exists; the second lands while the platform blocks in startup.
    install_early_shutdown_latch();
    assert_eq!(unsafe { libc::raise(libc::SIGTERM) }, 0);
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let platform = BlockingStartPlatform {
        entered: entered_tx,
        release: Arc::new(Mutex::new(release_rx)),
    };
    let _engine = engine_start_in_dir_with(
        dir,
        EngineOptions::new(Box::new(SilentBackend::new())).with_platform(Box::new(platform)),
    );
    entered_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("the platform start was entered");
    // Genuine second signal during startup: it must force-exit, not be drained as a duplicate
    // of the pre-stream signal.
    assert_eq!(unsafe { libc::raise(libc::SIGTERM) }, 0);
    let _ = release_tx.send(());
    std::thread::sleep(Duration::from_secs(5));
    std::process::exit(99);
}

#[test]
fn a_second_signal_during_startup_exits_143() {
    if std::env::var_os(DOUBLE_ENV).is_some() || std::env::var_os(STARTUP_ENV).is_some() {
        return;
    }
    let child = Command::new(std::env::current_exe().expect("test binary path"))
        .args(["--exact", "startup_second_signal_child", "--nocapture"])
        .env(STARTUP_ENV, "1")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("run the startup child");
    let child_pid = child.id();
    let output = child
        .wait_with_output()
        .expect("wait for the startup child");
    let _ = std::fs::remove_dir_all(
        std::env::temp_dir().join(format!("azurose-wp516a-startup-signal-{child_pid}")),
    );
    assert_eq!(
        output.status.code(),
        Some(143),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
