//! `PlatformServices` for Linux: MPRIS, tray, power profile, colour scheme and single instance.
//!
//! The engine keeps the policy (what the media session shows, what a tray click means); this
//! module owns the OS side. Every service runs on one background task started by
//! [`PlatformServices::start`], so publishing never blocks the coordinator actor. Position updates
//! are coalesced into shared state: at most one position message is queued, so a stalled D-Bus
//! peer cannot grow the queue without bound.

use std::any::Any;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use azurose_core::platform::{
    MediaSession, PlatformEvent, PlatformEventSender, PlatformServices, PlatformStartup,
    PowerProfile, TrayAction, TrayToggles, WindowAction,
};
use futures_util::FutureExt;
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::{debug, error, warn};

use crate::mpris::MprisService;
use crate::portal;
use crate::power_profile::PowerProfileMonitor;
use crate::single_instance::{
    SingleInstance, SingleInstanceCommand, SingleInstanceGuard, SingleInstanceOutcome,
};
use crate::tray::TrayService;

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

/// How long [`PlatformServices::shutdown`] waits for the platform task's teardown (about one
/// second, as the trait contract promises).
const TEARDOWN_BOUND: Duration = Duration::from_millis(1_100);

/// The tray's own D-Bus teardown gets this long before it is abandoned (legacy behaviour).
const TRAY_SHUTDOWN_BOUND: Duration = Duration::from_secs(1);

/// Messages the engine sends to the platform task.
enum ServiceMessage {
    MediaSession(MediaSession),
    /// The current position lives in [`PositionState`]; at most one of these is queued.
    Position,
    Seek(i64),
    TrayTitle(String),
    TrayToggles(TrayToggles),
    SetTrayEnabled(bool),
    Shutdown,
}

/// The latest playback position and whether a [`ServiceMessage::Position`] is already queued.
///
/// The engine publishes positions several times a second; coalescing them here means a slow or
/// wedged D-Bus peer only ever has one pending update, not one per publish.
#[derive(Default)]
struct PositionState {
    latest_us: AtomicI64,
    queued: AtomicBool,
}

#[derive(Default)]
struct ServiceHandle {
    sender: Option<mpsc::UnboundedSender<ServiceMessage>>,
    task: Option<JoinHandle<()>>,
    /// Signalled by the task after its teardown (tray shutdown, MPRIS drop) finished.
    finished: Option<std::sync::mpsc::Receiver<()>>,
}

/// The Linux implementation of [`PlatformServices`].
///
/// Construct it before the engine starts, with the same app directory the engine will use: the
/// constructor claims single-instance ownership (a Unix socket keyed by the app dir), so the host
/// can check [`PlatformServices::is_primary`] and exit before starting anything.
pub struct LinuxPlatform {
    app_dir: PathBuf,
    primary: bool,
    single_instance: Option<SingleInstanceGuard>,
    single_instance_rx: Option<mpsc::UnboundedReceiver<SingleInstanceCommand>>,
    services: Mutex<ServiceHandle>,
    position: Arc<PositionState>,
}

impl LinuxPlatform {
    /// Claims single-instance ownership for `app_dir` and learns whether another instance owns it.
    ///
    /// `open_args` are the paths / `file://` URIs from this launch's command line (flags and empty
    /// arguments already filtered by the host). A secondary launch forwards them to the running
    /// primary as `OPEN:<uri>` lines instead of starting a second app.
    pub fn new(app_dir: impl Into<PathBuf>, open_args: &[String]) -> Self {
        Self::build(app_dir.into(), true, open_args)
    }

    /// The same services without claiming single-instance ownership (`--no-single-instance`,
    /// tests that only need MPRIS/tray). `open_args` cannot be forwarded: there is no socket.
    pub fn without_single_instance(app_dir: impl Into<PathBuf>, open_args: &[String]) -> Self {
        Self::build(app_dir.into(), false, open_args)
    }

    fn build(app_dir: PathBuf, claim_single_instance: bool, open_args: &[String]) -> Self {
        let (primary, guard, rx) = if claim_single_instance {
            match SingleInstance::acquire(&app_dir, open_args) {
                Ok(SingleInstanceOutcome::Primary(guard, rx)) => (true, Some(guard), Some(rx)),
                Ok(SingleInstanceOutcome::SecondaryNotified) => (false, None, None),
                Err(err) => {
                    warn!(error = %err, "Single-instance setup failed; starting unguarded");
                    (true, None, None)
                }
            }
        } else {
            (true, None, None)
        };
        Self {
            app_dir,
            primary,
            single_instance: guard,
            single_instance_rx: rx,
            services: Mutex::new(ServiceHandle::default()),
            position: Arc::new(PositionState::default()),
        }
    }

    pub fn app_dir(&self) -> &Path {
        &self.app_dir
    }

