//! WP5.16a engine behaviour: the `Upcoming` clear scope, cross-section queue moves, the
//! single-slot undo journal and the shutdown ordering.
//!
//! The app dir is process-global in `azurose-core`, so these tests serialise on the harness lock
//! and only ever point it at a scratch tempdir — never `~/.azurose`.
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
use azurose_engine::protocol::event::EventKind;
use azurose_engine::protocol::event::engine as engine_event;
use azurose_engine::protocol::query::QueueSection;
use azurose_engine::protocol::types::{QueueRef, QueueScope, UndoKind};

use harness::*;
use mock::Call;
use support::{
    loaded_keys, queue_ids, stopped, wait_queue_changed, wait_snapshot, wait_undo_available,
    wait_undo_expired,
};

#[test]
fn clear_upcoming_keeps_playback_and_undo_restores_the_queue() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-clear-upcoming");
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
    engine.send(Command::Transport(transport::Command::InsertIntoQueue(
        vec![track("u1", "User", 120.0), track("u2", "User", 120.0)],
    )));
    wait_queue_changed(&engine);
    handle.clear_calls();

    engine.send(Command::Transport(transport::Command::ClearQueue(
        QueueScope::Upcoming,
    )));
    let (token, kind) = wait_undo_available(&engine);
    assert_eq!(kind, UndoKind::ClearQueue);
    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert!(
        snapshot.playback.playing,
        "clear upcoming must keep playing"
    );
    assert_eq!(snapshot.queue.play_next_len, 0);
    assert_eq!(snapshot.queue.source.len, 1);
    assert_eq!(snapshot.queue.current, Some(QueueRef::Source(0)));
    assert!(
        !stopped(&handle) && loaded_keys(&handle).is_empty(),
        "clearing what comes next must not touch the audio path"
    );

    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_queue_changed(&engine);
    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert!(snapshot.playback.playing);
    assert_eq!(snapshot.queue.play_next_len, 2);
    assert_eq!(snapshot.queue.source.len, 3);
    assert_eq!(snapshot.queue.current, Some(QueueRef::Source(0)));
    assert_eq!(queue_ids(&engine, QueueSection::PlayNext), ["u1", "u2"]);
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b", "c"]);
}

#[test]
fn undo_after_clear_all_restores_the_queue_without_resuming() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-clear-all");
    let (engine, handle) = start(&dir, base_settings());
    play(
        &engine,
        vec![track("a", "Album", 180.0), track("b", "Album", 180.0)],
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
    // Play 90 seconds in, then clear everything.
    handle.emit(azurose_engine::backend::BackendEvent::Position(90.0));
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while block_on(engine.snapshot())
        .expect("snapshot")
        .playback
        .position_s
        < 90.0
        && std::time::Instant::now() < deadline
    {
        std::thread::sleep(Duration::from_millis(10));
    }
    engine.send(Command::Transport(transport::Command::ClearQueue(
        QueueScope::All,
    )));
    let (token, kind) = wait_undo_available(&engine);
    assert_eq!(kind, UndoKind::ClearQueue);
    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert!(!snapshot.playback.playing);
    assert_eq!(snapshot.queue.current, None);
    assert_eq!(snapshot.queue.source.len, 0);

    handle.clear_calls();
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_queue_changed(&engine);
    // A stopped queue still announces the restored track and its position, like a session restore.
    assert!(
        wait_for_event(
            &engine,
            |kind| matches!(
                kind,
                EventKind::Transport(
                    azurose_engine::protocol::event::transport::Event::CurrentChanged {
                        track: Some(_)
                    }
                )
            ),
            Duration::from_secs(10),
        )
        .is_some()
    );
    assert!(
        wait_for_event(
            &engine,
            |kind| matches!(
                kind,
                EventKind::Transport(
                    azurose_engine::protocol::event::transport::Event::PlaybackState {
                        playing: false,
                        ..
                    }
                )
            ),
            Duration::from_secs(10),
        )
        .is_some()
    );
    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert_eq!(snapshot.queue.source.len, 2);
    assert_eq!(snapshot.queue.current, Some(QueueRef::Source(0)));
    assert!(
        !snapshot.playback.playing,
        "an edit that stopped playback must not auto-resume on undo"
    );
    assert_eq!(snapshot.playback.position_s, 90.0);
    assert_eq!(snapshot.playback.current.expect("a current").key, "a");
    assert!(
        loaded_keys(&handle).is_empty(),
        "undo must not reload a stopped queue"
    );

    // Pressing Play after the undo resumes at the restored position.
    handle.clear_calls();
    engine.send(Command::Transport(transport::Command::TogglePlayPause));
    let resumed = wait_for_call(
        &handle,
        |call| matches!(call, Call::Load { start, .. } if start.as_secs_f64() >= 89.0),
        Duration::from_secs(10),
    );
    assert!(
        resumed.is_some(),
        "Play must resume at the restored position"
    );
}

