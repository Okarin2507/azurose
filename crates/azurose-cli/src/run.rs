//! `azurose-cli play`: import, select the output, play and shut down.
//!
//! The CLI is a thin host on purpose: it builds the backend and platform services, sends commands
//! and folds the event stream. Every decision about playback lives in the engine.
//!
//! `--duration` starts counting when the first track starts, not when the process does: a slow
//! scan or output switch cannot eat the listening window. Ctrl-C/SIGTERM ([`Interrupt`]) always
//! shut down cleanly, and a closed stdout (`--events | head`) is treated as a clean shutdown too.

use std::sync::Arc;
use std::time::{Duration, Instant};

use azurose_engine::Engine;
use azurose_engine::attach::{Attached, EventStreamError};
use azurose_engine::protocol::Event;

use crate::app_dir::AppDir;
use crate::args::PlayArgs;
use crate::driver::Driver;
use crate::error::CliError;
use crate::event_line;
use crate::host::{shutdown_startup_failure, start_engine};
use crate::input::validate_inputs;
use crate::output::Out;
use crate::signal::Interrupt;
use crate::tracker::Tracker;

pub(crate) const ATTACH_TIMEOUT: Duration = Duration::from_secs(30);
pub(crate) const OUTPUT_TIMEOUT: Duration = Duration::from_secs(15);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(15);

/// Runs `azurose-cli play`.
pub(crate) async fn play(args: PlayArgs, interrupt: &Interrupt) -> Result<(), CliError> {
    validate_inputs(&args.paths)?;
    let app_dir = AppDir::resolve(
        args.common.app_dir.as_deref(),
        args.common.allow_real_app_dir,
    )?;
    let (engine, durations) = start_engine(&args, app_dir.path(), app_dir.is_ephemeral());
    let attached = match tokio::time::timeout(ATTACH_TIMEOUT, engine.attach()).await {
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
    let tracker = Tracker::new(attached.snapshot().clone());
    Driver::new(
        engine,
        attached,
        tracker,
        args,
        app_dir,
        durations,
        Out::new(),
        interrupt.clone(),
    )
    .run()
    .await
}

pub(crate) enum Step {
    Event(Box<Event>),
    Interrupt,
    Tick,
    Closed,
    Lost,
}

/// Waits for one event, an interrupt or the deadline.
pub(crate) async fn next_step(
    stream: &mut Attached,
    deadline: Option<Instant>,
    interrupt: &Interrupt,
) -> Step {
    let sleep = async move {
        match deadline {
            Some(deadline) => tokio::time::sleep_until(deadline.into()).await,
            None => std::future::pending::<()>().await,
        }
    };
    tokio::select! {
        _ = interrupt.wait() => Step::Interrupt,
        _ = sleep => Step::Tick,
        result = stream.recv() => match result {
            Ok(event) => Step::Event(Box::new(event)),
            Err(EventStreamError::ResyncRequired { .. }) => Step::Lost,
            Err(EventStreamError::Closed) => Step::Closed,
        },
    }
}

/// Folds one event and prints it when `print` is set. Returns `false` once stdout is gone.
pub(crate) fn handle_event(
    tracker: &mut Tracker,
    event: Event,
    out: &mut Out,
    print: bool,
) -> bool {
    let mut written = true;
    if print {
        written = out.line(event_line::format_event(&event));
    }
    tracker.apply(&event);
    written
}

/// Sends Shutdown and drains the stream until `ShutdownComplete` or the deadline.
pub(crate) async fn shutdown_and_wait(
    engine: &Arc<Engine>,
    stream: &mut Attached,
    tracker: &mut Tracker,
    out: &mut Out,
    print: bool,
    interrupt: &Interrupt,
) -> bool {
    if tracker.shutdown_complete {
        return true;
    }
    engine.shutdown();
    let deadline = Instant::now() + SHUTDOWN_TIMEOUT;
    loop {
        match next_step(stream, Some(deadline), interrupt).await {
            Step::Event(event) => {
                handle_event(tracker, *event, out, print);
                if tracker.shutdown_complete {
                    return true;
                }
            }
            Step::Tick => return false,
            Step::Interrupt => continue,
            Step::Closed => return tracker.shutdown_complete,
            Step::Lost => return tracker.shutdown_complete,
        }
    }
}
