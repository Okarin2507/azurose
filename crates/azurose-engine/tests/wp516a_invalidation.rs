//! WP5.16a: automatic queue changes keep the undo slot; explicit user edits withdraw it.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/mock.rs"]
mod mock;
#[path = "support/wp516a.rs"]
mod support;

use std::time::Duration;

use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::engine as engine_command;
use azurose_engine::protocol::command::transport;
use azurose_engine::protocol::query::QueueSection;
use azurose_engine::protocol::types::QueueRef;

use harness::*;
use mock::Call;
use support::{
    loaded_keys, queue_ids, wait_queue_changed, wait_snapshot, wait_undo_available,
    wait_undo_expired,
};

#[test]
fn a_natural_track_end_does_not_withdraw_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-natural-end");
    let (engine, handle) = start(&dir, base_settings());
    play(
        &engine,
        vec![
            track("a", "Album", 180.0),
            track("b", "Album", 180.0),
            track("c", "Album", 180.0),
        ],
    );
    assert!(
        wait_for_call(
            &handle,
            |call| matches!(call, Call::Load { .. }),
            Duration::from_secs(10)
        )
        .is_some()
    );
    wait_queue_changed(&engine);
    engine.send(Command::Transport(transport::Command::RemoveFromQueue(
        QueueRef::Source(2),
    )));
    let (token, _) = wait_undo_available(&engine);
    // The track ends: the engine advances automatically and the queue revision changes. That is
    // not a user edit, so the undo slot must survive it.
    handle.emit(azurose_engine::backend::BackendEvent::Ended);
    wait_snapshot(&engine, "the automatic advance to b", |snapshot| {
        snapshot.queue.current == Some(QueueRef::Source(1))
    });
    assert!(
        wait_for_call(
            &handle,
            |call| matches!(call, Call::Load { item, .. } if item.key == "b"),
            Duration::from_secs(10)
        )
        .is_some()
    );
    handle.clear_calls();
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_queue_changed(&engine);
    let restored = block_on(engine.snapshot()).expect("snapshot");
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b", "c"]);
    assert_eq!(
        restored.queue.current,
        Some(QueueRef::Source(1)),
        "the track that kept playing stays current"
    );
    assert!(restored.playback.playing);
    assert!(
        loaded_keys(&handle).is_empty(),
        "undo must not jump the audio"
    );
}

#[test]
fn a_repeat_toggle_does_not_withdraw_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-repeat");
    let (engine, _handle) = start(&dir, base_settings());
    play(
        &engine,
        vec![
            track("a", "Album", 180.0),
            track("b", "Album", 180.0),
            track("c", "Album", 180.0),
        ],
    );
    wait_queue_changed(&engine);
    engine.send(Command::Transport(transport::Command::RemoveFromQueue(
        QueueRef::Source(2),
    )));
    let (token, _) = wait_undo_available(&engine);
    engine.send(Command::Transport(transport::Command::CycleRepeat));
    wait_snapshot(&engine, "the repeat toggle", |snapshot| {
        snapshot.queue.repeat != azurose_engine::protocol::types::RepeatMode::Off
    });
    assert!(
        engine.send(Command::Engine(engine_command::Command::Undo { token })),
        "the repeat toggle must leave the undo slot alive"
    );
    wait_snapshot(&engine, "the restored source row", |snapshot| {
        snapshot.queue.source.len == 3
    });
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b", "c"]);
}

#[test]
fn an_insert_withdraws_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-insert");
    let (engine, _handle) = start(&dir, base_settings());
    play(
        &engine,
        vec![
            track("a", "Album", 180.0),
            track("b", "Album", 180.0),
            track("c", "Album", 180.0),
        ],
    );
    wait_queue_changed(&engine);
    engine.send(Command::Transport(transport::Command::RemoveFromQueue(
        QueueRef::Source(2),
    )));
    let (token, _) = wait_undo_available(&engine);
    engine.send(Command::Transport(transport::Command::InsertIntoQueue(
        vec![track("u1", "User", 120.0)],
    )));
    wait_undo_expired(&engine, token);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired(&engine, token);
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b"]);
    assert_eq!(queue_ids(&engine, QueueSection::PlayNext), ["u1"]);
}