#[test]
fn undo_after_removing_the_current_track_restores_it_and_resumes() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-remove-current");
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
    engine.send(Command::Transport(transport::Command::RemoveFromQueue(
        QueueRef::Source(0),
    )));
    let (token, kind) = wait_undo_available(&engine);
    assert_eq!(kind, UndoKind::RemoveFromQueue);
    let moved = block_on(engine.snapshot()).expect("snapshot");
    assert_eq!(moved.playback.current.expect("a current").key, "b");
    // The advance to `b` may still be loading when the undo event arrives; let it finish first.
    assert!(
        wait_for_call(
            &handle,
            |call| matches!(call, Call::Load { item, .. } if item.key == "b"),
            Duration::from_secs(10)
        )
        .is_some(),
        "removing the current row advanced to b"
    );

    handle.clear_calls();
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_queue_changed(&engine);
    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert_eq!(snapshot.queue.source.len, 3);
    assert_eq!(snapshot.queue.current, Some(QueueRef::Source(0)));
    assert_eq!(snapshot.playback.current.expect("a current").key, "a");
    assert!(snapshot.playback.playing);
    assert_eq!(
        loaded_keys(&handle),
        ["a"],
        "the restored track is loaded again"
    );
}

#[test]
fn undo_after_a_move_restores_the_order_without_touching_the_audio() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-move");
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
    engine.send(Command::Transport(transport::Command::MoveInQueue {
        from: QueueRef::Source(0),
        to: QueueRef::Source(2),
    }));
    let (token, kind) = wait_undo_available(&engine);
    assert_eq!(kind, UndoKind::MoveInQueue);
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["b", "c", "a"]);

    handle.clear_calls();
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_queue_changed(&engine);
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b", "c"]);
    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert_eq!(snapshot.queue.current, Some(QueueRef::Source(0)));
    assert!(snapshot.playback.playing);
    assert!(loaded_keys(&handle).is_empty() && !stopped(&handle));
}

#[test]
fn a_stale_token_or_a_newer_edit_is_refused() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-stale");
    let (engine, _handle) = start(&dir, base_settings());
    play(
        &engine,
        vec![
            track("a", "Album", 180.0),
            track("b", "Album", 180.0),
            track("c", "Album", 180.0),
        ],
    );
    engine.send(Command::Transport(transport::Command::RemoveFromQueue(
        QueueRef::Source(2),
    )));
    let (first, _) = wait_undo_available(&engine);

    // A token that was never issued is withdrawn and must not touch the live slot.
    assert!(engine.send(Command::Engine(engine_command::Command::Undo {
        token: first + 1000
    })));
    wait_undo_expired(&engine, first + 1000);
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b"]);

    // A newer edit replaces the slot; the old token can no longer undo it.
    engine.send(Command::Transport(transport::Command::MoveInQueue {
        from: QueueRef::Source(0),
        to: QueueRef::Source(1),
    }));
    let (second, _) = wait_undo_available(&engine);
    assert_ne!(first, second);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo {
        token: first
    })));
    wait_undo_expired(&engine, first);
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["b", "a"]);

    // The live token still works and restores the move.
    assert!(engine.send(Command::Engine(engine_command::Command::Undo {
        token: second
    })));
    wait_queue_changed(&engine);
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b"]);
}

