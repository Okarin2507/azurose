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
//!   [`Engine::snapshot`], [`Engine::attach`], [`Engine::shutdown`], [`Engine::is_closed`],
//!   [`Engine::spawn`], the paged queries ([`Engine::albums_page`], [`Engine::tracks_page`],
//!   [`Engine::search`], [`Engine::queue_page`], [`Engine::recap`], [`Engine::collections`],
//!   [`Engine::stats`], [`Engine::tracks_by_keys`], [`Engine::album_tracks`]) and the online
//!   lookups ([`Engine::search_online_lyrics`], [`Engine::search_online_album_covers`],
//!   [`Engine::artist_picture`], [`Engine::preview_playlist_link_import`], WP5.16c).
//! * [`engine_init`] / [`engine_init_with`] — start the process-wide engine once; [`EngineOptions`]
//!   carries the host-built audio backend and platform services plus the startup-only inputs
//!   (initial settings, cold-open URIs). [`engine_start_in_dir`] is the test/embedding constructor
//!   outside the `OnceLock`; [`backend::SilentBackend`] is a no-op backend for hosts
//!   without audio.
//! * [`backend`] — the `PlaybackBackend` contract re-exported from `azurose_core::backend`.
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
//! Handlers, the queue and the crossfade state are crate-private.
//!
//! Audio and platform services plug in through traits: the engine depends on neither the audio
//! crates nor `azurose-platform-linux`. The host passes a `PlaybackBackend` and a
//! `core::platform::PlatformServices` implementation in `EngineOptions`.
//! `azurose-online` stays a normal dependency (Discord RPC and online lookups).

pub mod attach;
pub mod backend;
pub mod early_signal;
pub mod emit;
pub mod protocol;
pub mod runtime;

pub(crate) mod coordinator;
pub(crate) mod crossfade;
pub(crate) mod handlers;
pub(crate) mod listen_writer;
pub(crate) mod persist;
pub(crate) mod playback_policy;
pub(crate) mod queries;
pub(crate) mod queue;
pub(crate) mod undo;

#[cfg(test)]
pub(crate) mod test_util;

pub use attach::{AttachError, Attached, EventStream, EventStreamError};
pub use early_signal::{
    early_shutdown_signal, install_early_shutdown_latch, take_early_shutdown_signal,
};
pub use emit::Emitter;
pub use protocol::*;
#[cfg(feature = "ytm")]
#[doc(hidden)]
pub use queries::ytm::merge_ytm_library_results;
pub use runtime::{
    Engine, EngineOptions, engine_init, engine_init_with, engine_start_in_dir,
    engine_start_in_dir_with,
};
