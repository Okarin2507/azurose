//! `azurose-cli devices`: list the backend's outputs and exit.

use std::time::Instant;

use azurose_engine::backend::PlaybackBackend;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::audio;
use azurose_engine::{EngineOptions, engine_init_with};

use crate::app_dir::AppDir;
use crate::args::DevicesArgs;
use crate::host::{harness_settings, platform_for, shutdown_startup_failure};
use crate::run::{
    ATTACH_TIMEOUT, OUTPUT_TIMEOUT, RunError, Step, handle_event, next_step, shutdown_and_wait,
};
use crate::tracker::Tracker;

/// Runs `azurose-cli devices`.
pub async fn devices(args: DevicesArgs) -> Result<(), RunError> {
    let app_dir = AppDir::resolve(args.common.app_dir.as_deref()).map_err(RunError::engine)?;
    let settings = harness_settings();
    let backend: Box<dyn PlaybackBackend> = Box::new(azurose_audio_mpv::backend::MpvBackend::new());
    let options = EngineOptions::new(backend)
        .with_settings(settings)
        .with_platform(platform_for(args.common.platform, app_dir.path()));
    let engine = engine_init_with(app_dir.path(), options);
    let mut stream = match tokio::time::timeout(ATTACH_TIMEOUT, engine.attach()).await {
        Ok(Ok(attached)) => attached,
        Ok(Err(err)) => {
            shutdown_startup_failure(&engine);
            return Err(RunError::engine(format!(
                "cannot attach to the engine: {err}"
            )));
        }
        Err(_) => {
            shutdown_startup_failure(&engine);
            return Err(RunError::engine(
                "timed out waiting for the engine to start",
            ));
        }
    };
    let mut tracker = Tracker::new(stream.snapshot().clone());
    if !engine.send(Command::Audio(audio::Command::RefreshDevices)) {
        return Err(RunError::engine(
            "the engine stopped before listing devices",
        ));
    }
    let deadline = Instant::now() + OUTPUT_TIMEOUT;
    let mut interrupted = false;
    while !tracker.devices_seen {
        match next_step(&mut stream, Some(deadline)).await {
            Step::Event(event) => handle_event(&mut tracker, event, false),
            Step::Tick => {
                shutdown_startup_failure(&engine);
                return Err(RunError::engine(
                    "timed out waiting for the output list (is libmpv installed?)",
                ));
            }
            Step::CtrlC => {
                interrupted = true;
                break;
            }
            Step::Closed => {
                return Err(RunError::engine(
                    "the engine stopped before listing devices",
                ));
            }
            Step::Lost => {
                shutdown_startup_failure(&engine);
                return Err(RunError::engine(
                    "the engine event stream lagged while listing devices",
                ));
            }
        }
    }
    if !interrupted {
        crate::tracker::print_devices(&tracker.last_devices);
    }
    shutdown_and_wait(&engine, &mut stream, &mut tracker, false).await;
    Ok(())
}
