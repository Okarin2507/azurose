//! The attach protocol: subscribe, take a snapshot, then stream only newer events.
//!
//! §3.2 of the migration plan defines the race-free attach order:
//!
//! 1. subscribe to the event stream,
//! 2. take a [`Snapshot`],
//! 3. apply it and drop buffered events with `seq <= snapshot.seq`.
//!
//! [`Engine::attach`] performs that sequence and returns an [`Attached`] stream that already
//! filters the old events, so a host cannot forget step 3. The snapshot is built inside the
//! coordinator actor, which is the only event sequencer: at the instant it runs, its `latest_seq`
//! is exactly the seq of the last event emitted, and the state it reads is the state that event
//! described.
//!
//! A subscriber that falls further behind than the broadcast buffer is not silently given a gap:
//! [`EventStream::recv`] and [`Attached::recv`] return [`EventStreamError::ResyncRequired`] and
//! the host attaches again for a fresh snapshot.

use std::collections::VecDeque;

use tokio::sync::broadcast;
use tokio::sync::broadcast::error::{RecvError, TryRecvError};
use tokio::sync::{oneshot, watch};

use crate::protocol::{Event, Snapshot};
use crate::runtime::Engine;

/// How many times [`Engine::attach`] restarts when a burst outgrows the broadcast buffer during
/// the hand-off. Each retry re-subscribes at the current tail and takes a fresh snapshot.
const ATTACH_ATTEMPTS: usize = 8;

/// Why an attach attempt failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachError {
    /// The coordinator stopped (or the engine was never started).
    Closed,
    /// Events were produced faster than the attach hand-off could drain them, even after the
    /// bounded retry count. The host may retry later.
    Lagged,
}

impl std::fmt::Display for AttachError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Closed => f.write_str("the engine has stopped"),
            Self::Lagged => f.write_str("events outran the attach hand-off"),
        }
    }
}

impl std::error::Error for AttachError {}

/// A live event stream from [`Engine::subscribe`], without a snapshot.
#[derive(Debug)]
pub struct EventStream {
    rx: broadcast::Receiver<Event>,
    closed: watch::Receiver<bool>,
}

impl EventStream {
    /// Waits for the next event.
    pub async fn recv(&mut self) -> Result<Event, EventStreamError> {
        next_live_event(&mut self.rx, &mut self.closed).await
    }
}

/// An attached subscriber: the snapshot plus only events with `seq > snapshot.seq`.
#[derive(Debug)]
pub struct Attached {
    snapshot: Snapshot,
    rx: broadcast::Receiver<Event>,
    closed: watch::Receiver<bool>,
    /// Events already emitted after the snapshot was taken; delivered before awaiting more.
    buffered: VecDeque<Event>,
}

impl Attached {
    /// The state to apply before the events.
    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    /// Waits for the next event after `snapshot.seq`.
    ///
    /// Returns [`EventStreamError::ResyncRequired`] if this subscriber lagged; the host must
    /// attach again rather than continue from a stream with holes. Returns
    /// [`EventStreamError::Closed`] once the engine has stopped.
    pub async fn recv(&mut self) -> Result<Event, EventStreamError> {
        if let Some(event) = self.buffered.pop_front() {
            return Ok(event);
        }
        loop {
            let event = next_live_event(&mut self.rx, &mut self.closed).await?;
            // Events emitted before the snapshot request reached the actor are dropped, as the
            // snapshot already folded them in.
            if event.seq > self.snapshot.seq {
                return Ok(event);
            }
        }
    }
}

