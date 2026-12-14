//! Transport, queue and now-playing events.

use azurose_core::CoverPalette;

use super::super::snapshot::SourceSummary;
use super::super::types::{QueueRef, RepeatMode, TrackRef};

#[derive(Debug, Clone)]
pub enum Event {
    /// The queue changed. Lists are fetched with the paged queue query (WP3.5); the event only
    /// carries the revision and the counts — plus, since WP5.4 review, the first upcoming
    /// source index and the source summary (title/cursor), so a client attaching before a
    /// play does not headline a stale source until the next snapshot.
    QueueChanged {
        revision: u64,
        play_next_len: u32,
        source_len: u32,
        play_next_pos: u32,
        /// First upcoming source index (see `QueueSnapshot::upcoming_source_start`).
        upcoming_source_start: u32,
        /// The source cursor (`source.cursor` when `source` is present).
        source_cursor: Option<u32>,
        /// The full source summary, when the queue has a source context.
        source: Option<SourceSummary>,
        current: Option<QueueRef>,
        shuffle: bool,
        repeat: RepeatMode,
        can_next: bool,
        can_previous: bool,
    },
    CurrentChanged {
        track: Option<TrackRef>,
    },
    /// Explicit state change (play/pause, seek, new track, duration change).
    PlaybackState {
        playing: bool,
        duration_s: f64,
        buffering: bool,
    },
    /// Periodic position tick; the rate follows `PlaybackTickMode`.
    Position {
        position_s: f64,
        rate: f64,
        at_mono_ms: u64,
    },
    BufferingChanged(bool),
    AccentPaletteChanged {
        palette: Option<CoverPalette>,
        /// `Some` when the result belongs to a specific queue entry; the UI drops stale ones.
        track_id: Option<String>,
    },
}
