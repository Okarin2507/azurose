//! WP5.16a round 2: a queue undo slot stays valid only while the current track is unchanged.
//!
//! Automatic changes that leave the current track alone (repeat toggle) keep it; any track change
//! (natural end, Next, Jump, a play) withdraws it. Explicit user edits withdraw it too.
#[path = "support/harness.rs"]
mod harness;
#[path = "support/mock.rs"]
mod mock;
#[path = "support/wp516a.rs"]
mod support;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use azurose_core::platform::{
    MediaSession, PlatformEvent, PlatformEventSender, PlatformServices, PlatformStartup,
    TrayToggles,
};
use azurose_core::{AppSettings, CoverPaths};
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::engine as engine_command;
use azurose_engine::protocol::command::settings;
use azurose_engine::protocol::command::transport;
use azurose_engine::protocol::query::QueueSection;
use azurose_engine::protocol::types::{QueueRef, RepeatMode, SourceDescriptor};
use azurose_engine::{EngineOptions, engine_start_in_dir_with};

use harness::*;
use mock::Call;
use support::{
    loaded_keys, queue_ids, wait_queue_changed, wait_snapshot, wait_undo_available,
    wait_undo_expired_fast,
};

/// One library track (`lib`), used by the Play-on-empty fallback probe.
fn seed_library(dir: &std::path::Path) {
    let json = serde_json::json!({
        "Library": {
            "name": "Library",
            "artist": "Lib",
            "year": 2020,
            "addedAt": 1,
            "tracks": [{
                "id": "lib",
                "title": "Library track",
                "artist": "Lib",
                "album": "Library",
                "filePath": "/music/lib.flac",
                "duration": 60.0
            }]
        }
    });
    std::fs::write(
        dir.join("library.json"),
        serde_json::to_vec(&json).expect("json"),
    )
    .expect("write library.json");
}

fn play_three(engine: &azurose_engine::Engine, handle: &mock::MockHandle) {
    play(
        engine,
        vec![
            track("a", "Album A", 180.0),
            track("b", "Album B", 180.0),
            track("c", "Album C", 180.0),
        ],
    );
    assert!(
        wait_for_call(
            handle,
            |call| matches!(call, Call::Load { .. }),
            Duration::from_secs(10)
        )
        .is_some()
    );
}

/// Arms a slot by removing a row that is not the current one: the current stays `a`.
fn arm_slot(engine: &azurose_engine::Engine) -> u64 {
    engine.send(Command::Transport(transport::Command::RemoveFromQueue(
        QueueRef::Source(2),
    )));
    wait_undo_available(engine).0
}

#[test]
fn a_track_change_withdraws_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-natural-end");
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    play_three(&engine, &handle);
    let token = arm_slot(&engine);
    handle.emit(azurose_engine::backend::BackendEvent::Ended);
    wait_undo_expired_fast(&engine, token);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired_fast(&engine, token);
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b"]);
}

#[test]
fn a_next_withdraws_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-next");
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    play_three(&engine, &handle);
    let token = arm_slot(&engine);
    engine.send(Command::Transport(transport::Command::Next));
    wait_undo_expired_fast(&engine, token);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired_fast(&engine, token);
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b"]);
    assert_eq!(
        block_on(engine.snapshot()).expect("snapshot").queue.current,
        Some(QueueRef::Source(1)),
        "the live queue is untouched by the refused undo"
    );
}

/// Probe C: removing the current row advances to `b`; Next moves to `c`; Undo must not jump back
/// to `a`.
#[test]
fn a_next_after_removing_the_current_row_withdraws_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-remove-then-next");
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    play_three(&engine, &handle);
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
    engine.send(Command::Transport(transport::Command::Next));
    wait_undo_expired_fast(&engine, token);
    handle.clear_calls();
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired_fast(&engine, token);
    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert_eq!(snapshot.queue.current, Some(QueueRef::Source(1)));
    assert_eq!(snapshot.playback.current.expect("current").key, "c");
    assert!(loaded_keys(&handle).is_empty(), "audio must not jump back");
}

