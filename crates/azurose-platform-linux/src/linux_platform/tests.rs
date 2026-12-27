//! Tests for the platform task's message loop and its shutdown handshake.
//!
//! Everything here runs without a session bus: the loop is driven through `service_loop` with fake
//! tray services (`test_support`), and the shutdown handshake is exercised through the same
//! `ServiceHandle` the real task installs. The single-instance socket needs only a tempdir.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use azurose_core::platform::{PlatformEvent, PlatformEventSender, PlatformServices};
use tokio::sync::mpsc;

use super::test_support::{self, FakeTrayLauncher, Trace};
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

fn event_channel() -> (PlatformEventSender, mpsc::UnboundedReceiver<PlatformEvent>) {
    let (tx, rx) = mpsc::unbounded_channel();
    let sender = PlatformEventSender::new(move |event| {
        let _ = tx.send(event);
    });
    (sender, rx)
}

fn traced_event_channel(
    trace: Trace,
) -> (PlatformEventSender, mpsc::UnboundedReceiver<PlatformEvent>) {
    let (tx, rx) = mpsc::unbounded_channel();
    let sender = PlatformEventSender::new(move |event| {
        trace.push(format!("event:{event:?}"));
        let _ = tx.send(event);
    });
    (sender, rx)
}

async fn next_event(rx: &mut mpsc::UnboundedReceiver<PlatformEvent>) -> PlatformEvent {
    tokio::time::timeout(Duration::from_secs(2), rx.recv())
        .await
        .expect("a platform event within 2 s")
        .expect("the platform event channel is open")
}

fn fake_services(launcher: FakeTrayLauncher) -> Services {
    Services {
        mpris: None,
        mpris_rx: None,
        profile_rx: None,
        scheme_rx: None,
        tray: None,
        tray_rx: None,
        tray_launcher: test_support::launcher(&launcher),
    }
}

/// Services already running a fake tray, as `Services::start` would with `enable_tray=true`.
fn services_with_tray(launcher: &FakeTrayLauncher) -> Services {
    let (tray, tray_rx) = launcher.start();
    Services {
        mpris: None,
        mpris_rx: None,
        profile_rx: None,
        scheme_rx: None,
        tray: Some(tray),
        tray_rx: Some(tray_rx),
        tray_launcher: test_support::launcher(launcher),
    }
}

