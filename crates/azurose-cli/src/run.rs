//! `azurose-cli play`: import, select the output, play and shut down.
//!
//! The CLI is a thin host on purpose: it builds the backend and platform services, sends commands
//! and folds the event stream. Every decision about playback lives in the engine.

use std::sync::Arc;
use std::time::{Duration, Instant};

use azurose_core::PlayableTrack;
use azurose_engine::Engine;
use azurose_engine::attach::{Attached, EventStreamError};
use azurose_engine::protocol::command::{audio, library, transport};
use azurose_engine::protocol::types::RepeatMode;
use azurose_engine::protocol::{Command, Event};

use crate::app_dir::AppDir;
use crate::args::{PlayArgs, RepeatChoice};
use crate::backend::DurationTable;
use crate::event_line;
use crate::host::{shutdown_startup_failure, start_engine};
use crate::input::{load_tracks, source_descriptor, validate_inputs};
use crate::tracker::{OutputSelection, Tracker};

pub(crate) const ATTACH_TIMEOUT: Duration = Duration::from_secs(30);
const SCAN_TIMEOUT: Duration = Duration::from_secs(120);
pub(crate) const OUTPUT_TIMEOUT: Duration = Duration::from_secs(15);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(15);
const SNAPSHOT_TIMEOUT: Duration = Duration::from_secs(5);

/// A failure that ends the run with a specific exit code.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    /// Invalid command line or arguments that do not fit the scanned source.
    #[error("{0}")]
    Usage(String),
    /// Engine, scan, output or playback failure.
    #[error("{0}")]
    Engine(String),
    /// The paths produced no playable tracks.
    #[error("{0}")]
    NothingPlayable(String),
}

impl RunError {
    pub fn usage(message: impl Into<String>) -> Self {
        Self::Usage(message.into())
    }

    pub fn engine(message: impl Into<String>) -> Self {
        Self::Engine(message.into())
    }

    pub fn nothing_playable(message: impl Into<String>) -> Self {
        Self::NothingPlayable(message.into())
    }

    /// The process exit code documented in the usage text.
    pub fn code(&self) -> u8 {
        match self {
            Self::Usage(_) => crate::args::USAGE_ERROR,
            Self::Engine(_) => 1,
            Self::NothingPlayable(_) => 3,
        }
    }

    pub fn message(&self) -> &str {
        match self {
            Self::Usage(message) | Self::Engine(message) | Self::NothingPlayable(message) => {
                message
            }
        }
    }
}

