//! The uniffi twin of the frb `events()` stream (WP6.2): attach, then push snapshots.
//!
//! The media service does not need the full sequenced event projection (that is Dart's); it
//! needs to know when the session-visible state (current track, playing, shuffle/repeat, skip
//! availability, volume, direct) changes so `AzurosePlayer` can invalidate its Media3 state.
//! So this forwarder attaches like the frb stream (subscribe first, snapshot second, only
//! `seq > snapshot.seq` after) but delivers [`SnapshotU`]s through the foreign
//! [`EngineEventSink`], filtered by [`SnapshotU::same_session_state`] so the 250 ms position
//! ticks never wake the Kotlin session player. A lagging subscriber re-attaches and gets a
//! fresh snapshot forced through, exactly like the frb resync item.
//!
//! One active uniffi subscription at a time: a newer `events` call retires the previous
//! forwarder (its own watch channel, separate from the frb stream's, so the service and the
//! UI each keep theirs). The forwarder task runs on the engine runtime via `Engine::spawn`.

use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use azurose_engine::protocol::event::EventKind;
use azurose_engine::protocol::event::audio::Event as AudioEvent;
use azurose_engine::protocol::event::library::Event as LibraryEvent;
use azurose_engine::protocol::event::transport::Event as TransportEvent;
use azurose_engine::{AttachError, Engine, EventStreamError};

use super::backend::guard_panic;
use tokio::sync::watch;

use super::types::{EngineErrorU, SnapshotU};

/// Receives engine state from [`events`](super::engine::engine_events), on an engine runtime
/// thread. Implementations must be quick and must not call the blocking uniffi twins
/// (`snapshot`, page queries, play commands) from the callback — they block on the engine;
/// hand the snapshot to the player's own thread instead.
#[uniffi::export(with_foreign)]
pub trait EngineEventSink: Send + Sync {
    /// A fresh snapshot: the attach snapshot first, then one per session-state change.
    fn on_snapshot(&self, snapshot: SnapshotU);
    /// The engine stopped (or the subscription was retired by a newer `events` call is
    /// *not* reported: only a real stop ends delivery this way).
    fn on_engine_stopped(&self);
}

/// Monotonic id of the active uniffi `events` call.
static NEXT_SUBSCRIBER: AtomicU64 = AtomicU64::new(0);
/// The one "which uniffi `events` call is current" watch channel (see `api::stream` for the
/// frb twin of this pattern).
static CURRENT_SUBSCRIBER: OnceLock<watch::Sender<u64>> = OnceLock::new();

fn current_subscriber() -> &'static watch::Sender<u64> {
    CURRENT_SUBSCRIBER.get_or_init(|| watch::channel(0).0)
}

struct UniffiSubscription {
    id: u64,
    changed: watch::Receiver<u64>,
}

impl UniffiSubscription {
    fn new() -> Self {
        let id = NEXT_SUBSCRIBER.fetch_add(1, Ordering::SeqCst) + 1;
        let tx = current_subscriber();
        let changed = tx.subscribe();
        tx.send_replace(id);
        Self { id, changed }
    }

