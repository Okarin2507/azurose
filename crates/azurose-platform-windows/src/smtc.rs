//! Windows System Media Transport Controls (SMTC) via WinRT `ISystemMediaTransportControlsInterop`.
//!
//! Runs on a dedicated MTA worker thread so WinRT calls never block the coordinator actor, and
//! degrades gracefully to a no-op on headless sessions or when no top-level HWND is registered.

use std::ffi::c_void;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use azurose_core::paths::decode_file_uri;
use azurose_core::platform::{
    LoopStatus, MediaCommand, MediaSession, PlaybackStatus, PlatformEvent, PlatformEventSender,
};
use tracing::warn;
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Media::{
    AutoRepeatModeChangeRequestedEventArgs, MediaPlaybackAutoRepeatMode, MediaPlaybackStatus,
    MediaPlaybackType, PlaybackPositionChangeRequestedEventArgs,
    ShuffleEnabledChangeRequestedEventArgs, SystemMediaTransportControls,
    SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
    SystemMediaTransportControlsTimelineProperties,
};
use windows::Storage::StorageFile;
use windows::Storage::Streams::RandomAccessStreamReference;
use windows::Win32::Foundation::{HWND, RPC_E_CHANGED_MODE, S_FALSE, S_OK};
use windows::Win32::System::WinRT::{
    ISystemMediaTransportControlsInterop, RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize,
};
use windows::core::{HSTRING, factory};

use crate::hwnd::main_hwnd;
use crate::protocol::{timespan_100ns_to_us, us_to_timespan_100ns};

pub(crate) enum SmtcMsg {
    Session(MediaSession),
    Position(i64),
    Shutdown,
}

pub(crate) struct SmtcService {
    tx: mpsc::Sender<SmtcMsg>,
    thread: Option<JoinHandle<()>>,
}

