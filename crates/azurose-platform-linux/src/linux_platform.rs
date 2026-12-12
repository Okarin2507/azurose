//! `PlatformServices` for Linux: MPRIS, tray, power profile, colour scheme and single instance.
//!
//! The engine keeps the policy (what the media session shows, what a tray click means); this
//! module owns the OS side. Every service runs on one background task started by
//! [`PlatformServices::start`], so publishing never blocks the coordinator actor.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use azurose_core::platform::{
    MediaSession, PlatformEvent, PlatformEventSender, PlatformServices, PlatformStartup,
    TrayAction, TrayToggles, WindowAction,
};
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::{debug, warn};

use crate::mpris::MprisService;
use crate::portal;
use crate::power_profile::PowerProfileMonitor;
use crate::single_instance::{
    SingleInstance, SingleInstanceCommand, SingleInstanceGuard, SingleInstanceOutcome,
};
use crate::tray::TrayService;

/// Messages the engine sends to the platform task.
enum ServiceMessage {
    MediaSession(MediaSession),
    Position(i64),
    Seek(i64),
    TrayTitle(String),
    TrayToggles(TrayToggles),
    SetTrayEnabled(bool),
    Shutdown,
}

#[derive(Default)]
struct ServiceHandle {
    sender: Option<mpsc::UnboundedSender<ServiceMessage>>,
    task: Option<JoinHandle<()>>,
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
}

impl LinuxPlatform {
    /// Claims single-instance ownership for `app_dir` and learns whether another instance owns it.
    pub fn new(app_dir: impl Into<PathBuf>) -> Self {
        Self::build(app_dir.into(), true)
    }

    /// The same services without claiming single-instance ownership (`--no-single-instance`,
    /// tests that only need MPRIS/tray).
    pub fn without_single_instance(app_dir: impl Into<PathBuf>) -> Self {
        Self::build(app_dir.into(), false)
    }

