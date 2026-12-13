//! WP5.16a round 5: the queue undo follows the current *entry* (row), not the track id.
//!
//! Each test drives the exact backend path it names (gapless `Advanced`, a load-failure skip, a
//! backend-driven crossfade swap) and waits on a condition that only the handled event makes true.
#[path = "support/harness.rs"]
mod harness;
#[path = "support/mock.rs"]
mod mock;
#[path = "support/wp516a.rs"]
mod support;

use std::time::Duration;

use azurose_engine::backend::{
    BackendCaps, BackendEvent, CrossfadeMode, CrossfadeSwap, StreamInfo,
};
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::engine as engine_command;
use azurose_engine::protocol::command::transport;
use azurose_engine::protocol::query::QueueSection;
use azurose_engine::protocol::types::{QueueRef, RepeatMode};

use harness::*;
use mock::Call;
use support::{queue_ids, wait_snapshot, wait_undo_available, wait_undo_expired_fast};

fn revision(engine: &azurose_engine::Engine) -> u64 {
    block_on(engine.snapshot())
        .expect("snapshot")
        .queue
        .revision
}

fn wait_load(handle: &mock::MockHandle, key: &str) {
    assert!(
        wait_for_call(
            handle,
            |call| matches!(call, Call::Load { item, .. } if item.key == key),
            Duration::from_secs(10)
        )
        .is_some(),
        "no load of {key}"
    );
}

fn wait_set_next(handle: &mock::MockHandle, key: &str) {
    assert!(
        wait_for_call(
            handle,
            |call| matches!(call, Call::SetNext(Some(item)) if item.key == key),
            Duration::from_secs(10)
        )
        .is_some(),
        "the backend was never handed {key} as its next file"
    );
}

/// Drives a gapless `Advanced` into the same entry: the backend reports that it moved on into the
/// file it was handed, which is the current row again.
fn advance_into_the_same_entry(engine: &azurose_engine::Engine, handle: &mock::MockHandle) {
    let current = block_on(engine.snapshot()).expect("snapshot").queue.current;
    let before = revision(engine);
    handle.emit(BackendEvent::Advanced {
        key: "a".to_owned(),
    });
    // `Followed` announces the queue again: only the handled event bumps the revision.
    wait_snapshot(engine, "the handled Advanced", |snapshot| {
        snapshot.queue.revision > before
    });
    assert_eq!(
        block_on(engine.snapshot()).expect("snapshot").queue.current,
        current,
        "the replay stays on the same entry"
    );
}

#[test]
fn a_gapless_repeat_one_replay_keeps_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-gapless-repeat-one");
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    support::play_three(&engine, &handle);
    wait_snapshot(&engine, "the first track", |snapshot| {
        snapshot.playback.playing
    });
    let token = support::arm_slot(&engine);
    handle.clear_calls();
    // Off -> All -> One
    engine.send(Command::Transport(transport::Command::CycleRepeat));
    engine.send(Command::Transport(transport::Command::CycleRepeat));
    wait_snapshot(&engine, "repeat one", |snapshot| {
        snapshot.queue.repeat == RepeatMode::One
    });
    // Repeat One hands the current track to the backend as its gapless next file.
    wait_set_next(&handle, "a");
    advance_into_the_same_entry(&engine, &handle);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_snapshot(&engine, "the restored source row", |snapshot| {
        snapshot.queue.source.len == 3
    });
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b", "c"]);
}

#[test]
fn a_one_track_repeat_all_replay_keeps_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-gapless-repeat-all");
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    play(
        &engine,
        vec![track("a", "Album A", 180.0), track("b", "Album B", 180.0)],
    );
    wait_load(&handle, "a");
    wait_snapshot(&engine, "the first track", |snapshot| {
        snapshot.playback.playing
    });
    // The source is now the one track `a`.
    engine.send(Command::Transport(transport::Command::RemoveFromQueue(
        QueueRef::Source(1),
    )));
    let (token, _) = wait_undo_available(&engine);
    handle.clear_calls();
    engine.send(Command::Transport(transport::Command::CycleRepeat));
    wait_snapshot(&engine, "repeat all", |snapshot| {
        snapshot.queue.repeat == RepeatMode::All
    });
    wait_set_next(&handle, "a");
    advance_into_the_same_entry(&engine, &handle);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_snapshot(&engine, "the restored source row", |snapshot| {
        snapshot.queue.source.len == 2
    });
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b"]);
}

#[test]
fn an_error_skip_to_a_duplicate_id_withdraws_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-error-skip-duplicate");
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    play(
        &engine,
        vec![
            track("a", "Album A", 180.0),
            track("a", "Album A", 180.0),
            track("c", "Album C", 180.0),
        ],
    );
    wait_load(&handle, "a");
    engine.send(Command::Transport(transport::Command::RemoveFromQueue(
        QueueRef::Source(2),
    )));
    let (token, _) = wait_undo_available(&engine);
    handle.clear_calls();
    // The first copy fails to load: the engine skips to the second copy (same id, new entry).
    handle.emit(mock::playback_error("a", "test load failure"));
    wait_snapshot(&engine, "the skip to the second copy", |snapshot| {
        snapshot.queue.current == Some(QueueRef::Source(1))
    });
    wait_load(&handle, "a");
    wait_undo_expired_fast(&engine, token);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired_fast(&engine, token);
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "a"]);
    assert_eq!(
        block_on(engine.snapshot()).expect("snapshot").queue.current,
        Some(QueueRef::Source(1)),
        "the refused undo must not move the queue away from the loaded entry"
    );
}

#[test]
fn a_crossfade_into_a_duplicate_id_withdraws_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-crossfade-duplicate");
    let mut settings = base_settings();
    settings.crossfade_seconds = 2;
    let (engine, handle) = start_with_undo_window(&dir, settings, Duration::from_secs(60));
    handle.set_caps(BackendCaps {
        crossfade: CrossfadeMode::BackendDriven,
        ..BackendCaps::SILENT
    });
    // Same id on two albums: the fade applies (an album heard in order would stay gapless).
    play(
        &engine,
        vec![
            track("a", "Album A", 180.0),
            track("a", "Album B", 180.0),
            track("c", "Album C", 180.0),
        ],
    );
    wait_load(&handle, "a");
    wait_snapshot(&engine, "the first track playing", |snapshot| {
        snapshot.playback.playing && snapshot.playback.duration_s >= 180.0
    });
    engine.send(Command::Transport(transport::Command::RemoveFromQueue(
        QueueRef::Source(2),
    )));
    let (token, _) = wait_undo_available(&engine);
    handle.emit(BackendEvent::Position(178.5));
    assert!(
        wait_for_call(
            &handle,
            |call| matches!(call, Call::BeginCrossfade { item, .. } if item.key == "a"),
            Duration::from_secs(10)
        )
        .is_some(),
        "the fade into the second copy did not start"
    );
    handle.emit(BackendEvent::CrossfadeCompleted(CrossfadeSwap {
        key: "a".to_owned(),
        position_s: Some(0.0),
        duration_s: Some(180.0),
        stream: StreamInfo::default(),
    }));
    wait_snapshot(&engine, "the swap to the second copy", |snapshot| {
        snapshot.queue.current == Some(QueueRef::Source(1))
    });
    wait_undo_expired_fast(&engine, token);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired_fast(&engine, token);
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "a"]);
    assert_eq!(
        block_on(engine.snapshot()).expect("snapshot").queue.current,
        Some(QueueRef::Source(1))
    );
}
