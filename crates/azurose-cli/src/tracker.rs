//! The CLI's fold of the engine snapshot and event stream.
//!
//! The engine's `Snapshot` is the authoritative state at attach time; every event after it is
//! applied here so the final status and the run loop can make decisions without another snapshot
//! round-trip. Only the fields the CLI reports are folded.

use std::path::Path;
use std::time::{Duration, Instant};

use azurose_engine::protocol::event::{
    EventKind, audio, engine as engine_event, library, settings, transport,
};
use azurose_engine::protocol::types::{
    DeviceOption, DirectStatus, NoticeKind, StreamInfo, TrackRef,
};
use azurose_engine::protocol::{Event, Snapshot, SourceKind};

use crate::output::Out;

/// How long a quiet, non-playing queue must stay quiet before the CLI calls it ended.
///
/// The engine has no explicit "queue ended" event: the last track's `Ended` stops playback with
/// `PlaybackState { playing: false }`, which is also what a pause looks like. [`Tracker`] waits
/// this long with no new `CurrentChanged` before setting [`Tracker::playback_ended`].
pub(crate) const END_SETTLE: Duration = Duration::from_millis(300);

/// What the run loop needs to know about the library scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ScanOutcome {
    pub(crate) cancelled: bool,
}

/// The state of the one explicit output switch the CLI performs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OutputSelection {
    Pending(String),
    Confirmed,
    Failed(String),
}

/// Folded engine state plus derived run flags.
pub(crate) struct Tracker {
    pub(crate) snapshot: Snapshot,
    pub(crate) last_direct: Option<DirectStatus>,
    pub(crate) last_stream: Option<StreamInfo>,
    pub(crate) last_devices: Vec<DeviceOption>,
    pub(crate) last_notice: Option<(NoticeKind, String)>,
    /// First engine error that must make the process exit non-zero.
    pub(crate) failure: Option<String>,
    /// Whether an `Error` notice is fatal yet. The scan is driven by `ScanFinished`; errors are
    /// armed once the CLI starts an explicit output switch or playback, so a transient
    /// library/cover error during the scan does not turn "nothing playable" into a hard failure.
    pub(crate) failures_armed: bool,
    pub(crate) scan: Option<ScanOutcome>,
    /// A manual scan reported progress, so a following `ScanFinished` is ours (the startup sync
    /// also emits `ScanFinished`, with no progress before it).
    pub(crate) scan_started: bool,
    pub(crate) output_selection: Option<OutputSelection>,
    pub(crate) shutdown_complete: bool,
    /// A `DevicesUpdated` event arrived (it may still carry an empty list).
    pub(crate) devices_seen: bool,
    /// CurrentChanges seen since the run started (tracks started, including the first).
    pub(crate) current_changes: u32,
    /// `DirectStatus` events seen; lets the run tell a stale status from the one its switch caused.
    pub(crate) direct_events: u32,
    /// When a quiet, non-playing queue was first observed (see [`END_SETTLE`]).
    pub(crate) end_pending_since: Option<Instant>,
    /// Set once a track started and the engine then stayed stopped with no next track.
    pub(crate) playback_ended: bool,
}

impl Tracker {
    pub(crate) fn new(snapshot: Snapshot) -> Self {
        Self {
            snapshot,
            last_direct: None,
            last_stream: None,
            last_devices: Vec::new(),
            last_notice: None,
            failure: None,
            failures_armed: false,
            scan: None,
            scan_started: false,
            output_selection: None,
            shutdown_complete: false,
            devices_seen: false,
            current_changes: 0,
            direct_events: 0,
            end_pending_since: None,
            playback_ended: false,
        }
    }

