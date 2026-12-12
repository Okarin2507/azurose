//! Transport and queue commands.

use azurose_core::PlayableTrack;

use super::super::types::{PlaybackTickMode, QueueRef, QueueScope, SourceDescriptor};

#[derive(Debug, Clone)]
pub enum Command {
    /// Change how often periodic position ticks are sent (desktop window lifecycle).
    SetTickMode(PlaybackTickMode),
    /// Start playing a new source. The user "Play next" section is kept.
    PlaySource {
        source: SourceDescriptor,
        tracks: Vec<PlayableTrack>,
        /// Index in `tracks` to start from; `None` starts at the beginning.
        start: Option<u32>,
        /// Force shuffle on or off for the new source; `None` keeps the current mode.
        shuffle: Option<bool>,
    },
    /// Insert tracks at the front of the user "Play next" section.
    InsertPlayNext(Vec<PlayableTrack>),
    /// Append tracks to the end of the user "Play next" section.
    InsertIntoQueue(Vec<PlayableTrack>),
    RemoveFromQueue(QueueRef),
    /// Reorder within one section; cross-section moves are rejected until WP4.9.
    MoveInQueue {
        from: QueueRef,
        to: QueueRef,
    },
    ClearQueue(QueueScope),
    JumpToQueue(QueueRef),
    TogglePlayPause,
    Next,
    Previous,
    ToggleShuffle,
    CycleRepeat,
    SeekSeconds(f64),
}
