//! Azurose engine: the UI-agnostic playback coordinator.
//!
//! * [`protocol`] — [`Command`], sequenced [`Event`]s and the attach [`Snapshot`].
//! * [`Emitter`] — the single `seq` source for the event stream.
//! * [`engine_init`] / [`Engine`] — the Tokio runtime and the coordinator actor.
//!
//! The public surface is the protocol plus `Engine`/`engine_init`; handlers, the queue and the
//! crossfade manager are crate-private. The engine owns one runtime (three `azurose-rt` workers)
//! and one coordinator task: every event is emitted by that task, so `seq` is monotonic across
//! handlers and off-thread work.
//!
//! TEMPORARY(WP3.3/WP3.4): the engine currently depends on `azurose-audio-mpv`,
//! `azurose-audio-linux`, `azurose-online` and `azurose-platform-linux` directly; the
//! `PlaybackBackend` and `PlatformServices` traits replace those edges.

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

pub use emit::Emitter;
pub use protocol::*;
pub use runtime::{Engine, EngineOptions, engine_init, engine_init_with, engine_start_in_dir};
