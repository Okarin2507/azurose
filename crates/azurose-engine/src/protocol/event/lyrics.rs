//! Lyrics events.

use azurose_core::LyricsDoc;

use super::super::types::{LyricsBatchProgress, LyricsBatchSummary};

#[derive(Debug, Clone)]
pub enum Event {
    Updated {
        track_id: Option<String>,
        lyrics: Option<LyricsDoc>,
    },
    BatchProgress(LyricsBatchProgress),
    BatchFinished(LyricsBatchSummary),
}