#[test]
fn an_expired_slot_is_withdrawn_and_refused() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-expire");
    let (engine, _handle) =
        start_with_undo_window(&dir, base_settings(), Duration::from_millis(150));
    play(
        &engine,
        vec![
            track("a", "Album", 180.0),
            track("b", "Album", 180.0),
            track("c", "Album", 180.0),
        ],
    );
    engine.send(Command::Transport(transport::Command::RemoveFromQueue(
        QueueRef::Source(2),
    )));
    let (token, _) = wait_undo_available(&engine);
    wait_undo_expired(&engine, token);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired(&engine, token);
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b"]);
}

#[test]
fn the_session_is_on_disk_before_the_audio_device_is_released() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("shutdown-before-audio");
    let (engine, handle) = start(&dir, base_settings());
    play(
        &engine,
        vec![track("a", "Album", 180.0), track("b", "Album", 180.0)],
    );
    assert!(
        wait_for_call(
            &handle,
            |call| matches!(call, Call::Load { .. }),
            Duration::from_secs(10)
        )
        .is_some()
    );
    // Whatever the startup wrote is irrelevant: the shutdown save must recreate these files.
    let _ = std::fs::remove_file(dir.path().join("native-session.json"));
    let _ = std::fs::remove_file(dir.path().join("native-queue.json"));
    let _ = std::fs::remove_file(dir.path().join("native-queue-user.json"));
    let (entered, release) = handle.block_shutdown();
    assert!(engine.shutdown());
    entered
        .recv_timeout(Duration::from_secs(10))
        .expect("the backend shutdown was entered");
    // The backend is inside shutdown() here: audio is still held, and the session must be saved.
    let session = std::fs::read_to_string(dir.path().join("native-session.json"))
        .expect("the session was written before the audio release");
    assert!(!session.is_empty());
    let queue = std::fs::read_to_string(dir.path().join("native-queue.json"))
        .expect("the source queue was written before the audio release");
    assert_eq!(
        serde_json::from_str::<Vec<String>>(&queue).expect("queue ids"),
        ["a", "b"]
    );
    let user = std::fs::read_to_string(dir.path().join("native-queue-user.json"))
        .expect("the user queue was written before the audio release");
    assert_eq!(user.trim(), "[]");
    let _ = release.send(());
    assert!(
        wait_for_event(
            &engine,
            |kind| matches!(
                kind,
                EventKind::Engine(engine_event::Event::ShutdownComplete)
            ),
            Duration::from_secs(15),
        )
        .is_some()
    );
}

#[test]
fn cross_section_moves_keep_the_current_track_playing() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("cross-section");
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
    // The start of the source emits its own QueueChanged after the Load; drain it so the next
    // wait observes the insert, not this one.
    wait_queue_changed(&engine);
    engine.send(Command::Transport(transport::Command::InsertIntoQueue(
        vec![track("u1", "User", 120.0)],
    )));
    wait_queue_changed(&engine);
    handle.clear_calls();

    // A source row joins the user section; the playing track is untouched.
    engine.send(Command::Transport(transport::Command::MoveInQueue {
        from: QueueRef::Source(2),
        to: QueueRef::PlayNext(0),
    }));
    wait_queue_changed(&engine);
    assert_eq!(queue_ids(&engine, QueueSection::PlayNext), ["c", "u1"]);
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b"]);
    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert_eq!(snapshot.queue.current, Some(QueueRef::Source(0)));
    assert!(snapshot.playback.playing);
    assert!(loaded_keys(&handle).is_empty() && !stopped(&handle));

    // And back: the user row is inserted into the source context.
    engine.send(Command::Transport(transport::Command::MoveInQueue {
        from: QueueRef::PlayNext(1),
        to: QueueRef::Source(2),
    }));
    wait_queue_changed(&engine);
    assert_eq!(queue_ids(&engine, QueueSection::PlayNext), ["c"]);
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b", "u1"]);
    assert!(loaded_keys(&handle).is_empty() && !stopped(&handle));
}