/// Probe A: clear Play next while a user item plays, then jump to a source row.
#[test]
fn a_jump_after_clearing_the_playing_user_item_withdraws_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-jump");
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    play_three(&engine, &handle);
    engine.send(Command::Transport(transport::Command::InsertIntoQueue(
        vec![track("u1", "User", 120.0), track("u2", "User", 120.0)],
    )));
    engine.send(Command::Transport(transport::Command::Next)); // u1 plays
    assert!(
        wait_for_call(
            &handle,
            |call| matches!(call, Call::Load { item, .. } if item.key == "u1"),
            Duration::from_secs(10)
        )
        .is_some()
    );
    engine.send(Command::Transport(transport::Command::ClearQueue(
        azurose_engine::protocol::types::QueueScope::PlayNext,
    )));
    let (token, _) = wait_undo_available(&engine);
    engine.send(Command::Transport(transport::Command::JumpToQueue(
        QueueRef::Source(1),
    )));
    wait_undo_expired_fast(&engine, token);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired_fast(&engine, token);
    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert_eq!(snapshot.queue.current, Some(QueueRef::Source(1)));
    assert_eq!(snapshot.playback.current.expect("current").key, "b");
}

/// Probe D: Clear All stops playback; pressing Play starts a library track. Undo is withdrawn and
/// must not show the old current while the library track is audible.
#[test]
fn a_play_after_clear_all_withdraws_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-play-after-clear");
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    seed_library(dir.path());
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    wait_snapshot(&engine, "the library", |snapshot| {
        snapshot.library.track_count == 1
    });
    play_three(&engine, &handle);
    engine.send(Command::Transport(transport::Command::ClearQueue(
        azurose_engine::protocol::types::QueueScope::All,
    )));
    let (token, _) = wait_undo_available(&engine);
    engine.send(Command::Transport(transport::Command::TogglePlayPause));
    wait_undo_expired_fast(&engine, token);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired_fast(&engine, token);
    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert_eq!(snapshot.playback.current.expect("current").key, "lib");
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["lib"]);
}

#[test]
fn a_repeat_toggle_keeps_the_undo_and_the_live_mode() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-repeat");
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    play_three(&engine, &handle);
    let token = arm_slot(&engine);
    engine.send(Command::Transport(transport::Command::CycleRepeat));
    wait_snapshot(&engine, "repeat all", |snapshot| {
        snapshot.queue.repeat == RepeatMode::All
    });
    assert!(
        engine.send(Command::Engine(engine_command::Command::Undo { token })),
        "a repeat toggle leaves the undo slot alive"
    );
    wait_snapshot(&engine, "the restored source row", |snapshot| {
        snapshot.queue.source.len == 3
    });
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b", "c"]);
    assert_eq!(
        block_on(engine.snapshot()).expect("snapshot").queue.repeat,
        RepeatMode::All,
        "the live repeat mode survives the restore"
    );
}

#[test]
fn a_shuffle_toggle_withdraws_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-shuffle");
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    play_three(&engine, &handle);
    let token = arm_slot(&engine);
    engine.send(Command::Transport(transport::Command::ToggleShuffle));
    wait_undo_expired_fast(&engine, token);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired_fast(&engine, token);
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b"]);
}

#[test]
fn a_new_source_withdraws_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-new-source");
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    play_three(&engine, &handle);
    let token = arm_slot(&engine);
    engine.send(Command::Transport(transport::Command::PlaySource {
        source: SourceDescriptor::default(),
        tracks: vec![track("x", "Other", 60.0)],
        start: Some(0),
        shuffle: None,
    }));
    wait_undo_expired_fast(&engine, token);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired_fast(&engine, token);
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["x"]);
}

#[test]
fn a_ytm_disable_withdraws_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-ytm-disable");
    let mut settings = base_settings();
    settings.ytm_enabled = true;
    let (engine, handle) = start_with_undo_window(&dir, settings.clone(), Duration::from_secs(60));
    play_three(&engine, &handle);
    let token = arm_slot(&engine);
    let mut next = AppSettings::load();
    next.ytm_enabled = false;
    engine.send(Command::Settings(settings::Command::Update(Box::new(next))));
    wait_undo_expired_fast(&engine, token);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired_fast(&engine, token);
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b"]);
}

#[test]
fn an_insert_withdraws_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-insert");
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    play_three(&engine, &handle);
    let token = arm_slot(&engine);
    engine.send(Command::Transport(transport::Command::InsertIntoQueue(
        vec![track("u1", "User", 120.0)],
    )));
    wait_undo_expired_fast(&engine, token);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired_fast(&engine, token);
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a", "b"]);
    assert_eq!(queue_ids(&engine, QueueSection::PlayNext), ["u1"]);
}

