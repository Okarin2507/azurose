//! Engine runtime bootstrap: [`engine_init`] and the [`Engine`] handle.
//!
//! The engine owns one Tokio multi-thread runtime with three workers named `azurose-rt` (the same
//! cap the iced app used) and one coordinator task on it. Hosts only send [`Command`]s and read
//! [`Event`]s; every command is asynchronous and no call blocks the host's thread. A host that
//! renders state attaches through [`Engine::attach`], which pairs a subscription with the
//! [`Snapshot`] it must start from.
//!
//! The host builds both pluggable boundaries before boot: the audio backend (`azurose-cli` in
//! WP3.6, the Flutter bridge in P4, tests) arrives in [`EngineOptions::backend`], and the OS
//! integration (media session, tray, power, single instance) in [`EngineOptions::platform`].

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use azurose_core::platform::{NullPlatform, PlatformEvent, PlatformEventSender, PlatformServices};
use tokio::runtime::Runtime;
use tokio::sync::{Mutex, broadcast, mpsc, oneshot, watch};

use crate::coordinator;
use crate::emit::Emitter;
use crate::protocol::{Command, Event, Snapshot};
use crate::queries::{FeedCell, QueryCache, QueryRequest};

/// The process-wide engine created by [`engine_init`].
static INSTANCE: OnceLock<Arc<Engine>> = OnceLock::new();

/// Extra startup inputs a host passes to the engine (backend, platform services, settings, open).
///
/// Build it with [`EngineOptions::new`]; the audio backend is required, the rest has defaults.
pub struct EngineOptions {
    /// The audio backend. The engine never constructs one: `azurose-core` has no audio
    /// implementation and `azurose-engine` does not depend on the audio crates.
    pub backend: Box<dyn crate::backend::PlaybackBackend>,
    /// Settings to start with; `None` loads `native-settings.json` from the app dir.
    pub settings: Option<azurose_core::AppSettings>,
    /// OS integration (media session, tray, power tier, single instance, colour scheme).
    ///
    /// The host builds the platform implementation (for example
    /// `azurose_platform_linux::LinuxPlatform`) and keeps ownership until here; the engine calls
    /// [`PlatformServices::start`] once from its coordinator task. The default
    /// [`NullPlatform`] publishes nothing and never sends an event, which is what tests and a
    /// headless run want. A host that forwards a second launch checks
    /// [`PlatformServices::is_primary`] before starting the engine.
    pub platform: Box<dyn PlatformServices>,
    /// Paths / URIs from the launching command line.
    pub open_uris: Vec<String>,
    /// How long an undo slot stays valid. [`crate::undo::UNDO_WINDOW`] outside tests; a test or
    /// embedding host may shorten it to observe expiry without waiting eight seconds.
    pub undo_window: std::time::Duration,
    /// The platform file opener for `content://` documents (Android SAF/MediaStore, WP6.4).
    /// Desktop hosts leave it `None`: real paths need no opener.
    pub uri_opener: Option<Arc<dyn azurose_core::scanner::UriOpener>>,
    /// The host feeds library entries from a platform source (`ExternalFeed`, Android)
    /// instead of walking only `library_folders` (WP6.4 review). Set at init — before the
    /// first feed snapshot arrives — so even the startup scan never derives walker roots
    /// from stored track parents (which would prune on a revoked permission, downgrade a
    /// deleted folder to suspect, and import files the platform feed excluded).
    pub external_feed_expected: bool,
}

impl EngineOptions {
    /// Startup inputs for a host that owns the audio backend.
    ///
    /// Platform services default to [`NullPlatform`]: nothing is published and no inbound event
    /// arrives. A desktop host sets its implementation with [`EngineOptions::with_platform`].
    pub fn new(backend: Box<dyn crate::backend::PlaybackBackend>) -> Self {
        Self {
            backend,
            settings: None,
            platform: Box::new(NullPlatform),
            open_uris: Vec::new(),
            undo_window: crate::undo::UNDO_WINDOW,
            uri_opener: None,
            external_feed_expected: false,
        }
    }

    /// Sets the host's OS integration implementation (MPRIS, tray, power, single instance).
    pub fn with_platform(mut self, platform: Box<dyn PlatformServices>) -> Self {
        self.platform = platform;
        self
    }

    /// Starts from these settings instead of loading `native-settings.json`.
    pub fn with_settings(mut self, settings: azurose_core::AppSettings) -> Self {
        self.settings = Some(settings);
        self
    }

    /// Paths / URIs from the launching command line, opened once the engine is up.
    pub fn with_open_uris(mut self, uris: Vec<String>) -> Self {
        self.open_uris = uris;
        self
    }

