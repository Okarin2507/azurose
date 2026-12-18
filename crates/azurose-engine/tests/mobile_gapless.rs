//! WP6.3 gapless two-item window behaviour against a mock mobile backend.
//!
//! Mirrors the legacy `WindowReconciler` contract: same-album and repeat-one
//! advances stay gapless (never fade), `usb-direct` gates fades like Direct ALSA
//! while still handing the gapless next over, and Play Next / shuffle edits
//! re-hand the next slot without cutting the current track.

#[path = "support/mock.rs"]
mod mock;

#[path = "support/harness.rs"]
mod harness;

use std::time::Duration;

use azurose_core::AppSettings;
use azurose_engine::backend::{BackendCaps, BackendEvent, CrossfadeMode};
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::transport;
use azurose_engine::protocol::event::EventKind;
use azurose_engine::protocol::types::BitPerfectKind as ProtocolBitPerfectKind;

use harness::*;
use mock::{Call, MockHandle};

const WAIT: Duration = Duration::from_secs(10);
fn start_backend_driven(
    dir: &TempDir,
    settings: AppSettings,
) -> (std::sync::Arc<azurose_engine::Engine>, MockHandle) {
    let (engine, handle) = start(dir, settings);
    handle.set_caps(BackendCaps {
        gapless: true,
        crossfade: CrossfadeMode::BackendDriven,
        ..BackendCaps::SILENT
    });
    (engine, handle)
}

fn fade_settings() -> AppSettings {
    let mut settings = base_settings();
    settings.crossfade_seconds = 2;
    settings
}

/// Plays a→b and waits for the load of `a`.
fn play_ab(engine: &azurose_engine::Engine, handle: &MockHandle, album_a: &str, album_b: &str) {
    play(
        engine,
        vec![track("a", album_a, 180.0), track("b", album_b, 180.0)],
    );
    let loaded = wait_for_call(
        handle,
        |c| matches!(c, Call::Load { item, .. } if item.key == "a"),
        WAIT,
    );
    assert!(loaded.is_some(), "the first track never loaded");
}

fn current_key(engine: &azurose_engine::Engine) -> Option<String> {
    block_on(engine.snapshot())
        .expect("snapshot")
        .playback
        .current
        .map(|t| t.key)
}

fn wait_current(engine: &azurose_engine::Engine, key: &str) {
    let event = wait_for_event(
        engine,
        |kind| {
            matches!(
                kind,
                EventKind::Transport(
                    azurose_engine::protocol::event::transport::Event::CurrentChanged {
                        track: Some(track)
                    }
                ) if track.key == key
            )
        },
        WAIT,
    );
    assert!(event.is_some(), "current never became {key}");
}

fn has_call(handle: &MockHandle, pred: impl Fn(&Call) -> bool) -> bool {
    handle.calls().iter().any(pred)
}

#[test]
fn same_album_stays_gapless_without_a_fade() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("mobile-same-album");
    let (engine, handle) = start_backend_driven(&dir, fade_settings());
    play_ab(&engine, &handle, "One Album", "One Album");

    let next = wait_for_call(
        &handle,
        |c| matches!(c, Call::SetNext(Some(item)) if item.key == "b"),
        WAIT,
    );
    assert!(
        next.is_some(),
        "the same-album next was not handed over gaplessly"
    );

    handle.emit(BackendEvent::Position(178.5));
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !has_call(&handle, |c| matches!(c, Call::BeginCrossfade { .. })),
        "a same-album advance started a fade"
    );

    handle.emit(BackendEvent::Advanced {
        key: "b".to_owned(),
    });
    wait_current(&engine, "b");
    assert!(
        !has_call(
            &handle,
            |c| matches!(c, Call::Load { item, .. } if item.key == "b")
        ),
        "the gapless advance reloaded the next track"
    );

    shutdown(&engine);
}

#[test]
fn repeat_one_hands_the_same_key_gaplessly_and_never_fades() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("mobile-repeat-one");
    let (engine, handle) = start_backend_driven(&dir, fade_settings());
    play_ab(&engine, &handle, "Album A", "Album B");

    // off -> all -> one
    for _ in 0..2 {
        assert!(engine.send(Command::Transport(transport::Command::CycleRepeat)));
    }
    let next = wait_for_call(
        &handle,
        |c| matches!(c, Call::SetNext(Some(item)) if item.key == "a"),
        WAIT,
    );
    assert!(
        next.is_some(),
        "repeat-one did not hand the same track as next"
    );

    handle.emit(BackendEvent::Position(178.5));
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !has_call(&handle, |c| matches!(c, Call::BeginCrossfade { .. })),
        "repeat-one started a fade"
    );

    handle.clear_calls();
    handle.emit(BackendEvent::Advanced {
        key: "a".to_owned(),
    });
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(current_key(&engine).as_deref(), Some("a"));
    assert!(
        !has_call(&handle, |c| matches!(c, Call::Load { .. })),
        "the repeat-one gapless replay reloaded the track"
    );

    shutdown(&engine);
}