    pub(crate) fn apply(&mut self, event: &Event) {
        match &event.kind {
            EventKind::Transport(event) => self.transport(event),
            EventKind::Audio(event) => self.audio(event),
            EventKind::Library(library::Event::Changed {
                generation,
                album_count,
                track_count,
                library_folder_count,
                restored_from_backup,
            }) => {
                self.snapshot.library.generation = *generation;
                self.snapshot.library.album_count = *album_count;
                self.snapshot.library.track_count = *track_count;
                self.snapshot.library.library_folder_count = *library_folder_count;
                self.snapshot.library.restored_from_backup = *restored_from_backup;
            }
            EventKind::Library(library::Event::ScanProgress { .. }) => {
                self.scan_started = true;
            }
            EventKind::Library(library::Event::ScanFinished { cancelled }) => {
                if self.scan_started {
                    self.scan = Some(ScanOutcome {
                        cancelled: *cancelled,
                    });
                }
            }
            EventKind::Settings(settings::Event::Saved(saved)) => {
                self.snapshot.audio.output_id = Some(saved.audio_device.clone());
                self.refresh_output_label();
                if let Some(selection) = &self.output_selection {
                    match selection {
                        OutputSelection::Pending(requested) if *requested == saved.audio_device => {
                            self.output_selection = Some(OutputSelection::Confirmed);
                        }
                        OutputSelection::Pending(_) => {
                            // The engine always emits a notice first; this is a defensive
                            // fallback for a backend that reports a different device.
                            self.output_selection = Some(OutputSelection::Failed(
                                "the output switch did not select the requested device".to_owned(),
                            ));
                        }
                        OutputSelection::Confirmed | OutputSelection::Failed(_) => {}
                    }
                }
            }
            EventKind::Engine(engine_event::Event::Notice { kind, text, .. }) => {
                self.last_notice = Some((*kind, text.clone()));
                // While the CLI waits for one explicit switch, any warning or error from the
                // engine belongs to that switch (the engine reports switch failures as Warn).
                if let Some(OutputSelection::Pending(_)) = &self.output_selection
                    && matches!(kind, NoticeKind::Warn | NoticeKind::Error)
                {
                    self.output_selection = Some(OutputSelection::Failed(text.clone()));
                }
                if *kind == NoticeKind::Error && self.failures_armed && self.failure.is_none() {
                    self.failure = Some(text.clone());
                }
            }
            EventKind::Engine(engine_event::Event::ShutdownComplete) => {
                self.shutdown_complete = true;
            }
            _ => {}
        }
    }

    fn transport(&mut self, event: &transport::Event) {
        match event {
            transport::Event::QueueChanged {
                revision,
                play_next_len,
                play_next_pos,
                current,
                shuffle,
                repeat,
                can_next,
                can_previous,
                ..
            } => {
                self.snapshot.queue.revision = *revision;
                self.snapshot.queue.play_next_len = *play_next_len;
                self.snapshot.queue.play_next_pos = *play_next_pos;
                self.snapshot.queue.current = *current;
                self.snapshot.queue.shuffle = *shuffle;
                self.snapshot.queue.repeat = *repeat;
                self.snapshot.queue.can_next = *can_next;
                self.snapshot.queue.can_previous = *can_previous;
                if *can_next {
                    self.end_pending_since = None;
                }
            }
            transport::Event::CurrentChanged { track } => {
                self.snapshot.playback.current = track.clone();
                if track.is_some() {
                    self.current_changes = self.current_changes.saturating_add(1);
                    self.playback_ended = false;
                    self.end_pending_since = None;
                }
            }
            transport::Event::PlaybackState {
                playing,
                duration_s,
                buffering,
            } => {
                self.snapshot.playback.playing = *playing;
                self.snapshot.playback.duration_s = *duration_s;
                self.snapshot.playback.buffering = *buffering;
                if !*playing && self.current_changes > 0 && !self.snapshot.queue.can_next {
                    // Candidate end of the queue; `poll_end` confirms it after the settle time.
                    self.end_pending_since.get_or_insert_with(Instant::now);
                } else {
                    self.end_pending_since = None;
                }
            }
            transport::Event::Position { position_s, .. } => {
                self.snapshot.playback.position_s = *position_s;
            }
            transport::Event::BufferingChanged(buffering) => {
                self.snapshot.playback.buffering = *buffering;
            }
            transport::Event::AccentPaletteChanged { .. } => {}
        }
    }