#[test]
fn a_fresh_app_dir_becomes_the_primary_instance() {
    let dir = temp_app_dir("primary");
    let platform = LinuxPlatform::new(&dir, &[]);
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
    let primary = LinuxPlatform::new(&dir, &[]);
    let secondary = LinuxPlatform::new(&dir, &[]);
    assert!(primary.is_primary());
    assert!(!secondary.is_primary());
    assert!(LinuxPlatform::without_single_instance(&dir, &[]).is_primary());
    drop(secondary);
    drop(primary);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_secondary_launch_forwards_its_uris_to_the_primary_events() {
    let dir = temp_app_dir("forward-open");
    let mut primary = LinuxPlatform::new(&dir, &[]);
    assert!(primary.is_primary());
    let single_instance_rx = primary.single_instance_rx.take();
    let (events, mut event_rx) = event_channel();
    let (messages, message_rx) = mpsc::unbounded_channel();
    let loop_task = tokio::spawn(service_loop(
        message_rx,
        events,
        single_instance_rx,
        Arc::new(PositionState::default()),
        fake_services(FakeTrayLauncher::default()),
    ));

    // The constructor forwards this launch's paths / URIs to the running primary.
    let secondary = LinuxPlatform::new(&dir, &["file:///x.flac".to_owned()]);
    assert!(!secondary.is_primary());
    assert_eq!(
        next_event(&mut event_rx).await,
        PlatformEvent::OpenUris(vec!["file:///x.flac".to_owned()])
    );

    messages.send(ServiceMessage::Shutdown).unwrap();
    tokio::time::timeout(Duration::from_secs(2), loop_task)
        .await
        .expect("the loop stops")
        .expect("the loop task does not panic");
    drop(secondary);
    drop(primary);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn disabling_the_tray_awaits_its_shutdown_before_reporting() {
    let trace = Trace::default();
    let launcher = FakeTrayLauncher::with_trace(trace.clone());
    let (events, mut event_rx) = traced_event_channel(trace.clone());
    let (messages, message_rx) = mpsc::unbounded_channel();
    let loop_task = tokio::spawn(service_loop(
        message_rx,
        events,
        None,
        Arc::new(PositionState::default()),
        fake_services(launcher.clone()),
    ));

    messages.send(ServiceMessage::SetTrayEnabled(true)).unwrap();
    assert_eq!(
        next_event(&mut event_rx).await,
        PlatformEvent::TrayAvailable(true)
    );
    let first = launcher.last().expect("the setting started a tray");

    let title = "Azurose — Artist - Song".to_owned();
    messages
        .send(ServiceMessage::TrayTitle(title.clone()))
        .unwrap();
    // Duplicate title must be skipped before touching the tray backend.
    messages
        .send(ServiceMessage::TrayTitle(title.clone()))
        .unwrap();
    let toggles = TrayToggles {
        minimize_to_tray: false,
        watch_folders: true,
        accent_from_cover: true,
    };
    messages.send(ServiceMessage::TrayToggles(toggles)).unwrap();
    // Duplicate toggles must be skipped as well.
    messages.send(ServiceMessage::TrayToggles(toggles)).unwrap();

    messages
        .send(ServiceMessage::SetTrayEnabled(false))
        .unwrap();
    assert_eq!(
        next_event(&mut event_rx).await,
        PlatformEvent::TrayAvailable(false)
    );
    assert_eq!(first.shutdowns(), 1, "the tray service was shut down");
    // Initial SetTrayEnabled(true) pushes defaults (1), then the first changed update (2);
    // the duplicate messages sent above must not increment these further.
    assert_eq!(first.title_updates(), 2, "duplicate TrayTitle is skipped");
    assert_eq!(first.toggles_updates(), 2, "duplicate TrayToggles is skipped");
    assert_eq!(
        trace.snapshot(),
        vec![
            "event:TrayAvailable(true)",
            "tray-shutdown",
            "event:TrayAvailable(false)",
        ],
        "TrayAvailable(false) must follow the tray's shutdown"
    );

    // Re-enabling starts a fresh tray with the last title and toggles: nothing is orphaned and the
    // new host is not left showing the defaults.
    messages.send(ServiceMessage::SetTrayEnabled(true)).unwrap();
    assert_eq!(
        next_event(&mut event_rx).await,
        PlatformEvent::TrayAvailable(true)
    );
    assert_eq!(launcher.len(), 2, "a new tray, not the shut-down one");
    let second = launcher.last().expect("the re-enabled tray");
    assert_eq!(second.title().as_deref(), Some(title.as_str()));
    assert_eq!(second.title_updates(), 1, "re-enable pushes cached title");
    assert_eq!(second.toggles(), Some(toggles));
    assert_eq!(second.toggles_updates(), 1, "re-enable pushes cached toggles");

    messages.send(ServiceMessage::Shutdown).unwrap();
    tokio::time::timeout(Duration::from_secs(2), loop_task)
        .await
        .expect("the loop stops")
        .expect("the loop task does not panic");
    assert_eq!(
        second.shutdowns(),
        1,
        "the last tray is torn down on shutdown"
    );
}

#[tokio::test]
async fn a_closed_tray_channel_disables_the_tray() {
    let trace = Trace::default();
    let launcher = FakeTrayLauncher::with_trace(trace.clone());
    let (events, mut event_rx) = traced_event_channel(trace);
    let (messages, message_rx) = mpsc::unbounded_channel();
    let loop_task = tokio::spawn(service_loop(
        message_rx,
        events,
        None,
        Arc::new(PositionState::default()),
        services_with_tray(&launcher),
    ));
    let tray = launcher.last().expect("the startup tray");

    // The StatusNotifier host disappears: no more actions will ever arrive.
    tray.close_actions_channel();
    assert_eq!(
        next_event(&mut event_rx).await,
        PlatformEvent::TrayAvailable(false)
    );
    assert_eq!(
        tray.shutdowns(),
        1,
        "the dead tray is shut down, not leaked"
    );

    // The setting can still turn the tray back on.
    messages.send(ServiceMessage::SetTrayEnabled(true)).unwrap();
    assert_eq!(
        next_event(&mut event_rx).await,
        PlatformEvent::TrayAvailable(true)
    );
    assert_eq!(launcher.len(), 2);

    messages.send(ServiceMessage::Shutdown).unwrap();
    tokio::time::timeout(Duration::from_secs(2), loop_task)
        .await
        .expect("the loop stops")
        .expect("the loop task does not panic");
}

#[tokio::test]
async fn shutdown_tears_the_tray_down_and_stops_the_loop() {
    let launcher = FakeTrayLauncher::default();
    let (events, mut event_rx) = event_channel();
    let (messages, message_rx) = mpsc::unbounded_channel();
    let loop_task = tokio::spawn(service_loop(
        message_rx,
        events,
        None,
        Arc::new(PositionState::default()),
        services_with_tray(&launcher),
    ));
    let tray = launcher.last().expect("the startup tray");

    messages.send(ServiceMessage::Shutdown).unwrap();
    tokio::time::timeout(Duration::from_secs(2), loop_task)
        .await
        .expect("the loop stops")
        .expect("the loop task does not panic");
    assert_eq!(tray.shutdowns(), 1);
    assert!(
        event_rx.try_recv().is_err(),
        "shutdown does not announce a tray change: the engine is exiting"
    );
}

#[tokio::test]
async fn a_panicking_platform_task_reports_the_tray_unavailable() {
    let (events, mut event_rx) = event_channel();
    let (finished_tx, finished_rx) = std::sync::mpsc::channel();
    let task = tokio::spawn(run_guarded(
        async {
            panic!("platform task panicked in a test");
        },
        events,
        finished_tx,
    ));

    assert_eq!(
        next_event(&mut event_rx).await,
        PlatformEvent::TrayAvailable(false)
    );
    tokio::time::timeout(Duration::from_secs(2), task)
        .await
        .expect("the guarded task returns")
        .expect("the panic is caught, not the task jointure");
    finished_rx
        .try_recv()
        .expect("teardown is signalled after a panic");
}

#[test]
fn shutdown_returns_within_the_bound_when_the_task_is_wedged() {
    let dir = temp_app_dir("wedged");
    let mut platform = LinuxPlatform::without_single_instance(&dir, &[]);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .expect("test runtime");
    let (sender, _messages) = mpsc::unbounded_channel();
    let (_finished_tx, finished) = std::sync::mpsc::channel();
    let task = runtime.spawn(std::future::pending::<()>());
    platform.install(sender, task, finished);

    let started = Instant::now();
    platform.shutdown();
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_millis(900),
        "shutdown must wait for the teardown signal ({elapsed:?})"
    );
    assert!(
        elapsed < Duration::from_secs(2),
        "shutdown must return within its bound even for a wedged task ({elapsed:?})"
    );

    drop(platform);
    runtime.shutdown_timeout(Duration::from_secs(1));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn shutdown_waits_for_a_cooperative_teardown() {
    let dir = temp_app_dir("cooperative");
    let mut platform = LinuxPlatform::without_single_instance(&dir, &[]);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .expect("test runtime");
    let (sender, _messages) = mpsc::unbounded_channel();
    let (finished_tx, finished) = std::sync::mpsc::channel();
    let task = runtime.spawn(async move {
        tokio::time::sleep(Duration::from_millis(150)).await;
        let _ = finished_tx.send(());
    });
    platform.install(sender, task, finished);

    let started = Instant::now();
    platform.shutdown();
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_millis(100),
        "shutdown must wait for the teardown handshake ({elapsed:?})"
    );
    assert!(
        elapsed < Duration::from_millis(900),
        "a cooperative teardown must not hit the bound ({elapsed:?})"
    );

    drop(platform);
    runtime.shutdown_timeout(Duration::from_secs(1));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn position_publishes_coalesce_to_one_queued_update() {
    let dir = temp_app_dir("position");
    let platform = LinuxPlatform::without_single_instance(&dir, &[]);
    let (sender, mut messages) = mpsc::unbounded_channel();
    platform
        .services
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .sender = Some(sender);

    for i in 0..100 {
        platform.publish_position(i * 1_000);
    }
    assert!(matches!(messages.try_recv(), Ok(ServiceMessage::Position)));
    assert!(
        matches!(messages.try_recv(), Err(mpsc::error::TryRecvError::Empty)),
        "positions coalesce into one queued update"
    );
    assert_eq!(platform.position.latest_us.load(Ordering::Relaxed), 99_000);

    drop(platform);
    let _ = std::fs::remove_dir_all(&dir);
}