    fn send(&self, message: ServiceMessage) {
        let handle = self.services.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(sender) = &handle.sender {
            let _ = sender.send(message);
        }
    }

    /// Installs the task handles. Kept separate so tests can run the message loop with fake
    /// services and the same shutdown handshake.
    fn install(
        &mut self,
        sender: mpsc::UnboundedSender<ServiceMessage>,
        task: JoinHandle<()>,
        finished: std::sync::mpsc::Receiver<()>,
    ) {
        let mut handle = self.services.lock().unwrap_or_else(|p| p.into_inner());
        handle.sender = Some(sender);
        handle.task = Some(task);
        handle.finished = Some(finished);
    }
}

impl PlatformServices for LinuxPlatform {
    /// Must be called from inside the engine's Tokio runtime.
    fn start(&mut self, startup: PlatformStartup) {
        let runtime = Handle::current();
        let (sender, messages) = mpsc::unbounded_channel();
        let (finished_tx, finished_rx) = std::sync::mpsc::channel();
        let single_instance_rx = self.single_instance_rx.take();
        let events = startup.events.clone();
        let positions = Arc::clone(&self.position);
        let task = runtime.spawn(run_guarded(
            run_services(
                messages,
                startup.events,
                single_instance_rx,
                startup.enable_tray,
                positions,
            ),
            events,
            finished_tx,
        ));
        self.install(sender, task, finished_rx);
        debug!("Linux platform services started");
    }

    fn is_primary(&self) -> bool {
        self.primary
    }

    fn publish_media_session(&self, session: MediaSession) {
        self.send(ServiceMessage::MediaSession(session));
    }

    /// Stores the newest position and queues a single update: while one is pending, later
    /// publishes only replace the value the task will read.
    fn publish_position(&self, position_us: i64) {
        self.position
            .latest_us
            .store(position_us.max(0), Ordering::Relaxed);
        if !self.position.queued.swap(true, Ordering::AcqRel) {
            self.send(ServiceMessage::Position);
        }
    }

    fn publish_seek(&self, position_us: i64) {
        self.send(ServiceMessage::Seek(position_us));
    }

    fn publish_tray_title(&self, title: String) {
        self.send(ServiceMessage::TrayTitle(title));
    }

    fn reclaim_memory(&self) {
        let _ = crate::trim_malloc();
    }

    fn publish_tray_toggles(&self, toggles: TrayToggles) {
        self.send(ServiceMessage::TrayToggles(toggles));
    }

    fn set_tray_enabled(&self, enabled: bool) {
        self.send(ServiceMessage::SetTrayEnabled(enabled));
    }

    /// Blocks until the platform task finished its teardown (bounded by [`TEARDOWN_BOUND`], so a
    /// wedged or panicked task cannot hold up the engine). The single-instance guard stays alive
    /// until this platform is dropped, after the engine finished shutting down.
    fn shutdown(&mut self) {
        self.send(ServiceMessage::Shutdown);
        let mut handle = self.services.lock().unwrap_or_else(|p| p.into_inner());
        handle.sender = None;
        if let Some(finished) = handle.finished.take() {
            match finished.recv_timeout(TEARDOWN_BOUND) {
                Ok(()) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    warn!(
                        bound = ?TEARDOWN_BOUND,
                        "Linux platform teardown did not finish in time; abandoning it"
                    );
                }
            }
        }
        // Detach: the task owns no resources the engine still uses once teardown is done.
        handle.task = None;
        // Forwarded launches are irrelevant from here on; dropping the receiver stops them.
        self.single_instance_rx = None;
        debug!(
            single_instance_held = self.single_instance.is_some(),
            "Linux platform stopped; the single-instance guard is released on drop"
        );
    }
}

impl Drop for LinuxPlatform {
    fn drop(&mut self) {
        // Idempotent after `PlatformServices::shutdown` (the sender is gone then). If the host
        // drops the platform without asking the engine to shut down first, this still stops the
        // task; the single-instance guard is released by field drop only after this returns.
        self.shutdown();
    }
}

/// A second launch is either "open these paths" or "just show the window".
fn forwarded_launch_event(command: SingleInstanceCommand) -> PlatformEvent {
    match command {
        SingleInstanceCommand::Raise => PlatformEvent::WindowAction(WindowAction::Raise),
        SingleInstanceCommand::OpenUris(uris) => PlatformEvent::OpenUris(uris),
    }
}

async fn recv_opt<T>(rx: &mut Option<mpsc::UnboundedReceiver<T>>) -> Option<T> {
    match rx.as_mut() {
        Some(receiver) => receiver.recv().await,
        None => std::future::pending().await,
    }
}

