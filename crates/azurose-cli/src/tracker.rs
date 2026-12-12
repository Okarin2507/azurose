//! The CLI's fold of the engine snapshot and event stream.
//!
//! The engine's `Snapshot` is the authoritative state at attach time; every event after it is
//! applied here so the final status and the run loop can make decisions without another snapshot
//! round-trip. Only the fields the CLI reports are folded.

use std::path::Path;

use azurose_engine::protocol::event::{
    EventKind, audio, engine as engine_event, library, settings, transport,
};
use azurose_engine::protocol::types::{
    DeviceOption, DirectStatus, NoticeKind, StreamInfo, TrackRef,
};
use azurose_engine::protocol::{Event, Snapshot, SourceKind};

/// What the run loop needs to know about the library scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanOutcome {
    pub cancelled: bool,
}

/// The state of the one explicit output switch the CLI performs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputSelection {
    Pending(String),
    Confirmed,
    Failed(String),
}

/// Folded engine state plus derived run flags.
pub struct Tracker {
    pub snapshot: Snapshot,
    pub last_direct: Option<DirectStatus>,
    pub last_stream: Option<StreamInfo>,
    pub last_devices: Vec<DeviceOption>,
    pub last_notice: Option<(NoticeKind, String)>,
    /// First engine error that must make the process exit non-zero.
    pub failure: Option<String>,
    pub scan: Option<ScanOutcome>,
    /// A manual scan reported progress, so a following `ScanFinished` is ours (the startup sync
    /// also emits `ScanFinished`, with no progress before it).
    pub scan_started: bool,
    pub output_selection: Option<OutputSelection>,
    pub shutdown_complete: bool,
    /// A `DevicesUpdated` event arrived (it may still carry an empty list).
    pub devices_seen: bool,
    /// CurrentChanges seen since the run started (tracks started, including the first).
    pub current_changes: u32,
    /// Set once a track started and the engine then stopped with no next track.
    pub playback_ended: bool,
}

impl Tracker {
    pub fn new(snapshot: Snapshot) -> Self {
        Self {
            snapshot,
            last_direct: None,
            last_stream: None,
            last_devices: Vec::new(),
            last_notice: None,
            failure: None,
            scan: None,
            scan_started: false,
            output_selection: None,
            shutdown_complete: false,
            devices_seen: false,
            current_changes: 0,
            playback_ended: false,
        }
    }