impl SmtcService {
    pub(crate) fn start(events: PlatformEventSender) -> Self {
        let (tx, rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("azurose-win-smtc".to_owned())
            .spawn(move || run_smtc_thread(rx, events))
            .ok();
        Self { tx, thread }
    }

    pub(crate) fn publish_session(&self, session: MediaSession) {
        let _ = self.tx.send(SmtcMsg::Session(session));
    }

    pub(crate) fn publish_position(&self, position_us: i64) {
        let _ = self.tx.send(SmtcMsg::Position(position_us));
    }

    pub(crate) fn shutdown(&mut self) {
        let _ = self.tx.send(SmtcMsg::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for SmtcService {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct WinRtGuard {
    should_uninit: bool,
}

impl WinRtGuard {
    fn init() -> Result<Self, windows::core::Error> {
        let hr = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        if hr == S_OK || hr == S_FALSE {
            Ok(Self {
                should_uninit: true,
            })
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self {
                should_uninit: false,
            })
        } else {
            Err(windows::core::Error::from(hr))
        }
    }
}

impl Drop for WinRtGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe { RoUninitialize() };
        }
    }
}

struct SmtcHandle {
    controls: SystemMediaTransportControls,
    last_art_url: Option<String>,
    last_length_us: i64,
}

impl SmtcHandle {
    fn attach(hwnd_raw: isize, events: &PlatformEventSender) -> Option<Self> {
        let interop: ISystemMediaTransportControlsInterop =
            factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>().ok()?;
        let hwnd = HWND(hwnd_raw as *mut c_void);
        let controls: SystemMediaTransportControls = unsafe { interop.GetForWindow(hwnd) }.ok()?;

        let _ = controls.SetIsEnabled(true);
        let _ = controls.SetIsPlayEnabled(true);
        let _ = controls.SetIsPauseEnabled(true);
        let _ = controls.SetIsStopEnabled(true);
        let _ = controls.SetIsNextEnabled(true);
        let _ = controls.SetIsPreviousEnabled(true);

        // ButtonPressed -> MediaCommand
        let btn_events = events.clone();
        let _ = controls.ButtonPressed(&TypedEventHandler::<
            SystemMediaTransportControls,
            SystemMediaTransportControlsButtonPressedEventArgs,
        >::new(move |_sender, args| {
            if let Some(args) = args
                && let Ok(btn) = args.Button()
            {
                let cmd = match btn {
                    SystemMediaTransportControlsButton::Play => Some(MediaCommand::Play),
                    SystemMediaTransportControlsButton::Pause => Some(MediaCommand::Pause),
                    SystemMediaTransportControlsButton::Stop => Some(MediaCommand::Stop),
                    SystemMediaTransportControlsButton::Next => Some(MediaCommand::Next),
                    SystemMediaTransportControlsButton::Previous => Some(MediaCommand::Previous),
                    _ => None,
                };
                if let Some(cmd) = cmd {
                    btn_events.send(PlatformEvent::MediaCommand(cmd));
                }
            }
            Ok(())
        }));

        // Seek request -> MediaCommand::SeekTo
        let seek_events = events.clone();
        let _ = controls.PlaybackPositionChangeRequested(&TypedEventHandler::<
            SystemMediaTransportControls,
            PlaybackPositionChangeRequestedEventArgs,
        >::new(move |_sender, args| {
            if let Some(args) = args
                && let Ok(ts) = args.RequestedPlaybackPosition()
            {
                let us = timespan_100ns_to_us(ts.Duration);
                seek_events.send(PlatformEvent::MediaCommand(MediaCommand::SeekTo(us)));
            }
            Ok(())
        }));

        // Shuffle toggle -> MediaCommand::SetShuffle
        let shuffle_events = events.clone();
        let _ = controls.ShuffleEnabledChangeRequested(&TypedEventHandler::<
            SystemMediaTransportControls,
            ShuffleEnabledChangeRequestedEventArgs,
        >::new(move |_sender, args| {
            if let Some(args) = args
                && let Ok(enabled) = args.RequestedShuffleEnabled()
            {
                shuffle_events.send(PlatformEvent::MediaCommand(MediaCommand::SetShuffle(
                    enabled,
                )));
            }
            Ok(())
        }));

        // Repeat toggle -> MediaCommand::SetLoopStatus
        let repeat_events = events.clone();
        let _ = controls.AutoRepeatModeChangeRequested(&TypedEventHandler::<
            SystemMediaTransportControls,
            AutoRepeatModeChangeRequestedEventArgs,
        >::new(move |_sender, args| {
            if let Some(args) = args
                && let Ok(mode) = args.RequestedAutoRepeatMode()
            {
                let status = match mode {
                    MediaPlaybackAutoRepeatMode::Track => LoopStatus::Track,
                    MediaPlaybackAutoRepeatMode::List => LoopStatus::Playlist,
                    _ => LoopStatus::None,
                };
                repeat_events.send(PlatformEvent::MediaCommand(MediaCommand::SetLoopStatus(
                    status,
                )));
            }
            Ok(())
        }));

        Some(Self {
            controls,
            last_art_url: None,
            last_length_us: 0,
        })
    }

    fn apply_session(&mut self, session: &MediaSession) {
        let status = match session.status {
            PlaybackStatus::Playing => MediaPlaybackStatus::Playing,
            PlaybackStatus::Paused => MediaPlaybackStatus::Paused,
            PlaybackStatus::Stopped => MediaPlaybackStatus::Stopped,
        };
        let _ = self.controls.SetPlaybackStatus(status);
        let _ = self.controls.SetIsPlayEnabled(session.can_play);
        let _ = self.controls.SetIsPauseEnabled(session.can_pause);
        let _ = self.controls.SetIsNextEnabled(session.can_go_next);
        let _ = self.controls.SetIsPreviousEnabled(session.can_go_previous);
        let _ = self.controls.SetShuffleEnabled(session.shuffle);
        let repeat = match session.loop_status {
            LoopStatus::None => MediaPlaybackAutoRepeatMode::None,
            LoopStatus::Track => MediaPlaybackAutoRepeatMode::Track,
            LoopStatus::Playlist => MediaPlaybackAutoRepeatMode::List,
        };
        let _ = self.controls.SetAutoRepeatMode(repeat);

        if let Ok(updater) = self.controls.DisplayUpdater() {
            let _ = updater.SetType(MediaPlaybackType::Music);
            if let Ok(props) = updater.MusicProperties() {
                let title = HSTRING::from(session.title.as_deref().unwrap_or(""));
                let artist = HSTRING::from(session.artist.as_deref().unwrap_or(""));
                let album = HSTRING::from(session.album.as_deref().unwrap_or(""));
                let _ = props.SetTitle(&title);
                let _ = props.SetArtist(&artist);
                let _ = props.SetAlbumTitle(&album);
            }
            if session.art_url != self.last_art_url {
                self.last_art_url = session.art_url.clone();
                if let Some(thumb) = session.art_url.as_deref().and_then(load_thumbnail) {
                    let _ = updater.SetThumbnail(&thumb);
                } else {
                    let _ = updater.SetThumbnail(None);
                }
            }
            let _ = updater.Update();
        }

        self.last_length_us = session.length_us.max(0);
        self.apply_timeline(session.position_us, self.last_length_us);
    }

