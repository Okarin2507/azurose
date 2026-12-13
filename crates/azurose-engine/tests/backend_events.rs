//! Engine ↔ backend contract tests: the engine decides, the backend executes.
//!
//! The `MockBackend` records calls and lets a test push scripted backend events, so gapless
//! handoff, crossfade, the seek guard, failed-track skipping and Direct status are testable
//! without libmpv or audio hardware.

#[path = "support/mock.rs"]
mod mock;

#[path = "support/harness.rs"]
mod harness;

use std::time::Duration;

use azurose_engine::backend::BitPerfectKind as BackendBitPerfectKind;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::audio;
use azurose_engine::protocol::command::transport;
use azurose_engine::protocol::event::EventKind;
use azurose_engine::protocol::types::BitPerfectKind;

use harness::*;
use mock::{Call, direct_status, playback_error};

#[test]
fn gapless_next_slot_is_handed_to_the_backend_and_advanced_events_follow_it() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("gapless");
    let mut settings = base_settings();
    settings.crossfade_seconds = 0;
    let (engine, handle) = start(&dir, settings);

    play(
        &engine,
        vec![track("a", "Album A", 180.0), track("b", "Album B", 180.0)],
    );
    let loaded = wait_for_call(
        &handle,
        |c| matches!(c, Call::Load { .. }),
        Duration::from_secs(10),
    );
    let Some(Call::Load { item, autoplay, .. }) = loaded else {
        panic!("the engine did not load the first track");
    };
    assert_eq!(item.key, "a");
    assert!(autoplay);
    assert_eq!(item.bits_per_sample, 24);

    let next = wait_for_call(
        &handle,
        |c| matches!(c, Call::SetNext(Some(_))),
        Duration::from_secs(10),
    );
    let Some(Call::SetNext(Some(item))) = next else {
        panic!("the gapless slot was not filled");
    };
    assert_eq!(item.key, "b");

    // The backend advanced into the handed item: the queue follows it without a reload.
    handle.emit(azurose_engine::backend::BackendEvent::Advanced {
        key: "b".to_owned(),
    });
    let current = wait_for_event(
        &engine,
        |kind| {
            matches!(
                kind,
                EventKind::Transport(
                    azurose_engine::protocol::event::transport::Event::CurrentChanged {
                        track: Some(track)
                    }
                ) if track.key == "b"
            )
        },
        Duration::from_secs(10),
    );
    assert!(current.is_some(), "the queue did not follow the advance");
    // No second Load: the backend already played it.
    let loads: Vec<_> = handle
        .calls()
        .into_iter()
        .filter(|c| matches!(c, Call::Load { .. }))
        .collect();
    assert_eq!(loads.len(), 1);

    shutdown(&engine);
}

#[test]
fn an_advance_into_an_unexpected_item_reloads_the_intended_next_track() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("reload");
    let mut settings = base_settings();
    settings.crossfade_seconds = 0;
    let (engine, handle) = start(&dir, settings);

    play(
        &engine,
        vec![track("a", "Album A", 180.0), track("b", "Album B", 180.0)],
    );
    let _ = wait_for_call(
        &handle,
        |c| matches!(c, Call::SetNext(Some(item)) if item.key == "b"),
        Duration::from_secs(10),
    );

    handle.emit(azurose_engine::backend::BackendEvent::Advanced {
        key: "not-in-the-queue".to_owned(),
    });
    let reload = wait_for_call(
        &handle,
        |c| matches!(c, Call::Load { item, .. } if item.key == "b"),
        Duration::from_secs(10),
    );
    assert!(
        reload.is_some(),
        "the intended next track was not loaded after a mismatched advance"
    );

    shutdown(&engine);
}

#[test]
fn a_crossfade_starts_in_the_backend_when_the_track_nears_its_end() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("crossfade");
    let mut settings = base_settings();
    settings.crossfade_seconds = 2;
    let (engine, handle) = start(&dir, settings);

    play(
        &engine,
        vec![track("a", "Album A", 180.0), track("b", "Album B", 180.0)],
    );
    let _ = wait_for_call(
        &handle,
        |c| matches!(c, Call::Load { item, .. } if item.key == "a"),
        Duration::from_secs(10),
    );
    // The backend reports a position inside the crossfade window.
    handle.emit(azurose_engine::backend::BackendEvent::Position(178.5));
    let fade = wait_for_call(
        &handle,
        |c| matches!(c, Call::BeginCrossfade { .. }),
        Duration::from_secs(10),
    );
    let Some(Call::BeginCrossfade { item, .. }) = fade else {
        panic!("the engine did not ask the backend for a crossfade");
    };
    assert_eq!(item.key, "b");
    assert!(handle.is_crossfading());

    shutdown(&engine);
}