/// Runs `azurose-cli play`.
pub async fn play(args: PlayArgs) -> Result<(), RunError> {
    validate_inputs(&args.paths)?;
    let app_dir = AppDir::resolve(args.common.app_dir.as_deref()).map_err(RunError::engine)?;
    let (engine, durations) = start_engine(&args, app_dir.path());
    let attached = match tokio::time::timeout(ATTACH_TIMEOUT, engine.attach()).await {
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
    let tracker = Tracker::new(attached.snapshot().clone());
    Driver::new(engine, attached, tracker, args, app_dir, durations)
        .run()
        .await
}

pub(crate) enum Step {
    Event(Event),
    CtrlC,
    Tick,
    Closed,
    Lost,
}

/// Waits for one event, a signal or the deadline.
pub(crate) async fn next_step(stream: &mut Attached, deadline: Option<Instant>) -> Step {
    let sleep = async move {
        match deadline {
            Some(deadline) => tokio::time::sleep_until(deadline.into()).await,
            None => std::future::pending::<()>().await,
        }
    };
    tokio::select! {
        _ = tokio::signal::ctrl_c() => Step::CtrlC,
        _ = sleep => Step::Tick,
        result = stream.recv() => match result {
            Ok(event) => Step::Event(event),
            Err(EventStreamError::ResyncRequired { .. }) => Step::Lost,
            Err(EventStreamError::Closed) => Step::Closed,
        },
    }
}

pub(crate) fn handle_event(tracker: &mut Tracker, event: Event, print: bool) {
    if print {
        println!("{}", event_line::format_event(&event));
    }
    tracker.apply(&event);
}

/// Sends Shutdown and drains the stream until `ShutdownComplete` or the deadline.
pub(crate) async fn shutdown_and_wait(
    engine: &Arc<Engine>,
    stream: &mut Attached,
    tracker: &mut Tracker,
    print: bool,
) -> bool {
    if tracker.shutdown_complete {
        return true;
    }
    engine.shutdown();
    let deadline = Instant::now() + SHUTDOWN_TIMEOUT;
    loop {
        match next_step(stream, Some(deadline)).await {
            Step::Event(event) => {
                handle_event(tracker, event, print);
                if tracker.shutdown_complete {
                    return true;
                }
            }
            Step::Tick => return false,
            Step::CtrlC => continue,
            Step::Closed => return tracker.shutdown_complete,
            Step::Lost => return tracker.shutdown_complete,
        }
    }
}

struct Driver {
    engine: Arc<Engine>,
    stream: Attached,
    tracker: Tracker,
    args: PlayArgs,
    app_dir: AppDir,
    durations: Option<DurationTable>,
    play_sent: bool,
    changes_before_play: u32,
    first_track_at: Option<Instant>,
    seek_sent: bool,
    next_sent: bool,
    tracks: Vec<PlayableTrack>,
}

impl Driver {
    fn new(
        engine: Arc<Engine>,
        stream: Attached,
        tracker: Tracker,
        args: PlayArgs,
        app_dir: AppDir,
        durations: Option<DurationTable>,
    ) -> Self {
        Self {
            engine,
            stream,
            tracker,
            args,
            app_dir,
            durations,
            play_sent: false,
            changes_before_play: 0,
            first_track_at: None,
            seek_sent: false,
            next_sent: false,
            tracks: Vec::new(),
        }
    }

    async fn run(mut self) -> Result<(), RunError> {
        let started = Instant::now();
        let duration_deadline = self
            .args
            .duration
            .map(|secs| started + Duration::from_secs_f64(secs));
        let scan_deadline = started + SCAN_TIMEOUT;

        self.send(Command::Library(library::Command::ImportPaths(
            self.args.paths.clone(),
        )))?;

        // 1. Wait for the scan, bounded by --duration.
        let mut stop = false;
        while self.tracker.scan.is_none() {
            let deadline = earlier(duration_deadline, Some(scan_deadline));
            match next_step(&mut self.stream, deadline).await {
                Step::Event(event) => {
                    handle_event(&mut self.tracker, event, self.args.events);
                    if self.tracker.failure.is_some() {
                        let failure = self.take_failure();
                        return self.finish(Err(RunError::engine(failure))).await;
                    }
                }
                Step::Tick => {
                    if expired(duration_deadline) {
                        stop = true;
                        break;
                    }
                    return self
                        .finish(Err(RunError::engine(
                            "timed out waiting for the library scan",
                        )))
                        .await;
                }
                Step::CtrlC => {
                    stop = true;
                    break;
                }
                Step::Closed => {
                    return self
                        .finish(Err(RunError::engine(
                            "the engine stopped during the library scan",
                        )))
                        .await;
                }
                Step::Lost => {
                    return self
                        .finish(Err(RunError::engine(
                            "the engine event stream lagged during the scan",
                        )))
                        .await;
                }
            }
        }
        if stop {
            return self.finish(Ok(())).await;
        }
        if self.tracker.scan.is_some_and(|scan| scan.cancelled) {
            return self
                .finish(Err(RunError::engine("the library scan was cancelled")))
                .await;
        }

        // 2. Read the scanned tracks and prepare the source.
        self.tracks = match load_tracks(&self.args.paths) {
            Ok(tracks) => tracks,
            Err(err) => return self.finish(Err(err)).await,
        };
        if self.tracks.is_empty() {
            return self
                .finish(Err(RunError::nothing_playable(
                    "nothing playable in the given paths",
                )))
                .await;
        }
        if let Some(start) = self.args.start
            && start as usize > self.tracks.len()
        {
            let err = RunError::usage(format!(
                "--start {start} exceeds the {} track(s) found",
                self.tracks.len()
            ));
            return self.finish(Err(err)).await;
        }

        // 3. Optionally switch the output before playing so a Direct failure is reported.
        if let Some(requested) = self.args.direct.clone().or(self.args.device.clone()) {
            self.tracker.output_selection = Some(OutputSelection::Pending(requested.clone()));
            if !self
                .engine
                .send(Command::Audio(audio::Command::SelectOutput(requested)))
            {
                let err = RunError::engine("the engine stopped before selecting the output");
                return self.finish(Err(err)).await;
            }
            let deadline = Instant::now() + OUTPUT_TIMEOUT;
            loop {
                let deadline = earlier(duration_deadline, Some(deadline));
                match next_step(&mut self.stream, deadline).await {
                    Step::Event(event) => {
                        handle_event(&mut self.tracker, event, self.args.events);
                        if let Some(selection) = &self.tracker.output_selection {
                            match selection {
                                OutputSelection::Confirmed => break,
                                OutputSelection::Failed(message) => {
                                    let message = message.clone();
                                    return self.finish(Err(RunError::engine(message))).await;
                                }
                                OutputSelection::Pending(_) => {}
                            }
                        }
                        if self.tracker.failure.is_some() {
                            let failure = self.take_failure();
                            return self.finish(Err(RunError::engine(failure))).await;
                        }
                    }
                    Step::Tick => {
                        if expired(duration_deadline) {
                            return self.finish(Ok(())).await;
                        }
                        let err = RunError::engine("timed out selecting the output");
                        return self.finish(Err(err)).await;
                    }
                    Step::CtrlC => return self.finish(Ok(())).await,
                    Step::Closed => {
                        let err = RunError::engine("the engine stopped while selecting the output");
                        return self.finish(Err(err)).await;
                    }
                    Step::Lost => {
                        let err = RunError::engine(
                            "the engine event stream lagged while selecting the output",
                        );
                        return self.finish(Err(err)).await;
                    }
                }
            }
        }

        // 4. Play.
        let outcome = self.playback_loop(duration_deadline).await;
        self.finish(outcome).await
    }

    async fn playback_loop(&mut self, duration_deadline: Option<Instant>) -> Result<(), RunError> {
        self.begin_play()?;
        loop {
            let next_at = match (self.first_track_at, self.args.next_after, self.next_sent) {
                (Some(start), Some(after), false) => Some(start + Duration::from_secs_f64(after)),
                _ => None,
            };
            let deadline = earlier(duration_deadline, next_at);
            match next_step(&mut self.stream, deadline).await {
                Step::Event(event) => {
                    handle_event(&mut self.tracker, event, self.args.events);
                    if self.first_track_at.is_none()
                        && self.tracker.current_changes > self.changes_before_play
                    {
                        self.on_first_track();
                    }
                    if let Some(failure) = self.tracker.failure.clone() {
                        return Err(RunError::engine(failure));
                    }
                    if self.tracker.playback_ended {
                        return Ok(());
                    }
                }
                Step::Tick => {
                    if expired(duration_deadline) {
                        return Ok(());
                    }
                    if let (Some(start), Some(after)) = (self.first_track_at, self.args.next_after)
                        && !self.next_sent
                        && Instant::now() >= start + Duration::from_secs_f64(after)
                    {
                        self.next_sent = true;
                        self.send(Command::Transport(transport::Command::Next))?;
                    }
                }
                Step::CtrlC => return Ok(()),
                Step::Closed => {
                    if self.tracker.shutdown_complete {
                        return Ok(());
                    }
                    return Err(RunError::engine("the engine stopped unexpectedly"));
                }
                Step::Lost => {
                    return Err(RunError::engine("the engine event stream lagged"));
                }
            }
        }
    }

    fn begin_play(&mut self) -> Result<(), RunError> {
        if self.play_sent {
            return Ok(());
        }
        self.changes_before_play = self.tracker.current_changes;
        if let Some(volume) = self.args.volume {
            self.send(Command::Audio(audio::Command::SetVolume(volume)))?;
        }
        if let Some(replay_gain) = self.args.replaygain {
            self.send(Command::Audio(audio::Command::SetReplayGain(
                replay_gain.setting().to_owned(),
            )))?;
        }
        if let Some(crossfade) = self.args.crossfade {
            self.send(Command::Audio(audio::Command::SetCrossfadeSeconds(
                crossfade,
            )))?;
        }
        if let Some(target) = self.args.repeat {
            let cycles = repeat_cycles(self.tracker.snapshot.queue.repeat, target);
            for _ in 0..cycles {
                self.send(Command::Transport(transport::Command::CycleRepeat))?;
            }
        }
        if let Some(durations) = &self.durations {
            let mut table = durations.lock().unwrap_or_else(|p| p.into_inner());
            for track in &self.tracks {
                if let PlayableTrack::Local(track) = track {
                    table.insert(track.id.clone(), track.duration);
                    table.insert(track.file_path.clone(), track.duration);
                }
            }
        }
        let start = self.args.start.map(|n| n - 1);
        let descriptor = source_descriptor(&self.args.paths, &self.tracks);
        self.send(Command::Transport(transport::Command::PlaySource {
            source: descriptor,
            tracks: self.tracks.clone(),
            start,
            shuffle: self.args.shuffle.then_some(true),
        }))?;
        self.play_sent = true;
        Ok(())
    }

    fn on_first_track(&mut self) {
        if self.first_track_at.is_some() {
            return;
        }
        let now = Instant::now();
        self.first_track_at = Some(now);
        if let Some(seek) = self.args.seek
            && !self.seek_sent
        {
            self.seek_sent = true;
            let _ = self
                .engine
                .send(Command::Transport(transport::Command::SeekSeconds(seek)));
        }
    }

    fn send(&self, command: Command) -> Result<(), RunError> {
        if self.engine.send(command) {
            Ok(())
        } else {
            Err(RunError::engine("the engine command channel is closed"))
        }
    }

    fn take_failure(&mut self) -> String {
        self.tracker
            .failure
            .take()
            .unwrap_or_else(|| "the engine reported an error".to_owned())
    }

    async fn finish(mut self, outcome: Result<(), RunError>) -> Result<(), RunError> {
        if !self.tracker.shutdown_complete
            && let Ok(Ok(snapshot)) =
                tokio::time::timeout(SNAPSHOT_TIMEOUT, self.engine.snapshot()).await
        {
            self.tracker.snapshot = snapshot;
        }
        let clean = shutdown_and_wait(
            &self.engine,
            &mut self.stream,
            &mut self.tracker,
            self.args.events,
        )
        .await;
        crate::tracker::print_status(
            &self.tracker,
            self.app_dir.path(),
            self.app_dir.is_ephemeral(),
        );
        match outcome {
            Err(err) => Err(err),
            Ok(()) => {
                if let Some(failure) = self.tracker.failure.take() {
                    return Err(RunError::engine(failure));
                }
                if !clean {
                    return Err(RunError::engine(
                        "timed out waiting for the engine to shut down",
                    ));
                }
                Ok(())
            }
        }
    }
}

/// How many `CycleRepeat` commands go from the engine's current mode to the requested one.
fn repeat_cycles(current: RepeatMode, target: RepeatChoice) -> u8 {
    let index = |mode: RepeatMode| match mode {
        RepeatMode::Off => 0,
        RepeatMode::All => 1,
        RepeatMode::One => 2,
    };
    let target = match target {
        RepeatChoice::Off => 0,
        RepeatChoice::All => 1,
        RepeatChoice::One => 2,
    };
    ((target + 3 - index(current)) % 3) as u8
}

fn earlier(a: Option<Instant>, b: Option<Instant>) -> Option<Instant> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

fn expired(deadline: Option<Instant>) -> bool {
    deadline.is_some_and(|deadline| Instant::now() >= deadline)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeat_cycles_walk_the_engine_order() {
        assert_eq!(repeat_cycles(RepeatMode::Off, RepeatChoice::Off), 0);
        assert_eq!(repeat_cycles(RepeatMode::Off, RepeatChoice::All), 1);
        assert_eq!(repeat_cycles(RepeatMode::Off, RepeatChoice::One), 2);
        assert_eq!(repeat_cycles(RepeatMode::All, RepeatChoice::Off), 2);
        assert_eq!(repeat_cycles(RepeatMode::One, RepeatChoice::One), 0);
    }

    #[test]
    fn earlier_picks_the_first_deadline() {
        let a = Instant::now();
        let b = a + Duration::from_secs(1);
        assert_eq!(earlier(Some(a), Some(b)), Some(a));
        assert_eq!(earlier(None, Some(b)), Some(b));
        assert_eq!(earlier(None, None), None);
    }
}