    fn apply_timeline(&self, position_us: i64, length_us: i64) {
        let Ok(timeline) = SystemMediaTransportControlsTimelineProperties::new() else {
            return;
        };
        let zero = TimeSpan { Duration: 0 };
        let end = TimeSpan {
            Duration: us_to_timespan_100ns(length_us),
        };
        let pos = TimeSpan {
            Duration: us_to_timespan_100ns(position_us.min(length_us.max(position_us))),
        };
        let _ = timeline.SetStartTime(zero);
        let _ = timeline.SetMinSeekTime(zero);
        let _ = timeline.SetEndTime(end);
        let _ = timeline.SetMaxSeekTime(end);
        let _ = timeline.SetPosition(pos);
        let _ = self.controls.UpdateTimelineProperties(&timeline);
    }

    fn disable(&self) {
        let _ = self.controls.SetPlaybackStatus(MediaPlaybackStatus::Closed);
        let _ = self.controls.SetIsEnabled(false);
    }
}

fn load_thumbnail(art_url: &str) -> Option<RandomAccessStreamReference> {
    let local_path = if art_url.starts_with("file://") {
        decode_file_uri(art_url)?
    } else {
        art_url.to_owned()
    };
    // WinRT StorageFile::GetFileFromPathAsync requires Windows backslashes.
    let win_path = local_path.replace('/', "\\");
    let hpath = HSTRING::from(&win_path);
    let file = StorageFile::GetFileFromPathAsync(&hpath).ok()?.get().ok()?;
    RandomAccessStreamReference::CreateFromFile(&file).ok()
}

fn run_smtc_thread(rx: mpsc::Receiver<SmtcMsg>, events: PlatformEventSender) {
    let _winrt = match WinRtGuard::init() {
        Ok(guard) => guard,
        Err(err) => {
            warn!(error = %err, "Failed to initialize WinRT for SMTC");
            return;
        }
    };

    let mut handle: Option<SmtcHandle> = None;
    let mut attached_hwnd: isize = 0;

    let ensure_attached = |handle: &mut Option<SmtcHandle>, attached_hwnd: &mut isize| {
        if let Some(hwnd) = main_hwnd()
            && *attached_hwnd != hwnd
        {
            *handle = SmtcHandle::attach(hwnd, &events);
            *attached_hwnd = hwnd;
        }
    };

    // Wait briefly for the runner to register its HWND if startup raced.
    if main_hwnd().is_none() {
        for _ in 0..10 {
            if main_hwnd().is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }
    }
    ensure_attached(&mut handle, &mut attached_hwnd);

    while let Ok(msg) = rx.recv() {
        match msg {
            SmtcMsg::Shutdown => break,
            SmtcMsg::Session(session) => {
                ensure_attached(&mut handle, &mut attached_hwnd);
                if let Some(h) = handle.as_mut() {
                    h.apply_session(&session);
                }
            }
            SmtcMsg::Position(pos_us) => {
                ensure_attached(&mut handle, &mut attached_hwnd);
                if let Some(h) = handle.as_ref() {
                    h.apply_timeline(pos_us, h.last_length_us);
                }
            }
        }
    }

    if let Some(h) = handle.as_ref() {
        h.disable();
    }
}
