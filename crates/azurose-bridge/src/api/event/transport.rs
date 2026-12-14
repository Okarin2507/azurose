//! Transport, queue and now-playing events.

use azurose_engine::protocol::event::transport as transport_events;

use crate::api::engine::{RepeatMode, SourceSummary, TrackRef};
use crate::api::player::QueueRefDto;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TransportEventKind {
    #[default]
    QueueChanged,
    CurrentChanged,
    PlaybackState,
    Position,
    BufferingChanged,
    AccentPaletteChanged,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TransportEvent {
    pub kind: TransportEventKind,
    pub queue: Option<QueueChangedDto>,
    /// `CurrentChanged`: `None` means playback stopped / the track was cleared.
    pub current: Option<TrackRef>,
    pub playback: Option<PlaybackChangedDto>,
    pub position: Option<PositionTickDto>,
    pub buffering: Option<bool>,
    pub accent: Option<AccentDto>,
}

impl TransportEvent {
    fn new(kind: TransportEventKind) -> Self {
        Self {
            kind,
            ..Self::default()
        }
    }
}

impl From<transport_events::Event> for TransportEvent {
    fn from(event: transport_events::Event) -> Self {
        use transport_events::Event as E;
        match event {
            E::QueueChanged {
                revision,
                play_next_len,
                source_len,
                play_next_pos,
                upcoming_source_start,
                source_cursor,
                source,
                current,
                shuffle,
                repeat,
                can_next,
                can_previous,
            } => Self {
                queue: Some(QueueChangedDto {
                    revision,
                    play_next_len,
                    source_len,
                    play_next_pos,
                    upcoming_source_start,
                    source_cursor,
                    source,
                    current: current.map(QueueRefDto::from_engine),
                    shuffle,
                    repeat,
                    can_next,
                    can_previous,
                }),
                ..Self::new(TransportEventKind::QueueChanged)
            },
            E::CurrentChanged { track } => Self {
                current: track,
                ..Self::new(TransportEventKind::CurrentChanged)
            },
            E::PlaybackState {
                playing,
                duration_s,
                buffering,
            } => Self {
                playback: Some(PlaybackChangedDto {
                    playing,
                    duration_s,
                    buffering,
                }),
                ..Self::new(TransportEventKind::PlaybackState)
            },
            E::Position {
                position_s,
                rate,
                at_mono_ms,
            } => Self {
                position: Some(PositionTickDto {
                    position_s,
                    rate,
                    at_mono_ms,
                }),
                ..Self::new(TransportEventKind::Position)
            },
            E::BufferingChanged(buffering) => Self {
                buffering: Some(buffering),
                ..Self::new(TransportEventKind::BufferingChanged)
            },
            E::AccentPaletteChanged { palette, track_id } => Self {
                accent: Some(AccentDto {
                    palette: palette.map(PaletteDto::from),
                    track_id,
                }),
                ..Self::new(TransportEventKind::AccentPaletteChanged)
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QueueChangedDto {
    pub revision: u64,
    pub play_next_len: u32,
    pub source_len: u32,
    pub play_next_pos: u32,
    /// First upcoming source index (see engine `QueueSnapshot`).
    pub upcoming_source_start: u32,
    /// The source cursor, when the engine reported one separately.
    pub source_cursor: Option<u32>,
    /// The full source summary (descriptor/len/cursor), when present.
    pub source: Option<SourceSummary>,
    pub current: Option<QueueRefDto>,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub can_next: bool,
    pub can_previous: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaybackChangedDto {
    pub playing: bool,
    pub duration_s: f64,
    pub buffering: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PositionTickDto {
    pub position_s: f64,
    pub rate: f64,
    /// Monotonic clock (ms) the position was measured at; Dart interpolates from here.
    pub at_mono_ms: u64,
}

/// The current cover palette, with the queue entry it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccentDto {
    /// `None` when the cover has no usable palette; the UI keeps the default scheme.
    pub palette: Option<PaletteDto>,
    /// The queue entry the palette belongs to, so a late result is dropped.
    pub track_id: Option<String>,
}

/// A cover palette packed as `0xRRGGBB` (Dart builds the `Color` from it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteDto {
    pub accent: u32,
    pub glow: u32,
    pub vivid: bool,
}

impl From<azurose_core::CoverPalette> for PaletteDto {
    fn from(palette: azurose_core::CoverPalette) -> Self {
        let pack = |c: [u8; 3]| (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]);
        Self {
            accent: pack(palette.accent),
            glow: pack(palette.glow),
            vivid: palette.vivid,
        }
    }
}