    /// The platform opener for `content://` documents (Android, WP6.4). `None` keeps any
    /// opener already set (registration may have happened before engine start).
    pub fn with_uri_opener(
        mut self,
        opener: Option<Arc<dyn azurose_core::scanner::UriOpener>>,
    ) -> Self {
        if opener.is_some() {
            self.uri_opener = opener;
        }
        self
    }

    /// Declares that the host will feed library entries from a platform source
    /// (`ExternalFeed`) rather than folder walks alone (WP6.4 review): scan roots then
    /// come only from `settings.library_folders`, never from stored track parents.
    pub fn with_external_feed_expected(mut self, expected: bool) -> Self {
        self.external_feed_expected = expected;
        self
    }

    /// Shortens the undo window (tests observe expiry without waiting the production eight
    /// seconds). Never set this from a user-facing setting.
    #[doc(hidden)]
    pub fn with_undo_window(mut self, window: std::time::Duration) -> Self {
        self.undo_window = window;
        self
    }
}

/// Shared active decoded-video surface plus the host's process-wide frame callback.
///
/// Storing the callback alongside the surface ensures attach-before-surface, rapid
/// `None -> Some(slot2)` swaps, and late detaches never drop registration or leave a
/// departing slot firing into a detached runner. Lock order is always `frame_cb` -> `surface`.
#[derive(Default)]
pub(crate) struct VideoSurfaceCell {
    surface: std::sync::RwLock<Option<Arc<dyn crate::backend::VideoSurface>>>,
    frame_cb: std::sync::Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

impl VideoSurfaceCell {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub(crate) fn get(&self) -> Option<Arc<dyn crate::backend::VideoSurface>> {
        self.surface.try_read().ok().and_then(|slot| slot.clone())
    }

    pub(crate) fn set(&self, next: Option<Arc<dyn crate::backend::VideoSurface>>) {
        let prev = {
            let cb = self.frame_cb.lock().unwrap_or_else(|p| p.into_inner());
            let prev = {
                let mut slot = self.surface.write().unwrap_or_else(|p| p.into_inner());
                std::mem::replace(&mut *slot, next.clone())
            };
            if let Some(ref prev_s) = prev {
                let same = next.as_ref().is_some_and(|n| Arc::ptr_eq(prev_s, n));
                if !same {
                    prev_s.set_frame_callback(None);
                }
            }
            if let Some(ref next_s) = next {
                next_s.set_frame_callback(cb.clone());
            }
            prev
        };
        drop(prev);
    }

