//! Azurose engine: the UI-agnostic playback coordinator.
//!
//! This crate currently owns the protocol and the pure playback model; the coordinator, handlers
//! and workers move in during the rest of WP3.2:
//!
//! * [`protocol`] — [`Command`], sequenced [`Event`]s and the attach [`Snapshot`].
//! * [`Emitter`] — the single `seq` source for the event stream.
//!
//! Internal modules (`queue`, `crossfade`, `playback_policy`) are crate-private; the public
//! surface is the protocol plus `Engine`/`engine_init`, which arrive with the coordinator.

pub mod emit;
pub mod protocol;

// WP3.2 step 1 moves the model only; the coordinator and handlers that consume these modules
// arrive in step 2. Remove these allowances when they are wired up.
#[allow(dead_code)]
pub(crate) mod crossfade;
#[allow(dead_code)]
pub(crate) mod playback_policy;
#[allow(dead_code)]
pub(crate) mod queue;

pub use emit::Emitter;
pub use protocol::*;
