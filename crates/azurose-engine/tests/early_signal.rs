//! The early SIGTERM latch (WP5.16a): the handler records and consumes the first signal, then the
//! engine takes ownership and disarms it.
//!
//! The engine-shutdown half lives in its own binary (`early_signal_shutdown.rs`): the latch is
//! process-global and `Once`-installed, so one engine test would leave it disarmed for any test
//! that follows in the same process.
#![cfg(unix)]

use std::sync::Mutex;

use azurose_engine::{
    early_shutdown_signal, install_early_shutdown_latch, take_early_shutdown_signal,
};

static LOCK: Mutex<()> = Mutex::new(());

#[test]
fn the_latch_records_and_consumes_the_first_signal() {
    let _guard = LOCK.lock().unwrap_or_else(|p| p.into_inner());
    install_early_shutdown_latch();
    // SAFETY: the latch handler only sets an atomic, and `raise` is async-signal-safe.
    assert_eq!(unsafe { libc::raise(libc::SIGTERM) }, 0);
    assert_eq!(early_shutdown_signal(), Some(libc::SIGTERM));
    assert_eq!(take_early_shutdown_signal(), Some(libc::SIGTERM));
    assert_eq!(early_shutdown_signal(), None, "taking the latch clears it");
    // Disarmed: a later signal is not recorded (the engine's Tokio handler owns it now).
    assert_eq!(unsafe { libc::raise(libc::SIGTERM) }, 0);
    assert_eq!(early_shutdown_signal(), None);
}