    pub(crate) fn set_frame_callback(&self, cb: Option<Arc<dyn Fn() + Send + Sync>>) {
        let prev_cb = {
            let mut guard = self.frame_cb.lock().unwrap_or_else(|p| p.into_inner());
            let prev = std::mem::replace(&mut *guard, cb.clone());
            let active = self
                .surface
                .read()
                .unwrap_or_else(|p| p.into_inner())
                .clone();
            if let Some(surface) = active {
                surface.set_frame_callback(cb);
            }
            prev
        };
        drop(prev_cb);
    }
}

/// A running engine: the command sender, the event broadcaster and the coordinator's runtime.
///
/// `Engine` owns the `azurose-rt` runtime; dropping the last handle shuts the runtime down with a
/// two-second bound, so a wedged C library can never keep the process alive. Callers that want a
/// clean shutdown send [`Command::Engine(EngineCommand::Shutdown)`](crate::protocol::command::engine::Command::Shutdown)
/// and wait for `Engine::ShutdownComplete` first.
pub struct Engine {
    commands: mpsc::UnboundedSender<Command>,
    /// Attach snapshot requests, answered by the actor loop. Kept apart from `Command` so the
    /// public protocol stays plain data (no reply channels to serialize in P4).
    pub(crate) snapshots: mpsc::UnboundedSender<oneshot::Sender<Snapshot>>,
    /// Queries the actor must answer itself (queue pages, recaps, collections, stats, settings).
    /// Library pages read [`Engine::feed`] instead and never reach the actor.
    pub(crate) queries: mpsc::UnboundedSender<QueryRequest>,
    /// The published library feed library pages are computed from (see `crate::queries`).
    pub(crate) feed: Arc<FeedCell>,
    /// Sorted orders, artist grouping and the folded search index, built per library generation.
    pub(crate) query_cache: Arc<QueryCache>,
    /// The single event source; subscribers clone a broadcast receiver from it.
    pub(crate) emitter: Emitter,
    /// The engine's own stream for the [`Engine::next_event`] convenience API.
    events: Mutex<Option<broadcast::Receiver<Event>>>,
    /// Set once the coordinator has exited; wakes `next_event` and attached streams.
    pub(crate) closed: watch::Receiver<bool>,
    _runtime: RuntimeGuard,
    /// The engine runtime's handle. Blocking query work is spawned here, so a host may drive a
    /// query future from any executor (or a plain thread) and does not need a Tokio context.
    pub(crate) handle: tokio::runtime::Handle,
    /// The coordinator's platform-event channel, cloned for the host: events sent here take
    /// the same arm as a platform implementation's own events (WP5.8).
    platform_events: PlatformEventSender,
    app_dir: PathBuf,
    /// Active decoded-video surface and host frame callback (P10).
    video_surface: Arc<VideoSurfaceCell>,
}

struct RuntimeGuard(Option<Runtime>);

impl Drop for RuntimeGuard {
    fn drop(&mut self) {
        if let Some(rt) = self.0.take() {
            rt.shutdown_timeout(Duration::from_secs(2));
        }
    }
}

impl Engine {
    /// Starts the runtime and coordinator. Used by [`engine_init`] and by tests.
    pub(crate) fn start(app_dir: PathBuf, startup: EngineOptions) -> Arc<Self> {
        // Every store in `azurose-core` resolves through this process-global directory, so the
        // host must point it here before the coordinator loads anything.
        azurose_core::CoverPaths::set_app_dir(app_dir.clone());

        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(3)
            .thread_name("azurose-rt")
            .enable_all()
            .build()
            .expect("building the azurose-rt runtime");

        let (emitter, events) = Emitter::channel();
        let (commands, command_rx) = mpsc::unbounded_channel();
        let (snapshots, snapshot_rx) = mpsc::unbounded_channel();
        let (queries, query_rx) = mpsc::unbounded_channel();
        let feed = FeedCell::new();
        let (closed_tx, closed) = watch::channel(false);
        let handle = runtime.handle().clone();
        // Read (without consuming) the latch before Tokio's handlers exist. A signal that lands
        // between this read and the registration is the only one Tokio and the latch can both
        // see; the coordinator drains that duplicate. A signal already latched here is *not*
        // drained, so a genuine second SIGTERM during startup still force-exits.
        let early_before_streams = crate::early_signal::early_shutdown_signal();
        let mut signals = {
            let _guard = handle.enter();
            crate::coordinator::ShutdownSignals {
                sigterm: crate::coordinator::unix_signal(
                    tokio::signal::unix::SignalKind::terminate(),
                ),
                sigint: crate::coordinator::unix_signal(
                    tokio::signal::unix::SignalKind::interrupt(),
                ),
                early: None,
                early_before_streams,
            }
        };
        signals.early = crate::early_signal::take_early_shutdown_signal();
        let (platform_tx, platform_rx) = mpsc::unbounded_channel::<PlatformEvent>();
        let platform_events = PlatformEventSender::new(move |event| {
            let _ = platform_tx.send(event);
        });
        let video_surface = VideoSurfaceCell::new();
        let query_cache = QueryCache::new();
        handle.spawn(coordinator::run(
            command_rx,
            snapshot_rx,
            query_rx,
            crate::coordinator::CoordinatorStart {
                emitter: emitter.clone(),
                feed: Arc::clone(&feed),
                query_cache: Arc::clone(&query_cache),
                closed: closed_tx,
                startup,
                signals,
                platform_events: platform_events.clone(),
                platform_rx,
                video_surface: Arc::clone(&video_surface),
            },
        ));

        Arc::new(Self {
            commands,
            snapshots,
            queries,
            feed,
            query_cache,
            emitter,
            events: Mutex::new(Some(events)),
            closed,
            _runtime: RuntimeGuard(Some(runtime)),
            handle,
            platform_events,
            app_dir,
            video_surface,
        })
    }

    /// Queues a command. Returns `false` once the coordinator has exited.
    pub fn send(&self, command: Command) -> bool {
        self.commands.send(command).is_ok()
    }

    /// Delivers a platform event to the coordinator as if the platform implementation had
    /// sent it (media keys, tray actions, a second launch's forwarded paths or Raise).
    ///
    /// The Flutter runner already owns the single-instance socket in its pre-GTK pre-init
    /// (the bridge builds `LinuxPlatform::without_single_instance`), so forwarded launches
    /// reach the engine through here instead of through the platform's own listener
    /// (WP5.8). After the coordinator exits this is a no-op.
    pub fn inject_platform_event(&self, event: PlatformEvent) {
        self.platform_events.send(event);
    }