    pub fn apply(&mut self, event: &Event) {
        match &event.kind {
            EventKind::Transport(event) => self.transport(event),
            EventKind::Audio(event) => self.audio(event),
            EventKind::Library(library::Event::Changed {
                generation,
                album_count,
                track_count,
                restored_from_backup,
            }) => {
                self.snapshot.library.generation = *generation;
                self.snapshot.library.album_count = *album_count;
                self.snapshot.library.track_count = *track_count;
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
                if let Some(OutputSelection::Pending(requested)) = &self.output_selection
                    && *requested == saved.audio_device
                {
                    self.output_selection = Some(OutputSelection::Confirmed);
                }
            }
            EventKind::Engine(engine_event::Event::Notice { kind, text }) => {
                self.last_notice = Some((*kind, text.clone()));
                if let Some(selection) = &mut self.output_selection
                    && matches!(selection, OutputSelection::Pending(_))
                    && is_output_notice(text)
                {
                    *selection = OutputSelection::Failed(text.clone());
                }
                if *kind == NoticeKind::Error
                    || (*kind == NoticeKind::Warn && is_output_notice(text))
                {
                    self.set_failure(text);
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
            }
            transport::Event::CurrentChanged { track } => {
                self.snapshot.playback.current = track.clone();
                if track.is_some() {
                    self.current_changes = self.current_changes.saturating_add(1);
                    self.playback_ended = false;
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
                    self.playback_ended = true;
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
            audio::Event::DirectStatus(status) => {
                self.snapshot.audio.is_direct = status.direct_active;
                self.snapshot.audio.bit_perfect_kind = status.bit_perfect_kind;
                self.last_direct = Some(status.clone());
            }
            audio::Event::StreamInfoUpdated(info) => {
                self.last_stream = Some(info.clone());
            }
            audio::Event::ReplayGainStatus { .. } => {}
        }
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

    fn set_failure(&mut self, text: &str) {
        if self.failure.is_none() {
            self.failure = Some(text.to_owned());
        }
    }

    /// The source is the one the run asked for (`Album` for a folder, `Unknown` otherwise).
    pub fn source_kind_label(&self) -> &'static str {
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

fn is_output_notice(text: &str) -> bool {
    let text = text.to_lowercase();
    text.contains("output") || text.contains("direct") || text.contains("audio engine")
}

/// Prints the final snapshot summary the CLI promises on exit.
pub fn print_status(tracker: &Tracker, app_dir: &Path, ephemeral: bool) {
    let snapshot = &tracker.snapshot;
    println!("status:");
    println!(
        "  app-dir: {} ({})",
        app_dir.display(),
        if ephemeral {
            "temporary, removed on exit"
        } else {
            "kept"
        }
    );
    println!(
        "  state: {}",
        if tracker.playback_ended {
            "ended"
        } else if !tracker.shutdown_complete && snapshot.playback.playing {
            "playing"
        } else {
            "stopped"
        }
    );
    match &snapshot.playback.current {
        Some(track) => println!("  track: {}", track_label(track)),
        None => println!("  track: none"),
    }
    println!(
        "  position: {:.2} s / {:.2} s",
        snapshot.playback.position_s, snapshot.playback.duration_s
    );
    let output_id = snapshot.audio.output_id.as_deref().unwrap_or("none");
    match snapshot.audio.output_label.as_deref() {
        Some(label) if label != output_id => {
            println!("  output: {label} ({output_id})");
        }
        _ => println!("  output: {output_id}"),
    }
    println!("  volume: {:.0}%", snapshot.audio.volume * 100.0);
    println!(
        "  direct: {}",
        if snapshot.audio.is_direct {
            "yes"
        } else {
            "no"
        }
    );
    match &tracker.last_direct {
        Some(status) if !status.bit_perfect_status.is_empty() => println!(
            "  bit-perfect: {} ({})",
            bit_perfect_label(status.bit_perfect_kind),
            status.bit_perfect_status
        ),
        _ => println!(
            "  bit-perfect: {}",
            bit_perfect_label(snapshot.audio.bit_perfect_kind)
        ),
    }
    match tracker.last_direct.as_ref().map(|s| &s.audio_path) {
        Some(path) => println!("  audio-path: {}", audio_path_label(path)),
        None => println!("  audio-path: unknown"),
    }
    println!(
        "  source: {} · {}/{}",
        tracker.source_kind_label(),
        if snapshot.queue.source.len == 0 {
            0
        } else {
            snapshot.queue.source.cursor.saturating_add(1)
        },
        snapshot.queue.source.len
    );
    if let Some(stream) = &tracker.last_stream {
        println!(
            "  stream: {} · {} Hz · {} kbps",
            stream.codec, stream.sample_rate, stream.bitrate_kbps
        );
    }
    println!(
        "  library: {} album(s) · {} track(s)",
        snapshot.library.album_count, snapshot.library.track_count
    );
    if let Some((kind, text)) = &tracker.last_notice {
        println!("  last-notice: {kind:?} · {text}");
    }
}

pub fn print_devices(devices: &[DeviceOption]) {
    if devices.is_empty() {
        println!("no outputs reported (is libmpv installed?)");
        return;
    }
    let direct: Vec<_> = devices.iter().filter(|d| d.is_direct).collect();
    let shared: Vec<_> = devices.iter().filter(|d| !d.is_direct).collect();
    println!("direct-capable outputs (bit-perfect):");
    if direct.is_empty() {
        println!("  (none)");
    }
    for device in direct {
        println!("  {:<38} {}", device.id, device.label);
    }
    println!("shared outputs:");
    if shared.is_empty() {
        println!("  (none)");
    }
    for device in shared {
        println!("  {:<38} {}", device.id, device.label);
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