#[test]
fn stale_position_events_after_a_seek_are_dropped() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("seek-guard");
    let (engine, handle) = start(&dir, base_settings());

    play(&engine, vec![track("a", "Album A", 180.0)]);
    let _ = wait_for_call(
        &handle,
        |c| matches!(c, Call::Load { item, .. } if item.key == "a"),
        Duration::from_secs(10),
    );

    assert!(engine.send(Command::Transport(transport::Command::SeekSeconds(30.0))));
    let seek = wait_for_call(
        &handle,
        |c| matches!(c, Call::Seek(_)),
        Duration::from_secs(10),
    );
    assert_eq!(seek, Some(Call::Seek(Duration::from_secs_f64(30.0))));

    // A `time-pos` reply that was already in flight still carries the old position.
    handle.emit(azurose_engine::backend::BackendEvent::Position(5.0));
    std::thread::sleep(Duration::from_millis(150));
    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert!(
        (snapshot.playback.position_s - 30.0).abs() < 1e-9,
        "the stale position moved the seek bar: {}",
        snapshot.playback.position_s
    );

    // The next position near the target ends the guard and is applied.
    handle.emit(azurose_engine::backend::BackendEvent::Position(30.4));
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let mut position = 0.0;
    while std::time::Instant::now() < deadline {
        position = block_on(engine.snapshot())
            .expect("snapshot")
            .playback
            .position_s;
        if (position - 30.4).abs() < 1e-9 {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!((position - 30.4).abs() < 1e-9);

    shutdown(&engine);
}

#[test]
fn a_backend_playback_error_skips_to_the_next_track() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("failed-skip");
    let (engine, handle) = start(&dir, base_settings());

    play(
        &engine,
        vec![track("a", "Album A", 180.0), track("b", "Album B", 180.0)],
    );
    let _ = wait_for_call(
        &handle,
        |c| matches!(c, Call::Load { item, .. } if item.key == "a"),
        Duration::from_secs(10),
    );

    handle.emit(playback_error("a", "decoder failed"));
    let loaded = wait_for_call(
        &handle,
        |c| matches!(c, Call::Load { item, .. } if item.key == "b"),
        Duration::from_secs(10),
    );
    assert!(
        loaded.is_some(),
        "the failed track was not skipped to the next one"
    );

    shutdown(&engine);
}

#[test]
fn direct_status_from_the_backend_reaches_the_audio_events_and_the_snapshot() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("direct");
    let (engine, handle) = start(&dir, base_settings());

    handle.set_output_status(direct_status());
    handle.set_next_output(Ok(azurose_engine::backend::OutputChange {
        status: direct_status(),
        volume: None,
        muted: None,
    }));
    assert!(engine.send(Command::Audio(audio::Command::SelectOutput(
        "alsa/hw:CARD=Pro,DEV=0".to_owned()
    ))));
    let status = wait_for_event(
        &engine,
        |kind| {
            matches!(
                kind,
                EventKind::Audio(azurose_engine::protocol::event::audio::Event::DirectStatus(
                    _
                ))
            )
        },
        Duration::from_secs(10),
    );
    let Some(EventKind::Audio(azurose_engine::protocol::event::audio::Event::DirectStatus(status))) =
        status
    else {
        panic!("no DirectStatus event");
    };
    assert!(status.direct_active);
    assert_eq!(status.bit_perfect_kind, BitPerfectKind::Perfect);
    assert_eq!(status.direct_mixer_control.as_deref(), Some("PCM"));

    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert!(snapshot.audio.is_direct);
    assert_eq!(snapshot.audio.bit_perfect_kind, BitPerfectKind::Perfect);

    shutdown(&engine);
}

#[test]
fn backend_status_events_update_the_cached_output_status() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("status-event");
    let (engine, handle) = start(&dir, base_settings());

    let mut status = direct_status();
    status.bit_perfect.kind = BackendBitPerfectKind::NotPerfect;
    status.bit_perfect.text = "Not bit-perfect · resampled".to_owned();
    handle.emit(azurose_engine::backend::BackendEvent::Status(status));

    let event = wait_for_event(
        &engine,
        |kind| {
            matches!(
                kind,
                EventKind::Audio(azurose_engine::protocol::event::audio::Event::DirectStatus(status))
                    if status.bit_perfect_kind == BitPerfectKind::NotPerfect
            )
        },
        Duration::from_secs(10),
    );
    assert!(event.is_some());

    shutdown(&engine);
}

