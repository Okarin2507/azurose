//! Engine lifecycle, snapshots, the event stream and the transport/queue commands.
//!
//! `init` mirrors `azurose-cli`'s host wiring (WP3.6): on Linux the real `MpvBackend` and
//! `LinuxPlatform`, everywhere else the silent backend and `NullPlatform`. The engine is
//! process-wide and idempotent, so the Android service or an iOS app delegate can initialise it
//! first; later calls return the running instance.
//!
//! The attach protocol is the one from the plan §3.2: Dart subscribes to [`events`], calls
//! [`snapshot`], applies it, and drops events whose `seq` is at or below `snapshot.seq`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use azurose_core::CoverPaths;
use azurose_core::backend::SilentBackend;
use azurose_core::library::LibraryStore;
use azurose_core::platform::NullPlatform;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::{audio, library as library_command, transport};
use azurose_engine::protocol::snapshot::{
    AudioSnapshot, LibraryMeta, PlaybackSnapshot, QueueSnapshot,
};
use azurose_engine::protocol::types::QueueRef;
use azurose_engine::{Engine, EngineOptions, engine_init_with};
use flutter_rust_bridge::frb;

use crate::frb_generated::StreamSink;

pub use azurose_engine::protocol::query::QueueSection;
pub use azurose_engine::protocol::snapshot::{Snapshot, SourceSummary};
pub use azurose_engine::protocol::types::{
    BitPerfectKind, PlaybackTickMode, QueueScope, RepeatMode, SourceDescriptor, SourceKind,
    TrackRef,
};

/// Why a bridge call did not complete.
///
/// Codes are stable across releases (§8): the Dart side may switch on them. `message` is for logs
/// and the error toast, never for control flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeErrorCode {
    /// `init` was not called (or returned an error) before this call.
    NotInitialized,
    /// The engine coordinator stopped; a new `init` cannot revive it in this process.
    EngineClosed,
    /// A query task failed or its runtime shut down mid-flight.
    QueryFailed,
    /// The caller abandoned the page (a newer event made it stale).
    QueryCancelled,
    /// `library.json` is missing, damaged and without a backup, or unreadable.
    LibraryUnavailable,
    /// None of the requested track ids exist in the library.
    NothingToPlay,
    /// The argument cannot be expressed as an engine command (NaN volume, non-finite seek, …).
    InvalidArgument,
    /// Anything else; `message` says what happened.
    Internal,
}

/// A bridge failure. `code` is the stable part; `message` is human-readable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeError {
    pub code: BridgeErrorCode,
    pub message: String,
}

impl BridgeError {
    pub(crate) fn new(code: BridgeErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::new(BridgeErrorCode::InvalidArgument, message)
    }

    pub(crate) fn not_initialized() -> Self {
        Self::new(
            BridgeErrorCode::NotInitialized,
            "the Azurose engine is not running; call init first",
        )
    }

    pub(crate) fn engine_closed() -> Self {
        Self::new(
            BridgeErrorCode::EngineClosed,
            "the Azurose engine has stopped",
        )
    }

    pub(crate) fn nothing_to_play() -> Self {
        Self::new(
            BridgeErrorCode::NothingToPlay,
            "none of the requested tracks are in the library",
        )
    }
}

impl std::fmt::Display for BridgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for BridgeError {}

impl From<azurose_engine::protocol::query::QueryError> for BridgeError {
    fn from(err: azurose_engine::protocol::query::QueryError) -> Self {
        use azurose_engine::protocol::query::QueryError;
        match err {
            QueryError::Closed => Self::engine_closed(),
            QueryError::Failed => Self::new(
                BridgeErrorCode::QueryFailed,
                "the query task failed (see native-error.log)",
            ),
            QueryError::Cancelled => Self::new(
                BridgeErrorCode::QueryCancelled,
                "the query was superseded before it ran",
            ),
        }
    }
}

/// The audio backend the bridge built at `init`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeBackend {
    /// The real desktop backend (`libmpv`, Direct ALSA, PipeWire bridge).
    Mpv,
    /// The silent backend: no audio, deterministic, used by tests and non-desktop hosts.
    Silent,
}

/// What `init` produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeInfo {
    /// The app data directory this process reads and writes (`~/.azurose` or `$AZUROSE_APPDIR`).
    pub app_dir: String,
    pub backend: BridgeBackend,
    /// This call found the engine already running and returned it.
    pub reused: bool,
}

/// The process-wide engine handle. `engine_init_with` keeps the authoritative `OnceLock`; this
/// mirror lets the bridge answer "is it running?" and hold the `Arc` for query calls.
static ENGINE: OnceLock<Arc<Engine>> = OnceLock::new();
static BACKEND: OnceLock<BridgeBackend> = OnceLock::new();

