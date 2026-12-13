//! Two hosts racing to initialise the bridge get one engine.
//!
//! This lives in its own integration binary so the process-wide `ENGINE`/`engine_init_with`
//! `OnceLock`s start empty: the unit-test binary initialises the global engine in its end-to-end
//! test, and Rust does not order tests within one binary.

use std::path::PathBuf;
use std::sync::{Arc, Barrier};
use std::time::{SystemTime, UNIX_EPOCH};

use azurose_bridge::api::engine::{self, BridgeBackend};

#[test]
fn two_threads_initialise_one_engine() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "azurose-bridge-concurrent-init-{}-{unique}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create app dir");

    let barrier = Arc::new(Barrier::new(3));
    let mut threads = Vec::new();
    for _ in 0..2 {
        let barrier = Arc::clone(&barrier);
        let dir = dir.clone();
        threads.push(std::thread::spawn(move || {
            barrier.wait();
            engine::init(Some(dir.to_string_lossy().into_owned()), true, Vec::new())
        }));
    }
    barrier.wait();
    let results: Vec<_> = threads
        .into_iter()
        .map(|thread| thread.join().expect("init thread"))
        .collect();

    let mut created = 0;
    let mut reused = 0;
    for result in &results {
        let info = result.as_ref().expect("init succeeds");
        assert_eq!(info.backend, BridgeBackend::Silent);
        assert_eq!(PathBuf::from(&info.app_dir), dir);
        if info.reused {
            reused += 1;
        } else {
            created += 1;
        }
    }
    assert_eq!(created, 1, "exactly one call created the engine");
    assert_eq!(reused, 1, "the racing call reused the winner's engine");

    assert!(engine::shutdown().is_ok());
}
