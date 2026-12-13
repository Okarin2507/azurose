//! Transport, queue and playback commands.
//!
//! A command is fire-and-forget: its result arrives as an event. Commands that need
//! `PlayableTrack` values resolve library ids through the engine's published feed
//! ([`Engine::tracks_by_keys`], [`Engine::album_tracks`], [`Engine::scope_tracks`]) — the bridge
//! never re-reads `library.json`. Scope playback takes an artist key, playlist id or smart-playlist
//! id and builds the list in Rust (GAP-B1).
//!
//! `start` is an index into the track-key list the caller sent. Ids that no longer exist are
//! skipped, and the index is remapped to the resolved track's position; a start id that is gone is
//! an error, never a silent jump to a neighbouring track. The index addresses one *occurrence*, so
//! a repeated id starts at the occurrence the caller named, not at its first match.

use std::sync::Arc;

use azurose_core::PlayableTrack;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::{audio, transport};
use azurose_engine::protocol::types::QueueRef;
use azurose_engine::Engine;

use crate::api::engine::{
    engine, send_or_closed, BridgeError, PlaybackTickMode, QueueScope, SourceDescriptor, SourceKind,
};
use crate::api::library::{LibrarySort, TrackFilter, TrackScopeDto};

pub use azurose_engine::protocol::query::QueueSection;

/// Sends a payload-free command.
///
/// Commands that carry data have their own functions (`play_source`, `seek`, `set_volume`, …)
/// because a Dart data-carrying enum would need the `freezed` build step (plan §3.8, rule 8).
pub fn send(command: EngineCommand) -> Result<(), BridgeError> {
    let engine = engine()?;
    let command = match command {
        EngineCommand::TogglePlayPause => Command::Transport(transport::Command::TogglePlayPause),
        EngineCommand::Next => Command::Transport(transport::Command::Next),
        EngineCommand::Previous => Command::Transport(transport::Command::Previous),
        EngineCommand::ToggleShuffle => Command::Transport(transport::Command::ToggleShuffle),
        EngineCommand::CycleRepeat => Command::Transport(transport::Command::CycleRepeat),
        EngineCommand::ToggleMute => Command::Audio(audio::Command::ToggleMute),
        EngineCommand::RefreshDevices => Command::Audio(audio::Command::RefreshDevices),
        EngineCommand::RescanLibrary => {
            Command::Library(azurose_engine::protocol::command::library::Command::Rescan)
        }
        EngineCommand::CancelScan => {
            Command::Library(azurose_engine::protocol::command::library::Command::CancelScan)
        }
    };
    send_or_closed(&engine, command)
}

/// Seeks to an absolute position.
pub fn seek(seconds: f64) -> Result<(), BridgeError> {
    if !seconds.is_finite() {
        return Err(BridgeError::invalid("seek position must be finite"));
    }
    send_or_closed(
        &engine()?,
        Command::Transport(transport::Command::SeekSeconds(seconds.max(0.0))),
    )
}

/// Sets the linear volume (`0.0..=1.0`, clamped like the engine's own UI).
pub fn set_volume(volume: f64) -> Result<(), BridgeError> {
    if !volume.is_finite() {
        return Err(BridgeError::invalid("volume must be finite"));
    }
    send_or_closed(
        &engine()?,
        Command::Audio(audio::Command::SetVolume(volume.clamp(0.0, 1.0))),
    )
}

/// How often the engine emits position ticks; the app maps focus/lifecycle to this.
pub fn set_tick_mode(mode: PlaybackTickMode) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Transport(transport::Command::SetTickMode(mode)),
    )
}

/// Starts a new playback source from library track ids (the `key` of a track row).
///
/// Only ids cross the FFI; the engine resolves them against its published library feed in the
/// order given, so the Dart side never holds a second copy of the library. Ids that no longer
/// exist are skipped; at least one must resolve. A `start` id that is gone fails with
/// `NothingToPlay` instead of starting a different track.
pub async fn play_source(
    source: SourceDescriptor,
    track_keys: Vec<String>,
    start: Option<u32>,
    shuffle: Option<bool>,
) -> Result<(), BridgeError> {
    let engine = engine()?;
    let (tracks, start) = resolve_start(&engine, &track_keys, start).await?;
    send_or_closed(
        &engine,
        Command::Transport(transport::Command::PlaySource {
            source,
            tracks,
            start,
            shuffle,
        }),
    )
}

