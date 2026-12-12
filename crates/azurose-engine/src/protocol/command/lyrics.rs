//! Lyrics loading and batch-fetch commands.

use std::path::PathBuf;

use super::super::types::{LyricProviders, LyricSaveMode};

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
}
