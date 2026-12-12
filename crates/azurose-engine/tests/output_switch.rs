//! Output-switch contract tests: a device change must cancel an active crossfade on the
//! same backend path, so the engine and the backend never disagree about the spare stream.

#[path = "support/mock.rs"]
mod mock;

#[path = "support/harness.rs"]
mod harness;

use std::time::Duration;

use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::audio;

use harness::*;
use mock::Call;

/// Finding 3: a shared→shared output switch during a fade cancels it through the backend, so
/// the engine and the backend never disagree about the spare stream.
#[test]
fn switching_shared_outputs_cancels_an_active_fade() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("switch-fade");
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
        .is_some(),
        "the fade did not start"
    );
    assert!(handle.is_crossfading());

    let target = "pipewire/alsa_output.test";
    assert!(engine.send(Command::Audio(audio::Command::SelectOutput(
        target.to_owned()
    ))));
    assert!(
        wait_for_call(
            &handle,
            |c| matches!(c, Call::SelectOutput(request) if request.id.as_setting() == target),
            Duration::from_secs(10)
        )
        .is_some(),
        "the output switch never reached the backend"
    );

    let calls = handle.calls();
    let fade_at = calls
        .iter()
        .position(|c| matches!(c, Call::BeginCrossfade { .. }))
        .expect("the fade began");
    let cancel_at = calls
        .iter()
        .position(|c| matches!(c, Call::CancelCrossfade { .. }));
    let switch_at = calls
        .iter()
        .position(|c| matches!(c, Call::SelectOutput(request) if request.id.as_setting() == target))
        .expect("the switch reached the backend");
    assert!(
        cancel_at.is_some_and(|at| at > fade_at && at < switch_at),
        "the fade was not cancelled before the switch: {calls:?}"
    );
    assert!(!handle.is_crossfading());

    shutdown(&engine);
}