/// Monotonic id of the active event-forwarding thread. A second `events` call retires the first.
static EVENTS_SUBSCRIBER: AtomicU64 = AtomicU64::new(0);
static PANIC_HOOK: OnceLock<()> = OnceLock::new();

/// Installs the frb user utilities and the panic hook that appends to `native-error.log`.
///
/// frb calls this once when the Dart `RustLib` initialises. The hook chains to frb's own hook so
/// its backtrace capture still works; a panic therefore both reaches Dart's error handler and is
/// persisted (D-11).
#[frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_default_user_utils();
    PANIC_HOOK.get_or_init(|| {
        let inner = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            azurose_core::error_log::write("panic", &format!("{info}"));
            inner(info);
        }));
    });
}

/// Starts the engine, or returns the one already running.
///
/// `app_dir` comes from the host: `None` means `$AZUROSE_APPDIR` when set, else the platform
/// default. `silent_backend` forces the no-audio backend and `NullPlatform`, which is what the
/// Rust tests and a headless harness use; without it Linux gets `MpvBackend` + `LinuxPlatform`
/// exactly like the CLI host, and every other platform gets the silent backend because its
/// foreign backend arrives with uniffi later (P6/P9).
///
/// `open_uris` are the paths / URIs the process was launched with (cold open). The Linux runner
/// forwards them in P4.3; the single-instance socket is the runner's job, so the bridge uses
/// `LinuxPlatform::without_single_instance` like the CLI harness.
pub fn init(
    app_dir: Option<String>,
    silent_backend: bool,
    open_uris: Vec<String>,
) -> Result<BridgeInfo, BridgeError> {
    if let Some(engine) = ENGINE.get() {
        return Ok(BridgeInfo {
            app_dir: engine.app_dir().to_string_lossy().into_owned(),
            backend: *BACKEND.get().unwrap_or(&BridgeBackend::Silent),
            reused: true,
        });
    }

    let dir = match app_dir {
        Some(path) if !path.trim().is_empty() => PathBuf::from(path),
        _ => CoverPaths::app_dir(),
    };

    let backend = if cfg!(target_os = "linux") && !silent_backend {
        BridgeBackend::Mpv
    } else {
        BridgeBackend::Silent
    };

    #[cfg(target_os = "linux")]
    let options = if silent_backend {
        EngineOptions::new(Box::new(SilentBackend::new())).with_platform(Box::new(NullPlatform))
    } else {
        EngineOptions::new(Box::new(azurose_audio_mpv::backend::MpvBackend::new())).with_platform(
            Box::new(
                azurose_platform_linux::LinuxPlatform::without_single_instance(dir.clone(), &[]),
            ),
        )
    };

    #[cfg(not(target_os = "linux"))]
    let options = {
        let _ = silent_backend;
        EngineOptions::new(Box::new(SilentBackend::new())).with_platform(Box::new(NullPlatform))
    };

    let engine = engine_init_with(dir, options.with_open_uris(open_uris));
    let app_dir = engine.app_dir().to_string_lossy().into_owned();
    let reused = ENGINE.set(engine).is_err();
    let _ = BACKEND.set(backend);
    Ok(BridgeInfo {
        app_dir,
        backend,
        reused,
    })
}

/// The running engine, or `NotInitialized`.
pub(crate) fn engine() -> Result<Arc<Engine>, BridgeError> {
    ENGINE
        .get()
        .cloned()
        .ok_or_else(BridgeError::not_initialized)
}

/// Asks the coordinator for a consistent snapshot (plan §3.2, step 2).
pub async fn snapshot() -> Result<SnapshotDto, BridgeError> {
    let engine = engine()?;
    let snapshot = engine
        .snapshot()
        .await
        .map_err(|_| BridgeError::engine_closed())?;
    Ok(SnapshotDto::from_engine(snapshot))
}

