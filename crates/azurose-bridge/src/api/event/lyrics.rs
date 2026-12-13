//! Lyrics load and batch-fetch events.

use flutter_rust_bridge::frb;

use azurose_engine::protocol::event::lyrics as lyrics_events;

pub use azurose_engine::protocol::types::LyricsBatchSummary;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LyricsEventKind {
    #[default]
    Updated,
    BatchProgress,
    BatchFinished,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LyricsEvent {
    pub kind: LyricsEventKind,
    pub updated: Option<LyricsUpdatedDto>,
    pub batch_progress: Option<LyricsBatchProgressDto>,
    pub batch_finished: Option<LyricsBatchSummary>,
}

impl From<lyrics_events::Event> for LyricsEvent {
    fn from(event: lyrics_events::Event) -> Self {
        use lyrics_events::Event as E;
        match event {
            E::Updated { track_id, lyrics } => Self {
                kind: LyricsEventKind::Updated,
                updated: Some(LyricsUpdatedDto {
                    track_id,
                    lyrics: lyrics.map(LyricsDocDto::from),
                }),
                batch_progress: None,
                batch_finished: None,
            },
            E::BatchProgress(progress) => Self {
                kind: LyricsEventKind::BatchProgress,
                updated: None,
                batch_progress: Some(LyricsBatchProgressDto {
                    job_id: progress.job_id,
                    phase: progress.phase,
                    discovered_total: progress.discovered_total,
                    processed: progress.processed,
                    current_track: progress.current_track,
                    latest: progress.latest.map(BatchLogEntryDto::from),
                }),
                batch_finished: None,
            },
            E::BatchFinished(summary) => Self {
                kind: LyricsEventKind::BatchFinished,
                updated: None,
                batch_progress: None,
                batch_finished: Some(summary),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricsUpdatedDto {
    pub track_id: Option<String>,
    pub lyrics: Option<LyricsDocDto>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricsDocDto {
    pub lines: Vec<LyricLineDto>,
    pub is_synced: bool,
    /// `"LRC"` or `"TAG"`.
    pub source: String,
}

impl From<azurose_core::LyricsDoc> for LyricsDocDto {
    fn from(doc: azurose_core::LyricsDoc) -> Self {
        Self {
            lines: doc
                .lines
                .into_iter()
                .map(|line| LyricLineDto {
                    time: line.time,
                    text: line.text,
                })
                .collect(),
            is_synced: doc.is_synced,
            source: doc.source.to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricLineDto {
    /// Seconds, or `-1.0` for a plain (unsynced) line.
    pub time: f64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricsBatchProgressDto {
    pub job_id: u64,
    pub phase: String,
    pub discovered_total: usize,
    pub processed: usize,
    pub current_track: String,
    pub latest: Option<BatchLogEntryDto>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchLogEntryDto {
    pub track_label: String,
    pub outcome: BatchOutcomeDto,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchOutcomeDto {
    pub kind: BatchOutcomeKind,
    /// Synced or plain lyrics text, or the failure message.
    pub text: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchOutcomeKind {
    Synced,
    Plain,
    Skipped,
    NotFound,
    Failed,
}

impl From<azurose_engine::protocol::types::BatchLogEntry> for BatchLogEntryDto {
    fn from(entry: azurose_engine::protocol::types::BatchLogEntry) -> Self {
        use azurose_engine::protocol::types::BatchItemOutcome as O;
        let (kind, text) = match entry.outcome {
            O::Synced(text) => (BatchOutcomeKind::Synced, Some(text)),
            O::Plain(text) => (BatchOutcomeKind::Plain, Some(text)),
            O::Skipped => (BatchOutcomeKind::Skipped, None),
            O::NotFound => (BatchOutcomeKind::NotFound, None),
            O::Failed(text) => (BatchOutcomeKind::Failed, Some(text)),
        };
        Self {
            track_label: entry.track_label,
            outcome: BatchOutcomeDto { kind, text },
        }
    }
}

#[frb(mirror(LyricsBatchSummary))]
pub struct _LyricsBatchSummary {
    pub job_id: u64,
    pub total: usize,
    pub found_synced: usize,
    pub found_plain: usize,
    pub skipped: usize,
    pub not_found: usize,
    pub failed: usize,
    pub cancelled: bool,
}
