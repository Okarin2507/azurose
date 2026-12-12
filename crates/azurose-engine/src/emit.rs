//! The single event emitter.
//!
//! Every protocol [`Event`] is created here so one `AtomicU64` orders the whole stream. Workers
//! that finish off-thread send internal result messages to the coordinator; only the coordinator
//! calls [`Emitter::emit`]. That keeps `seq` monotonic even when a client attaches while jobs are
//! running.
//!
//! Events fan out through a `tokio::sync::broadcast` channel so any number of subscribers can
//! attach. A subscriber that falls more than [`EVENT_BUFFER`] events behind gets
//! `RecvError::Lagged` from its receiver instead of a silent gap; the host re-attaches for a fresh
//! snapshot (see [`crate::attach`]).

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use tokio::sync::broadcast;

use crate::protocol::{Event, EventKind};

/// Events retained for lagging subscribers. Position ticks are at most 4 Hz; the buffer covers
/// several minutes of a stalled client, and a client that falls further behind must re-attach.
pub const EVENT_BUFFER: usize = 1024;

#[derive(Debug, Clone)]
pub struct Emitter {
    tx: broadcast::Sender<Event>,
    seq: Arc<AtomicU64>,
}

impl Emitter {
    pub fn new(tx: broadcast::Sender<Event>) -> Self {
        Self {
            tx,
            seq: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Creates a connected emitter and its first receiver.
    pub fn channel() -> (Self, broadcast::Receiver<Event>) {
        Self::with_capacity(EVENT_BUFFER)
    }

    /// Like [`Emitter::channel`] with an explicit broadcast capacity (tests).
    pub fn with_capacity(capacity: usize) -> (Self, broadcast::Receiver<Event>) {
        let (tx, rx) = broadcast::channel(capacity);
        (Self::new(tx), rx)
    }

    /// A new independent subscriber. Events emitted before this call are not replayed; attach
    /// through [`crate::Engine::attach`] to pair it with a snapshot.
    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.tx.subscribe()
    }

    /// Assigns the next sequence number and sends the event. Returns the assigned `seq`.
    ///
    /// An event sent with no subscriber is dropped (broadcast keeps it for receivers that
    /// subscribed before the send); the engine keeps running and emission stays best-effort.
    pub fn emit(&self, kind: EventKind) -> u64 {
        let seq = self.seq.fetch_add(1, Ordering::Relaxed) + 1;
        let _ = self.tx.send(Event { seq, kind });
        seq
    }

    /// The last assigned sequence number (`0` before the first event).
    pub fn latest_seq(&self) -> u64 {
        self.seq.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests;
