//! The frb (Dart) API, one file per §3.8 vertical slice.
//!
//! `mod.rs` only declares the modules; the types and functions live in the feature files.
//! Generation scans `crate::api` only, so every engine or core type used in a signature is
//! mirrored (and re-exported) in the file that owns that domain.

pub mod audio;
pub mod engine;
pub mod event;
pub mod library;
pub mod library_overlays;
pub mod lyrics;
pub mod peq;
pub mod pickers;
pub mod player;
pub mod playlists;
pub mod search;
pub mod settings;
pub mod snapshot;
pub mod stats;
pub(crate) mod stream;
pub mod tags;
pub mod theme;
pub mod ytm;
