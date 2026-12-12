//! Regression tests for the second WP3.3 review findings: the Direct bridge receiver, output
//! switches during a fade, the off-thread holder scan, worker panics and bounded shutdown.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use azurose_core::backend::{
    BackendErrorKind, BackendEvent, MediaItem, OutputError, OutputId, OutputMode, OutputRequest,
    PlaybackBackend,
};
use tokio::sync::mpsc;

use super::super::direct;
use super::super::worker::{BackendWorker, Command};
use super::super::worker_guard::bridge_rx_after_enter;
use super::super::{MpvBackend, join_bounded};
use super::{futures_lite_block_on, main_engine, worker};
use crate::mpv_engine::{AO_INIT_FAILED, EngineEvent};

fn output_request(id: OutputId) -> OutputRequest {
    OutputRequest {
        mode: if id.is_direct() {
            OutputMode::Direct
        } else {
            OutputMode::Shared
        },
        id,
        live: true,
        playing: false,
        volume: 0.5,
        muted: false,
        follow_system_volume: false,
    }
}

/// A real `MpvEngine` spare (no libmpv in tests) and an active fade.
fn active_backend_fade(worker: &mut BackendWorker) {
    worker.crossfade.spare = Some(main_engine());
    worker.crossfade.begin(
        MediaItem::local("b", "/music/b.flac"),
        Duration::from_secs(5),
    );
    assert!(worker.crossfade.is_active());
}

/// Finding 3: a shared→shared switch must cancel the backend fade, not leave the spare fading
/// on the old sink while the engine forgets it.
#[test]
fn a_shared_output_switch_cancels_the_backend_fade() {
    let mut worker = worker();
    worker.recovered_pinned = true;
    worker.engine.force_running.store(true, Ordering::Release);
    active_backend_fade(&mut worker);

    let result = futures_lite_block_on(worker.select_output_impl(output_request(OutputId::Named(
        "pipewire/alsa_output.test".to_owned(),
    ))));
    assert!(result.is_ok(), "the shared switch failed: {result:?}");
    assert_eq!(worker.mode, OutputMode::Shared);
    assert!(
        !worker.crossfade.is_active(),
        "the fade survived a shared output switch"
    );
}

/// Finding 3 (backstop): the backend cancels at the top of the switch, even when opening the
/// new Direct device fails.
#[test]
fn a_failed_direct_switch_still_cancels_the_backend_fade() {
    let mut worker = worker();
    worker.recovered_pinned = true;
    active_backend_fade(&mut worker);

    let result = futures_lite_block_on(worker.select_output_impl(output_request(
        OutputId::DirectAlsa("alsa/hw:CARD=__azurose_missing__,DEV=0".to_owned()),
    )));
    assert!(result.is_err(), "a missing card must fail");
    assert!(
        !worker.crossfade.is_active(),
        "the fade survived the failed switch"
    );
}

/// Finding 1: the bridge receiver survives a switch that keeps the bridge, and a failed switch
/// while the bridge is still alive. Dropping it would detach the worker from its events.
#[test]
fn a_direct_switch_keeps_the_bridge_receiver_when_the_bridge_survives() {
    let (old_tx, old_rx) = mpsc::unbounded_channel::<direct::BridgeEvent>();
    let (next_rx, outcome) = bridge_rx_after_enter(Some(old_rx), Ok(None), true);
    assert!(outcome.is_ok());
    assert!(next_rx.is_some(), "the receiver was dropped");
    assert!(
        !old_tx.is_closed(),
        "the receiver was dropped although the bridge survived"
    );

    let (old_tx, old_rx) = mpsc::unbounded_channel::<direct::BridgeEvent>();
    let (next_rx, outcome) =
        bridge_rx_after_enter(Some(old_rx), Err(OutputError::UnknownDevice), true);
    assert!(outcome.is_err());
    assert!(next_rx.is_some());
    assert!(!old_tx.is_closed());
}

/// Finding 1: a new bridge replaces the old receiver, and a switch that tore the bridge down
/// must not resurrect a dead receiver.
#[test]
fn a_direct_switch_replaces_the_receiver_only_with_a_new_bridge() {
    let (old_tx, old_rx) = mpsc::unbounded_channel::<direct::BridgeEvent>();
    let (new_tx, new_rx) = mpsc::unbounded_channel::<direct::BridgeEvent>();
    let (next_rx, outcome) = bridge_rx_after_enter(Some(old_rx), Ok(Some(new_rx)), true);
    assert!(outcome.is_ok());
    assert!(next_rx.is_some());
    assert!(old_tx.is_closed(), "the old receiver outlived its bridge");
    drop(next_rx);
    assert!(new_tx.is_closed());

    let (_old_tx, old_rx) = mpsc::unbounded_channel::<direct::BridgeEvent>();
    let (next_rx, outcome) = bridge_rx_after_enter(Some(old_rx), Ok(None), false);
    assert!(outcome.is_ok());
    assert!(next_rx.is_none(), "a dead bridge receiver was kept");
}