/// Forwards every engine event to Dart until the stream is cancelled or the engine stops.
///
/// Call this **before** [`snapshot`]: events that arrive in between are buffered by the Dart
/// stream and dropped there when their `seq` is at or below the snapshot's. A lagging subscriber
/// gets a `resync_skipped` marker instead of a silent gap.
pub fn events(sink: StreamSink<crate::api::event::BridgeEvent>) {
    let Ok(engine) = engine() else {
        let _ = sink.add_error(String::from(
            "the Azurose engine is not running; call init first",
        ));
        return;
    };
    let id = EVENTS_SUBSCRIBER.fetch_add(1, Ordering::SeqCst) + 1;
    let thread_sink = sink.clone();
    let spawn = std::thread::Builder::new()
        .name("azurose-frb-events".to_owned())
        .spawn(move || {
            // The engine's own runtime is private; a current-thread runtime drives the broadcast
            // receiver here and is cheap because the thread only waits.
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            runtime.block_on(async move {
                let mut stream = engine.subscribe();
                loop {
                    if EVENTS_SUBSCRIBER.load(Ordering::SeqCst) != id {
                        break;
                    }
                    match stream.recv().await {
                        Ok(event) => {
                            if thread_sink.add(event.into()).is_err() {
                                break;
                            }
                        }
                        Err(azurose_engine::EventStreamError::ResyncRequired { skipped }) => {
                            if thread_sink
                                .add(crate::api::event::BridgeEvent::resync(skipped))
                                .is_err()
                            {
                                break;
                            }
                        }
                        Err(azurose_engine::EventStreamError::Closed) => break,
                    }
                }
            });
        });
    if spawn.is_err() {
        let _ = sink.add_error(String::from("could not start the event thread"));
    }
}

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
        EngineCommand::RescanLibrary => Command::Library(library_command::Command::Rescan),
        EngineCommand::CancelScan => Command::Library(library_command::Command::CancelScan),
    };
    send_or_closed(&engine, command)
}