/// A platform that keeps the engine event sender so a test can inject a second-launch open.
struct OpenPlatform(Arc<Mutex<Option<PlatformEventSender>>>);

impl PlatformServices for OpenPlatform {
    fn start(&mut self, startup: PlatformStartup) {
        *self.0.lock().expect("open platform lock") = Some(startup.events);
    }

    fn publish_media_session(&self, _session: MediaSession) {}
    fn publish_position(&self, _position_us: i64) {}
    fn publish_seek(&self, _position_us: i64) {}
    fn publish_tray_title(&self, _title: String) {}
    fn publish_tray_toggles(&self, _toggles: TrayToggles) {}
    fn set_tray_enabled(&self, _enabled: bool) {}
    fn shutdown(&mut self) {}
}

fn write_silence_wav(path: &std::path::Path) {
    let rate: u32 = 8_000;
    let data_len = rate * 2;
    let mut bytes = Vec::with_capacity(44 + data_len as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    bytes.resize(44 + data_len as usize, 0);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create wav dir");
    }
    std::fs::write(path, bytes).expect("write wav");
}

/// Probe H: remove a row, then open a file from outside. The open replaces the queue and the slot
/// is withdrawn before Undo can run.
#[test]
fn an_open_file_withdraws_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-open-file");
    CoverPaths::set_app_dir(dir.path().to_path_buf());
    let audio = dir.path().join("opened.wav");
    write_silence_wav(&audio);
    let audio_id = audio.to_string_lossy().into_owned();
    let json = serde_json::json!({
        "Opened": {
            "name": "Opened",
            "artist": "Outside",
            "year": 2020,
            "addedAt": 1,
            "tracks": [{
                "id": audio_id,
                "title": "Opened",
                "artist": "Outside",
                "album": "Opened",
                "filePath": audio_id,
                "duration": 1.0
            }]
        }
    });
    std::fs::write(
        dir.path().join("library.json"),
        serde_json::to_vec(&json).expect("json"),
    )
    .expect("write library");
    let settings = base_settings();
    settings.save();
    let events = Arc::new(Mutex::new(None));
    let (backend, handle) = mock::MockBackend::new();
    let engine = engine_start_in_dir_with(
        dir.path().to_path_buf(),
        EngineOptions::new(Box::new(backend))
            .with_platform(Box::new(OpenPlatform(Arc::clone(&events))))
            .with_undo_window(Duration::from_secs(60)),
    );
    wait_snapshot(&engine, "the opened library track", |snapshot| {
        snapshot.library.track_count == 1
    });
    play_three(&engine, &handle);
    let token = arm_slot(&engine);
    let sender = events
        .lock()
        .expect("open platform lock")
        .clone()
        .expect("platform started");
    sender.send(PlatformEvent::OpenUris(vec![audio_id.clone()]));
    wait_undo_expired_fast(&engine, token);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired_fast(&engine, token);
    assert_eq!(
        queue_ids(&engine, QueueSection::Source),
        [audio_id],
        "the open file owns the live queue"
    );
}

#[test]
fn moving_the_crossfade_target_away_cancels_it() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("crossfade-move");
    let mut settings = base_settings();
    settings.crossfade_seconds = 2;
    let (engine, handle) = start(&dir, settings);
    play_three(&engine, &handle);
    wait_snapshot(&engine, "the first track playing", |snapshot| {
        snapshot.playback.playing && snapshot.playback.duration_s >= 180.0
    });
    handle.emit(azurose_engine::backend::BackendEvent::Position(178.5));
    assert!(
        wait_for_call(
            &handle,
            |call| matches!(call, Call::BeginCrossfade { .. }),
            Duration::from_secs(10)
        )
        .is_some(),
        "the crossfade did not start"
    );
    // Move the fade target (b) behind c: it is no longer the next slot.
    engine.send(Command::Transport(transport::Command::MoveInQueue {
        from: QueueRef::Source(1),
        to: QueueRef::Source(2),
    }));
    assert!(
        wait_for_call(
            &handle,
            |call| matches!(call, Call::CancelCrossfade { .. }),
            Duration::from_secs(10)
        )
        .is_some(),
        "moving the fade target away must cancel the crossfade"
    );
    shutdown(&engine);
}

/// A duplicate id started again is still a track change: the play-start generation catches it
/// even though the runtime key is unchanged.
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

/// A radio start replaces the queue context; it must withdraw the undo.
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
