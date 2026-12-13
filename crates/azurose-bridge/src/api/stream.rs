//! The event forwarder behind [`events`](crate::api::engine::events).
//!
//! `events()` takes the broadcast subscription synchronously (by polling the engine's attach
//! future once) and hands the started attach here. This module then:
//!
//! 1. emits the snapshot item, so Dart has the full state before any event;
//! 2. forwards `Attached::recv`, which already filters `seq <= snapshot.seq`;
//! 3. on a lag, re-attaches once and emits a `Resync` item with the fresh snapshot.
//!
//! Nothing here blocks an frb worker: the whole task runs on the engine runtime through
//! [`Engine::spawn`](azurose_engine::Engine::spawn).

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::Poll;

use azurose_engine::{AttachError, Attached, Engine, EventStreamError};

use crate::api::engine::{BridgeError, BridgeErrorCode};
use crate::api::event::BridgeEvent;

/// An [`Engine::attach`](azurose_engine::Engine::attach) call after its first poll.
pub(crate) enum StartedAttach {
    /// The subscription exists; the snapshot round-trip is still in flight.
    Pending(Pin<Box<dyn Future<Output = Result<Attached, AttachError>> + Send>>),
    /// The snapshot was already waiting when the first poll ran.
    Ready(Box<Attached>),
    /// The attach failed before it started (the engine is closed, or a burst outran it).
    Failed(AttachError),
}

/// Starts an attach and takes the broadcast subscription **before returning**.
///
/// `Engine::attach` runs `subscribe()` before its first `.await`, so driving the future one step
/// here puts the receiver in place while the caller still owns the thread. The rest of the
/// hand-off (the snapshot reply) completes on the engine runtime.
pub(crate) fn start_attach(engine: Arc<Engine>) -> StartedAttach {
    let mut future = Box::pin(async move { engine.attach().await });
    let waker = std::task::Waker::noop();
    let mut context = std::task::Context::from_waker(waker);
    match future.as_mut().poll(&mut context) {
        Poll::Pending => StartedAttach::Pending(future),
        Poll::Ready(Ok(attached)) => StartedAttach::Ready(Box::new(attached)),
        Poll::Ready(Err(err)) => StartedAttach::Failed(err),
    }
}

/// Forwards `attached` until the sink closes, the engine stops, or `current()` reports that a
/// newer `events` call took over.
///
/// `emit` returns `false` when the Dart stream is gone; `Ok(())` then ends the task quietly.
pub(crate) async fn forward(
    engine: Arc<Engine>,
    mut attached: Attached,
    current: impl Fn() -> bool,
    mut emit: impl FnMut(BridgeEvent) -> bool,
) -> Result<(), BridgeError> {
    if !emit(BridgeEvent::snapshot(attached.snapshot())) {
        return Ok(());
    }
    loop {
        if !current() {
            return Ok(());
        }
        match attached.recv().await {
            Ok(event) => {
                if !emit(event.into()) {
                    return Ok(());
                }
            }
            Err(EventStreamError::ResyncRequired { skipped }) => {
                // Re-attach in one call: subscribe, then a fresh snapshot. The item that follows
                // is self-describing (`kind == resync`), so no `seq == 0` sentinel is involved.
                attached = engine.attach().await.map_err(attach_error)?;
                if !emit(BridgeEvent::resync(skipped, attached.snapshot())) {
                    return Ok(());
                }
            }
            Err(EventStreamError::Closed) => return Ok(()),
        }
    }
}

pub(crate) fn attach_error(err: AttachError) -> BridgeError {
    match err {
        AttachError::Closed => BridgeError::engine_closed(),
        AttachError::Lagged => BridgeError::new(
            BridgeErrorCode::Internal,
            "engine events outran the attach hand-off; retry events()",
        ),
    }
}