pub(crate) fn send_or_closed(engine: &Arc<Engine>, command: Command) -> Result<(), BridgeError> {
    if engine.send(command) {
        Ok(())
    } else {
        Err(BridgeError::engine_closed())
    }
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
/// Only ids cross the FFI; the bridge resolves them against `library.json` in the album's stored
/// order, so the Dart side never holds a second copy of the library. Ids that no longer exist are
/// skipped; at least one must resolve.
pub fn play_source(
    source: SourceDescriptor,
    track_keys: Vec<String>,
    start: Option<u32>,
    shuffle: Option<bool>,
) -> Result<(), BridgeError> {
    let tracks = crate::api::library::playable_tracks(&track_keys)?;
    send_or_closed(
        &engine()?,
        Command::Transport(transport::Command::PlaySource {
            source,
            tracks,
            start,
            shuffle,
        }),
    )
}

/// Plays one album by its opaque [`crate::api::library::AlbumSummary::key`], in stored order.
pub fn play_album(
    album_key: String,
    start: Option<u32>,
    shuffle: Option<bool>,
) -> Result<(), BridgeError> {
    let (title, tracks) = crate::api::library::album_tracks(&album_key)?;
    if tracks.is_empty() {
        return Err(BridgeError::nothing_to_play());
    }
    let source = SourceDescriptor {
        kind: SourceKind::Album,
        title: Some(title),
        key: Some(album_key),
    };
    send_or_closed(
        &engine()?,
        Command::Transport(transport::Command::PlaySource {
            source,
            tracks,
            start,
            shuffle,
        }),
    )
}

/// Inserts tracks at the front of the user "Play next" section.
pub fn insert_play_next(track_keys: Vec<String>) -> Result<(), BridgeError> {
    let tracks = crate::api::library::playable_tracks(&track_keys)?;
    send_or_closed(
        &engine()?,
        Command::Transport(transport::Command::InsertPlayNext(tracks)),
    )
}

/// Appends tracks to the end of the user "Play next" section.
pub fn add_to_queue(track_keys: Vec<String>) -> Result<(), BridgeError> {
    let tracks = crate::api::library::playable_tracks(&track_keys)?;
    send_or_closed(
        &engine()?,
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

/// Asks for a clean shutdown; `Engine::ShutdownComplete` arrives as an event first.
pub fn shutdown() -> Result<(), BridgeError> {
    let engine = engine()?;
    if engine.shutdown() {
        Ok(())
    } else {
        Err(BridgeError::engine_closed())
    }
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

/// The attach state: everything a fresh UI needs, with `seq`.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotDto {
    pub seq: u64,
    pub playback: PlaybackStateDto,
    pub queue: QueueStateDto,
    pub audio: AudioStateDto,
    /// Library counts and generation.
    pub library_meta: LibraryMetaDto,
    /// Incremented with every `Settings::Saved`; refetch settings when it changes.
    pub settings_generation: u64,
    /// Incremented with every `Collections::Updated`; refetch with `collections`.
    pub collections_generation: u64,
    /// Incremented with every `Collections::StatsUpdated`; refetch with `stats`.
    pub stats_generation: u64,
    pub tick_mode: PlaybackTickMode,
}

impl SnapshotDto {
    fn from_engine(snapshot: Snapshot) -> Self {
        Self {
            seq: snapshot.seq,
            playback: PlaybackStateDto::from_engine(snapshot.playback),
            queue: QueueStateDto::from_engine(snapshot.queue),
            audio: AudioStateDto::from_engine(snapshot.audio),
            library_meta: LibraryMetaDto::from_engine(snapshot.library),
            settings_generation: snapshot.settings_generation,
            collections_generation: snapshot.collections_generation,
            stats_generation: snapshot.stats_generation,
            tick_mode: snapshot.tick_mode,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackStateDto {
    pub current: Option<TrackRef>,
    pub origin: Option<QueueRefDto>,
    pub playing: bool,
    pub position_s: f64,
    pub duration_s: f64,
    pub buffering: bool,
}

impl PlaybackStateDto {
    fn from_engine(state: PlaybackSnapshot) -> Self {
        Self {
            current: state.current,
            origin: state.origin.map(QueueRefDto::from_engine),
            playing: state.playing,
            position_s: state.position_s,
            duration_s: state.duration_s,
            buffering: state.buffering,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QueueStateDto {
    pub revision: u64,
    pub play_next_len: u32,
    pub play_next_pos: u32,
    pub source: SourceSummary,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub current: Option<QueueRefDto>,
    pub can_next: bool,
    pub can_previous: bool,
}

impl QueueStateDto {
    fn from_engine(state: QueueSnapshot) -> Self {
        Self {
            revision: state.revision,
            play_next_len: state.play_next_len,
            play_next_pos: state.play_next_pos,
            source: state.source,
            shuffle: state.shuffle,
            repeat: state.repeat,
            current: state.current.map(QueueRefDto::from_engine),
            can_next: state.can_next,
            can_previous: state.can_previous,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioStateDto {
    pub volume: f64,
    pub muted: bool,
    pub output_id: Option<String>,
    pub output_label: Option<String>,
    pub is_direct: bool,
    pub bit_perfect_kind: BitPerfectKind,
}

impl AudioStateDto {
    fn from_engine(state: AudioSnapshot) -> Self {
        Self {
            volume: state.volume,
            muted: state.muted,
            output_id: state.output_id,
            output_label: state.output_label,
            is_direct: state.is_direct,
            bit_perfect_kind: state.bit_perfect_kind,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryMetaDto {
    pub generation: u64,
    pub album_count: u32,
    pub track_count: u32,
    pub restored_from_backup: bool,
}

impl LibraryMetaDto {
    fn from_engine(meta: LibraryMeta) -> Self {
        Self {
            generation: meta.generation,
            album_count: meta.album_count,
            track_count: meta.track_count,
            restored_from_backup: meta.restored_from_backup,
        }
    }
}

/// Reads the library and resolves track ids to playable tracks.
///
/// The engine owns the loaded library and has no public "give me a `Track`" read (the paged
/// queries return row summaries), so playback commands that need `PlayableTrack` re-read
/// `library.json` here. The read happens on the frb worker thread, never on the Dart UI thread,
/// and keeps a second resident library out of the bridge.
pub(crate) fn load_library() -> Result<Vec<azurose_core::Album>, BridgeError> {
    LibraryStore::load().map_err(|err| {
        BridgeError::new(
            BridgeErrorCode::LibraryUnavailable,
            format!("could not read library.json: {err}"),
        )
    })
}

// ---------------------------------------------------------------------------------------------
// Mirrored engine types (the bridge uses them directly; no engine change is needed).
// ---------------------------------------------------------------------------------------------

#[frb(mirror(TrackRef))]
pub struct _TrackRef {
    pub key: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_s: f64,
    pub is_local: bool,
}

#[frb(mirror(SourceDescriptor))]
pub struct _SourceDescriptor {
    pub kind: SourceKind,
    pub title: Option<String>,
    pub key: Option<String>,
}

#[frb(mirror(SourceKind))]
pub enum _SourceKind {
    Album,
    Playlist,
    Artist,
    Liked,
    SmartPlaylist,
    Search,
    Library,
    Radio,
    Ytm,
    Unknown,
}

#[frb(mirror(SourceSummary))]
pub struct _SourceSummary {
    pub descriptor: SourceDescriptor,
    pub len: u32,
    pub cursor: u32,
}

#[frb(mirror(RepeatMode))]
pub enum _RepeatMode {
    Off,
    All,
    One,
}

#[frb(mirror(PlaybackTickMode))]
pub enum _PlaybackTickMode {
    Active,
    Unfocused,
    Paused,
}

#[frb(mirror(BitPerfectKind))]
pub enum _BitPerfectKind {
    Unknown,
    Perfect,
    Direct,
    NotPerfect,
    Inactive,
}

#[frb(mirror(QueueScope))]
pub enum _QueueScope {
    All,
    PlayNext,
    Source,
}
