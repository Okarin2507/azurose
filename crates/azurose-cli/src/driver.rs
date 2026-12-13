//! The `play` run loop: scan, output selection, playback, shutdown.
//!
//! Split from `run.rs` to keep both files under the 600-line rule; `run.rs` owns the shared step
//! and shutdown helpers, this module owns the state machine that uses them.

use std::sync::Arc;
use std::time::{Duration, Instant};

use azurose_core::PlayableTrack;
use azurose_engine::Engine;
use azurose_engine::attach::Attached;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::{audio, library, transport};
use azurose_engine::protocol::types::RepeatMode;

use crate::app_dir::AppDir;
use crate::args::{PlayArgs, RepeatChoice};
use crate::backend::DurationTable;
use crate::error::CliError;
use crate::input::{load_tracks, source_descriptor};
use crate::output::Out;
use crate::run::{OUTPUT_TIMEOUT, Step, handle_event, next_step, shutdown_and_wait};
use crate::signal::Interrupt;
use crate::tracker::{OutputSelection, Tracker, print_status};

/// How long the Direct status may take to confirm an already-accepted Direct switch.
const DIRECT_TIMEOUT: Duration = Duration::from_secs(10);
const SNAPSHOT_TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) struct Driver {
    engine: Arc<Engine>,
    stream: Attached,
    tracker: Tracker,
    args: PlayArgs,
    app_dir: AppDir,
    durations: Option<DurationTable>,
    out: Out,
    interrupt: Interrupt,
    play_sent: bool,
    changes_before_play: u32,
    first_track_at: Option<Instant>,
    /// Set when the first track starts: `--duration` counts from playback start.
    duration_deadline: Option<Instant>,
    seek_sent: bool,
    next_sent: bool,
    /// An interrupt arrived while the run still had to finish an output switch.
    interrupted: bool,
    tracks: Vec<PlayableTrack>,
}

