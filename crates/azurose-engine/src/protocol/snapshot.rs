//! The engine state snapshot used by the attach protocol.
//!
//! A client subscribes to `Event`s, calls `Snapshot`, applies it and drops buffered events with
//! `seq <= snapshot.seq`. The snapshot therefore holds scalars and identities only: queue lists,
//! library contents, settings and recaps are fetched with the paged queries (WP3.5).

use super::types::{
    BitPerfectKind, PlaybackTickMode, QueueRef, RepeatMode, SourceDescriptor, TrackRef,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    /// Sequence number of the last event folded into this snapshot.
    pub seq: u64,
    pub playback: PlaybackSnapshot,
    pub queue: QueueSnapshot,
    pub audio: AudioSnapshot,
    pub library: LibraryMeta,
    pub settings_generation: u64,
    pub tick_mode: PlaybackTickMode,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlaybackSnapshot {
    pub current: Option<TrackRef>,
    /// Where the current source came from.
    pub origin: Option<SourceDescriptor>,
    pub playing: bool,
    pub position_s: f64,
    pub duration_s: f64,
    pub buffering: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct QueueSnapshot {
    pub revision: u64,
    pub play_next_len: u32,
    pub play_next_pos: u32,
    pub source: SourceSummary,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub current: Option<QueueRef>,
    pub can_next: bool,
    pub can_previous: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SourceSummary {
    pub descriptor: SourceDescriptor,
    pub len: u32,
    pub cursor: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct AudioSnapshot {
    pub volume: f64,
    pub muted: bool,
    pub output_id: Option<String>,
    pub output_label: Option<String>,
    pub is_direct: bool,
    pub bit_perfect_kind: BitPerfectKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryMeta {
    pub generation: u64,
    pub album_count: u32,
    pub track_count: u32,
    pub restored_from_backup: bool,
}