#[test]
fn usb_direct_gates_the_fade_like_direct_alsa() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("mobile-usb-direct");
    let mut settings = fade_settings();
    settings.audio_device = "usb-direct".to_owned();
    let (engine, handle) = start_backend_driven(&dir, settings);
    play_ab(&engine, &handle, "Album A", "Album B");

    // Direct output: no fade, and the next slot is handed over (gapless still applies).
    let next = wait_for_call(
        &handle,
        |c| matches!(c, Call::SetNext(Some(item)) if item.key == "b"),
        WAIT,
    );
    assert!(next.is_some(), "usb-direct did not hand the gapless next");
    handle.emit(BackendEvent::Position(178.5));
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !has_call(&handle, |c| matches!(c, Call::BeginCrossfade { .. })),
        "a fade began on usb-direct output"
    );

    // The saved-but-inactive direct id reports Inactive with the platform-neutral text.
    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert_eq!(
        snapshot.direct_status.bit_perfect_kind,
        ProtocolBitPerfectKind::Inactive
    );
    assert_eq!(
        snapshot.direct_status.bit_perfect_status,
        "Not active. Playing through the system output."
    );

    shutdown(&engine);
}

#[test]
fn play_next_insertion_updates_the_gapless_next_without_cutting_the_current_track() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("mobile-gapless-playnext");
    let mut settings = base_settings();
    settings.crossfade_seconds = 0;
    let (engine, handle) = start_backend_driven(&dir, settings);
    play_ab(&engine, &handle, "Album A", "Album B");
    let next = wait_for_call(
        &handle,
        |c| matches!(c, Call::SetNext(Some(item)) if item.key == "b"),
        WAIT,
    );
    assert!(next.is_some());
    handle.clear_calls();

    assert!(
        engine.send(Command::Transport(transport::Command::InsertPlayNext(
            vec![track("c", "Album C", 180.0)]
        )))
    );
    let next = wait_for_call(
        &handle,
        |c| matches!(c, Call::SetNext(Some(item)) if item.key == "c"),
        WAIT,
    );
    assert!(
        next.is_some(),
        "the inserted track did not become the gapless next"
    );
    assert!(
        !has_call(&handle, |c| matches!(c, Call::Load { .. })),
        "the current track was cut by the insertion"
    );
    assert_eq!(current_key(&engine).as_deref(), Some("a"));

    handle.emit(BackendEvent::Advanced {
        key: "c".to_owned(),
    });
    wait_current(&engine, "c");
    assert!(
        !has_call(
            &handle,
            |c| matches!(c, Call::Load { item, .. } if item.key == "c")
        ),
        "the inserted track was reloaded instead of followed gaplessly"
    );

    shutdown(&engine);
}

#[test]
fn shuffle_toggle_rehands_the_gapless_next_without_a_load() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("mobile-gapless-shuffle");
    let mut settings = base_settings();
    settings.crossfade_seconds = 0;
    let (engine, handle) = start_backend_driven(&dir, settings);
    play(
        &engine,
        vec![
            track("a", "Album A", 180.0),
            track("b", "Album B", 180.0),
            track("c", "Album C", 180.0),
        ],
    );
    let _ = wait_for_call(
        &handle,
        |c| matches!(c, Call::Load { item, .. } if item.key == "a"),
        WAIT,
    );
    let _ = wait_for_call(
        &handle,
        |c| matches!(c, Call::SetNext(Some(item)) if item.key == "b"),
        WAIT,
    );
    handle.clear_calls();

    assert!(engine.send(Command::Transport(transport::Command::ToggleShuffle)));
    let next = wait_for_call(
        &handle,
        |c| matches!(c, Call::SetNext(Some(item)) if item.key == "b" || item.key == "c"),
        WAIT,
    );
    assert!(
        next.is_some(),
        "the shuffle toggle did not re-hand the next slot"
    );
    assert!(
        !has_call(&handle, |c| matches!(c, Call::Load { .. })),
        "the shuffle toggle cut the current track"
    );
    assert_eq!(current_key(&engine).as_deref(), Some("a"));

    shutdown(&engine);
}