/// Finding 8: an output failure scans `/proc` off the worker and reports the error later
/// through the command channel.
#[test]
fn an_output_failure_scans_the_card_holders_off_the_worker() {
    let mut worker = worker();
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink_seen = Arc::clone(&seen);
    worker.events = Some(Arc::new(move |event| {
        sink_seen
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(event);
    }));

    futures_lite_block_on(async {
        worker.handle_main_event(EngineEvent::PlaybackFailed {
            path: "track-a".to_owned(),
            reason: AO_INIT_FAILED.to_owned(),
        });
        assert!(
            seen.lock().unwrap_or_else(|p| p.into_inner()).is_empty(),
            "the worker scanned /proc synchronously"
        );
        let command = tokio::time::timeout(Duration::from_secs(2), worker.command_rx.recv())
            .await
            .expect("the holder scan never answered")
            .expect("the command channel closed");
        assert!(matches!(command, Command::OutputFailure { .. }));
        worker.handle_command(command).await;
    });

    let events = seen.lock().unwrap_or_else(|p| p.into_inner());
    match events.as_slice() {
        [
            BackendEvent::Error {
                key,
                reason,
                kind,
                holders,
            },
        ] => {
            assert_eq!(key, "track-a");
            assert_eq!(reason, AO_INIT_FAILED);
            assert_eq!(*kind, BackendErrorKind::Output);
            assert!(holders.is_empty());
        }
        other => panic!("unexpected events: {other:?}"),
    }
}

/// Finding 6: a panic in the worker loop reports `Exited` and clears `running` on unwind.
#[test]
fn a_worker_panic_reports_exit_and_clears_running() {
    let mut worker = worker();
    worker.running.store(true, Ordering::Release);
    let running = Arc::clone(&worker.running);
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink_seen = Arc::clone(&seen);
    worker.events = Some(Arc::new(move |event| {
        sink_seen
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(event);
    }));

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let _worker = worker;
        panic!("worker panic");
    }));
    assert!(result.is_err());
    assert!(!running.load(Ordering::Acquire));
    assert_eq!(
        seen.lock().unwrap_or_else(|p| p.into_inner()).as_slice(),
        &[BackendEvent::Exited]
    );
}

/// Finding 4: `shutdown` still reaches the worker when it is not running (Exited, failed
/// start), so Direct release and the bridge teardown always run.
#[test]
fn shutdown_reaches_the_worker_even_when_it_is_not_running() {
    let (commands, mut command_rx) = mpsc::unbounded_channel();
    let (seen_tx, seen_rx) = std::sync::mpsc::channel();
    let thread = std::thread::spawn(move || {
        if let Some(Command::Shutdown(reply)) = command_rx.blocking_recv() {
            let _ = seen_tx.send(());
            let _ = reply.send(());
        }
    });
    let mut backend = MpvBackend {
        commands,
        running: Arc::new(AtomicBool::new(false)),
        current_is_http: Arc::new(AtomicBool::new(false)),
        video_supported: Arc::new(AtomicBool::new(false)),
        shutdown_done: Arc::new(AtomicBool::new(false)),
        thread: Some(thread),
    };
    futures_lite_block_on(backend.shutdown());
    seen_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("shutdown was skipped because the worker was not running");
}

/// Finding 5: the bounded join detaches a wedged worker instead of hanging `Drop`.
#[test]
fn a_bounded_join_detaches_a_thread_that_does_not_finish() {
    let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
    let thread = std::thread::spawn(move || {
        let _ = release_rx.recv();
    });
    let started = std::time::Instant::now();
    join_bounded(thread, Duration::from_millis(50));
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "the bounded join blocked for {:?}",
        started.elapsed()
    );
    let _ = release_tx.send(());
}

/// Finding 5: a worker that already finished is reaped immediately.
#[test]
fn a_bounded_join_reaps_a_finished_thread_immediately() {
    let thread = std::thread::spawn(|| {});
    let started = std::time::Instant::now();
    join_bounded(thread, Duration::from_secs(1));
    assert!(started.elapsed() < Duration::from_millis(500));
}

/// Finding 7: shutdown detaches mpv from the Direct card before the timed mpv shutdown, as
/// the old controller did.
#[cfg(target_os = "linux")]
#[test]
fn shutdown_detaches_mpv_before_stopping_it() {
    let mut worker = worker();
    worker.direct = super::super::direct::DirectOutput::active_mixerless_for_test();
    futures_lite_block_on(worker.shutdown_impl());

    let ops = worker.engine.recorded_ops();
    let null_at = ops
        .iter()
        .position(|op| *op == "device:null")
        .unwrap_or_else(|| panic!("mpv was never detached: {ops:?}"));
    let shutdown_at = ops
        .iter()
        .position(|op| *op == "shutdown")
        .unwrap_or_else(|| panic!("mpv was never shut down: {ops:?}"));
    assert!(
        null_at < shutdown_at,
        "mpv was stopped before leaving the Direct card: {ops:?}"
    );
}
