//! Public options, report and error types of the backup module.

use thiserror::Error;

use crate::playlist_io::PlaylistIoError;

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
    /// Cover files written to the cover cache by this import.
    pub covers_restored: usize,
    /// Cover files that already existed (non-empty) and were kept as they were.
    pub covers_reused: usize,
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
    #[error(
        "The listening-history file listens/{0}.jsonl could not be read; export was stopped so no listens are left out."
    )]
    ListenYearUnreadable(i32),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Playlist(#[from] PlaylistIoError),
}
