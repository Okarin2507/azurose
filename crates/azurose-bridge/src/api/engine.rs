//! Engine lifecycle, the attach stream, snapshots and the shared bridge error type.
//!
//! `init` mirrors `azurose-cli`'s host wiring (WP3.6): on Linux the real `MpvBackend` and
//! `LinuxPlatform`, everywhere else the silent backend and `NullPlatform`. The engine is
//! process-wide and idempotent, so the Android service or an iOS app delegate can initialise it
//! first; later calls return the running instance.
//!
//! The attach protocol is the one from the plan §3.2, performed by the engine in one call:
//! [`events`] uses [`Engine::attach`] (subscription first, snapshot second) and the stream's
//! **first item is the snapshot**, so no event between the call and the hand-off can be lost.
//! [`snapshot`] stays for ad-hoc reads.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use azurose_core::CoverPaths;
use azurose_core::backend::SilentBackend;
use azurose_core::platform::NullPlatform;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::snapshot::{
    AudioSnapshot, LibraryMeta, PlaybackSnapshot, QueueSnapshot, Snapshot,
};
use azurose_engine::{Engine, EngineOptions, engine_init_with};
use flutter_rust_bridge::frb;

use crate::api::event::{AccentDto, PaletteDto, PowerTierDto, StreamInfo};
use crate::api::player::QueueRefDto;
use crate::frb_generated::StreamSink;

pub use azurose_engine::protocol::snapshot::SourceSummary;
pub use azurose_engine::protocol::types::{
    BitPerfectKind, DeviceOption, DirectStatus, PlaybackTickMode, QueueScope, RepeatMode,
    SourceDescriptor, SourceKind, TrackRef,
};

/// Most rows any bridge page returns, whatever `limit` a Dart caller passes. The engine has the
/// same guard (`MAX_PAGE_LIMIT` 10 000); the bridge clamps harder so one Dart object stays small.
pub const MAX_PAGE_ROWS: u32 = 500;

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

/// Serialises `init`: the Dart isolate and a platform service (Android service, iOS delegate) can
/// race at startup, and both must report the winner's engine and backend.
static INIT_LOCK: Mutex<()> = Mutex::new(());

/// Monotonic id of the active event forwarder. A second `events` call retires the first.
static EVENTS_SUBSCRIBER: AtomicU64 = AtomicU64::new(0);
/// Set when `shutdown` was accepted. The coordinator emits `ShutdownComplete` just before it
/// exits, so the watch that `Engine::is_closed` reads flips a moment later; a call between the two
/// must still see a stopped engine.
static SHUTDOWN_REQUESTED: AtomicBool = AtomicBool::new(false);
static PANIC_HOOK: OnceLock<()> = OnceLock::new();

