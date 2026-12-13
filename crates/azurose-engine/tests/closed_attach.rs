//! WP5.16a round 4: `AttachError::Closed` always implies `Engine::is_closed()`.
//!
//! The coordinator marks the engine closed before the snapshot/query receivers (its parameters)
//! drop. An attach that fails during shutdown therefore observes `is_closed()` already true.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/mock.rs"]
mod mock;

use std::time::{Duration, Instant};

use azurose_engine::AttachError;
use harness::*;

#[test]
fn a_closed_attach_observes_is_closed() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("closed-attach");
    let (engine, handle) = start(&dir, base_settings());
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
        Err(AttachError::Lagged) => {
            // A burst can legitimately lag the hand-off; the close invariant is the same.
            assert!(
                closed,
                "a failed attach must observe the close once it is set"
            );
        }
        Ok(_) => panic!("the shutdown must not serve a fresh attach"),
    }
    // Give the actor's tail a moment, then the flag is still true.
    let deadline = Instant::now() + Duration::from_secs(5);
    while !engine.is_closed() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(engine.is_closed());
}