#[test]
fn undo_after_the_advanced_track_was_paused_keeps_the_loaded_track() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-remove-paused");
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
    // Removing the current row advances and starts the next track.
    engine.send(Command::Transport(transport::Command::RemoveFromQueue(
        QueueRef::Source(0),
    )));
    let (token, _) = wait_undo_available(&engine);
    assert!(
        wait_for_call(
            &handle,
            |call| matches!(call, Call::Load { item, .. } if item.key == "b"),
            Duration::from_secs(10)
        )
        .is_some()
    );
    // The user pauses the advanced track before pressing Undo: undo must not start audio.
    handle.emit(azurose_engine::backend::BackendEvent::Pause(true));
    assert!(
        wait_for_event(
            &engine,
            |kind| matches!(
                kind,
                EventKind::Transport(
                    azurose_engine::protocol::event::transport::Event::PlaybackState {
                        playing: false,
                        ..
                    }
                )
            ),
            Duration::from_secs(10),
        )
        .is_some()
    );
    handle.clear_calls();
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_queue_changed(&engine);
    // The removed row is back; the paused track the edit advanced to stays current and no track
    // is loaded: the queue never describes a different track than the audio.
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b", "c"]);
    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert_eq!(snapshot.queue.current, Some(QueueRef::Source(1)));
    assert_eq!(snapshot.playback.current.expect("a current").key, "b");
    assert!(!snapshot.playback.playing);
    assert!(loaded_keys(&handle).is_empty(), "undo must not start audio");
}

#[test]
fn a_stopped_undo_does_not_credit_a_listen_for_the_silent_track() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-stopped-listen");
    let (engine, handle) = start(&dir, base_settings());
    play(&engine, vec![track("a", "Album", 180.0)]);
    assert!(
        wait_for_call(
            &handle,
            |call| matches!(call, Call::Load { .. }),
            Duration::from_secs(10)
        )
        .is_some()
    );
    wait_queue_changed(&engine);
    handle.emit(azurose_engine::backend::BackendEvent::Position(90.0));
    wait_snapshot(&engine, "ninety seconds", |snapshot| {
        snapshot.playback.position_s >= 90.0
    });
    engine.send(Command::Transport(transport::Command::ClearQueue(
        QueueScope::All,
    )));
    let (token, _) = wait_undo_available(&engine);
    let plays = |rows: &[azurose_engine::protocol::query::TrackPlayStat]| {
        rows.iter()
            .find(|row| row.track_id == "a")
            .map(|row| row.plays)
    };
    let before = plays(&block_on(engine.stats()).expect("stats").rows);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_snapshot(&engine, "the restored stopped queue", |snapshot| {
        snapshot.queue.current == Some(QueueRef::Source(0)) && snapshot.playback.position_s >= 90.0
    });
    // Nothing is audible, so no listen may be started or credited for the restored track.
    assert_eq!(
        block_on(engine.active_listen_track()).expect("listen state"),
        None,
        "a stopped undo must not open a listen for the silent track"
    );
    std::thread::sleep(Duration::from_millis(200));
    let after = plays(&block_on(engine.stats()).expect("stats").rows);
    assert_eq!(after, before, "undo must not credit a silent track");
    shutdown(&engine);
    let saved = azurose_core::PlayStats::load();
    let persisted = saved.tracks.get("a").map(|row| row.count);
    assert_eq!(
        persisted,
        before.map(|plays| plays as i32),
        "the shutdown flush must not add a listen for the silent track"
    );
}
