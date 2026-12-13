//! WP5.16a round 4: `AttachError::Closed` always implies `Engine::is_closed()`.
//!
//! The coordinator marks the engine closed before the snapshot/query receivers (its parameters)
//! drop. An attach that fails during shutdown therefore observes `is_closed()` already true.
//!
//! The platform's `Drop` sleeps, widening the window between the receivers dropping and the
//! actor's own teardown finishing: marking the engine closed after that teardown fails here.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/mock.rs"]
mod mock;

use std::time::{Duration, Instant};

use azurose_core::platform::{MediaSession, PlatformServices, PlatformStartup, TrayToggles};
use azurose_engine::{AttachError, EngineOptions, engine_start_in_dir_with};
use harness::*;

/// Platform services whose teardown is slow, like a tray or MPRIS service joining its thread.
struct SlowDropPlatform;

impl PlatformServices for SlowDropPlatform {
    fn start(&mut self, _startup: PlatformStartup) {}
    fn publish_media_session(&self, _session: MediaSession) {}
    fn publish_position(&self, _position_us: i64) {}
    fn publish_seek(&self, _position_us: i64) {}
    fn publish_tray_title(&self, _title: String) {}
    fn publish_tray_toggles(&self, _toggles: TrayToggles) {}
    fn set_tray_enabled(&self, _enabled: bool) {}
    fn shutdown(&mut self) {}
}

impl Drop for SlowDropPlatform {
    fn drop(&mut self) {
        std::thread::sleep(Duration::from_millis(500));
    }
}

#[test]
fn a_closed_attach_observes_is_closed() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("closed-attach");
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    base_settings().save();
    let (backend, handle) = mock::MockBackend::new();
    let engine = engine_start_in_dir_with(
        dir.path().to_path_buf(),
        EngineOptions::new(Box::new(backend)).with_platform(Box::new(SlowDropPlatform)),
    );
    let (entered, release) = handle.block_shutdown();
    assert!(engine.shutdown());
    entered
        .recv_timeout(Duration::from_secs(10))
        .expect("the shutdown reached the backend");

    // The coordinator is inside shutdown and no longer answers snapshot requests. The attach is
    // queued until the snapshot receiver drops when the actor returns.
    let task_engine = std::sync::Arc::clone(&engine);
    let attach = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("attach runtime");
        let result = runtime.block_on(task_engine.attach());
        // Read the flag at the exact moment the attach resolved: Closed must already imply it.
        let closed = task_engine.is_closed();
        (result, closed)
    });
    std::thread::sleep(Duration::from_millis(100));
    let _ = release.send(());
    let (result, closed) = attach.join().expect("attach thread");
    match result {
        Err(AttachError::Closed) => {
            assert!(closed, "AttachError::Closed must imply is_closed()");
        }
        other => panic!("the shutdown must fail the attach with Closed, got {other:?}"),
    }
    // Give the actor's tail a moment, then the flag is still true.
    let deadline = Instant::now() + Duration::from_secs(5);
    while !engine.is_closed() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(engine.is_closed());
}