    /// Waits for the next sequenced event. Returns `None` once the coordinator exited and the
    /// channel drained.
    ///
    /// This is a compatibility shortcut over a private subscriber: a burst larger than the
    /// broadcast buffer silently skips the oldest events (the `seq` stays increasing). Hosts that
    /// render state use [`Engine::attach`](crate::Engine::attach), which reports lag instead.
    pub async fn next_event(&self) -> Option<Event> {
        let mut guard = self.events.lock().await;
        let receiver = guard.as_mut()?;
        let event = loop {
            match receiver.try_recv() {
                Ok(event) => break Some(event),
                Err(broadcast::error::TryRecvError::Lagged(_)) => continue,
                Err(broadcast::error::TryRecvError::Closed) => break None,
                Err(broadcast::error::TryRecvError::Empty) => {}
            }
            if *self.closed.borrow() {
                // ShutdownComplete may have landed between the empty try_recv and the closed flag.
                match receiver.try_recv() {
                    Ok(event) => break Some(event),
                    Err(broadcast::error::TryRecvError::Lagged(_)) => continue,
                    Err(_) => break None,
                }
            }
            let mut closed = self.closed.clone();
            tokio::select! {
                result = receiver.recv() => match result {
                    Ok(event) => break Some(event),
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break None,
                },
                result = closed.changed() => {
                    if result.is_err() {
                        break None;
                    }
                    // Loop once more so events still buffered when the coordinator exited
                    // (notably `ShutdownComplete`) are delivered before reporting the end.
                }
            }
        };
        if event.is_none() {
            *guard = None;
        }
        event
    }

    /// The app data directory this engine reads and writes.
    pub fn app_dir(&self) -> &Path {
        &self.app_dir
    }

    /// The active decoded-video surface, if a music video is currently drawing. Reads the
    /// shared slot non-blockingly: `None` when no video is active or the slot is being updated.
    pub fn video_surface(&self) -> Option<Arc<dyn crate::backend::VideoSurface>> {
        self.video_surface.get()
    }

    /// Registers (or clears with `None`) the host's process-wide frame-ready callback.
    /// Survives attach-before-surface and slot swaps across active videos.
    pub fn set_video_frame_callback(&self, cb: Option<Arc<dyn Fn() + Send + Sync>>) {
        self.video_surface.set_frame_callback(cb);
    }

    /// Whether the coordinator has stopped. A stopped engine cannot be revived: `send` and every
    /// query fail, and a host must start a new process. The bridge uses this to reject `init`
    /// after a shutdown instead of handing back a dead engine.
    pub fn is_closed(&self) -> bool {
        *self.closed.borrow()
    }

    /// Runs `future` on the engine runtime.
    ///
    /// Hosts use this for work that must live exactly as long as the engine (the bridge's event
    /// forwarder, a command pump) instead of building a second Tokio runtime next to the engine's
    /// own. The future is dropped when the runtime shuts down.
    pub fn spawn<F>(&self, future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: std::future::Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.handle.spawn(future)
    }

    /// Requests a clean shutdown; the coordinator answers with `Engine::ShutdownComplete`.
    pub fn shutdown(&self) -> bool {
        self.send(Command::Engine(
            crate::protocol::command::engine::Command::Shutdown,
        ))
    }

    /// Number of workers the runtime was built with (3, as the legacy app).
    pub(crate) const WORKERS: usize = 3;
}

/// Starts the process-wide engine on `backend`, or returns the one already running.
///
/// Idempotent: whichever host calls it first (Flutter, the Android service, the iOS app delegate)
/// wins; later calls ignore `app_dir` and their backend is dropped.
pub fn engine_init(
    app_dir: impl Into<PathBuf>,
    backend: Box<dyn crate::backend::PlaybackBackend>,
) -> Arc<Engine> {
    engine_init_with(app_dir, EngineOptions::new(backend))
}

/// Starts the process-wide engine with explicit startup inputs (backend, platform services,
/// settings, cold open).
///
/// Like [`engine_init`], only the first call wins; later calls ignore their inputs.
pub fn engine_init_with(app_dir: impl Into<PathBuf>, options: EngineOptions) -> Arc<Engine> {
    INSTANCE
        .get_or_init(|| Engine::start(app_dir.into(), options))
        .clone()
}

/// Starts an engine that is **not** process-global, with an explicit app directory and backend.
///
/// This is the R13 test/embedding constructor: it bypasses [`engine_init`]'s `OnceLock` so a test
/// binary can start and stop its own engine in a tempdir. The app dir is still the process-global
/// `azurose-core` directory (`CoverPaths::set_app_dir`), so engine-starting tests must run
/// serially within one test binary and never point it at `~/.azurose`.
#[doc(hidden)]
pub fn engine_start_in_dir(
    app_dir: impl Into<PathBuf>,
    backend: Box<dyn crate::backend::PlaybackBackend>,
) -> Arc<Engine> {
    Engine::start(app_dir.into(), EngineOptions::new(backend))
}

/// [`engine_start_in_dir`] with startup inputs (a mock platform, initial settings, cold open).
///
/// Engine-starting tests must still run serially and never point the app dir at `~/.azurose`.
#[doc(hidden)]
pub fn engine_start_in_dir_with(
    app_dir: impl Into<PathBuf>,
    options: EngineOptions,
) -> Arc<Engine> {
    Engine::start(app_dir.into(), options)
}
