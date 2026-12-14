//! `azurose-cli devices`: list the backend's outputs and exit.

use std::time::Instant;

use azurose_engine::backend::PlaybackBackend;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::audio;
use azurose_engine::{EngineOptions, engine_init_with};

use crate::app_dir::AppDir;
use crate::args::DevicesArgs;
use crate::error::CliError;
use crate::host::{base_settings, platform_for, shutdown_startup_failure};
use crate::output::Out;
use crate::run::{
    ATTACH_TIMEOUT, OUTPUT_TIMEOUT, Step, handle_event, next_step, shutdown_and_wait,
};
use crate::signal::Interrupt;
use crate::tracker::{Tracker, print_devices};

/// Runs `azurose-cli devices`.
pub(crate) async fn devices(args: DevicesArgs, interrupt: &Interrupt) -> Result<(), CliError> {
    let app_dir = AppDir::resolve(
        args.common.app_dir.as_deref(),
        args.common.allow_real_app_dir,
    )?;
    let settings = base_settings(app_dir.path(), app_dir.is_ephemeral());
    let backend: Box<dyn PlaybackBackend> = Box::new(azurose_audio_mpv::backend::MpvBackend::new());
    let options = EngineOptions::new(backend)
        .with_settings(settings)
        .with_platform(platform_for(args.common.platform, app_dir.path()));
    let engine = engine_init_with(app_dir.path(), options);
    let mut stream = match tokio::time::timeout(ATTACH_TIMEOUT, engine.attach()).await {
        Ok(Ok(attached)) => attached,
        Ok(Err(err)) => {
            shutdown_startup_failure(&engine);
            return Err(CliError::engine(format!(
                "cannot attach to the engine: {err}"
            )));
        }
        Err(_) => {
            shutdown_startup_failure(&engine);
            return Err(CliError::engine(
                "timed out waiting for the engine to start",
            ));
        }
    };
    let mut tracker = Tracker::new(stream.snapshot().clone());
    if !engine.send(Command::Audio(audio::Command::RefreshDevices)) {
        return Err(CliError::engine(
            "the engine stopped before listing devices",
        ));
    }
    let mut out = Out::new();
    let deadline = Instant::now() + OUTPUT_TIMEOUT;
    let mut interrupted = false;
    while !tracker.devices_seen {
        match next_step(&mut stream, Some(deadline), interrupt).await {
            Step::Event(event) => {
                handle_event(&mut tracker, *event, &mut out, false);
            }
            Step::Tick => {
                shutdown_startup_failure(&engine);
                return Err(CliError::engine(
                    "timed out waiting for the output list (is libmpv installed?)",
                ));
            }
            Step::Interrupt => {
                interrupted = true;
                break;
            }
            Step::Closed => {
                return Err(CliError::engine(
                    "the engine stopped before listing devices",
                ));
            }
            Step::Lost => {
                shutdown_startup_failure(&engine);
                return Err(CliError::engine(
                    "the engine event stream lagged while listing devices",
                ));
            }
        }
    }
    if !interrupted {
        print_devices(&tracker.last_devices, &mut out);
    }
    shutdown_and_wait(
        &engine,
        &mut stream,
        &mut tracker,
        &mut out,
        false,
        interrupt,
    )
    .await;
    Ok(())
}