impl Driver {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        engine: Arc<Engine>,
        stream: Attached,
        tracker: Tracker,
        args: PlayArgs,
        app_dir: AppDir,
        durations: Option<DurationTable>,
        out: Out,
        interrupt: Interrupt,
    ) -> Self {
        Self {
            engine,
            stream,
            tracker,
            args,
            app_dir,
            durations,
            out,
            interrupt,
            play_sent: false,
            changes_before_play: 0,
            first_track_at: None,
            duration_deadline: None,
            seek_sent: false,
            next_sent: false,
            interrupted: false,
            tracks: Vec::new(),
        }
    }

    pub(crate) async fn run(mut self) -> Result<(), CliError> {
        // 1. Wait for the scan, bounded by --scan-timeout (never by --duration: that starts with
        //    playback). A closed stdout or an interrupt ends the run cleanly.
        let scan_deadline =
            deadline_after(Instant::now(), self.args.scan_timeout, "--scan-timeout")?;
        self.send(Command::Library(library::Command::ImportPaths(
            self.args.paths.clone(),
        )))?;
        let mut stop = false;
        while self.tracker.scan.is_none() {
            match next_step(&mut self.stream, Some(scan_deadline), &self.interrupt).await {
                Step::Event(event) => {
                    handle_event(&mut self.tracker, *event, &mut self.out, self.args.events);
                    if self.out.is_broken() {
                        stop = true;
                        break;
                    }
                }
                Step::Tick => {
                    let message = format!(
                        "timed out waiting for the library scan (--scan-timeout {} s)",
                        self.args.scan_timeout
                    );
                    return self.finish(Err(CliError::engine(message))).await;
                }
                Step::Interrupt => {
                    stop = true;
                    break;
                }
                Step::Closed => {
                    return self
                        .finish(Err(CliError::engine(
                            "the engine stopped during the library scan",
                        )))
                        .await;
                }
                Step::Lost => {
                    return self
                        .finish(Err(CliError::engine(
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
                .finish(Err(CliError::engine("the library scan was cancelled")))
                .await;
        }

        // 2. Read the scanned tracks and prepare the source.
        self.tracks = match load_tracks(&self.args.paths) {
            Ok(tracks) => tracks,
            Err(err) => return self.finish(Err(err)).await,
        };
        if self.tracks.is_empty() {
            return self
                .finish(Err(CliError::nothing_playable(
                    "nothing playable in the given paths",
                )))
                .await;
        }
        if let Some(start) = self.args.start
            && start as usize > self.tracks.len()
        {
            let err = CliError::usage(format!(
                "--start {start} exceeds the {} track(s) found",
                self.tracks.len()
            ));
            return self.finish(Err(err)).await;
        }

        // 3. Optionally switch the output before playing so a Direct failure is reported.
        if let Err(err) = self.select_output().await {
            return self.finish(Err(err)).await;
        }
        if self.out.is_broken() || self.interrupted {
            return self.finish(Ok(())).await;
        }

        // 4. Play.
        let outcome = self.playback_loop().await;
        self.finish(outcome).await
    }

    /// Sends `SelectOutput` when `--direct`/`--device` asked for one and waits for the engine to
    /// confirm it. A Direct request must additionally report `direct_active: true`; otherwise the
    /// run exits 1 instead of pretending the DAC is open.
    async fn select_output(&mut self) -> Result<(), CliError> {
        let Some(requested) = self
            .args
            .direct
            .clone()
            .or_else(|| self.args.device.clone())
        else {
            return Ok(());
        };
        self.tracker.failures_armed = true;
        self.tracker.output_selection = Some(OutputSelection::Pending(requested.clone()));
        if !self
            .engine
            .send(Command::Audio(audio::Command::SelectOutput(requested)))
        {
            return Err(CliError::engine(
                "the engine stopped before selecting the output",
            ));
        }
        let deadline = Instant::now() + OUTPUT_TIMEOUT;
        loop {
            match next_step(&mut self.stream, Some(deadline), &self.interrupt).await {
                Step::Event(event) => {
                    handle_event(&mut self.tracker, *event, &mut self.out, self.args.events);
                    if self.out.is_broken() {
                        return Ok(());
                    }
                    match &self.tracker.output_selection {
                        Some(OutputSelection::Confirmed) => break,
                        Some(OutputSelection::Failed(message)) => {
                            return Err(CliError::engine(message.clone()));
                        }
                        Some(OutputSelection::Pending(_)) | None => {}
                    }
                    if let Some(failure) = self.tracker.failure.take() {
                        return Err(CliError::engine(failure));
                    }
                }
                Step::Tick => {
                    return Err(CliError::engine("timed out selecting the output"));
                }
                Step::Interrupt => {
                    self.interrupted = true;
                    return Ok(());
                }
                Step::Closed => {
                    return Err(CliError::engine(
                        "the engine stopped while selecting the output",
                    ));
                }
                Step::Lost => {
                    return Err(CliError::engine(
                        "the engine event stream lagged while selecting the output",
                    ));
                }
            }
        }

        if self.args.direct.is_some() {
            self.wait_direct_active().await?;
        }
        Ok(())
    }

    /// Waits for the `DirectStatus` produced by the switch just confirmed.
    async fn wait_direct_active(&mut self) -> Result<(), CliError> {
        let seen_before = self.tracker.direct_events;
        let deadline = Instant::now() + DIRECT_TIMEOUT;
        loop {
            if self.tracker.direct_events > seen_before {
                return if self.tracker.snapshot.audio.is_direct {
                    Ok(())
                } else {
                    Err(CliError::engine(
                        "the Direct output did not become active (is the card busy?)",
                    ))
                };
            }
            match next_step(&mut self.stream, Some(deadline), &self.interrupt).await {
                Step::Event(event) => {
                    handle_event(&mut self.tracker, *event, &mut self.out, self.args.events);
                    if self.out.is_broken() {
                        return Ok(());
                    }
                    if let Some(failure) = self.tracker.failure.take() {
                        return Err(CliError::engine(failure));
                    }
                }
                Step::Tick => {
                    return Err(CliError::engine(
                        "timed out waiting for the Direct output to become active",
                    ));
                }
                Step::Interrupt => {
                    self.interrupted = true;
                    return Ok(());
                }
                Step::Closed => {
                    return Err(CliError::engine(
                        "the engine stopped while waiting for the Direct output",
                    ));
                }
                Step::Lost => {
                    return Err(CliError::engine(
                        "the engine event stream lagged while waiting for the Direct output",
                    ));
                }
            }
        }
    }

    async fn playback_loop(&mut self) -> Result<(), CliError> {
        self.begin_play()?;
        loop {
            let next_at = match (self.first_track_at, self.args.next_after, self.next_sent) {
                (Some(start), Some(after), false) => {
                    Some(deadline_after(start, after, "--next-after")?)
                }
                _ => None,
            };
            let deadline =
                earliest(&[self.duration_deadline, self.tracker.end_deadline(), next_at]);
            match next_step(&mut self.stream, deadline, &self.interrupt).await {
                Step::Event(event) => {
                    handle_event(&mut self.tracker, *event, &mut self.out, self.args.events);
                    if self.out.is_broken() {
                        return Ok(());
                    }
                    if self.first_track_at.is_none()
                        && self.tracker.current_changes > self.changes_before_play
                    {
                        self.on_first_track()?;
                    }
                    if let Some(failure) = self.tracker.failure.take() {
                        return Err(CliError::engine(failure));
                    }
                    self.tracker.poll_end();
                    if self.tracker.playback_ended {
                        return Ok(());
                    }
                }
                Step::Tick => {
                    self.tracker.poll_end();
                    if self.tracker.playback_ended {
                        return Ok(());
                    }
                    if expired(self.duration_deadline) {
                        return Ok(());
                    }
                    if let (Some(start), Some(after)) = (self.first_track_at, self.args.next_after)
                        && !self.next_sent
                        && Instant::now() >= deadline_after(start, after, "--next-after")?
                    {
                        self.next_sent = true;
                        self.send(Command::Transport(transport::Command::Next))?;
                    }
                }
                Step::Interrupt => return Ok(()),
                Step::Closed => {
                    if self.tracker.shutdown_complete {
                        return Ok(());
                    }
                    return Err(CliError::engine("the engine stopped unexpectedly"));
                }
                Step::Lost => {
                    return Err(CliError::engine("the engine event stream lagged"));
                }
            }
        }
    }

    fn begin_play(&mut self) -> Result<(), CliError> {
        if self.play_sent {
            return Ok(());
        }
        self.tracker.failures_armed = true;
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

    fn on_first_track(&mut self) -> Result<(), CliError> {
        if self.first_track_at.is_some() {
            return Ok(());
        }
        let now = Instant::now();
        self.first_track_at = Some(now);
        if let Some(duration) = self.args.duration {
            self.duration_deadline = Some(deadline_after(now, duration, "--duration")?);
        }
        if let Some(seek) = self.args.seek
            && !self.seek_sent
        {
            self.seek_sent = true;
            let _ = self
                .engine
                .send(Command::Transport(transport::Command::SeekSeconds(seek)));
        }
        Ok(())
    }

    fn send(&self, command: Command) -> Result<(), CliError> {
        if self.engine.send(command) {
            Ok(())
        } else {
            Err(CliError::engine("the engine command channel is closed"))
        }
    }

    async fn finish(mut self, outcome: Result<(), CliError>) -> Result<(), CliError> {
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
            &mut self.out,
            self.args.events,
            &self.interrupt,
        )
        .await;
        print_status(
            &self.tracker,
            self.app_dir.path(),
            self.app_dir.is_ephemeral(),
            &mut self.out,
        );
        match outcome {
            Err(err) => Err(err),
            Ok(()) => {
                if let Some(failure) = self.tracker.failure.take() {
                    return Err(CliError::engine(failure));
                }
                if !clean {
                    return Err(CliError::engine(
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

/// `base + secs`, rejecting values that would overflow [`Duration`] or [`Instant`] (exit 2).
fn deadline_after(base: Instant, secs: f64, flag: &str) -> Result<Instant, CliError> {
    let duration = Duration::try_from_secs_f64(secs)
        .map_err(|_| CliError::usage(format!("{flag} is too large, got `{secs}`")))?;
    base.checked_add(duration)
        .ok_or_else(|| CliError::usage(format!("{flag} is too large, got `{secs}`")))
}

fn earliest(deadlines: &[Option<Instant>]) -> Option<Instant> {
    deadlines.iter().flatten().copied().min()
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
    fn earliest_picks_the_first_deadline() {
        let a = Instant::now();
        let b = a + Duration::from_secs(1);
        assert_eq!(earliest(&[Some(a), Some(b)]), Some(a));
        assert_eq!(earliest(&[None, Some(b)]), Some(b));
        assert_eq!(earliest(&[None, None]), None);
    }

    #[test]
    fn huge_seconds_are_a_usage_error_not_a_panic() {
        let now = Instant::now();
        assert!(deadline_after(now, 1e300, "--duration").is_err());
        assert!(deadline_after(now, f64::INFINITY, "--duration").is_err());
        assert!(deadline_after(now, 1.5, "--duration").is_ok());
    }
}
