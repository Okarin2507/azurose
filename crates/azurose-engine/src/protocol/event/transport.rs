//! Transport, queue and now-playing events.

use azurose_core::CoverPalette;

use super::super::types::{QueueRef, RepeatMode, TrackRef};

#[derive(Debug, Clone)]
pub enum Event {
    /// The queue changed. Lists are fetched with the paged queue query (WP3.5); the event only
    /// carries the revision and the counts.
    QueueChanged {
        revision: u64,
        play_next_len: u32,
        source_len: u32,
        play_next_pos: u32,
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