    fn audio(&mut self, event: &audio::Event) {
        match event {
            audio::Event::VolumeChanged { volume, muted } => {
                self.snapshot.audio.volume = *volume;
                self.snapshot.audio.muted = *muted;
            }
            audio::Event::DevicesUpdated(devices) => {
                self.last_devices = devices.clone();
                self.devices_seen = true;
                self.refresh_output_label();
            }
            audio::Event::OutputDeviceLost { .. } => {}
            audio::Event::DirectStatus(status) => {
                self.direct_events = self.direct_events.saturating_add(1);
                self.snapshot.audio.is_direct = status.direct_active;
                self.snapshot.audio.bit_perfect_kind = status.bit_perfect_kind;
                self.snapshot.audio.bit_perfect_reasons = status.bit_perfect_reasons.clone();
                self.last_direct = Some(status.clone());
            }
            audio::Event::StreamInfoUpdated(info) => {
                self.last_stream = Some(info.clone());
            }
            audio::Event::ReplayGainStatus { .. } => {}
        }
    }

    /// Confirms a candidate end of the queue once [`END_SETTLE`] passed without a new track.
    pub(crate) fn poll_end(&mut self) {
        if self.playback_ended {
            return;
        }
        if self.snapshot.playback.playing {
            // A pause/repeat-restart cancelled the candidate; never keep a stale deadline.
            self.end_pending_since = None;
            return;
        }
        if self
            .end_pending_since
            .is_some_and(|since| since.elapsed() >= END_SETTLE)
        {
            self.playback_ended = true;
        }
    }

    /// When the run loop should wake to confirm the end of the queue.
    pub(crate) fn end_deadline(&self) -> Option<Instant> {
        self.end_pending_since.map(|since| since + END_SETTLE)
    }

    fn refresh_output_label(&mut self) {
        let id = self.snapshot.audio.output_id.as_deref();
        self.snapshot.audio.output_label = id.and_then(|id| {
            self.last_devices
                .iter()
                .find(|device| device.id == id)
                .map(|device| device.label.clone())
        });
    }

    /// The source is the one the run asked for (`Album` for a folder, `Unknown` otherwise).
    pub(crate) fn source_kind_label(&self) -> &'static str {
        match self.snapshot.queue.source.descriptor.kind {
            SourceKind::Album => "album",
            SourceKind::Playlist => "playlist",
            SourceKind::Artist => "artist",
            SourceKind::Liked => "liked",
            SourceKind::SmartPlaylist => "smart playlist",
            SourceKind::Search => "search",
            SourceKind::Library => "library",
            SourceKind::Radio => "radio",
            SourceKind::Ytm => "youtube music",
            SourceKind::Unknown => "unknown",
        }
    }
}