    fn build(app_dir: PathBuf, claim_single_instance: bool) -> Self {
        let (primary, guard, rx) = if claim_single_instance {
            match SingleInstance::acquire(&app_dir, &[]) {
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

impl PlatformServices for LinuxPlatform {
    /// Must be called from inside the engine's Tokio runtime.
    fn start(&mut self, startup: PlatformStartup) {
        let runtime = Handle::current();
        let (tx, rx) = mpsc::unbounded_channel();
        let single_instance_rx = self.single_instance_rx.take();
        let task = runtime.spawn(run_services(
            rx,
            startup.events,
            single_instance_rx,
            startup.enable_tray,
        ));
        let mut handle = self.services.lock().unwrap_or_else(|p| p.into_inner());
        handle.sender = Some(tx);
        handle.task = Some(task);
        debug!("Linux platform services started");
    }

    fn is_primary(&self) -> bool {
        self.primary
    }

    fn publish_media_session(&self, session: MediaSession) {
        self.send(ServiceMessage::MediaSession(session));
    }

    fn publish_position(&self, position_us: i64) {
        self.send(ServiceMessage::Position(position_us));
    }

    fn publish_seek(&self, position_us: i64) {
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
        self.send(ServiceMessage::Shutdown);
        let mut handle = self.services.lock().unwrap_or_else(|p| p.into_inner());
        handle.sender = None;
        // Detach: the task drains `Shutdown`, releases MPRIS/tray and exits; the runtime's own
        // drop is the backstop.
        handle.task = None;
        self.single_instance_rx = None;
        self.single_instance = None;
    }
}

impl Drop for LinuxPlatform {
    fn drop(&mut self) {
        self.send(ServiceMessage::Shutdown);
        self.single_instance = None;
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

/// Owns every Linux service until the engine shuts down.
async fn run_services(
    mut messages: mpsc::UnboundedReceiver<ServiceMessage>,
    events: PlatformEventSender,
    mut single_instance_rx: Option<mpsc::UnboundedReceiver<SingleInstanceCommand>>,
    enable_tray: bool,
) {
    let (mut mpris, mut mpris_rx) = match MprisService::start().await {
        Ok((service, commands)) => (Some(service), Some(commands)),
        Err(err) => {
            warn!(error = %err, "MPRIS disabled/unavailable");
            (None, None)
        }
    };

    let (profile, profile_rx) = PowerProfileMonitor::start().await;
    let mut profile_rx = Some(profile_rx);
    events.send(PlatformEvent::PowerProfileChanged(profile));
    let mut scheme_rx = Some(portal::watch_color_scheme());

    let mut tray: Option<TrayService> = None;
    let mut tray_rx: Option<mpsc::UnboundedReceiver<TrayAction>> = None;
    let mut tray_title = "Azurose".to_owned();
    let mut tray_toggles = TrayToggles::default();
    if enable_tray {
        match TrayService::start().await {
            Ok((service, actions)) => {
                tray = Some(service);
                tray_rx = Some(actions);
            }
            Err(err) => warn!(error = %err, "System tray unavailable"),
        }
    }
    events.send(PlatformEvent::TrayAvailable(tray.is_some()));

    loop {
        tokio::select! {
            message = messages.recv() => match message {
                Some(ServiceMessage::MediaSession(session)) => {
                    if let Some(mpris) = mpris.as_ref() {
                        mpris.update_state(session).await;
                    }
                }
                Some(ServiceMessage::Position(position_us)) => {
                    if let Some(mpris) = mpris.as_ref() {
                        mpris.update_position(position_us).await;
                    }
                }
                Some(ServiceMessage::Seek(position_us)) => {
                    if let Some(mpris) = mpris.as_ref() {
                        mpris.seeked_to(position_us).await;
                    }
                }
                Some(ServiceMessage::TrayTitle(title)) => {
                    tray_title = title;
                    if let Some(tray) = tray.as_ref() {
                        tray.update_title(tray_title.clone()).await;
                    }
                }
                Some(ServiceMessage::TrayToggles(toggles)) => {
                    tray_toggles = toggles;
                    if let Some(tray) = tray.as_ref() {
                        tray.update_toggles(toggles).await;
                    }
                }
                Some(ServiceMessage::SetTrayEnabled(enabled)) => {
                    if enabled {
                        if tray.is_none() {
                            match TrayService::start().await {
                                Ok((service, actions)) => {
                                    tray = Some(service);
                                    tray_rx = Some(actions);
                                    if let Some(tray) = tray.as_ref() {
                                        tray.update_title(tray_title.clone()).await;
                                        tray.update_toggles(tray_toggles).await;
                                    }
                                }
                                Err(err) => warn!(error = %err, "System tray unavailable"),
                            }
                        }
                        events.send(PlatformEvent::TrayAvailable(tray.is_some()));
                    } else if tray.take().is_some() {
                        tray_rx = None;
                        events.send(PlatformEvent::TrayAvailable(false));
                    }
                }
                Some(ServiceMessage::Shutdown) | None => break,
            },
            command = recv_opt(&mut mpris_rx) => match command {
                Some(command) => events.send(PlatformEvent::MediaCommand(command)),
                None => mpris_rx = None,
            },
            action = recv_opt(&mut tray_rx) => match action {
                Some(action) => events.send(PlatformEvent::TrayAction(action)),
                None => tray_rx = None,
            },
            profile = recv_opt(&mut profile_rx) => match profile {
                Some(profile) => events.send(PlatformEvent::PowerProfileChanged(profile)),
                None => profile_rx = None,
            },
            dark = recv_opt(&mut scheme_rx) => match dark {
                Some(dark) => events.send(PlatformEvent::SystemColorScheme { dark }),
                None => scheme_rx = None,
            },
            forwarded = recv_opt(&mut single_instance_rx) => match forwarded {
                Some(command) => events.send(forwarded_launch_event(command)),
                None => single_instance_rx = None,
            },
        }
    }

    if let Some(tray) = tray.take() {
        tray.shutdown().await;
    }
    drop(mpris.take());
    debug!("Linux platform services stopped");
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_app_dir(label: &str) -> PathBuf {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "azurose-linux-platform-{label}-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_fresh_app_dir_becomes_the_primary_instance() {
        let dir = temp_app_dir("primary");
        let platform = LinuxPlatform::new(&dir);
        assert!(platform.is_primary());
        assert_eq!(platform.app_dir(), dir.as_path());
        drop(platform);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn forwarded_launches_map_to_platform_events() {
        assert_eq!(
            forwarded_launch_event(SingleInstanceCommand::Raise),
            PlatformEvent::WindowAction(WindowAction::Raise)
        );
        assert_eq!(
            forwarded_launch_event(SingleInstanceCommand::OpenUris(vec![
                "/music/a b.flac".to_owned(),
                "file:///music/c.flac".to_owned(),
            ])),
            PlatformEvent::OpenUris(vec![
                "/music/a b.flac".to_owned(),
                "file:///music/c.flac".to_owned(),
            ])
        );
    }

    #[test]
    fn a_second_platform_instance_is_secondary() {
        let dir = temp_app_dir("secondary");
        let primary = LinuxPlatform::new(&dir);
        let secondary = LinuxPlatform::new(&dir);
        assert!(primary.is_primary());
        assert!(!secondary.is_primary());
        assert!(LinuxPlatform::without_single_instance(&dir).is_primary());
        drop(secondary);
        drop(primary);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