/// A tray the message loop can update and shut down.
///
/// The loop only needs this small surface, so tests swap in a fake without a StatusNotifier host.
enum TrayBackend {
    Real(TrayService),
    #[cfg(test)]
    Fake(test_support::FakeTray),
}

impl TrayBackend {
    async fn update_title(&mut self, title: String) {
        match self {
            Self::Real(tray) => tray.update_title(title).await,
            #[cfg(test)]
            Self::Fake(tray) => tray.update_title(title),
        }
    }

    async fn update_toggles(&mut self, toggles: TrayToggles) {
        match self {
            Self::Real(tray) => tray.update_toggles(toggles).await,
            #[cfg(test)]
            Self::Fake(tray) => tray.update_toggles(toggles),
        }
    }

    async fn shutdown(self) {
        match self {
            Self::Real(tray) => tray.shutdown().await,
            #[cfg(test)]
            Self::Fake(tray) => tray.shutdown(),
        }
    }
}

/// Starts a tray at startup and when the setting turns it back on.
enum TrayLauncher {
    Real,
    #[cfg(test)]
    Fake(test_support::FakeTrayLauncher),
}

impl TrayLauncher {
    async fn start(&self) -> Result<(TrayBackend, mpsc::UnboundedReceiver<TrayAction>), String> {
        match self {
            Self::Real => TrayService::start()
                .await
                .map(|(service, actions)| (TrayBackend::Real(service), actions)),
            #[cfg(test)]
            Self::Fake(launcher) => Ok(launcher.start()),
        }
    }
}

/// The OS services the message loop drives, started once per platform task.
struct Services {
    mpris: Option<MprisService>,
    mpris_rx: Option<mpsc::UnboundedReceiver<azurose_core::platform::MediaCommand>>,
    profile_rx: Option<mpsc::UnboundedReceiver<PowerProfile>>,
    scheme_rx: Option<mpsc::UnboundedReceiver<bool>>,
    tray: Option<TrayBackend>,
    tray_rx: Option<mpsc::UnboundedReceiver<TrayAction>>,
    tray_launcher: TrayLauncher,
}

impl Services {
    /// Starts MPRIS, power-profiles-daemon and the tray concurrently, as the legacy controller did,
    /// so a slow session bus does not delay the tray or the power tier.
    async fn start(enable_tray: bool, events: &PlatformEventSender) -> Self {
        let (mpris_start, (profile, profile_rx), tray_start) = tokio::join!(
            MprisService::start(),
            PowerProfileMonitor::start(),
            async move {
                if enable_tray {
                    Some(TrayService::start().await)
                } else {
                    None
                }
            },
        );
        let (mpris, mpris_rx) = match mpris_start {
            Ok((service, commands)) => (Some(service), Some(commands)),
            Err(err) => {
                warn!(error = %err, "MPRIS disabled/unavailable");
                (None, None)
            }
        };
        events.send(PlatformEvent::PowerProfileChanged(profile));
        let scheme_rx = Some(portal::watch_color_scheme());
        let (tray, tray_rx) = match tray_start {
            Some(Ok((service, actions))) => (Some(TrayBackend::Real(service)), Some(actions)),
            Some(Err(err)) => {
                warn!(error = %err, "System tray unavailable");
                (None, None)
            }
            None => (None, None),
        };
        events.send(PlatformEvent::TrayAvailable(tray.is_some()));
        Self {
            mpris,
            mpris_rx,
            profile_rx: Some(profile_rx),
            scheme_rx,
            tray,
            tray_rx,
            tray_launcher: TrayLauncher::Real,
        }
    }
}

/// Owns every Linux service until the engine shuts down.
async fn run_services(
    messages: mpsc::UnboundedReceiver<ServiceMessage>,
    events: PlatformEventSender,
    single_instance_rx: Option<mpsc::UnboundedReceiver<SingleInstanceCommand>>,
    enable_tray: bool,
    positions: Arc<PositionState>,
) {
    let services = Services::start(enable_tray, &events).await;
    service_loop(messages, events, single_instance_rx, positions, services).await;
}