/// Finding 1: a pause pushed by the backend reaches the engine immediately, even in the state
/// where the old poll loop waited 500 ms.
#[test]
fn a_pushed_pause_event_reaches_the_engine_without_polling() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("push-pause");
    let (engine, handle) = start(&dir, base_settings());

    play(&engine, vec![track("a", "Album A", 180.0)]);
    let _ = wait_for_call(
        &handle,
        |c| matches!(c, Call::Load { item, .. } if item.key == "a"),
        Duration::from_secs(10),
    );

    handle.emit(azurose_engine::backend::BackendEvent::Pause(true));
    let paused = wait_for_event(
        &engine,
        |kind| {
            matches!(
                kind,
                EventKind::Transport(
                    azurose_engine::protocol::event::transport::Event::PlaybackState {
                        playing: false,
                        ..
                    }
                )
            )
        },
        Duration::from_secs(2),
    );
    assert!(paused.is_some(), "the pushed pause never reached the engine");

    // Paused = not playing, so the old 50 ms loop fell back to its 500 ms sleep.
    let started = std::time::Instant::now();
    handle.emit(azurose_engine::backend::BackendEvent::Pause(false));
    let resumed = wait_for_event(
        &engine,
        |kind| {
            matches!(
                kind,
                EventKind::Transport(
                    azurose_engine::protocol::event::transport::Event::PlaybackState {
                        playing: true,
                        ..
                    }
                )
            )
        },
        Duration::from_secs(2),
    );
    assert!(resumed.is_some(), "the pushed resume never reached the engine");
    assert!(
        started.elapsed() < Duration::from_millis(300),
        "the resume waited for a poll: {:?}",
        started.elapsed()
    );

    shutdown(&engine);
}

/// Finding 1: crossfade steps do not stop position events from flowing.
#[test]
fn position_events_flow_during_an_engine_crossfade() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("crossfade-position");
    let mut settings = base_settings();
    settings.crossfade_seconds = 2;
    let (engine, handle) = start(&dir, settings);

    play(
        &engine,
        vec![track("a", "Album A", 180.0), track("b", "Album B", 180.0)],
    );
    let _ = wait_for_call(
        &handle,
        |c| matches!(c, Call::Load { item, .. } if item.key == "a"),
        Duration::from_secs(10),
    );
    handle.emit(azurose_engine::backend::BackendEvent::Position(178.5));
    let fade = wait_for_call(
        &handle,
        |c| matches!(c, Call::BeginCrossfade { .. }),
        Duration::from_secs(10),
    );
    assert!(fade.is_some(), "the fade did not start");
    assert!(handle.is_crossfading());

    handle.emit(azurose_engine::backend::BackendEvent::Position(179.2));
    let moved = wait_for_event(
        &engine,
        |kind| {
            matches!(
                kind,
                EventKind::Transport(azurose_engine::protocol::event::transport::Event::Position {
                    position_s,
                    ..
                }) if (*position_s - 179.2).abs() < 1e-9
            )
        },
        Duration::from_secs(2),
    );
    assert!(moved.is_some(), "position stopped flowing during the fade");

    shutdown(&engine);
}

/// Finding 3: the saved EQ and ReplayGain mode reach the backend at startup, after the output
/// was selected (the old controller applied mpv filters and gain right after starting mpv).
#[test]
fn the_saved_dsp_chain_is_applied_at_startup() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("startup-dsp");
    let mut settings = base_settings();
    settings.eq_enabled = true;
    settings.replay_gain = "album".to_owned();
    settings.peq_profile.name = "Startup".to_owned();
    let (engine, handle) = start(&dir, settings);

    let dsp = wait_for_call(
        &handle,
        |c| matches!(c, Call::SetDsp(chain) if chain.replay_gain == azurose_engine::backend::ReplayGainMode::Album),
        Duration::from_secs(10),
    );
    let Some(Call::SetDsp(chain)) = dsp else {
        panic!("the saved DSP chain was not handed to the backend at startup");
    };
    assert!(chain.peq.is_some(), "the saved EQ was not part of the chain");

    shutdown(&engine);
}

