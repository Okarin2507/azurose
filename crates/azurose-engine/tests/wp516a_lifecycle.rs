//! WP5.16a rounds 4–5: retries/resumes/resolves do not withdraw Undo; entry moves do.
#![allow(clippy::too_many_arguments)]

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
use azurose_engine::protocol::types::{QueueRef, RepeatMode};

use harness::*;
use mock::Call;
use support::{
    arm_slot, play_three, queue_ids, wait_queue_changed, wait_snapshot, wait_undo_available,
    wait_undo_expired_fast,
};

#[test]
fn a_duplicate_id_start_withdraws_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-duplicate-id");
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    play(
        &engine,
        vec![
            track("a", "Album A", 180.0),
            track("a", "Album A", 180.0),
            track("c", "Album C", 180.0),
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
    // Next starts the second copy of "a": same key, new play-start generation.
    engine.send(Command::Transport(transport::Command::Next));
    wait_undo_expired_fast(&engine, token);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired_fast(&engine, token);
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "a"]);
    assert_eq!(
        block_on(engine.snapshot()).expect("snapshot").queue.current,
        Some(QueueRef::Source(1))
    );
}

#[cfg(feature = "ytm")]
#[test]
fn a_radio_start_withdraws_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-radio-start");
    let mut settings = base_settings();
    settings.ytm_enabled = true;
    let (engine, handle) = start_with_undo_window(&dir, settings, Duration::from_secs(60));
    play_three(&engine, &handle);
    let token = arm_slot(&engine);
    engine.send(Command::Ytm(
        azurose_engine::protocol::command::ytm::Command::StartRadio(azurose_core::YtmTrack::new(
            "abcdefghijk",
            "Title",
            "Artist",
            "Album",
            180.0,
            None,
            None,
            None,
            None,
        )),
    ));
    wait_undo_expired_fast(&engine, token);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired_fast(&engine, token);
}

#[test]
fn an_output_retry_keeps_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-output-retry");
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    play_three(&engine, &handle);
    wait_snapshot(&engine, "the first track", |snapshot| {
        snapshot.playback.playing
    });
    let token = arm_slot(&engine);
    handle.clear_calls();
    handle.emit(azurose_engine::backend::BackendEvent::Error {
        key: "a".to_owned(),
        reason: "test output failure".to_owned(),
        kind: azurose_engine::backend::BackendErrorKind::Output,
        holders: Vec::new(),
    });
    assert!(
        wait_for_call(
            &handle,
            |call| matches!(call, Call::Load { item, .. } if item.key == "a"),
            Duration::from_secs(10)
        )
        .is_some(),
        "the output failure did not retry the same track"
    );
    // The slot is still live; its token undoes the removed row.
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_snapshot(&engine, "the restored source row", |snapshot| {
        snapshot.queue.source.len == 3
    });
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b", "c"]);
}

/// The non-gapless EOF path (`Ended` → `step_queue`); `wp516a_entry` covers the gapless
/// `Advanced` path that the engine uses when the backend preloaded the replay.
#[test]
fn repeat_one_replay_after_ended_keeps_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-repeat-one");
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    play_three(&engine, &handle);
    wait_snapshot(&engine, "the first track", |snapshot| {
        snapshot.playback.playing
    });
    let token = arm_slot(&engine);
    // Off -> All -> One
    engine.send(Command::Transport(transport::Command::CycleRepeat));
    engine.send(Command::Transport(transport::Command::CycleRepeat));
    wait_snapshot(&engine, "repeat one", |snapshot| {
        snapshot.queue.repeat == RepeatMode::One
    });
    let before = block_on(engine.snapshot()).expect("snapshot");
    handle.emit(azurose_engine::backend::BackendEvent::Ended);
    // `step_queue` announces the queue again: wait for that, not for a state that already held.
    wait_snapshot(&engine, "the repeat-one replay", |snapshot| {
        snapshot.queue.revision > before.queue.revision
    });
    assert_eq!(
        block_on(engine.snapshot()).expect("snapshot").queue.current,
        before.queue.current
    );
    // Still live: undo the removed row.
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_snapshot(&engine, "the restored source row", |snapshot| {
        snapshot.queue.source.len == 3
    });
}

#[test]
fn a_session_restore_play_keeps_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-session-play");
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    let json = serde_json::json!({
        "Album": {
            "name": "Album",
            "artist": "Artist",
            "year": 2020,
            "addedAt": 1,
            "tracks": [
                {
                    "id": "a",
                    "title": "a",
                    "artist": "Artist",
                    "album": "Album",
                    "filePath": "/music/a.flac",
                    "duration": 180.0
                },
                {
                    "id": "b",
                    "title": "b",
                    "artist": "Artist",
                    "album": "Album",
                    "filePath": "/music/b.flac",
                    "duration": 180.0
                }
            ]
        }
    });
    std::fs::write(
        dir.path().join("library.json"),
        serde_json::to_vec(&json).expect("json"),
    )
    .expect("write library");
    let state = azurose_core::SessionState {
        current_id: Some("a".to_owned()),
        position: 0.0,
        source_cursor: Some(0),
        ..Default::default()
    };
    azurose_core::SessionStore::save_state(&state);
    azurose_core::SessionStore::save_queue(&["a".to_owned(), "b".to_owned()]);
    azurose_core::SessionStore::save_user_queue(&[]);
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    wait_snapshot(&engine, "the restored queue", |snapshot| {
        snapshot.queue.current == Some(QueueRef::Source(0)) && snapshot.queue.source.len == 2
    });
    engine.send(Command::Transport(transport::Command::RemoveFromQueue(
        QueueRef::Source(1),
    )));
    let (token, _) = wait_undo_available(&engine);
    engine.send(Command::Transport(transport::Command::TogglePlayPause));
    assert!(
        wait_for_call(
            &handle,
            |call| matches!(call, Call::Load { item, .. } if item.key == "a"),
            Duration::from_secs(10)
        )
        .is_some(),
        "Play did not resume the restored current track"
    );
    assert!(
        engine.send(Command::Engine(engine_command::Command::Undo { token })),
        "a resume must not withdraw the undo slot"
    );
    wait_snapshot(&engine, "the restored queue", |snapshot| {
        snapshot.queue.source.len == 2
    });
}

#[test]
fn a_start_that_completes_after_the_edit_keeps_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-late-start");
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    play_three(&engine, &handle);
    wait_snapshot(&engine, "the first track", |snapshot| {
        snapshot.playback.playing
    });
    // Remove a later row; then a backend `FileLoaded` (the start's completion) arrives.
    engine.send(Command::Transport(transport::Command::RemoveFromQueue(
        QueueRef::Source(2),
    )));
    let (token, _) = wait_undo_available(&engine);
    handle.clear_calls();
    handle.emit(azurose_engine::backend::BackendEvent::FileLoaded);
    // Backend events and commands travel on separate channels: wait until the actor has handled
    // `FileLoaded` (it re-hands the gapless next file) before sending Undo.
    assert!(
        wait_for_call(
            &handle,
            |call| matches!(call, Call::SetNext(_)),
            Duration::from_secs(10)
        )
        .is_some(),
        "FileLoaded was not handled"
    );
    assert!(
        engine.send(Command::Engine(engine_command::Command::Undo { token })),
        "a late start completion must not withdraw the slot"
    );
    wait_snapshot(&engine, "the restored source row", |snapshot| {
        snapshot.queue.source.len == 3
    });
}