/// Prints the final snapshot summary the CLI promises on exit.
///
/// `state` is `ended` after the queue finished, `playing` while the snapshot still says so, and
/// `stopped` after an interrupt, `--duration` or a seek-less stop.
pub(crate) fn print_status(tracker: &Tracker, app_dir: &Path, ephemeral: bool, out: &mut Out) {
    let snapshot = &tracker.snapshot;
    out.line("status:");
    out.line(format_args!(
        "  app-dir: {} ({})",
        app_dir.display(),
        if ephemeral {
            "temporary, removed on exit"
        } else {
            "kept"
        }
    ));
    out.line(format_args!(
        "  state: {}",
        if tracker.playback_ended {
            "ended"
        } else if !tracker.shutdown_complete && snapshot.playback.playing {
            "playing"
        } else {
            "stopped"
        }
    ));
    let _ = match &snapshot.playback.current {
        Some(track) => out.line(format_args!("  track: {}", track_label(track))),
        None => out.line("  track: none"),
    };
    out.line(format_args!(
        "  position: {:.2} s / {:.2} s",
        snapshot.playback.position_s, snapshot.playback.duration_s
    ));
    let output_id = snapshot.audio.output_id.as_deref().unwrap_or("none");
    match snapshot.audio.output_label.as_deref() {
        Some(label) if label != output_id => {
            let _ = out.line(format_args!("  output: {label} ({output_id})"));
        }
        _ => {
            let _ = out.line(format_args!("  output: {output_id}"));
        }
    }
    out.line(format_args!(
        "  volume: {:.0}%",
        snapshot.audio.volume * 100.0
    ));
    out.line(format_args!(
        "  direct: {}",
        if snapshot.audio.is_direct {
            "yes"
        } else {
            "no"
        }
    ));
    let _ = match &tracker.last_direct {
        Some(status) if !status.bit_perfect_status.is_empty() => out.line(format_args!(
            "  bit-perfect: {} ({})",
            bit_perfect_label(status.bit_perfect_kind),
            status.bit_perfect_status
        )),
        _ => out.line(format_args!(
            "  bit-perfect: {}",
            bit_perfect_label(snapshot.audio.bit_perfect_kind)
        )),
    };
    let _ = match tracker.last_direct.as_ref().map(|s| &s.audio_path) {
        Some(path) => out.line(format_args!("  audio-path: {}", audio_path_label(path))),
        None => out.line("  audio-path: unknown"),
    };
    out.line(format_args!(
        "  source: {} · {}/{}",
        tracker.source_kind_label(),
        if snapshot.queue.source.len == 0 {
            0
        } else {
            snapshot.queue.source.cursor.saturating_add(1)
        },
        snapshot.queue.source.len
    ));
    if let Some(stream) = &tracker.last_stream {
        out.line(format_args!(
            "  stream: {} · {} Hz · {} kbps",
            stream.codec, stream.sample_rate, stream.bitrate_kbps
        ));
    }
    out.line(format_args!(
        "  library: {} album(s) · {} track(s)",
        snapshot.library.album_count, snapshot.library.track_count
    ));
    if let Some((kind, text)) = &tracker.last_notice {
        out.line(format_args!("  last-notice: {kind:?} · {text}"));
    }
}

pub(crate) fn print_devices(devices: &[DeviceOption], out: &mut Out) {
    if devices.is_empty() {
        out.line("no outputs reported (is libmpv installed?)");
        return;
    }
    let direct: Vec<_> = devices.iter().filter(|d| d.is_direct).collect();
    let shared: Vec<_> = devices.iter().filter(|d| !d.is_direct).collect();
    out.line("direct-capable outputs (bit-perfect):");
    if direct.is_empty() {
        out.line("  (none)");
    }
    for device in direct {
        out.line(format_args!("  {:<38} {}", device.id, device.label));
    }
    out.line("shared outputs:");
    if shared.is_empty() {
        out.line("  (none)");
    }
    for device in shared {
        out.line(format_args!("  {:<38} {}", device.id, device.label));
    }
}

fn track_label(track: &TrackRef) -> String {
    format!("{} — {} / {}", track.title, track.artist, track.album)
}

fn bit_perfect_label(kind: azurose_engine::protocol::types::BitPerfectKind) -> &'static str {
    use azurose_engine::protocol::types::BitPerfectKind;
    match kind {
        BitPerfectKind::Unknown => "unknown",
        BitPerfectKind::Perfect => "perfect",
        BitPerfectKind::Direct => "direct (lossy source)",
        BitPerfectKind::NotPerfect => "not perfect",
        BitPerfectKind::Inactive => "inactive",
    }
}

fn audio_path_label(path: &azurose_engine::protocol::types::AudioPath) -> String {
    let side = |format: &Option<azurose_engine::protocol::types::AudioFormat>| match format {
        Some(format) => format!(
            "{} {} Hz/{} ch",
            if format.format.is_empty() {
                "?"
            } else {
                &format.format
            },
            format.rate,
            format.channels
        ),
        None => "unknown".to_owned(),
    };
    format!("in {} -> out {}", side(&path.input), side(&path.output))
}
