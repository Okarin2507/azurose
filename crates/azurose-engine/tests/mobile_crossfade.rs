//! WP6.3 `BackendDriven` crossfade lifecycle against a mock mobile backend.
//!
//! The cases mirror the legacy Android coordinator rules (`PlaybackCoordinator` /
//! `CrossfadeFsm`): while a fade applies the window holds no next item, a
//! seek/pause/skip/queue edit cancels the fade (and a later position may start a new
//! one), a failed fade falls back to gapless, and a stray completion is ignored.

#[path = "support/mock.rs"]
mod mock;

#[path = "support/harness.rs"]
mod harness;

use std::time::Duration;

use azurose_core::AppSettings;
use azurose_engine::backend::{
    BackendCaps, BackendEvent, CrossfadeMode, CrossfadeSwap, StreamInfo,
};
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::transport;
use azurose_engine::protocol::event::EventKind;
use azurose_engine::protocol::types::QueueRef;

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

/// Pushes a position near the end of `a` and waits for the fade to `key` to begin.
fn begin_fade(handle: &MockHandle, key: &str) -> Duration {
    handle.emit(BackendEvent::Position(178.5));
    let fade = wait_for_call(
        handle,
        |c| matches!(c, Call::BeginCrossfade { item, .. } if item.key == key),
        WAIT,
    );
    let Some(Call::BeginCrossfade { dur, .. }) = fade else {
        panic!("the engine never began a crossfade to {key}");
    };
    dur
}

fn has_call(handle: &MockHandle, pred: impl Fn(&Call) -> bool) -> bool {
    handle.calls().iter().any(pred)
}

fn swap(key: &str) -> BackendEvent {
    BackendEvent::CrossfadeCompleted(CrossfadeSwap {
        key: key.to_owned(),
        position_s: Some(1.4),
        duration_s: Some(180.0),
        stream: StreamInfo::default(),
    })
}

#[test]
fn backend_driven_fade_holds_no_window_next_and_completes_without_engine_steps() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("mobile-fade-complete");
    let (engine, handle) = start_backend_driven(&dir, fade_settings());
    play_ab(&engine, &handle, "Album A", "Album B");

    // While a fade applies the gapless slot stays empty: the fade, not the window, brings
    // the next track in (legacy `nextInWindow == null` while crossfading).
    let withheld = wait_for_call(&handle, |c| matches!(c, Call::SetNext(None)), WAIT);
    assert!(
        withheld.is_some(),
        "the next slot was not withheld for the fade"
    );
    assert!(
        !has_call(&handle, |c| matches!(c, Call::SetNext(Some(_)))),
        "a window next was handed out although a fade applies"
    );

    let dur = begin_fade(&handle, "b");
    assert!(
        dur >= Duration::from_millis(400) && dur <= Duration::from_secs(2),
        "fade duration {dur:?} is not the remaining time"
    );

    handle.emit(swap("b"));
    wait_current(&engine, "b");
    // The backend already plays b: no reload, and the engine never drives the fade.
    assert!(
        !has_call(
            &handle,
            |c| matches!(c, Call::Load { item, .. } if item.key == "b")
        ),
        "the promoted track was reloaded"
    );
    assert!(
        !has_call(&handle, |c| matches!(
            c,
            Call::StepCrossfade | Call::CompleteCrossfade
        )),
        "the engine stepped/completed a backend-driven fade"
    );

    shutdown(&engine);
}

#[test]
fn backend_driven_ended_mid_fade_neither_steps_nor_calls_spare_completion() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("mobile-fade-ended");
    let (engine, handle) = start_backend_driven(&dir, fade_settings());
    play_ab(&engine, &handle, "Album A", "Album B");
    let _ = begin_fade(&handle, "b");
    handle.clear_calls();

    // The mobile backend commits on its end-of-media listener and reports the completion
    // instead of `Ended`; a stray `Ended` first must not advance twice.
    handle.emit(BackendEvent::Ended);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(current_key(&engine).as_deref(), Some("a"));
    assert!(
        !has_call(&handle, |c| matches!(
            c,
            Call::Load { .. } | Call::CompleteCrossfade
        )),
        "Ended mid-fade reloaded or called the spare completion"
    );

    handle.emit(swap("b"));
    wait_current(&engine, "b");

    shutdown(&engine);
}