/// The next event, or the lag/closed signal; also wakes when the coordinator exits, which the
/// broadcast sender alone cannot report because `Engine` keeps a sender alive for subscriptions.
async fn next_live_event(
    rx: &mut broadcast::Receiver<Event>,
    closed: &mut watch::Receiver<bool>,
) -> Result<Event, EventStreamError> {
    loop {
        match rx.try_recv() {
            Ok(event) => return Ok(event),
            Err(TryRecvError::Lagged(skipped)) => {
                return Err(EventStreamError::ResyncRequired { skipped });
            }
            Err(TryRecvError::Closed) => return Err(EventStreamError::Closed),
            Err(TryRecvError::Empty) => {}
        }
        if *closed.borrow() {
            // ShutdownComplete may have landed between the empty try_recv and the closed flag.
            match rx.try_recv() {
                Ok(event) => return Ok(event),
                Err(TryRecvError::Lagged(skipped)) => {
                    return Err(EventStreamError::ResyncRequired { skipped });
                }
                Err(_) => return Err(EventStreamError::Closed),
            }
        }
        tokio::select! {
            result = rx.recv() => match result {
                Ok(event) => return Ok(event),
                Err(RecvError::Lagged(skipped)) => {
                    return Err(EventStreamError::ResyncRequired { skipped });
                }
                Err(RecvError::Closed) => return Err(EventStreamError::Closed),
            },
            result = closed.changed() => {
                if result.is_err() {
                    return Err(EventStreamError::Closed);
                }
                // Loop once more: events buffered when the coordinator exited are still owed
                // to the subscriber before the closed signal.
            }
        }
    }
}

/// Why an event stream stopped delivering usable events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventStreamError {
    /// The subscriber fell behind the broadcast buffer; events were dropped. Attach again for a
    /// fresh snapshot before resuming.
    ResyncRequired { skipped: u64 },
    /// The engine stopped.
    Closed,
}

impl std::fmt::Display for EventStreamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ResyncRequired { skipped } => write!(
                f,
                "subscriber lagged {skipped} events; attach again for a fresh snapshot"
            ),
            Self::Closed => f.write_str("the engine event stream closed"),
        }
    }
}

impl std::error::Error for EventStreamError {}

impl Engine {
    /// Subscribes to the event stream without taking a snapshot.
    ///
    /// Prefer [`Engine::attach`]: it pairs the subscription with the snapshot that makes
    /// `seq <= snapshot.seq` safe to drop. Use this only for a pure event feed that starts at the
    /// next event (for example a debug log).
    pub fn subscribe(&self) -> EventStream {
        EventStream {
            rx: self.emitter.subscribe(),
            closed: self.closed.clone(),
        }
    }

    /// Asks the coordinator for a consistent state snapshot.
    ///
    /// The reply is built in the actor loop, so `snapshot.seq` is the sequence number of the last
    /// event emitted before the snapshot was taken.
    pub async fn snapshot(&self) -> Result<Snapshot, AttachError> {
        let (reply, rx) = oneshot::channel();
        if self.snapshots.send(reply).is_err() {
            return Err(AttachError::Closed);
        }
        rx.await.map_err(|_| AttachError::Closed)
    }

    /// Subscribes, takes a snapshot, and returns a stream of events with `seq > snapshot.seq`.
    ///
    /// This is the only supported way to start a client: subscribing first guarantees that every
    /// event newer than the snapshot is already buffered for this subscriber, so no event between
    /// the snapshot and the hand-off is lost.
    pub async fn attach(&self) -> Result<Attached, AttachError> {
        for _ in 0..ATTACH_ATTEMPTS {
            let mut rx = self.emitter.subscribe();
            let closed = self.closed.clone();
            let snapshot = self.snapshot().await?;

            let mut buffered = VecDeque::new();
            let mut lagged = false;
            loop {
                match rx.try_recv() {
                    Ok(event) => {
                        if event.seq > snapshot.seq {
                            buffered.push_back(event);
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Lagged(_)) => {
                        // The lost range may include events newer than the snapshot; a fresh
                        // subscription plus snapshot is the only sound recovery.
                        lagged = true;
                        break;
                    }
                    Err(TryRecvError::Closed) => return Err(AttachError::Closed),
                }
            }
            if lagged {
                continue;
            }
            return Ok(Attached {
                snapshot,
                rx,
                closed,
                buffered,
            });
        }
        Err(AttachError::Lagged)
    }
}
