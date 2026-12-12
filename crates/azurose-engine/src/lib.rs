//! Azurose engine: the UI-agnostic playback coordinator.
//!
//! The engine is one Tokio runtime (`azurose-rt`, three workers) with one coordinator actor. It
//! owns playback state, the two-section queue, persistence, the listen writer and the background
//! job orchestration. Hosts never mutate that state directly: they send [`Command`]s and read
//! sequenced [`Event`]s.
//!
//! # Public surface
//!
//! * [`Engine`] — the running engine handle: [`Engine::send`], [`Engine::subscribe`],
//!   [`Engine::snapshot`], [`Engine::attach`], [`Engine::shutdown`].
//! * [`engine_init`] / [`engine_init_with`] — start the process-wide engine once; [`EngineOptions`]
//!   carries startup-only inputs (initial settings, the host's `PlatformServices`, cold-open
//!   URIs). [`engine_start_in_dir`] is the test/embedding constructor outside the `OnceLock`.
//! * [`Command`], [`Event`] and [`Snapshot`] — the protocol (`crate::protocol`), plain Rust data
//!   with no player, platform or UI types.
//! * [`attach`] — the subscribe → snapshot → `seq > snapshot.seq` hand-off, plus
//!   [`AttachError`], [`Attached`], [`EventStream`] and [`EventStreamError`].
//! * [`Emitter`] — the single `seq` source behind the event stream.
//!
//! Every event is emitted by the coordinator task, so `seq` is monotonic across handlers and
//! off-thread work. [`Engine::attach`] is the supported way for a rendering host to start: it
//! takes the snapshot from that same actor, which guarantees the snapshot's `seq` is the last
//! event emitted before it. A subscriber that falls behind gets a resync signal rather than a
//! silent gap.
//!
//! Handlers, the queue and the crossfade manager are crate-private.
//!
//! Platform services are pluggable since WP3.4: the engine sees only
//! [`azurose_core::platform::PlatformServices`], and the host passes its implementation in
//! `EngineOptions::platform`. TEMPORARY(WP3.3): the engine still depends on `azurose-audio-mpv`
//! and `azurose-audio-linux` directly; the `PlaybackBackend` trait replaces those edges.
//! `azurose-online` stays a normal dependency (Discord RPC and online lookups).

pub mod attach;
pub mod emit;
pub mod protocol;
pub mod runtime;

pub(crate) mod coordinator;
pub(crate) mod crossfade;
pub(crate) mod handlers;
pub(crate) mod listen_writer;
pub(crate) mod persist;
pub(crate) mod playback_policy;
pub(crate) mod queue;

#[cfg(test)]
pub(crate) mod test_util;

pub use attach::{AttachError, Attached, EventStream, EventStreamError};
pub use emit::Emitter;
pub use protocol::*;
pub use runtime::{
    Engine, EngineOptions, engine_init, engine_init_with, engine_start_in_dir,
    engine_start_in_dir_with,
};
