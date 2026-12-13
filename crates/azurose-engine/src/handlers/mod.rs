//! Coordinator handlers, one module per former `controller/*.rs` domain.
//!
//! Every handler mutates coordinator state only; protocol events are emitted by the coordinator
//! (the single sequencer). Off-thread work reports through handler-owned `mpsc` result channels.

pub(crate) mod audio;
pub(crate) mod collections;
mod integrations;
pub(crate) mod library;
pub(crate) mod listens;
pub(crate) mod lyrics;
pub(crate) mod playback;
pub(crate) mod playlists;
pub(crate) mod replaygain;
mod settings;
pub(crate) mod tags;
pub(crate) mod undo;
pub(crate) mod ytm;
pub(crate) mod ytm_video;
