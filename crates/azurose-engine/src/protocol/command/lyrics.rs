//! Lyrics loading and batch-fetch commands.

use std::path::PathBuf;

use super::super::types::{LyricProviders, LyricSaveMode, LyricsSaveTarget};

#[derive(Debug, Clone)]
pub enum Command {
    ReloadCurrent,
    StartBatch {
        job_id: u64,
        targets: Vec<PathBuf>,
        save_mode: LyricSaveMode,
        skip_existing: bool,
        providers: LyricProviders,
    },
    CancelBatch,
    /// Saves one chosen online candidate's text for `track_id` (GAP-B2): a sidecar `.lrc` beside
    /// the file, or the app-private lyrics cache, per `target`.
    ApplyLyrics {
        track_id: String,
        text: String,
        target: LyricsSaveTarget,
    },
}
