//! The iOS library roots (ADR 0002): the Swift adapter says where each `root:<rootId>` folder is
//! in this run. Everything else about a root ID lives in `azurose_core::TrackLocator`.
//!
//! Only iOS calls this. It is also compiled on the desktop, where the Swift bindings are generated,
//! but not on Android, whose Kotlin bindings have no use for it.

use std::path::Path;

use azurose_core::TrackLocator;

/// Opens the library root `root_id` at `path`, replacing its earlier location. Works before the
/// engine starts. Returns `false` when `root_id` cannot be part of an ID (empty, or it holds a path
/// separator).
#[uniffi::export]
pub fn engine_open_library_root(root_id: String, path: String) -> bool {
    TrackLocator::open_root(&root_id, Path::new(&path))
}

/// Closes the library root `root_id`: its tracks stay in the library but cannot be played or
/// scanned until it is opened again.
#[uniffi::export]
pub fn engine_close_library_root(root_id: String) {
    TrackLocator::close_root(&root_id);
}