/// The actor part of the platform task: no OS startup, so tests drive it with fakes.
async fn service_loop(
    mut messages: mpsc::UnboundedReceiver<ServiceMessage>,
    events: PlatformEventSender,
    mut single_instance_rx: Option<mpsc::UnboundedReceiver<SingleInstanceCommand>>,
    positions: Arc<PositionState>,
    mut services: Services,
) {
    let mut tray_title = "Azurose".to_owned();
    let mut tray_toggles = TrayToggles::default();

    loop {
        tokio::select! {
            message = messages.recv() => match message {
                Some(ServiceMessage::MediaSession(session)) => {
                    if let Some(mpris) = services.mpris.as_ref() {
                        mpris.update_state(session).await;
                    }
                }
                Some(ServiceMessage::Position) => {
                    let position_us = positions.latest_us.load(Ordering::Relaxed);
                    positions.queued.store(false, Ordering::Release);
                    if let Some(mpris) = services.mpris.as_ref() {
                        mpris.update_position(position_us).await;
                    }
                }
                Some(ServiceMessage::Seek(position_us)) => {
                    if let Some(mpris) = services.mpris.as_ref() {
                        mpris.seeked_to(position_us).await;
                    }
                }
                Some(ServiceMessage::TrayTitle(title)) => {
                    if title != tray_title {
                        tray_title = title;
                        if let Some(tray) = services.tray.as_mut() {
                            tray.update_title(tray_title.clone()).await;
                        }
                    }
                }
                Some(ServiceMessage::TrayToggles(toggles)) => {
                    if toggles != tray_toggles {
                        tray_toggles = toggles;
                        if let Some(tray) = services.tray.as_mut() {
                            tray.update_toggles(toggles).await;
                        }
                    }
                }
                Some(ServiceMessage::SetTrayEnabled(enabled)) => {
                    if enabled {
                        if services.tray.is_none() {
                            match services.tray_launcher.start().await {
                                Ok((service, actions)) => {
                                    services.tray = Some(service);
                                    services.tray_rx = Some(actions);
                                    if let Some(tray) = services.tray.as_mut() {
                                        tray.update_title(tray_title.clone()).await;
                                        tray.update_toggles(tray_toggles).await;
                                    }
                                }
                                Err(err) => warn!(error = %err, "System tray unavailable"),
                            }
                        }
                        events.send(PlatformEvent::TrayAvailable(services.tray.is_some()));
                    } else if let Some(tray) = services.tray.take() {
                        services.tray_rx = None;
                        shutdown_tray(tray).await;
                        events.send(PlatformEvent::TrayAvailable(false));
                    }
                }
                Some(ServiceMessage::Shutdown) | None => break,
            },
            command = recv_opt(&mut services.mpris_rx) => match command {
                Some(command) => events.send(PlatformEvent::MediaCommand(command)),
                None => services.mpris_rx = None,
            },
            action = recv_opt(&mut services.tray_rx) => match action {
                Some(action) => events.send(PlatformEvent::TrayAction(action)),
                None => {
                    // The tray host went away: drop the service and tell the engine, like a
                    // disabled tray (legacy behaviour).
                    if let Some(tray) = services.tray.take() {
                        services.tray_rx = None;
                        shutdown_tray(tray).await;
                        events.send(PlatformEvent::TrayAvailable(false));
                    }
                }
            },
            profile = recv_opt(&mut services.profile_rx) => match profile {
                Some(profile) => events.send(PlatformEvent::PowerProfileChanged(profile)),
                None => services.profile_rx = None,
            },
            dark = recv_opt(&mut services.scheme_rx) => match dark {
                Some(dark) => events.send(PlatformEvent::SystemColorScheme { dark }),
                None => services.scheme_rx = None,
            },
            forwarded = recv_opt(&mut single_instance_rx) => match forwarded {
                Some(command) => events.send(forwarded_launch_event(command)),
                None => single_instance_rx = None,
            },
        }
    }

    if let Some(tray) = services.tray.take() {
        shutdown_tray(tray).await;
    }
    drop(services.mpris.take());
    debug!("Linux platform services stopped");
}

/// Awaits the tray's own teardown, bounded so a hung StatusNotifier host cannot stall the platform
/// task or its shutdown.
async fn shutdown_tray(tray: TrayBackend) {
    if tokio::time::timeout(TRAY_SHUTDOWN_BOUND, tray.shutdown())
        .await
        .is_err()
    {
        warn!(
            bound = ?TRAY_SHUTDOWN_BOUND,
            "Tray shutdown did not finish in time; abandoning it"
        );
    }
}

/// Runs the platform task and turns a panic into a logged event instead of a silently dead task.
///
/// The teardown signal is sent on every path, so [`PlatformServices::shutdown`] never waits for a
/// panicked task. `TrayAvailable(false)` is a best-effort notification that the tray is gone; the
/// remaining services were dropped with the future.
async fn run_guarded<F>(
    work: F,
    events: PlatformEventSender,
    finished: std::sync::mpsc::Sender<()>,
) where
    F: Future<Output = ()>,
{
    match std::panic::AssertUnwindSafe(work).catch_unwind().await {
        Ok(()) => {}
        Err(payload) => {
            error!(
                panic = %panic_message(payload.as_ref()),
                "Linux platform task panicked; its services were dropped"
            );
            events.send(PlatformEvent::TrayAvailable(false));
        }
    }
    let _ = finished.send(());
}

fn panic_message(payload: &(dyn Any + Send)) -> &str {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("non-string panic payload")
}
