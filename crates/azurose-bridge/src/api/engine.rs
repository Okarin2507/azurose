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
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use azurose_core::CoverPaths;
use azurose_core::backend::SilentBackend;
use azurose_core::platform::NullPlatform;
use azurose_engine::protocol::Command;
use azurose_engine::{Engine, EngineOptions, engine_init_with};
use flutter_rust_bridge::frb;

use crate::api::snapshot::SnapshotDto;
use crate::frb_generated::StreamSink;

pub use azurose_engine::protocol::snapshot::SourceSummary;
pub use azurose_engine::protocol::types::{
    ArtistPictureInfo, BitPerfectKind, BitPerfectReason, DeviceOption, DirectStatus, LyricSaveMode,
    LyricsSaveTarget, PlaybackTickMode, QueueScope, RepeatMode, SourceDescriptor, SourceKind,
    TrackRef, UndoKind,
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
    /// An online lookup (lyrics, covers, playlist link) failed; `message` says what happened
    /// (no providers enabled, rate-limited, playlist private, …).
    OnlineFailed,
    /// Anything else; `message` says what happened.
    Internal,
    /// The system folder picker is unavailable (no FileChooser portal on
    /// Linux); `message` says what the platform reported. Separate from
    /// `Internal` so the UI can say the picker is unavailable instead of
    /// offering a retry that cannot work (WP5.13 review).
    FolderPickerUnavailable,
    /// This build was compiled without YouTube Music support (the `ytm` feature is off).
    YtmDisabled,
    /// The action requires a signed-in YouTube Music account.
    YtmNotSignedIn,
    /// The YouTube Music session expired or was rejected; the engine has been told to clear it.
    YtmAuthExpired,
    /// The network could not reach YouTube Music.
    YtmOffline,
    /// The platform does not support this YouTube Music action (for example browser launch off
    /// Linux).
    YtmUnsupported,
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

impl From<azurose_engine::protocol::query::OnlineLookupError> for BridgeError {
    fn from(err: azurose_engine::protocol::query::OnlineLookupError) -> Self {
        use azurose_engine::protocol::query::OnlineLookupError;
        match err {
            OnlineLookupError::InvalidQuery => Self::invalid(err.to_string()),
            err => Self::new(BridgeErrorCode::OnlineFailed, err.to_string()),
        }
    }
}

impl From<azurose_engine::protocol::query::PlaylistLinkImportError> for BridgeError {
    fn from(err: azurose_engine::protocol::query::PlaylistLinkImportError) -> Self {
        use azurose_engine::protocol::query::PlaylistLinkImportError;
        match err {
            PlaylistLinkImportError::InvalidUrl => Self::invalid(err.to_string()),
            err => Self::new(BridgeErrorCode::OnlineFailed, err.to_string()),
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
    /// A platform foreign backend supplied through uniffi (WP6.2): Media3/ExoPlayer on
    /// Android, AVAudioEngine on iOS. It is adopted only when the host registered one before
    /// the engine started (see `uniffi_api::engine::engine_register_backend`).
    Foreign,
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
    crate::logging::init_logging();
    flutter_rust_bridge::setup_backtrace();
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
/// exactly like the CLI host, and every other platform gets the silent backend unless a
/// foreign backend was registered through uniffi first (WP6.2: Android registers its Media3
/// backend from the plugin, then Dart's `init` adopts it — one engine either way).
///
/// `open_uris` are the paths / URIs the process was launched with (cold open). The Linux
/// runner's pre-init owns the single-instance socket (a second launch exits there), so the
/// bridge builds `LinuxPlatform::without_single_instance` and instead drains the pre-init
/// queue: launches forwarded before `init` merge into the cold-open list, and a forwarder
/// thread injects later ones as engine platform events (WP5.8).
///
/// Idempotent and serialised: concurrent calls all return the first engine with `reused = true`.
/// Once the engine has shut down, a new `init` fails with `EngineClosed`; the process cannot
/// revive a stopped engine.
pub fn init(
    app_dir: Option<String>,
    silent_backend: bool,
    open_uris: Vec<String>,
) -> Result<BridgeInfo, BridgeError> {
    init_bridge(app_dir, move |dir| {
        // The host wiring, exactly as `azurose-cli` builds it on Linux. Everywhere else the
        // silent backend unless a foreign (uniffi) backend was registered first (WP6.2): the
        // Android plugin registers its Media3 backend from `onAttachedToEngine`, which runs
        // before Dart's first `init`, and the media service registers the same singleton when
        // it starts the engine itself. A registered backend also wins over the silent fallback
        // on Linux, so a headless test can drive the foreign path; the non-silent desktop
        // branch keeps mpv and never looks at the registry.
        #[cfg(target_os = "linux")]
        let pair = if silent_backend {
            match crate::uniffi_api::engine::take_registered_backend() {
                Some(backend) => (
                    EngineOptions::new(backend).with_external_feed_expected(true),
                    BridgeBackend::Foreign,
                ),
                None => (
                    EngineOptions::new(Box::new(SilentBackend::new()))
                        .with_platform(Box::new(NullPlatform)),
                    BridgeBackend::Silent,
                ),
            }
        } else {
            (
                EngineOptions::new(Box::new(azurose_audio_mpv::backend::MpvBackend::new()))
                    .with_platform(Box::new(
                        azurose_platform_linux::LinuxPlatform::without_single_instance(
                            dir.clone(),
                            &[],
                        ),
                    )),
                BridgeBackend::Mpv,
            )
        };
        #[cfg(target_os = "windows")]
        let pair = if silent_backend {
            match crate::uniffi_api::engine::take_registered_backend() {
                Some(backend) => (
                    EngineOptions::new(backend).with_external_feed_expected(true),
                    BridgeBackend::Foreign,
                ),
                None => (
                    EngineOptions::new(Box::new(SilentBackend::new()))
                        .with_platform(Box::new(NullPlatform)),
                    BridgeBackend::Silent,
                ),
            }
        } else {
            let _ = &dir; // `WindowsPlatform` adopts `dir` in WP8.3
            (
                EngineOptions::new(Box::new(azurose_audio_mpv::backend::MpvBackend::new()))
                    .with_platform(Box::new(NullPlatform)),
                BridgeBackend::Mpv,
            )
        };
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        let pair = {
            let _ = silent_backend;
            let _ = &dir; // only the Linux/Windows branches build a desktop platform from `dir`
            match crate::uniffi_api::engine::take_registered_backend() {
                Some(backend) => (
                    EngineOptions::new(backend).with_external_feed_expected(true),
                    BridgeBackend::Foreign,
                ),
                None => (
                    EngineOptions::new(Box::new(SilentBackend::new()))
                        .with_platform(Box::new(NullPlatform)),
                    BridgeBackend::Silent,
                ),
            }
        };
        let (options, backend) = pair;
        // A second launch can land between pre-init and here; its paths join the cold open.
        // A bare Raise this early needs no injection: the window is being shown anyway.
        #[cfg(target_os = "linux")]
        let open_uris = {
            let mut open_uris = open_uris;
            for command in crate::preinit::take_forwarded_commands() {
                if let azurose_platform_linux::SingleInstanceCommand::OpenUris(uris) = command {
                    open_uris.extend(uris);
                }
            }
            open_uris
        };
        // WP6.4: adopt a pre-registered Android opener (plugin attach ran first).
        let options = options
            .with_open_uris(open_uris)
            .with_uri_opener(crate::uniffi_api::library_feed::take_registered_uri_opener());
        (options, backend)
    })
}

/// The shared idempotent start behind [`init`] (frb) and `engine_init` (uniffi, WP6.2).
///
/// Both faces funnel here so the process has exactly one bridge engine slot: whichever host
/// (Flutter UI, Android service, iOS delegate) calls first wins, later calls return the same
/// engine with `reused = true`, and a stopped engine can never be revived. `make_options`
/// runs only when no engine is running yet, under the init lock, so a registered foreign
/// backend is consumed exactly once and by the winner.
pub(crate) fn init_bridge(
    app_dir: Option<String>,
    make_options: impl FnOnce(PathBuf) -> (EngineOptions, BridgeBackend),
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

    let (options, backend) = make_options(dir.clone());
    let engine = engine_init_with(dir, options);
    #[cfg(target_os = "linux")]
    crate::preinit::spawn_forwarded_launch_forwarder(&engine);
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
    // WP6.4: a library feed pushed before the engine started applies to the fresh engine.
    if let Some(feed) = crate::uniffi_api::library_feed::take_registered_feed() {
        let _ = engine.send(Command::Library(
            azurose_engine::protocol::command::library::Command::SetExternalFeed(
                azurose_engine::protocol::command::library::ExternalFeedUpdate(feed),
            ),
        ));
    }
    // An opener registered while this start was in flight (after the options take) is
    // adopted the same way instead of being parked forever.
    if let Some(opener) = crate::uniffi_api::library_feed::take_registered_uri_opener() {
        let _ = engine.send(Command::Library(
            azurose_engine::protocol::command::library::Command::SetUriOpener(
                azurose_engine::protocol::command::library::UriOpenerUpdate(opener),
            ),
        ));
    }
    Ok(BridgeInfo {
        app_dir: engine.app_dir().to_string_lossy().into_owned(),
        backend,
        reused: false,
    })
}

/// Identity of the running engine as an opaque id (0 before `init`).
///
/// The Dart face of the WP6.2 one-engine check (D-12/V-01): `init` from Dart and `engine_init`
/// from Kotlin must return the same id, because both funnel through [`init_bridge`] into the
/// one `azurose_engine` singleton. Log it next to the uniffi `engine_instance_id` value; the
/// numbers are the `Arc<Engine>` address in this process and are only comparable within it.
pub fn instance_id() -> u64 {
    engine_ptr()
}

/// The bridge engine slot as a raw id, or 0 when no engine was ever started through the bridge.
pub(crate) fn engine_ptr() -> u64 {
    ENGINE
        .get()
        .map_or(0, |engine| Arc::as_ptr(engine) as usize as u64)
}

/// Whether a bridge-inited engine exists and has not stopped.
pub(crate) fn is_running() -> bool {
    engine().is_ok()
}

/// The running engine, if one is up (the uniffi register/set twins park instead).
pub(crate) fn engine_opt() -> Option<Arc<Engine>> {
    engine().ok()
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
/// `events` call retires it. A call against an already stopped engine yields one
/// `kind == engineStopped` item (not an error), so a host that attached after an early SIGTERM can
/// still take its clean-exit path.
pub fn events(sink: StreamSink<crate::api::event::BridgeEvent>) {
    let Some(engine) = ENGINE.get().cloned() else {
        let _ = sink.add_error(String::from(
            "the Azurose engine is not running; call init first",
        ));
        return;
    };
    let emitter = sink.clone();
    let errors = emitter.clone();
    let _task = start_events(
        engine,
        move |event| emitter.add(event).is_ok(),
        move |message| {
            let _ = errors.add_error(message);
        },
    );
}

/// Starts the `events()` stream for `engine` and returns its forwarder task.
///
/// The terminal branch lives here so a unit test can drive the exact code `events()` uses without
/// constructing an frb `StreamSink`: a stopped engine emits one `EngineStopped` item and returns
/// `None`; a live engine returns the spawned forwarder.
pub(crate) fn start_events(
    engine: Arc<Engine>,
    mut emit: impl FnMut(crate::api::event::BridgeEvent) -> bool + Send + 'static,
    mut on_error: impl FnMut(String) + Send + 'static,
) -> Option<tokio::task::JoinHandle<()>> {
    // A stopped engine is not an error for the stream: it is the terminal `engineStopped` item
    // that lets the app quit cleanly (an early SIGTERM can land before Dart ever attached). A
    // shutdown that is merely requested but still flushing keeps the live attach path; the
    // terminal item follows only once `is_closed()` is true.
    let started = match crate::api::stream::start_stream(&engine) {
        crate::api::stream::StreamStart::Terminal(event) => {
            let _ = emit(*event);
            return None;
        }
        crate::api::stream::StreamStart::Attach(started) => started,
    };
    let subscription = crate::api::stream::Subscription::new();
    let task_engine = Arc::clone(&engine);
    Some(engine.spawn(async move {
        let attached = match started {
            crate::api::stream::StartedAttach::Pending(future) => match future.await {
                Ok(attached) => attached,
                // Shutdown between `events()` and the snapshot reply: deliver the terminal item.
                Err(azurose_engine::AttachError::Closed) => {
                    let _ = emit(crate::api::event::BridgeEvent::engine_stopped());
                    return;
                }
                Err(err) => {
                    on_error(crate::api::stream::attach_error(err).message);
                    return;
                }
            },
            crate::api::stream::StartedAttach::Ready(attached) => *attached,
            crate::api::stream::StartedAttach::Failed(azurose_engine::AttachError::Closed) => {
                let _ = emit(crate::api::event::BridgeEvent::engine_stopped());
                return;
            }
            crate::api::stream::StartedAttach::Failed(err) => {
                on_error(crate::api::stream::attach_error(err).message);
                return;
            }
        };
        if let Err(err) = crate::api::stream::forward(task_engine, attached, subscription, emit).await {
            on_error(err.message);
        }
    }))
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

/// Restores the state before the last undoable edit (remove/clear/move in the queue, delete of a
/// playlist), if `token` still names the live journal slot.
///
/// The engine emits `UndoAvailable` when a slot opens and `UndoExpired` when it goes away; pass
/// the token from that event. A stale token is refused and never touches a newer edit.
pub fn undo(token: u64) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Engine(azurose_engine::protocol::command::engine::Command::Undo {
            token,
        }),
    )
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
    pub codec: String,
    pub sample_rate: i32,
    pub bits_per_sample: i32,
    pub bitrate_kbps: i32,
    pub album_key: Option<String>,
    pub artist_key: Option<String>,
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

#[frb(mirror(BitPerfectReason))]
pub enum _BitPerfectReason {
    Volume,
    Equalizer,
    ReplayGain,
    Resampling,
    ChannelMixing,
    BitDepthReduction,
    LossyCodec,
    SharedOutput,
    HardwareUnavailable,
    Other,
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
    /// Everything that has not played yet; the current track keeps playing.
    Upcoming,
}

#[frb(mirror(UndoKind))]
pub enum _UndoKind {
    RemoveFromQueue,
    ClearQueue,
    MoveInQueue,
    DeletePlaylist,
}

#[frb(mirror(LyricsSaveTarget))]
pub enum _LyricsSaveTarget {
    /// Beside the audio file as `<audio>.lrc` (desktop).
    Sidecar,
    /// The app-private `lyrics_cache/` entry (mobile).
    Cache,
}

#[frb(mirror(LyricSaveMode))]
pub enum _LyricSaveMode {
    /// A `.lrc` sidecar beside the audio file.
    SidecarLrc,
    /// The audio file's own lyrics tag.
    EmbedTag,
    /// Both of the above.
    Both,
}

#[frb(mirror(ArtistPictureInfo))]
pub struct _ArtistPictureInfo {
    /// The canonical 1.0 artist key the picture was resolved for.
    pub artist_key: String,
    pub path: String,
    /// True for a user-customized picture, false for an auto-fetched one.
    pub custom: bool,
}