/// Plays one album by its opaque [`crate::api::library::AlbumSummary::key`], in stored order.
pub async fn play_album(
    album_key: String,
    start: Option<u32>,
    shuffle: Option<bool>,
) -> Result<(), BridgeError> {
    let engine = engine()?;
    let (title, tracks) = resolve_album(&engine, &album_key).await?;
    if let Some(index) = start
        && index as usize >= tracks.len()
    {
        return Err(BridgeError::invalid(
            "the start index is past the end of the album",
        ));
    }
    let source = SourceDescriptor {
        kind: SourceKind::Album,
        title: Some(title),
        key: Some(album_key),
    };
    send_or_closed(
        &engine,
        Command::Transport(transport::Command::PlaySource {
            source,
            tracks,
            start,
            shuffle,
        }),
    )
}
/// Starts playback of a key-based scope (artist, playlist, smart playlist, favorites, album, the
/// whole library, the Albums tab grid or an explicit album selection), building the track list in
/// Rust (GAP-B1).
///
/// `sort` is the Tracks-page order, or `None` for the natural order (album stored order, artist
/// albums oldest first, collection order). `filter` applies to library scopes; playlists,
/// favorites, smart playlists, `Albums` and `AlbumKeys` keep their own order. A `start` index
/// addresses the resolved list and is rejected when it is past its end.
pub async fn play_scope(
    scope: TrackScopeDto,
    sort: Option<LibrarySort>,
    filter: TrackFilter,
    start: Option<u32>,
    shuffle: Option<bool>,
) -> Result<(), BridgeError> {
    let engine = engine()?;
    let resolved = engine.scope_tracks(scope.to_engine()?, sort, filter).await?;
    if resolved.tracks.is_empty() {
        return Err(BridgeError::nothing_to_play());
    }
    if let Some(index) = start
        && index as usize >= resolved.tracks.len()
    {
        return Err(BridgeError::invalid(
            "the start index is past the end of the scope",
        ));
    }
    send_or_closed(
        &engine,
        Command::Transport(transport::Command::PlaySource {
            source: resolved.source,
            tracks: resolved.tracks,
            start,
            shuffle,
        }),
    )
}

/// Inserts a key-based scope at the front of the user "Play next" section (GAP-B1).
pub async fn insert_play_next_scope(
    scope: TrackScopeDto,
    sort: Option<LibrarySort>,
    filter: TrackFilter,
) -> Result<(), BridgeError> {
    let engine = engine()?;
    let resolved = engine.scope_tracks(scope.to_engine()?, sort, filter).await?;
    if resolved.tracks.is_empty() {
        return Err(BridgeError::nothing_to_play());
    }
    send_or_closed(
        &engine,
        Command::Transport(transport::Command::InsertPlayNext(resolved.tracks)),
    )
}

/// Appends a key-based scope to the end of the user "Play next" section (GAP-B1).
pub async fn add_scope_to_queue(
    scope: TrackScopeDto,
    sort: Option<LibrarySort>,
    filter: TrackFilter,
) -> Result<(), BridgeError> {
    let engine = engine()?;
    let resolved = engine.scope_tracks(scope.to_engine()?, sort, filter).await?;
    if resolved.tracks.is_empty() {
        return Err(BridgeError::nothing_to_play());
    }
    send_or_closed(
        &engine,
        Command::Transport(transport::Command::InsertIntoQueue(resolved.tracks)),
    )
}
/// Inserts one album, in stored order, at the front of the user "Play next" section.
pub async fn insert_play_next_album(album_key: String) -> Result<(), BridgeError> {
    let engine = engine()?;
    let (_, tracks) = resolve_album(&engine, &album_key).await?;
    send_or_closed(
        &engine,
        Command::Transport(transport::Command::InsertPlayNext(tracks)),
    )
}
/// Appends one album, in stored order, to the end of the user "Play next" section.
pub async fn add_album_to_queue(album_key: String) -> Result<(), BridgeError> {
    let engine = engine()?;
    let (_, tracks) = resolve_album(&engine, &album_key).await?;
    send_or_closed(
        &engine,
        Command::Transport(transport::Command::InsertIntoQueue(tracks)),
    )
}
/// Resolves an opaque album key into its display title and stored-order tracks.
async fn resolve_album(
    engine: &Arc<Engine>,
    album_key: &str,
) -> Result<(String, Vec<PlayableTrack>), BridgeError> {
    let (title, _artist) = album_key
        .split_once('\u{1f}')
        .ok_or_else(|| BridgeError::invalid("the album key is not an engine album key"))?;
    let tracks = engine.album_tracks(album_key.to_owned()).await?;
    if tracks.is_empty() {
        return Err(BridgeError::nothing_to_play());
    }
    Ok((title.to_owned(), tracks))
}

/// Inserts tracks at the front of the user "Play next" section.
pub async fn insert_play_next(track_keys: Vec<String>) -> Result<(), BridgeError> {
    let engine = engine()?;
    let tracks = resolve_tracks(&engine, &track_keys).await?;
    send_or_closed(
        &engine,
        Command::Transport(transport::Command::InsertPlayNext(tracks)),
    )
}

