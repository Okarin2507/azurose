//! Worker lifecycle: the panic guard and the Direct bridge receiver retention.

use std::sync::atomic::Ordering;

use azurose_core::backend::{BackendEvent, OutputError};

use super::direct;
use super::worker::BackendWorker;

impl Drop for BackendWorker {
    fn drop(&mut self) {
        // A panic in the loop skips the normal `running = false` tail. Report the exit from
        // the unwind instead, so the engine restarts or reports it rather than waiting forever.
        if std::thread::panicking() {
            tracing::error!("The audio backend worker panicked; reporting the stream as exited");
            self.running.store(false, Ordering::Release);
            self.video_supported.store(false, Ordering::Release);
            let events = self.events.take();
            if let Some(sink) = events {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    sink(BackendEvent::Exited);
                }));
            }
        }
    }
}

/// Keeps the bridge's event receiver across a Direct switch.
///
/// `enter` returns `Ok(None)` when it kept the existing bridge and `Err` after a failed
/// switch; the bridge (and its receiver) is still live in both cases unless `enter` tore it
/// down. Dropping the receiver would silently detach the worker from that bridge.
pub(super) fn bridge_rx_after_enter(
    old: Option<direct::BridgeRx>,
    entered: Result<Option<direct::BridgeRx>, OutputError>,
    bridge_alive: bool,
) -> (Option<direct::BridgeRx>, Result<(), OutputError>) {
    match entered {
        Ok(Some(rx)) => (Some(rx), Ok(())),
        Ok(None) if bridge_alive => (old, Ok(())),
        Ok(None) => (None, Ok(())),
        Err(err) if bridge_alive => (old, Err(err)),
        Err(err) => (None, Err(err)),
    }
}