#[test]
fn backend_driven_pause_mid_fade_cancels_rearms_gapless_and_may_refade_on_resume() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("mobile-fade-pause");
    let (engine, handle) = start_backend_driven(&dir, fade_settings());
    play_ab(&engine, &handle, "Album A", "Album B");
    let _ = begin_fade(&handle, "b");
    handle.clear_calls();

    // A backend-originated pause never passes through the engine's toggle path, which is
    // the one that cancels fades: the pause event itself must cancel (legacy `fsm.cancel()`).
    handle.emit(BackendEvent::Pause(true));
    let cancelled = wait_for_call(&handle, |c| matches!(c, Call::CancelCrossfade { .. }), WAIT);
    assert!(
        cancelled.is_some(),
        "a mid-fade pause did not cancel the fade"
    );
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
        WAIT,
    );
    assert!(paused.is_some(), "the pause itself never landed");
    // Gapless is re-armed in place of the cancelled fade.
    let rearmed = wait_for_call(
        &handle,
        |c| matches!(c, Call::SetNext(Some(item)) if item.key == "b"),
        WAIT,
    );
    assert!(
        rearmed.is_some(),
        "gapless was not re-armed after the cancelled fade"
    );

    // Resuming near the end starts a fresh fade (legacy cancel allows a restart).
    handle.emit(BackendEvent::Pause(false));
    let _ = wait_for_event(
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
        WAIT,
    );
    handle.clear_calls();
    let _ = begin_fade(&handle, "b");

    shutdown(&engine);
}

#[test]
fn backend_driven_seek_and_skip_cancel_the_fade() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("mobile-fade-seek");
    let (engine, handle) = start_backend_driven(&dir, fade_settings());
    play_ab(&engine, &handle, "Album A", "Album B");
    let _ = begin_fade(&handle, "b");
    handle.clear_calls();

    assert!(engine.send(Command::Transport(transport::Command::SeekSeconds(10.0))));
    let cancelled = wait_for_call(&handle, |c| matches!(c, Call::CancelCrossfade { .. }), WAIT);
    assert!(
        cancelled.is_some(),
        "a mid-fade seek did not cancel the fade"
    );
    assert_eq!(current_key(&engine).as_deref(), Some("a"));

    // A seek clears the one-shot attempt: near the end the fade may begin again. (A
    // near-target position first clears the post-seek stale guard.)
    handle.emit(BackendEvent::Position(10.4));
    handle.clear_calls();
    let _ = begin_fade(&handle, "b");

    // Skip next also cancels, then loads the skipped-to track itself.
    handle.clear_calls();
    assert!(engine.send(Command::Transport(transport::Command::Next)));
    let cancelled = wait_for_call(&handle, |c| matches!(c, Call::CancelCrossfade { .. }), WAIT);
    assert!(cancelled.is_some(), "skip-next did not cancel the fade");
    let loaded = wait_for_call(
        &handle,
        |c| matches!(c, Call::Load { item, .. } if item.key == "b"),
        WAIT,
    );
    assert!(loaded.is_some(), "skip-next did not load the next track");

    shutdown(&engine);
}

#[test]
fn play_next_insertion_mid_fade_retargets_the_fade() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("mobile-fade-playnext");
    let (engine, handle) = start_backend_driven(&dir, fade_settings());
    play_ab(&engine, &handle, "Album A", "Album B");
    let _ = begin_fade(&handle, "b");
    handle.clear_calls();

    assert!(
        engine.send(Command::Transport(transport::Command::InsertPlayNext(
            vec![track("c", "Album C", 180.0)]
        )))
    );
    let cancelled = wait_for_call(&handle, |c| matches!(c, Call::CancelCrossfade { .. }), WAIT);
    assert!(
        cancelled.is_some(),
        "a Play Next insertion did not cancel the fade"
    );
    assert_eq!(
        current_key(&engine).as_deref(),
        Some("a"),
        "the current track was cut"
    );

    // The new fade points at the inserted track, not the old next.
    let _ = begin_fade(&handle, "c");

    shutdown(&engine);
}

#[test]
fn removing_the_fade_target_cancels_the_fade_and_retargets() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("mobile-fade-remove");
    let (engine, handle) = start_backend_driven(&dir, fade_settings());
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
    let _ = begin_fade(&handle, "b");
    handle.clear_calls();

    assert!(
        engine.send(Command::Transport(transport::Command::RemoveFromQueue(
            QueueRef::Source(1)
        )))
    );
    let cancelled = wait_for_call(&handle, |c| matches!(c, Call::CancelCrossfade { .. }), WAIT);
    assert!(
        cancelled.is_some(),
        "removing the fade target did not cancel the fade"
    );

    let _ = begin_fade(&handle, "c");

    shutdown(&engine);
}