/// Whether the engine has stopped or will stop; a new `init` cannot revive it.
fn stopped(engine: &Engine) -> bool {
    SHUTDOWN_REQUESTED.load(Ordering::SeqCst) || engine.is_closed()
}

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
///
/// Idempotent and serialised: concurrent calls all return the first engine with `reused = true`.
/// Once the engine has shut down, a new `init` fails with `EngineClosed`; the process cannot
/// revive a stopped engine.
pub fn init(
    app_dir: Option<String>,
    silent_backend: bool,
    open_uris: Vec<String>,
) -> Result<BridgeInfo, BridgeError> {
    let _guard = INIT_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(engine) = ENGINE.get() {
        if stopped(engine) {
            return Err(BridgeError::engine_closed());
        }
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
    if ENGINE.set(Arc::clone(&engine)).is_err() {
        // Unreachable while every writer holds `INIT_LOCK`; keep the result correct anyway.
        let stored = ENGINE
            .get()
            .expect("the engine slot was set by another init");
        if stopped(stored) {
            return Err(BridgeError::engine_closed());
        }
        return Ok(BridgeInfo {
            app_dir: stored.app_dir().to_string_lossy().into_owned(),
            backend: *BACKEND.get().unwrap_or(&BridgeBackend::Silent),
            reused: true,
        });
    }
    let _ = BACKEND.set(backend);
    Ok(BridgeInfo {
        app_dir: engine.app_dir().to_string_lossy().into_owned(),
        backend,
        reused: false,
    })
}

/// The running engine, or `NotInitialized`.
pub(crate) fn engine() -> Result<Arc<Engine>, BridgeError> {
    let engine = ENGINE
        .get()
        .cloned()
        .ok_or_else(BridgeError::not_initialized)?;
    if stopped(&engine) {
        return Err(BridgeError::engine_closed());
    }
    Ok(engine)
}

/// Asks the coordinator for a consistent snapshot (plan §3.2).
///
/// Ad-hoc reads only: [`events`] already starts every stream with a snapshot, and a resync brings
/// a fresh one. Calling this by hand does not participate in that stream's `seq` filter.
pub async fn snapshot() -> Result<SnapshotDto, BridgeError> {
    let engine = engine()?;
    let snapshot = engine
        .snapshot()
        .await
        .map_err(|_| BridgeError::engine_closed())?;
    Ok(SnapshotDto::from_engine(&snapshot))
}

/// Streams the attached engine: a snapshot item first, then every event with a higher `seq`.
///
/// The attach is taken synchronously (the broadcast subscription exists before this function
/// returns), so no event emitted after the call is missing. The first item has
/// `kind == BridgeEventKind::snapshot` and carries the full state; the Dart projection store
/// applies it and then folds `kind == event` items, which are already filtered to
/// `seq > snapshot.seq`.
///
/// If the engine drops events for a lagging subscriber, the bridge re-attaches in that same task
/// and emits one `kind == resync` item with a fresh snapshot; Dart applies it and continues. No
/// extra call is needed. The stream ends when the sink is cancelled, the engine stops, or a newer
/// `events` call retires it.
pub fn events(sink: StreamSink<crate::api::event::BridgeEvent>) {
    let Ok(engine) = engine() else {
        let _ = sink.add_error(String::from(
            "the Azurose engine is not running; call init first",
        ));
        return;
    };
    let id = EVENTS_SUBSCRIBER.fetch_add(1, Ordering::SeqCst) + 1;
    // Take the subscription before returning: `attach` subscribes before its first await, and
    // this poll runs that far synchronously. The snapshot round-trip finishes on the engine
    // runtime, so no frb worker thread blocks.
    let started = crate::api::stream::start_attach(Arc::clone(&engine));
    let emitter = sink.clone();
    let task_engine = Arc::clone(&engine);
    let _task = engine.spawn(async move {
        let attached = match started {
            crate::api::stream::StartedAttach::Pending(future) => match future.await {
                Ok(attached) => attached,
                Err(err) => {
                    let _ = emitter.add_error(crate::api::stream::attach_error(err).message);
                    return;
                }
            },
            crate::api::stream::StartedAttach::Ready(attached) => *attached,
            crate::api::stream::StartedAttach::Failed(err) => {
                let _ = emitter.add_error(crate::api::stream::attach_error(err).message);
                return;
            }
        };
        let current = move || EVENTS_SUBSCRIBER.load(Ordering::SeqCst) == id;
        if let Err(err) =
            crate::api::stream::forward(task_engine, attached, current, |event| {
                emitter.add(event).is_ok()
            })
            .await
        {
            let _ = emitter.add_error(err.message);
        }
    });
}

pub(crate) fn send_or_closed(engine: &Arc<Engine>, command: Command) -> Result<(), BridgeError> {
    // `engine()` rejects a stopped engine before the caller does work, but a command may be sent
    // after an await (track resolution); check again so nothing reaches a dying coordinator.
    if !stopped(engine) && engine.send(command) {
        Ok(())
    } else {
        Err(BridgeError::engine_closed())
    }
}

/// Asks for a clean shutdown.
///
/// The coordinator stops accepting commands, flushes the persist worker and emits
/// `Engine::ShutdownComplete` just before it exits. Callers should wait for that event; every
/// bridge call after it fails with `EngineClosed`, and `init` cannot restart the engine in this
/// process.
pub fn shutdown() -> Result<(), BridgeError> {
    let engine = engine()?;
    if SHUTDOWN_REQUESTED.swap(true, Ordering::SeqCst) {
        return Err(BridgeError::engine_closed());
    }
    if engine.shutdown() {
        Ok(())
    } else {
        Err(BridgeError::engine_closed())
    }
}

/// The attach state: everything a fresh UI needs, with `seq`.
///
/// `seq` is the last event the snapshot folded in; events delivered after it have a higher one.
/// The snapshot also carries the last platform/audio values the engine announced (devices, Direct
/// status, stream info, colour scheme, tray, cover palette, power tier), so a late attach starts
/// with a complete UI instead of waiting for sporadic events.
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
    /// The last output device list (empty until the backend reports one).
    pub devices: Vec<DeviceOption>,
    /// The output chip data of the current audio path.
    pub direct_status: DirectStatus,
    /// The last YouTube Music stream info, when one was announced.
    pub stream_info: Option<StreamInfo>,
    /// The desktop colour-scheme preference: `true` = dark. `None` before the platform reports.
    pub system_dark: Option<bool>,
    /// Tray availability; `None` before the platform reports.
    pub tray_available: Option<bool>,
    /// The last cover palette (and the queue entry it belongs to).
    pub accent: Option<AccentDto>,
    /// The announced power tier; `None` until the platform reports one.
    pub power: Option<PowerTierDto>,
}

impl SnapshotDto {
    pub(crate) fn from_engine(snapshot: &Snapshot) -> Self {
        Self {
            seq: snapshot.seq,
            playback: PlaybackStateDto::from_engine(snapshot.playback.clone()),
            queue: QueueStateDto::from_engine(snapshot.queue.clone()),
            audio: AudioStateDto::from_engine(snapshot.audio.clone()),
            library_meta: LibraryMetaDto::from_engine(snapshot.library.clone()),
            settings_generation: snapshot.settings_generation,
            collections_generation: snapshot.collections_generation,
            stats_generation: snapshot.stats_generation,
            tick_mode: snapshot.tick_mode,
            devices: snapshot.devices.clone(),
            direct_status: snapshot.direct_status.clone(),
            stream_info: snapshot.stream_info.clone(),
            system_dark: snapshot.system_dark,
            tray_available: snapshot.tray_available,
            accent: snapshot.accent.as_ref().map(|accent| AccentDto {
                palette: accent.palette.map(PaletteDto::from),
                track_id: accent.track_id.clone(),
            }),
            power: snapshot.power.map(|power| PowerTierDto {
                profile: power.profile,
                tier: power.tier,
            }),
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

#[frb(mirror(BitPerfectKind))]
pub enum _BitPerfectKind {
    Unknown,
    Perfect,
    Direct,
    NotPerfect,
    Inactive,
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

#[frb(mirror(QueueScope))]
pub enum _QueueScope {
    All,
    PlayNext,
    Source,
}
