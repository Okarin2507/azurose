//! The engine state snapshot used by the attach protocol.
//!
//! A client subscribes to `Event`s, calls `Snapshot`, applies it and drops buffered events with
//! `seq <= snapshot.seq`. The snapshot is built by the coordinator actor itself, so `seq` is the
//! last event emitted before the snapshot and every field is the state that event described.
//!
//! The snapshot holds scalars and identities only: queue lists, library contents, collections,
//! stats, settings structs and recaps are fetched with the paged queries (WP3.5,
//! [`crate::protocol::query`]).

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
    /// Incremented with every `Settings::Saved` event.
    pub settings_generation: u64,
    /// Incremented with every `Collections::Updated` event; fetch the data with the
    /// [`collections`](crate::Engine::collections) query.
    pub collections_generation: u64,
    /// Incremented with every `Collections::StatsUpdated` event; fetch the data with the
    /// [`stats`](crate::Engine::stats) query.
    pub stats_generation: u64,
    pub tick_mode: PlaybackTickMode,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlaybackSnapshot {
    /// Identity of the current track.
    pub current: Option<TrackRef>,
    /// Where that track sits in the queue; `None` when nothing is current.
    pub origin: Option<QueueRef>,
    pub playing: bool,
    pub position_s: f64,
    pub duration_s: f64,
    pub buffering: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct QueueSnapshot {
    pub revision: u64,
    pub play_next_len: u32,
    /// How many user "Play next" items have played.
    pub play_next_pos: u32,
    pub source: SourceSummary,
    pub shuffle: bool,
    /// Applies to the source section only (Repeat One loops the current track of either section).
    pub repeat: RepeatMode,
    /// The current track's position, same as `PlaybackSnapshot::origin`.
    pub current: Option<QueueRef>,
    pub can_next: bool,
    pub can_previous: bool,
}

/// The playback source: kind/title/key, its play-order length and its cursor.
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
    /// The direct (bit-perfect) path is active.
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
