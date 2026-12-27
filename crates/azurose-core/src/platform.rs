//! Platform services: the OS-integration boundary between the engine and its host platform.
//!
//! The engine owns *policy*: what to publish (from queue, playback and settings state) and what an
//! inbound OS request means (a media key becomes the same handling as a transport command). A
//! platform crate owns *mechanism*: MPRIS on Linux, SMTC on Windows, `MPNowPlayingInfoCenter` on
//! iOS, the tray, the colour-scheme portal, single-instance forwarding and the power tier.
//!
//! This module is always compiled and depends only on `std`, so core stays portable:
//!
//! * [`PlatformServices`] is the outbound half. The engine calls it; whoever starts the engine
//!   (the `azurose` CLI, the Flutter bridge in P4, tests) builds the implementation and passes it
//!   in through the engine options.
//! * [`PlatformEvent`] is the inbound half. [`PlatformServices::start`] receives a
//!   [`PlatformEventSender`], which is the platform side of the channel the engine drains in one
//!   `select!` arm. The engine wraps its own `tokio::sync::mpsc` sender in it, so this module
//!   needs no async runtime and no channel dependency.
//! * [`NullPlatform`] is the no-op implementation for tests and headless runs: it publishes
//!   nothing and never sends an event.
//!
//! **Discord Rich Presence is not part of this trait.** It is a network service, not an OS
//! integration: the code lives in `azurose-online` (`DiscordRpcService`), it works the same on
//! every platform, and the engine calls it directly next to the media-session publish. Only
//! platform-owned presence (SMTC, Now Playing) goes through [`PlatformServices`].
//!
//! All publishing methods take `&self`: an implementation does its I/O on its own worker (D-Bus
//! and tray calls are asynchronous) and may coalesce or drop state when no OS session exists.
//! Calls come from the coordinator task; `Send + Sync` keeps the coordinator future `Send`
//! because some helpers hold `&Coordinator` across an await.

use std::fmt;
use std::sync::Arc;

/// Playback state shown in the OS media session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaybackStatus {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// Repeat mode shown in the OS media session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoopStatus {
    #[default]
    None,
    /// Loop the current track.
    Track,
    /// Loop the queue / source context.
    Playlist,
}

/// Everything an OS media session needs about the current playback.
///
/// The engine fills this from queue and playback state; a platform maps it to its own protocol
/// (MPRIS on Linux, SMTC on Windows, Now Playing on iOS). Runtime keys are `Track.id` for local
/// files and `ytm:<video_id>` for streams.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaSession {
    pub status: PlaybackStatus,
    pub track_id: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    /// Artwork URL (a `file://` URL for local covers).
    pub art_url: Option<String>,
    /// Track length in microseconds; 0 when unknown.
    pub length_us: i64,
    /// Position at publish time, in microseconds.
    pub position_us: i64,
    /// 0.0–1.0 playback volume.
    pub volume: f64,
    pub can_go_next: bool,
    pub can_go_previous: bool,
    pub can_play: bool,
    pub can_pause: bool,
    pub can_seek: bool,
    pub loop_status: LoopStatus,
    pub shuffle: bool,
}

impl Default for MediaSession {
    fn default() -> Self {
        Self {
            status: PlaybackStatus::Stopped,
            track_id: None,
            title: None,
            artist: None,
            album: None,
            art_url: None,
            length_us: 0,
            position_us: 0,
            volume: 0.5,
            can_go_next: true,
            can_go_previous: true,
            can_play: true,
            can_pause: true,
            can_seek: true,
            loop_status: LoopStatus::None,
            shuffle: false,
        }
    }
}

/// Media-session commands sent back by the OS (media keys, MPRIS, SMTC, Now Playing).
#[derive(Debug, Clone, PartialEq)]
pub enum MediaCommand {
    Play,
    Pause,
    PlayPause,
    Stop,
    Next,
    Previous,
    /// Relative seek in microseconds.
    SeekBy(i64),
    /// Absolute seek in microseconds.
    SeekTo(i64),
    SetVolume(f64),
    SetLoopStatus(LoopStatus),
    SetShuffle(bool),
    /// The OS media session asked for the window.
    Raise,
    /// The OS media session asked the app to quit.
    Quit,
}

/// Tray menu actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    /// Left click: hide the window when it is shown, else bring it back.
    ToggleWindow,
    /// "Show Player".
    ShowWindow,
    /// "Mini player (Ctrl+M)".
    ToggleMiniPlayer,
    /// "Rescan library".
    RescanLibrary,
    /// "Minimize to tray on close" checkbox.
    ToggleMinimizeToTray,
    /// "Watch library folders for new files" checkbox.
    ToggleWatchFolders,
    /// "Accent colour from the cover" checkbox.
    ToggleAccentFromCover,
    /// "Exit".
    Quit,
}

