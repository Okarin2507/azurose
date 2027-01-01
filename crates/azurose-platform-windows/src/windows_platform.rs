//! `PlatformServices` for Windows: SMTC, system tray, Registry colour-scheme watcher, and
//! single-instance forwarding.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use azurose_core::platform::{
    MediaSession, PlatformEvent, PlatformEventSender, PlatformServices, PlatformStartup,
    TrayToggles, WindowAction,
};
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::warn;

use crate::protocol::SingleInstanceCommand;
use crate::single_instance::{SingleInstance, SingleInstanceGuard, SingleInstanceOutcome};
use crate::smtc::SmtcService;
use crate::theme::ThemeWatcher;
use crate::tray::TrayService;

const TEARDOWN_BOUND: Duration = Duration::from_millis(1_100);

enum ServiceMessage {
    MediaSession(MediaSession),
    Position,
    Seek(i64),
    TrayTitle(String),
    TrayToggles(TrayToggles),
    SetTrayEnabled(bool),
    Shutdown,
}

#[derive(Default)]
struct PositionState {
    latest_us: AtomicI64,
    queued: AtomicBool,
}

#[derive(Default)]
struct ServiceHandle {
    sender: Option<mpsc::UnboundedSender<ServiceMessage>>,
    task: Option<JoinHandle<()>>,
    finished: Option<std::sync::mpsc::Receiver<()>>,
}

/// The Windows implementation of [`PlatformServices`].
pub struct WindowsPlatform {
    app_dir: PathBuf,
    primary: bool,
    _single_instance: Option<SingleInstanceGuard>,
    single_instance_rx: Option<mpsc::UnboundedReceiver<SingleInstanceCommand>>,
    services: Mutex<ServiceHandle>,
    position: Arc<PositionState>,
}

impl WindowsPlatform {
    /// Claims single-instance ownership for `app_dir` and forwards `open_args` if another
    /// instance is already running.
    pub fn new(app_dir: impl Into<PathBuf>, open_args: &[String]) -> Self {
        Self::build(app_dir.into(), true, open_args)
    }

    /// Runs without claiming single-instance ownership (used when `preinit` already owns the
    /// named mutex/pipe).
    pub fn without_single_instance(app_dir: impl Into<PathBuf>, open_args: &[String]) -> Self {
        Self::build(app_dir.into(), false, open_args)
    }

    fn build(app_dir: PathBuf, claim_single_instance: bool, open_args: &[String]) -> Self {
        let (primary, guard, rx) = if claim_single_instance {
            match SingleInstance::acquire(&app_dir, open_args) {
                Ok(SingleInstanceOutcome::Primary(guard, rx)) => (true, Some(guard), Some(rx)),
                Ok(SingleInstanceOutcome::SecondaryNotified) => (false, None, None),
                Err(err) => {
                    warn!(error = %err, "Windows single-instance setup failed; starting unguarded");
                    (true, None, None)
                }
            }
        } else {
            (true, None, None)
        };
        Self {
            app_dir,
            primary,
            _single_instance: guard,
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
}

impl PlatformServices for WindowsPlatform {
    fn start(&mut self, startup: PlatformStartup) {
        let runtime = Handle::current();
        let (sender, messages) = mpsc::unbounded_channel();
        let (finished_tx, finished_rx) = std::sync::mpsc::channel();
        let single_instance_rx = self.single_instance_rx.take();
        let position = Arc::clone(&self.position);

        let task = runtime.spawn(run_platform_task(
            startup.events,
            startup.enable_tray,
            messages,
            single_instance_rx,
            position,
            finished_tx,
        ));

        let mut handle = self.services.lock().unwrap_or_else(|p| p.into_inner());
        handle.sender = Some(sender);
        handle.task = Some(task);
        handle.finished = Some(finished_rx);
    }

    fn is_primary(&self) -> bool {
        self.primary
    }

    fn publish_media_session(&self, session: MediaSession) {
        self.send(ServiceMessage::MediaSession(session));
    }

    fn publish_position(&self, position_us: i64) {
        self.position.latest_us.store(position_us, Ordering::Relaxed);
        if !self.position.queued.swap(true, Ordering::AcqRel) {
            self.send(ServiceMessage::Position);
        }
    }

    fn publish_seek(&self, position_us: i64) {
        self.position.latest_us.store(position_us, Ordering::Relaxed);
        self.send(ServiceMessage::Seek(position_us));
    }

    fn publish_tray_title(&self, title: String) {
        self.send(ServiceMessage::TrayTitle(title));
    }

    fn publish_tray_toggles(&self, toggles: TrayToggles) {
        self.send(ServiceMessage::TrayToggles(toggles));
    }

    fn set_tray_enabled(&self, enabled: bool) {
        self.send(ServiceMessage::SetTrayEnabled(enabled));
    }

    fn shutdown(&mut self) {
        let (sender, task, finished) = {
            let mut handle = self.services.lock().unwrap_or_else(|p| p.into_inner());
            (
                handle.sender.take(),
                handle.task.take(),
                handle.finished.take(),
            )
        };
        if let Some(sender) = sender {
            let _ = sender.send(ServiceMessage::Shutdown);
        }
        if let Some(finished) = finished {
            let _ = finished.recv_timeout(TEARDOWN_BOUND);
        }
        if let Some(task) = task {
            task.abort();
        }
    }
}

async fn run_platform_task(
    events: PlatformEventSender,
    enable_tray: bool,
    mut messages: mpsc::UnboundedReceiver<ServiceMessage>,
    mut single_instance_rx: Option<mpsc::UnboundedReceiver<SingleInstanceCommand>>,
    position: Arc<PositionState>,
    finished: std::sync::mpsc::Sender<()>,
) {
    let mut smtc = SmtcService::start(events.clone());
    let mut tray = TrayService::start(events.clone(), enable_tray);
    let mut theme = ThemeWatcher::start(events.clone());

    loop {
        tokio::select! {
            msg = messages.recv() => {
                match msg {
                    Some(ServiceMessage::MediaSession(session)) => smtc.publish_session(session),
                    Some(ServiceMessage::Position) => {
                        position.queued.store(false, Ordering::Release);
                        let pos = position.latest_us.load(Ordering::Relaxed);
                        smtc.publish_position(pos);
                    }
                    Some(ServiceMessage::Seek(pos)) => smtc.publish_position(pos),
                    Some(ServiceMessage::TrayTitle(title)) => tray.set_title(title),
                    Some(ServiceMessage::TrayToggles(toggles)) => tray.set_toggles(toggles),
                    Some(ServiceMessage::SetTrayEnabled(enabled)) => tray.set_enabled(enabled),
                    Some(ServiceMessage::Shutdown) | None => break,
                }
            }
            cmd = recv_opt(&mut single_instance_rx) => {
                match cmd {
                    Some(SingleInstanceCommand::Raise) => {
                        events.send(PlatformEvent::WindowAction(WindowAction::Raise));
                    }
                    Some(SingleInstanceCommand::OpenUris(uris)) => {
                        events.send(PlatformEvent::OpenUris(uris));
                    }
                    None => single_instance_rx = None,
                }
            }
        }
    }

    let _ = tokio::task::spawn_blocking(move || {
        theme.shutdown();
        tray.shutdown();
        smtc.shutdown();
    })
    .await;
    let _ = finished.send(());
}

async fn recv_opt<T>(rx: &mut Option<mpsc::UnboundedReceiver<T>>) -> Option<T> {
    match rx.as_mut() {
        Some(receiver) => receiver.recv().await,
        None => std::future::pending().await,
    }
}
