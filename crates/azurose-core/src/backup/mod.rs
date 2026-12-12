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
//! - `remap`: post-scan remap of stored foreign track IDs and the saved backup source roots.
//!
//! Device-local settings never leave the device and are ignored on import; the single list is
//! [`DEVICE_LOCAL_SETTINGS_KEYS`].

use thiserror::Error;

use crate::playlist_io::PlaylistIoError;
use crate::settings;

mod apply;
mod export;
mod import;
mod merge;
mod remap;
#[cfg(test)]
mod tests;

pub use apply::{gc_after_import, import_backup_bundle};
pub use export::{
    export_backup_bundle, export_backup_zip_file, export_playlist_backup_bundle,
    export_playlist_zip_file, listen_files_for_backup,
};
pub use import::{PreparedImport, parse_listen_files, prepare_backup_import};
pub use remap::{remap_stored_collections, remap_stored_stats, saved_backup_source_roots};

pub use crate::playlist_io::{BackupBundle, BackupCoverFile, BackupListenFile};

/// How many source roots the import remembers for the post-scan remap (newest kept).
pub const MAX_SAVED_SOURCE_ROOTS: usize = 32;

/// Device-local settings keys: never exported and never overwritten by an import.
///
/// These are the JSON key names as serialized in `native-settings.json` (PascalCase typed fields
/// and the Android keys kept in `extra`). `LibraryFolders` is deliberately absent: it travels in
/// the backup as a path-mapping hint only and is never written to the importing device's settings.
/// `KEY_BACKUP_SOURCE_ROOTS` is never copied either, but an import appends the backup's path hints
/// to the local list used by the post-scan remap.
pub const DEVICE_LOCAL_SETTINGS_KEYS: [&str; 20] = [
    "AudioDevice",
    "DirectVolumeBridge",
    "GpuPreference",
    "DisplayBackend",
    "MiniX",
    "MiniY",
    "MinimizeToTray",
    "EnableTray",
    "ShowTitlebar",
    "WatchFolders",
    "DiscogsToken",
    "TheaudiodbKey",
    "FanartKey",
    settings::KEY_SAF_TREES,
    settings::KEY_USE_MEDIA_STORE,
    settings::KEY_USB_BIT_PERFECT,
    settings::KEY_USB_DSD_MODE,
    settings::KEY_USB_WARMUP_MS,
    settings::KEY_USB_KEEP_ALIVE,
    settings::KEY_BACKUP_SOURCE_ROOTS,
];

/// Caller options for one import.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BackupImportOptions {
    /// Replace local data instead of merging into it.
    pub replace: bool,
    /// An extra path root used to remap track IDs of the backup.
    pub source_root_override: Option<String>,
}

impl BackupImportOptions {
    /// Whether the backup replaces local data (rather than merging into it).
    pub fn is_replace(&self) -> bool {
        self.replace
    }
}

/// What an import changed. "imported" counts what the backup carried, "total" the resulting state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BackupImportReport {
    pub collections_imported: bool,
    pub liked_added: usize,
    pub liked_total: usize,
    pub playlists_imported: usize,
    pub playlists_total: usize,
    pub smart_playlists_imported: usize,
    pub smart_playlists_total: usize,
    pub stats_imported: bool,
    pub stats_track_count: usize,
    pub settings_imported: bool,
    /// Settings were present but could not be parsed; the rest of the backup still imported.
    pub settings_skipped: bool,
    /// Distinct imported track IDs resolved exactly.
    pub tracks_exact: usize,
    /// Distinct imported track IDs remapped from another OS / root / SAF path.
    pub tracks_remapped: usize,
    /// Distinct imported track IDs that could not be matched to the local library (kept as-is).
    pub tracks_unmatched: usize,
    pub covers_restored: usize,
    /// Cover files dropped because they failed name, size or image validation.
    pub covers_rejected: usize,
    /// Listens read from the backup's `listens/` files (0 when it had none).
    pub listens_in_backup: usize,
    /// Listens actually added to the local history (merge) or restored (replace).
    pub listens_added: usize,
}

/// Import/export errors. `PlaylistIoError` is wrapped for the ZIP container layer.
#[derive(Debug, Error)]
pub enum BackupError {
    #[error("Backup archive contains no Azurose data files.")]
    EmptyBackup,
    #[error("Invalid JSON in {file}: {message}")]
    InvalidJson { file: &'static str, message: String },
    #[error("Backup data is too large ({what}, limit {limit}).")]
    TooLarge { what: &'static str, limit: String },
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Playlist(#[from] PlaylistIoError),
}