/// The checkbox states shown in a tray menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TrayToggles {
    pub minimize_to_tray: bool,
    pub watch_folders: bool,
    pub accent_from_cover: bool,
}

/// A window request from the OS (tray click, media session, second launch).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAction {
    Raise,
    Toggle,
    /// Switch between the main window and the mini player.
    ToggleMiniPlayer,
    Quit,
}

/// System power profile: power-profiles-daemon's `ActiveProfile` or the CPU's own power state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PowerProfile {
    Performance,
    PowerSaver,
    /// PPD's "balanced" (or no PPD at all): the default tier.
    #[default]
    Unknown,
}

impl PowerProfile {
    /// Parse power-profiles-daemon's label; anything unrecognised is [`Self::Unknown`].
    pub fn from_system_label(raw: &str) -> Self {
        match raw.trim() {
            "performance" => Self::Performance,
            "power-saver" => Self::PowerSaver,
            _ => Self::Unknown,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Performance => "performance",
            Self::PowerSaver => "power-saver",
            Self::Unknown => "unknown",
        }
    }
}

/// What the system power profile allows the app: animations, playback polling, scan threads.
/// It always follows the system (there is no in-app override); the user can still turn
/// animations off themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderTier {
    pub enable_animations: bool,
    pub poll_interval_ms: u64,
    pub scan_threads: usize,
}

impl RenderTier {
    pub fn resolve(system: PowerProfile) -> Self {
        let host_cpus = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);

        match system {
            PowerProfile::Performance => Self {
                enable_animations: true,
                poll_interval_ms: 200,
                scan_threads: host_cpus.clamp(2, 8),
            },
            PowerProfile::Unknown => Self {
                enable_animations: true,
                poll_interval_ms: 250,
                scan_threads: (host_cpus / 2).clamp(2, 4),
            },
            PowerProfile::PowerSaver => Self {
                enable_animations: false,
                poll_interval_ms: 1000,
                scan_threads: 2,
            },
        }
    }
}

/// Inbound platform events, delivered to the engine through a [`PlatformEventSender`].
#[derive(Debug, Clone, PartialEq)]
pub enum PlatformEvent {
    /// Media key, MPRIS method or an OS media-session control.
    MediaCommand(MediaCommand),
    /// A tray menu entry or click.
    TrayAction(TrayAction),
    /// A second launch asked this instance to open paths / `file://` URIs.
    OpenUris(Vec<String>),
    /// A second launch, the tray or the media session asked for a window action.
    WindowAction(WindowAction),
    /// The system power profile changed (sent once at start with the current profile).
    PowerProfileChanged(PowerProfile),
    /// The desktop's light/dark preference, at start and on every change.
    SystemColorScheme { dark: bool },
    /// The tray became available or went away (also sent when settings toggle it).
    TrayAvailable(bool),
}

/// The platform side of the inbound event channel.
///
/// Cheap to clone. Sending after the engine exited is a no-op: the engine drops the receiver.
#[derive(Clone)]
pub struct PlatformEventSender {
    send: Arc<dyn Fn(PlatformEvent) + Send + Sync>,
}

impl PlatformEventSender {
    pub fn new(send: impl Fn(PlatformEvent) + Send + Sync + 'static) -> Self {
        Self {
            send: Arc::new(send),
        }
    }

    pub fn send(&self, event: PlatformEvent) {
        (self.send)(event);
    }
}

impl fmt::Debug for PlatformEventSender {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PlatformEventSender")
    }
}

/// What the engine hands the platform when it starts.
#[derive(Debug, Clone)]
pub struct PlatformStartup {
    /// Inbound events: one channel, drained in a single coordinator `select!` arm.
    pub events: PlatformEventSender,
    /// `AppSettings::enable_tray` at start; later changes use
    /// [`PlatformServices::set_tray_enabled`].
    pub enable_tray: bool,
}

/// Outbound platform integration: media session, tray and power/colour-scheme notifications.
///
/// The engine keeps all policy; an implementation only talks to the OS. `start` is called once,
/// from inside the engine's Tokio runtime, before the first publish. `is_primary` is checked by
/// the host before it starts the engine at all: a secondary launch was already forwarded to the
/// running instance and the host exits.
///
/// **Tray availability.** A platform without a tray never sends [`PlatformEvent::TrayAvailable`]:
/// absence means "no tray", not "not probed yet". A platform with a tray sends it at start, on
/// every enable/disable change and when the tray host goes away. UIs therefore show no tray
/// affordance until an event says a tray exists.
///
/// **Shutdown.** [`PlatformServices::shutdown`] is synchronous but blocks its calling thread until
/// the platform's own teardown finished (tray shutdown awaited, media session dropped), bounded to
/// about one second. The engine calls it from a blocking task, never on the coordinator thread; it
/// must return within that bound even if the platform's task is wedged or panicked. A platform may
/// keep process-level resources that only need to outlive the engine — the single-instance guard,
/// for example — until the implementation itself is dropped.
pub trait PlatformServices: Send + Sync {
    /// Start the OS integrations. Inbound events go through `startup.events`.
    fn start(&mut self, startup: PlatformStartup);

