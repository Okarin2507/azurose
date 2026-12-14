//! Backup export/import with Android 1.0.1 semantics on the desktop ZIP layer.
//!
//! The archive format is the platform-independent one (see `docs/Architect.md`): the three
//! `native-*.json` stores, `covers/<name>` and `listens/<year>.jsonl`. Reading and writing the
//! container itself stays in [`crate::playlist_io`] (`read_backup_zip`, `write_backup_zip`,
//! `inspect_backup_zip`); this module owns the data semantics:
//!
//! - `export`: full backups (collections, stats, portable settings, listening history) and
//!   single-playlist exports, including the cover and size checks.
//! - `import`: staged, validation-first import. [`prepare_backup_import`] parses and remaps in
//!   memory without taking store locks; the `PreparedImport` methods write covers, apply the
//!   stores and hand over the listening history.
//! - `merge`: playlist/smart-playlist/stats/settings merge rules (unknown keys are kept).
//! - `remap`: post-scan remap of stored foreign track IDs (collections, stats and listens) and the
//!   saved backup source roots.
//!
//! Device-local settings never leave the device and are ignored on import; the single list is
//! [`DEVICE_LOCAL_SETTINGS_KEYS`].

mod apply;
mod device_local;
mod export;
mod import;
mod limits;
mod merge;
mod remap;
mod types;
#[cfg(test)]
mod tests;

pub use apply::{gc_after_import, import_backup_bundle};
pub use device_local::{DEVICE_LOCAL_SETTINGS_KEYS, is_device_local_key};
pub use export::{
    export_backup_bundle, export_backup_zip_file, export_playlist_backup_bundle,
    export_playlist_zip_file, listen_files_for_backup,
};
pub use import::{PreparedImport, parse_listen_files, prepare_backup_import};
pub use limits::MAX_SAVED_SOURCE_ROOTS;
pub use remap::{
    remap_stored_collections, remap_stored_listens, remap_stored_stats, saved_backup_source_roots,
};
pub use types::{BackupError, BackupImportOptions, BackupImportReport};

pub use crate::playlist_io::{BackupBundle, BackupCoverFile, BackupListenFile};
