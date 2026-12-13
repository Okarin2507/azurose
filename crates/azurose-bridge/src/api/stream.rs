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
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::task::Poll;

use azurose_engine::{AttachError, Attached, Engine, EventStreamError};
use tokio::sync::watch;

use crate::api::engine::{BridgeError, BridgeErrorCode};
use crate::api::event::BridgeEvent;

/// Monotonic id of the active `events()` call, handed to each forwarder.
static NEXT_SUBSCRIBER: AtomicU64 = AtomicU64::new(0);
/// The one "which `events()` call is current" slot. A `watch` channel keeps a retirement
/// notification alive even when it fires between two `changed()` calls, so a forwarder never
/// misses it and waits for an event that may never come.
static CURRENT_SUBSCRIBER: OnceLock<watch::Sender<u64>> = OnceLock::new();

fn current_subscriber() -> &'static watch::Sender<u64> {
    CURRENT_SUBSCRIBER.get_or_init(|| watch::channel(0).0)
}

/// A forwarder's claim on the single `events()` stream.
///
/// A newer call replaces the id in the watch channel; the older forwarder sees
/// [`Subscription::retired`] fire (and also re-checks [`Subscription::is_current`] on every loop)
/// and ends without emitting another item.
pub(crate) struct Subscription {
    id: u64,
    changed: watch::Receiver<u64>,
}

impl Subscription {
    /// Registers this call as the active `events()` stream.
    pub(crate) fn new() -> Self {
        let id = NEXT_SUBSCRIBER.fetch_add(1, Ordering::SeqCst) + 1;
        let tx = current_subscriber();
        let changed = tx.subscribe();
        tx.send_replace(id);
        Self { id, changed }
    }

    fn is_current(&self) -> bool {
        *self.changed.borrow() == self.id
    }

    /// Resolves once a newer `events()` call replaced this one (or the channel disappears).
    async fn retired(&mut self) {
        loop {
            if !self.is_current() {
                return;
            }
            if self.changed.changed().await.is_err() {
                return;
            }
        }
    }
}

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

/// What [`start_stream`] decided for one `events()` call.
pub(crate) enum StreamStart {
    /// The engine is already stopped: deliver the terminal item and close.
    Terminal(Box<BridgeEvent>),
    /// The engine is running: attach and forward.
    Attach(StartedAttach),
}

/// Starts an `events()` stream, or returns the terminal shutdown item for a stopped engine.
///
/// A host can call `events()` after the engine finished (an early SIGTERM before Dart attached,
/// a tray quit, a window reopened during shutdown). That is not a failure: the app needs the same
/// `engineStopped` item a live subscriber gets from `Engine::ShutdownComplete`, so it can quit
/// cleanly instead of showing the engine-disconnected surface.
pub(crate) fn start_stream(engine: &Arc<Engine>) -> StreamStart {
    if engine.is_closed() {
        return StreamStart::Terminal(Box::new(BridgeEvent::engine_stopped()));
    }
    StreamStart::Attach(start_attach(Arc::clone(engine)))
}

/// Forwards `attached` until the sink closes, the engine stops, or a newer `events` call retires
/// this subscription.
///
/// Retirement is checked on both sides of every await: the watch channel wakes a forwarder that
/// is waiting for the next event, and an event that arrives in the same instant is dropped before
/// it reaches the sink, so a retired stream can never deliver one item too many.
///
/// `emit` returns `false` when the Dart stream is gone; `Ok(())` then ends the task quietly.
pub(crate) async fn forward(
    engine: Arc<Engine>,
    mut attached: Attached,
    mut subscription: Subscription,
    mut emit: impl FnMut(BridgeEvent) -> bool,
) -> Result<(), BridgeError> {
    if !subscription.is_current() {
        return Ok(());
    }
    if !emit(BridgeEvent::snapshot(attached.snapshot())) {
        return Ok(());
    }
    let mut saw_shutdown = false;
    loop {
        if !subscription.is_current() {
            return Ok(());
        }
        let result = tokio::select! {
            biased;
            () = subscription.retired() => return Ok(()),
            result = attached.recv() => result,
        };
        if !subscription.is_current() {
            return Ok(());
        }
        match result {
            Ok(event) => {
                if matches!(
                    event.kind,
                    azurose_engine::protocol::event::EventKind::Engine(
                        azurose_engine::protocol::event::engine::Event::ShutdownComplete
                    )
                ) {
                    saw_shutdown = true;
                }
                if !emit(event.into()) {
                    return Ok(());
                }
            }
            Err(EventStreamError::ResyncRequired { skipped }) => {
                // Re-attach in one call: subscribe, then a fresh snapshot. The item that follows
                // is self-describing (`kind == resync`), so no `seq == 0` sentinel is involved.
                match engine.attach().await {
                    Ok(next) => attached = next,
                    Err(AttachError::Closed) => {
                        // The shutdown started while this subscriber was lagging; finish with the
                        // same terminal item a late `events()` call gets, not an error.
                        if !saw_shutdown && engine.is_closed() {
                            let _ = emit(BridgeEvent::engine_stopped());
                        }
                        return Ok(());
                    }
                    Err(err) => return Err(attach_error(err)),
                }
                if !subscription.is_current() {
                    return Ok(());
                }
                if !emit(BridgeEvent::resync(skipped, attached.snapshot())) {
                    return Ok(());
                }
            }
            Err(EventStreamError::Closed) => {
                // An orderly stop that the subscriber missed (it attached after the last emit)
                // still deserves the terminal item; a crash leaves `is_closed` false and the
                // stream ends so Dart can show its failure surface.
                if !saw_shutdown && engine.is_closed() {
                    let _ = emit(BridgeEvent::engine_stopped());
                }
                return Ok(());
            }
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
