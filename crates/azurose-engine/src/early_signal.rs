//! The early shutdown-signal latch.
//!
//! The coordinator installs Tokio's asynchronous SIGTERM/SIGINT streams only when the actor loop
//! starts, which is after the library, collections and session load. A signal that arrives before
//! that — including the first seconds of the Flutter process, before `engine_init` is called at
//! all — would hit the default disposition and kill the process without saving the session.
//!
//! [`install_early_shutdown_latch`] installs a tiny synchronous handler that only records the
//! signal. Hosts call it as their first Rust statement: the Linux runner reaches
//! `azurose_preinit` before GTK starts. [`take_early_shutdown_signal`] consumes and **disarms**
//! the latch; the coordinator checks it before its normal startup work, so a latched SIGTERM still
//! produces an orderly shutdown (session saved, `Engine::ShutdownComplete`) instead of a hard
//! exit.
//!
//! Once the engine has installed its Tokio streams it owns signal handling; the early handler
//! stays installed on some platforms (signal-hook chains to it) but is disarmed, so it can never
//! swallow a signal the coordinator needs. A second signal goes through the normal
//! `run_signal_shutdown` path, which force-exits with 143/130.
//!
//! Install it **before** the engine starts: it only ever installs once.
#[cfg(unix)]
use std::sync::Once;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

/// The first signal number, or 0 when nothing was latched.
static LATCHED: AtomicI32 = AtomicI32::new(0);
/// Whether the latch still owns SIGTERM/SIGINT. Cleared when the engine takes over.
static ACTIVE: AtomicBool = AtomicBool::new(false);
#[cfg(unix)]
static INSTALLED: Once = Once::new();

/// Records the first shutdown signal. Async-signal-safe: two atomic operations. A second signal
/// before the engine takes over restores the default action and re-raises, so a wedged pre-engine
/// start can still be killed.
#[cfg(unix)]
extern "C" fn on_signal(signal: libc::c_int) {
    if !ACTIVE.load(Ordering::SeqCst) {
        return;
    }
    if LATCHED.swap(signal, Ordering::SeqCst) == 0 {
        return;
    }
    // SAFETY: `signal` and `raise` are async-signal-safe; both are only reached on the second
    // signal, before the engine's Tokio handlers exist.
    unsafe {
        libc::signal(signal, libc::SIG_DFL);
        libc::raise(signal);
    }
}

/// Installs the process-wide SIGTERM/SIGINT latch. Idempotent, and a no-op off Unix.
///
/// Call it before the engine (and before any other signal handler) so an early signal is not
/// lost. The engine's own Tokio handler takes over once the actor loop exists.
#[cfg(unix)]
pub fn install_early_shutdown_latch() {
    INSTALLED.call_once(|| {
        // SAFETY: `on_signal` only performs atomic operations, so it is async-signal-safe. The
        // cast goes through a raw pointer because the C handler type is a plain integer.
        let handler = on_signal as *const () as libc::sighandler_t;
        unsafe {
            libc::signal(libc::SIGTERM, handler);
            libc::signal(libc::SIGINT, handler);
        }
        ACTIVE.store(true, Ordering::SeqCst);
    });
}

/// Installs the process-wide SIGTERM/SIGINT latch. Idempotent, and a no-op off Unix.
#[cfg(not(unix))]
pub fn install_early_shutdown_latch() {}

/// The signal the early latch recorded, without consuming it.
pub fn early_shutdown_signal() -> Option<i32> {
    match LATCHED.load(Ordering::SeqCst) {
        0 => None,
        signal => Some(signal),
    }
}

/// Consumes the early latch and disarms it: from this point the engine's Tokio handlers own
/// shutdown signals. The engine calls this when it creates its own signal streams.
pub fn take_early_shutdown_signal() -> Option<i32> {
    ACTIVE.store(false, Ordering::SeqCst);
    match LATCHED.swap(0, Ordering::SeqCst) {
        0 => None,
        signal => Some(signal),
    }
}