/// Appends tracks to the end of the user "Play next" section.
pub async fn add_to_queue(track_keys: Vec<String>) -> Result<(), BridgeError> {
    let engine = engine()?;
    let tracks = resolve_tracks(&engine, &track_keys).await?;
    send_or_closed(
        &engine,
        Command::Transport(transport::Command::InsertIntoQueue(tracks)),
    )
}

/// Removes one queue row.
pub fn remove_from_queue(section: QueueSectionDto, index: u32) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Transport(transport::Command::RemoveFromQueue(
            QueueRefDto { section, index }.to_engine(),
        )),
    )
}

/// Moves one queue row inside its section or across the two sections.
pub fn move_in_queue(from: QueueRefDto, to: QueueRefDto) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Transport(transport::Command::MoveInQueue {
            from: from.to_engine(),
            to: to.to_engine(),
        }),
    )
}

/// Clears the whole queue, only "Play next", or only the playback source.
pub fn clear_queue(scope: QueueScope) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Transport(transport::Command::ClearQueue(scope)),
    )
}

/// Jumps to a queue row and starts it.
pub fn jump_to_queue(section: QueueSectionDto, index: u32) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Transport(transport::Command::JumpToQueue(
            QueueRefDto { section, index }.to_engine(),
        )),
    )
}

/// Resolves `keys` in order and remaps `start` to its position in the resolved list.
///
/// `play_source` start indices address *occurrences*, not unique ids: the same id may appear
/// twice, and a missing id before the requested one shifts the resolved position. The position
/// is therefore counted over the prefix only, mirroring how [`Engine::tracks_by_keys`] skips
/// missing ids while preserving request order.
async fn resolve_start(
    engine: &Arc<Engine>,
    keys: &[String],
    start: Option<u32>,
) -> Result<(Vec<PlayableTrack>, Option<u32>), BridgeError> {
    if keys.is_empty() {
        return Err(BridgeError::nothing_to_play());
    }
    let start_index = match start {
        None => None,
        Some(index) => {
            let index = index as usize;
            if index >= keys.len() {
                return Err(BridgeError::invalid(
                    "the start index is past the end of the list",
                ));
            }
            Some(index)
        }
    };
    let tracks = engine.tracks_by_keys(keys).await?;
    if tracks.is_empty() {
        return Err(BridgeError::nothing_to_play());
    }
    let start = match start_index {
        None => None,
        Some(index) => {
            // Count the resolved entries before `index`: missing ids consume no resolved slot,
            // and repeated ids stay distinct occurrences.
            let mut resolved = tracks.iter().peekable();
            let position = keys[..index]
                .iter()
                .filter(|candidate| {
                    resolved
                        .next_if(|track| track.runtime_key() == candidate.as_str())
                        .is_some()
                })
                .count();
            tracks
                .get(position)
                .filter(|track| track.runtime_key() == keys[index].as_str())
                .ok_or_else(BridgeError::nothing_to_play)?;
            Some(position as u32)
        }
    };
    Ok((tracks, start))
}

/// Resolves every id, erroring when none of them exists any more.
async fn resolve_tracks(
    engine: &Arc<Engine>,
    keys: &[String],
) -> Result<Vec<PlayableTrack>, BridgeError> {
    if keys.is_empty() {
        return Err(BridgeError::nothing_to_play());
    }
    let tracks = engine.tracks_by_keys(keys).await?;
    if tracks.is_empty() {
        return Err(BridgeError::nothing_to_play());
    }
    Ok(tracks)
}

/// A payload-free command for [`send`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineCommand {
    TogglePlayPause,
    Next,
    Previous,
    ToggleShuffle,
    CycleRepeat,
    ToggleMute,
    RefreshDevices,
    RescanLibrary,
    CancelScan,
}

/// Which queue section a row index belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueSectionDto {
    PlayNext,
    Source,
}

impl QueueSectionDto {
    pub(crate) fn to_engine(self) -> QueueSection {
        match self {
            Self::PlayNext => QueueSection::PlayNext,
            Self::Source => QueueSection::Source,
        }
    }
}

/// A row in the two-section queue: the section plus the index inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueRefDto {
    pub section: QueueSectionDto,
    pub index: u32,
}

impl QueueRefDto {
    pub(crate) fn from_engine(reference: QueueRef) -> Self {
        match reference {
            QueueRef::PlayNext(index) => Self {
                section: QueueSectionDto::PlayNext,
                index,
            },
            QueueRef::Source(index) => Self {
                section: QueueSectionDto::Source,
                index,
            },
        }
    }

    pub(crate) fn to_engine(self) -> QueueRef {
        match self.section {
            QueueSectionDto::PlayNext => QueueRef::PlayNext(self.index),
            QueueSectionDto::Source => QueueRef::Source(self.index),
        }
    }
}