/// Finding 10: an output failure waits for the Direct card and reports who holds it.
#[test]
fn a_direct_output_failure_reports_the_card_holders() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("card-busy");
    let mut settings = base_settings();
    settings.audio_device = "alsa/hw:CARD=Pro,DEV=0".to_owned();
    let (engine, handle) = start(&dir, settings);

    play(&engine, vec![track("a", "Album A", 180.0)]);
    let _ = wait_for_call(
        &handle,
        |c| matches!(c, Call::Load { item, .. } if item.key == "a"),
        Duration::from_secs(10),
    );
    handle.set_card_free(Err(vec!["Rhythmbox".to_owned()]));

    handle.emit(mock::output_error(
        "a",
        "audio output initialization failed",
        &[],
    ));
    let notice = wait_for_event(
        &engine,
        |kind| {
            matches!(
                kind,
                EventKind::Engine(azurose_engine::protocol::event::engine::Event::Notice {
                    kind: azurose_engine::protocol::types::NoticeKind::Error,
                    text,
                    ..
                }) if text.contains("in use by Rhythmbox")
            )
        },
        Duration::from_secs(10),
    );
    assert!(notice.is_some(), "the card holder was not named");
    assert!(
        wait_for_call(
            &handle,
            |c| matches!(c, Call::WaitForCardFree),
            Duration::from_secs(5)
        )
        .is_some(),
        "the retry did not wait for the card"
    );

    shutdown(&engine);
}

/// Finding 5/12: the engine's exit path cancels the fade (stops the spare, restores volume).
#[test]
fn an_engine_exit_cancels_an_active_fade() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("exit-fade");
    let mut settings = base_settings();
    settings.crossfade_seconds = 2;
    let (engine, handle) = start(&dir, settings);

    play(
        &engine,
        vec![track("a", "Album A", 180.0), track("b", "Album B", 180.0)],
    );
    let _ = wait_for_call(
        &handle,
        |c| matches!(c, Call::Load { item, .. } if item.key == "a"),
        Duration::from_secs(10),
    );
    handle.emit(azurose_engine::backend::BackendEvent::Position(178.5));
    assert!(
        wait_for_call(
            &handle,
            |c| matches!(c, Call::BeginCrossfade { .. }),
            Duration::from_secs(10)
        )
        .is_some()
    );

    handle.emit(azurose_engine::backend::BackendEvent::Exited);
    let cancelled = wait_for_call(
        &handle,
        |c| matches!(c, Call::CancelCrossfade { .. }),
        Duration::from_secs(5),
    );
    assert!(cancelled.is_some(), "the fade was not cancelled on exit");

    shutdown(&engine);
}

/// Finding 11/12: a backend-driven fade finishes on `CrossfadeCompleted`, without the 40 ms
/// engine steps; the promoted item becomes current.
#[test]
fn a_backend_driven_crossfade_completes_on_the_backend_event() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("backend-fade");
    let mut settings = base_settings();
    settings.crossfade_seconds = 2;
    let (engine, handle) = start(&dir, settings);
    handle.set_caps(azurose_engine::backend::BackendCaps {
        crossfade: azurose_engine::backend::CrossfadeMode::BackendDriven,
        ..azurose_engine::backend::BackendCaps::SILENT
    });

    play(
        &engine,
        vec![track("a", "Album A", 180.0), track("b", "Album B", 180.0)],
    );
    let _ = wait_for_call(
        &handle,
        |c| matches!(c, Call::Load { item, .. } if item.key == "a"),
        Duration::from_secs(10),
    );
    handle.emit(azurose_engine::backend::BackendEvent::Position(178.5));
    assert!(
        wait_for_call(
            &handle,
            |c| matches!(c, Call::BeginCrossfade { .. }),
            Duration::from_secs(10)
        )
        .is_some()
    );
    std::thread::sleep(Duration::from_millis(120));
    assert!(
        !handle
            .calls()
            .iter()
            .any(|c| matches!(c, Call::StepCrossfade)),
        "the engine stepped a backend-driven fade"
    );

    handle.emit(azurose_engine::backend::BackendEvent::CrossfadeCompleted(
        azurose_engine::backend::CrossfadeSwap {
            key: "b".to_owned(),
            position_s: Some(0.0),
            duration_s: Some(180.0),
            stream: azurose_engine::backend::StreamInfo::default(),
        },
    ));
    let current = wait_for_event(
        &engine,
        |kind| {
            matches!(
                kind,
                EventKind::Transport(
                    azurose_engine::protocol::event::transport::Event::CurrentChanged {
                        track: Some(track)
                    }
                ) if track.key == "b"
            )
        },
        Duration::from_secs(5),
    );
    assert!(current.is_some(), "the completed fade did not promote b");

    shutdown(&engine);
}