#[test]
fn crossfade_failed_falls_back_to_the_gapless_next() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("mobile-fade-failed");
    let (engine, handle) = start_backend_driven(&dir, fade_settings());
    play_ab(&engine, &handle, "Album A", "Album B");
    let _ = begin_fade(&handle, "b");
    handle.clear_calls();

    handle.emit(BackendEvent::CrossfadeFailed("spare died".to_owned()));
    let next = wait_for_call(
        &handle,
        |c| matches!(c, Call::SetNext(Some(item)) if item.key == "b"),
        WAIT,
    );
    assert!(
        next.is_some(),
        "gapless was not armed after the failed fade"
    );
    assert_eq!(current_key(&engine).as_deref(), Some("a"));

    handle.emit(BackendEvent::Advanced {
        key: "b".to_owned(),
    });
    wait_current(&engine, "b");

    shutdown(&engine);
}

#[test]
fn a_refused_begin_crossfade_falls_back_to_the_gapless_next() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("mobile-fade-refused");
    let (engine, handle) = start_backend_driven(&dir, fade_settings());
    play_ab(&engine, &handle, "Album A", "Album B");
    handle.set_crossfade_begin_error(Some("no spare player"));
    handle.clear_calls();

    handle.emit(BackendEvent::Position(178.5));
    let attempted = wait_for_call(
        &handle,
        |c| matches!(c, Call::BeginCrossfade { item, .. } if item.key == "b"),
        WAIT,
    );
    assert!(attempted.is_some(), "the fade was never attempted");
    let next = wait_for_call(
        &handle,
        |c| matches!(c, Call::SetNext(Some(item)) if item.key == "b"),
        WAIT,
    );
    assert!(
        next.is_some(),
        "gapless was not armed after the refused fade"
    );
    assert_eq!(current_key(&engine).as_deref(), Some("a"));

    shutdown(&engine);
}

#[test]
fn a_stale_crossfade_completed_without_an_active_fade_is_ignored() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("mobile-fade-stale");
    let (engine, handle) = start_backend_driven(&dir, fade_settings());
    play_ab(&engine, &handle, "Album A", "Album B");

    handle.emit(swap("b"));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(current_key(&engine).as_deref(), Some("a"));
    assert!(
        !has_call(
            &handle,
            |c| matches!(c, Call::Load { item, .. } if item.key == "b")
        ),
        "a stale completion loaded the next track"
    );

    shutdown(&engine);
}

#[test]
fn ui_toggle_play_pause_mid_fade_cancels_rearms_gapless_and_refades_on_resume() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("mobile-fade-toggle");
    let (engine, handle) = start_backend_driven(&dir, fade_settings());
    play_ab(&engine, &handle, "Album A", "Album B");
    let _ = begin_fade(&handle, "b");
    handle.clear_calls();

    // The UI toggle path (not a backend-originated pause): it cancels the fade itself,
    // so it must also clear the one-shot attempt and re-arm the withheld gapless next,
    // exactly like the pause-event path in `events.rs`.
    assert!(engine.send(Command::Transport(transport::Command::TogglePlayPause)));
    let cancelled = wait_for_call(&handle, |c| matches!(c, Call::CancelCrossfade { .. }), WAIT);
    assert!(cancelled.is_some(), "the UI toggle did not cancel the fade");
    let rearmed = wait_for_call(
        &handle,
        |c| matches!(c, Call::SetNext(Some(item)) if item.key == "b"),
        WAIT,
    );
    assert!(
        rearmed.is_some(),
        "gapless was not re-armed by the UI toggle cancel"
    );
    // The mock backend echoes no pause of its own; push what a real backend would.
    handle.emit(BackendEvent::Pause(true));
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
        WAIT,
    );
    assert!(paused.is_some(), "the toggle pause never landed");

    assert!(engine.send(Command::Transport(transport::Command::TogglePlayPause)));
    handle.emit(BackendEvent::Pause(false));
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
        WAIT,
    );
    assert!(resumed.is_some(), "the resume never landed");

    // Attempt cleared: near the end a fresh fade may begin again.
    handle.clear_calls();
    let _ = begin_fade(&handle, "b");

    shutdown(&engine);
}
