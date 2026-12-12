//! The single event emitter.
//!
//! Every protocol [`Event`] is created here so one `AtomicU64` orders the whole stream. Workers
//! that finish off-thread send internal result messages to the coordinator; only the coordinator
//! calls [`Emitter::emit`]. That keeps `seq` monotonic even when a client attaches while jobs are
//! running.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use tokio::sync::mpsc;

use crate::protocol::{Event, EventKind};

#[derive(Debug, Clone)]
pub struct Emitter {
    tx: mpsc::UnboundedSender<Event>,
    seq: Arc<AtomicU64>,
}

impl Emitter {
    pub fn new(tx: mpsc::UnboundedSender<Event>) -> Self {
        Self {
            tx,
            seq: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Creates a connected emitter and receiver pair.
    pub fn channel() -> (Self, mpsc::UnboundedReceiver<Event>) {
        let (tx, rx) = mpsc::unbounded_channel();
        (Self::new(tx), rx)
    }

    /// Assigns the next sequence number and sends the event. Returns the assigned `seq`.
    ///
    /// A send failure means the subscriber is gone; the engine keeps running and emission stays
    /// best-effort, as the legacy controller did.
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