    fn is_current(&self) -> bool {
        *self.changed.borrow() == self.id
    }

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

/// Starts the forwarder for `sink` on `engine` (retiring any previous one). Assumes the
/// caller already resolved the running engine; a stopped engine delivers
/// `on_engine_stopped` once and returns.
pub(crate) fn start_events(
    engine: Arc<Engine>,
    sink: Arc<dyn EngineEventSink>,
) -> Result<(), EngineErrorU> {
    let subscription = UniffiSubscription::new();
    let spawner = Arc::clone(&engine);
    let _task = spawner.spawn(async move {
        forward(engine, sink, subscription).await;
    });
    Ok(())
}

/// Delivers a snapshot to the foreign sink under the panic guard: a Kotlin throw in
/// `onSnapshot` must not kill the forwarder task (or unwind into the engine runtime).
fn notify_snapshot(sink: &dyn EngineEventSink, snapshot: &SnapshotU) {
    let _ = guard_panic("engine event sink on_snapshot", || {
        sink.on_snapshot(snapshot.clone());
    });
}

/// Delivers the terminal stop notice under the panic guard (see `notify_snapshot`).
fn notify_stopped(sink: &dyn EngineEventSink) {
    let _ = guard_panic("engine event sink on_engine_stopped", || {
        sink.on_engine_stopped();
    });
}

fn event_affects_session_snapshot(kind: &EventKind) -> bool {
    matches!(
        kind,
        EventKind::Transport(
            TransportEvent::PlaybackState { .. }
                | TransportEvent::CurrentChanged { .. }
                | TransportEvent::QueueChanged { .. }
                | TransportEvent::BufferingChanged(_)
        ) | EventKind::Audio(
            AudioEvent::VolumeChanged { .. } | AudioEvent::DirectStatus(_)
        ) | EventKind::Library(LibraryEvent::Changed { .. })
    )
}

async fn forward(
    engine: Arc<Engine>,
    sink: Arc<dyn EngineEventSink>,
    mut subscription: UniffiSubscription,
) {
    if engine.is_closed() {
        notify_stopped(&*sink);
        return;
    }
    let mut attached = match engine.attach().await {
        Ok(attached) => attached,
        Err(AttachError::Closed) => {
            notify_stopped(&*sink);
            return;
        }
        Err(AttachError::Lagged) => {
            // The attach hand-off was outrun eight times; end delivery rather than spin.
            // The service re-calls `events` if it still cares (and gets a fresh snapshot).
            tracing::warn!("uniffi events attach lagged repeatedly; ending subscription");
            return;
        }
    };
    if !subscription.is_current() {
        return;
    }
    let mut last = SnapshotU::from_snapshot(attached.snapshot());
    notify_snapshot(&*sink, &last);
    loop {
        if !subscription.is_current() {
            return;
        }
        let result = tokio::select! {
            biased;
            () = subscription.retired() => return,
            result = attached.recv() => result,
        };
        if !subscription.is_current() {
            return;
        }
        match result {
            Ok(event) => {
                // Only events that can affect `SnapshotU::same_session_state` justify an actor
                // snapshot round-trip; skipping Position (4 Hz), ScanProgress (12 Hz), lyrics,
                // listens and YTM UI events avoids mobile bridge stalls.
                if !event_affects_session_snapshot(&event.kind) {
                    continue;
                }
                // The event payload is Dart's; the service only needs the resulting state.
                // Fetch the actor snapshot so the delivered state is exactly consistent.
                match engine.snapshot().await {
                    Ok(snapshot) => {
                        let next = SnapshotU::from_snapshot(&snapshot);
                        if !next.same_session_state(&last) {
                            last = next.clone();
                            notify_snapshot(&*sink, &next);
                        }
                    }
                    Err(_closed) => {
                        notify_stopped(&*sink);
                        return;
                    }
                }
            }
            Err(EventStreamError::ResyncRequired { .. }) => {
                match engine.attach().await {
                    Ok(next) => attached = next,
                    Err(AttachError::Closed) => {
                        notify_stopped(&*sink);
                        return;
                    }
                    Err(AttachError::Lagged) => return,
                }
                if !subscription.is_current() {
                    return;
                }
                // Forced: after a lag the service's cached state may be arbitrarily stale.
                last = SnapshotU::from_snapshot(attached.snapshot());
                notify_snapshot(&*sink, &last);
            }
            Err(EventStreamError::Closed) => {
                if engine.is_closed() {
                    notify_stopped(&*sink);
                }
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct PanickingSink;

    impl EngineEventSink for PanickingSink {
        fn on_snapshot(&self, _snapshot: SnapshotU) {
            panic!("foreign onSnapshot boom");
        }
        fn on_engine_stopped(&self) {
            panic!("foreign onEngineStopped boom");
        }
    }

    fn snapshot() -> SnapshotU {
        SnapshotU {
            seq: 1,
            current_key: None,
            current_title: String::new(),
            playing: false,
            position_s: 0.0,
            duration_s: 0.0,
            buffering: false,
            shuffle: false,
            repeat_mode: "off".to_owned(),
            can_next: false,
            can_previous: false,
            queue_revision: 0,
            play_next_len: 0,
            play_next_pos: 0,
            volume: 1.0,
            muted: false,
            is_direct: false,
            bit_perfect_kind: "unknown".to_owned(),
            library_generation: 0,
            album_count: 0,
            track_count: 0,
        }
    }

    #[test]
    fn panicking_sink_neither_unwinds_nor_stops_the_forwarder_helpers() {
        let sink = PanickingSink;
        // Returns normally (guarded): the forwarder loop would continue after these.
        notify_snapshot(&sink, &snapshot());
        notify_stopped(&sink);
    }
}