    /// False when another process already owned the app and this launch was forwarded to it.
    fn is_primary(&self) -> bool {
        true
    }

    /// Replace the whole media-session state (metadata, status, capabilities, volume, loop).
    fn publish_media_session(&self, session: MediaSession);

    /// Advance the reported playback position (microseconds); no property change is emitted.
    fn publish_position(&self, position_us: i64);

    /// Report an explicit seek/restart, which desktops show as a seek (microseconds).
    fn publish_seek(&self, position_us: i64);

    /// The tray tooltip title ("Azurose — artist - title").
    fn publish_tray_title(&self, title: String);

    /// The tray menu checkbox states.
    fn publish_tray_toggles(&self, toggles: TrayToggles);

    /// Enable or disable the tray at runtime (`AppSettings::enable_tray`).
    fn set_tray_enabled(&self, enabled: bool);

    /// Best-effort allocator trim hook called after heavy transient work (scan, stop, idle evict).
    fn reclaim_memory(&self) {}

    /// Stop every service; called once when the engine shuts down.
    ///
    /// Runs on a blocking task and returns only after this platform's teardown finished (tray
    /// shutdown awaited, media session dropped), or after the implementation's own bound (about
    /// one second) when its task is wedged or panicked. Must not be called from inside the
    /// platform's own task. Dropping the implementation afterwards is the final release point;
    /// for example `LinuxPlatform` releases single-instance ownership there.
    fn shutdown(&mut self);
}

/// A platform with no OS integration: publishes nothing and never sends an event.
///
/// Used by tests and by headless hosts that only need the engine.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullPlatform;

impl PlatformServices for NullPlatform {
    fn start(&mut self, _startup: PlatformStartup) {}

    fn publish_media_session(&self, _session: MediaSession) {}

    fn publish_position(&self, _position_us: i64) {}

    fn publish_seek(&self, _position_us: i64) {}

    fn publish_tray_title(&self, _title: String) {}

    fn publish_tray_toggles(&self, _toggles: TrayToggles) {}

    fn set_tray_enabled(&self, _enabled: bool) {}

    fn shutdown(&mut self) {}
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[test]
    fn render_tier_follows_the_power_profile() {
        let ps = RenderTier::resolve(PowerProfile::PowerSaver);
        assert_eq!(
            (ps.enable_animations, ps.poll_interval_ms, ps.scan_threads),
            (false, 1000, 2)
        );
        let perf = RenderTier::resolve(PowerProfile::Performance);
        assert_eq!((perf.enable_animations, perf.poll_interval_ms), (true, 200));
        let fallback = RenderTier::resolve(PowerProfile::Unknown);
        assert_eq!(
            (fallback.enable_animations, fallback.poll_interval_ms),
            (true, 250)
        );
    }

    #[test]
    fn ppd_labels_parse_and_balanced_is_the_unknown_default() {
        assert_eq!(
            PowerProfile::from_system_label("balanced"),
            PowerProfile::Unknown
        );
        assert_eq!(
            PowerProfile::from_system_label("bogus"),
            PowerProfile::Unknown
        );
        assert_eq!(PowerProfile::default(), PowerProfile::Unknown);
        assert_eq!(
            PowerProfile::from_system_label("performance"),
            PowerProfile::Performance
        );
        assert_eq!(
            PowerProfile::from_system_label(" power-saver\n"),
            PowerProfile::PowerSaver
        );
        assert_eq!(PowerProfile::Performance.label(), "performance");
    }

    #[test]
    fn the_event_sender_carries_events_to_its_owner() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&seen);
        let sender = PlatformEventSender::new(move |event| sink.lock().unwrap().push(event));
        let clone = sender.clone();
        sender.send(PlatformEvent::MediaCommand(MediaCommand::Next));
        clone.send(PlatformEvent::WindowAction(WindowAction::Raise));
        assert_eq!(
            *seen.lock().unwrap(),
            vec![
                PlatformEvent::MediaCommand(MediaCommand::Next),
                PlatformEvent::WindowAction(WindowAction::Raise),
            ]
        );
    }

    #[test]
    fn null_platform_accepts_every_call() {
        let mut platform = NullPlatform;
        let (events, _rx) = std::sync::mpsc::channel();
        platform.start(PlatformStartup {
            events: PlatformEventSender::new(move |event| {
                let _ = events.send(event);
            }),
            enable_tray: false,
        });
        assert!(platform.is_primary());
        platform.publish_media_session(MediaSession::default());
        platform.publish_position(1_000);
        platform.publish_seek(2_000);
        platform.publish_tray_title("Azurose".to_owned());
        platform.publish_tray_toggles(TrayToggles::default());
        platform.set_tray_enabled(true);
        platform.shutdown();
    }
}
