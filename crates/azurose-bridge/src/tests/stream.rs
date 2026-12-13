//! The attach stream: snapshot first, then filtered events; a lag produces a resync item.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use azurose_core::AppSettings;
use azurose_core::backend::SilentBackend;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::audio as audio_command;
use azurose_engine::engine_start_in_dir;

use super::{APP_DIR_LOCK, TempDir, attach_now, block_on};
use crate::api::event::{BridgeEvent, BridgeEventKind};

#[test]
fn events_stream_starts_with_a_snapshot_and_resyncs_after_a_lag() {
    let _guard = APP_DIR_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let dir = TempDir::new("forward");
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    AppSettings::default().save();
    let engine = engine_start_in_dir(dir.path().to_path_buf(), Box::new(SilentBackend::new()));
    // The snapshot request is answered only after the startup load.
    let _ = block_on(engine.snapshot()).expect("snapshot");

    let attached = attach_now(&engine);
    let collected: Arc<Mutex<Vec<BridgeEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::new(AtomicBool::new(false));
    let (stalled_tx, stalled_rx) = std::sync::mpsc::channel::<()>();
    let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
    let writer = Arc::clone(&collected);
    let first_seen = Arc::clone(&seen);
    let task_engine = Arc::clone(&engine);
    let thread = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("forwarder runtime");
        runtime.block_on(crate::api::stream::forward(
            task_engine,
            attached,
            || true,
            move |event| {
                let first = !first_seen.swap(true, Ordering::SeqCst);
                writer.lock().expect("collected").push(event);
                if first {
                    // Hold the forwarder here while the test outruns the broadcast buffer.
                    let _ = stalled_tx.send(());
                    let _ = release_rx.recv();
                }
                true
            },
        ))
    });

    stalled_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("the forwarder emitted the snapshot");
    for i in 0..5000u32 {
        assert!(engine.send(Command::Audio(audio_command::Command::SetVolume(
            f64::from(i % 100) / 100.0
        ))));
    }
    // Let the coordinator emit the whole flood before the forwarder drains again; otherwise the
    // consumer can keep up and the broadcast buffer never overflows.
    std::thread::sleep(Duration::from_millis(250));
    release_tx.send(()).expect("release the forwarder");

    let deadline = Instant::now() + Duration::from_secs(30);
    while !collected
        .lock()
        .expect("collected")
        .iter()
        .any(|event| event.kind == BridgeEventKind::Resync)
    {
        assert!(Instant::now() < deadline, "no resync item within 30 s");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(engine.shutdown());
    thread
        .join()
        .expect("forwarder thread")
        .expect("forwarder result");

    let events = collected.lock().expect("collected");
    assert_eq!(events[0].kind, BridgeEventKind::Snapshot);
    assert!(events[0].snapshot.is_some(), "the first item is the state");
    let snapshot_seq = events[0].seq;
    let resync_index = events
        .iter()
        .position(|event| event.kind == BridgeEventKind::Resync)
        .expect("a resync item");
    let resync = &events[resync_index];
    assert!(
        resync.snapshot.is_some(),
        "resync carries the fresh state"
    );
    assert!(
        resync.resync_skipped.unwrap_or(0) > 0,
        "the marker says how many events were dropped"
    );
    for event in &events[1..resync_index] {
        assert_eq!(event.kind, BridgeEventKind::Event);
        assert!(
            event.seq > snapshot_seq,
            "an event at or below the snapshot seq must be filtered"
        );
    }
    for event in &events[resync_index + 1..] {
        assert!(
            event.seq > resync.seq,
            "events after a resync must be newer than its snapshot"
        );
    }
    assert!(
        events[resync_index + 1..].iter().any(|event| matches!(
            &event.engine,
            Some(dto) if dto.kind == crate::api::event::EngineEventKind::ShutdownComplete
        )),
        "the stream keeps running after a resync"
    );
}
