//! Desktop integrations: media session (MPRIS on Linux), tray and Discord presence.
//!
//! The engine decides *what* to publish from queue/playback/settings state and *what* an inbound
//! OS request means; `PlatformServices` (implemented by `azurose-platform-linux` and, later, the
//! Windows/iOS platform crates) owns the OS side. Port of
//! `legacy/desktop-iced/src/controller/integrations.rs:14-102` and `:265-382`.
//!
//! Discord Rich Presence stays an engine → `azurose-online` call: it is a network service, not an
//! OS integration, and it behaves the same on every platform.

use azurose_core::platform::{
    LoopStatus, MediaCommand, MediaSession, PlatformEvent, PlaybackStatus, TrayAction, TrayToggles,
    WindowAction,
};
use azurose_core::{CoverPaths, PlayableTrack};
use azurose_online::{DiscordPlaybackStatus, DiscordPresence, PresenceSource};

use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::RepeatMode;

impl Coordinator {
    /// Inbound platform events: one channel, one `select!` arm, all mapping in one place.
    pub(crate) async fn handle_platform_event(&mut self, event: PlatformEvent) {
        match event {
            PlatformEvent::MediaCommand(cmd) => self.handle_media_command(cmd).await,
            PlatformEvent::TrayAction(action) => self.handle_tray_action(action).await,
            PlatformEvent::OpenUris(uris) => {
                self.open_uris(uris).await;
                self.emit_platform_window(WindowAction::Raise);
            }
            PlatformEvent::WindowAction(action) => self.emit_platform_window(action),
            PlatformEvent::PowerProfileChanged(profile) => {
                self.power_profile = profile;
                self.apply_render_tier();
            }
            PlatformEvent::SystemColorScheme { dark } => {
                self.emit(EventKind::Platform(
                    event::platform::Event::SystemColorScheme { dark },
                ));
            }
            PlatformEvent::TrayAvailable(available) => {
                self.emit(EventKind::Platform(
                    event::platform::Event::TrayAvailable(available),
                ));
            }
        }
    }

    /// Media keys and OS media-session controls use the same handlers as the transport commands.
    async fn handle_media_command(&mut self, cmd: MediaCommand) {
        match cmd {
            MediaCommand::Play => self.play_or_resume().await,
            MediaCommand::Pause => {
                if self.crossfade.is_active() {
                    self.crossfade
                        .cancel(&mut *self.backend, self.shared_vol, self.shared_muted);
                }
                if !self.set_ytm_resolving_paused(true) {
                    self.backend.set_paused(true);
                }
            }
            MediaCommand::PlayPause => self.toggle_play_pause().await,
            MediaCommand::Stop => {
                self.crossfade
                    .cancel(&mut *self.backend, self.shared_vol, self.shared_muted);
                self.backend.stop();
                self.stop_playback_keep_track(true, true).await;
            }
            MediaCommand::Next => self.next_track().await,
            MediaCommand::Previous => self.previous_track().await,
            MediaCommand::SeekBy(offset_us) => {
                let target = (self.position_s + offset_us as f64 / 1_000_000.0).max(0.0);
                self.seek_seconds(target).await;
            }
            MediaCommand::SeekTo(position_us) => {
                self.seek_seconds((position_us as f64 / 1_000_000.0).max(0.0))
                    .await;
            }
            MediaCommand::SetVolume(vol) => self.apply_volume(vol).await,
            MediaCommand::SetLoopStatus(status) => {
                self.set_repeat_mode(repeat_from_loop_status(status)).await;
            }
            MediaCommand::SetShuffle(shuffle) => self.set_shuffle_mode(shuffle).await,
            MediaCommand::Raise => self.emit_platform_window(WindowAction::Raise),
            MediaCommand::Quit => self.emit_platform_window(WindowAction::Quit),
        }
    }

    async fn handle_tray_action(&mut self, action: TrayAction) {
        match action {
            TrayAction::ToggleWindow => self.emit_platform_window(WindowAction::Toggle),
            TrayAction::ShowWindow => self.emit_platform_window(WindowAction::Raise),
            TrayAction::ToggleMiniPlayer => {
                self.emit_platform_window(WindowAction::ToggleMiniPlayer)
            }
            TrayAction::RescanLibrary => self.rescan_library(),
            TrayAction::ToggleMinimizeToTray => {
                let on = self.settings.minimize_to_tray != Some(false);
                let mut next = self.settings.clone();
                next.minimize_to_tray = Some(!on);
                self.apply_updated_settings(next).await;
            }
            TrayAction::ToggleWatchFolders => {
                let mut next = self.settings.clone();
                next.watch_folders = !next.watch_folders;
                self.apply_updated_settings(next).await;
            }
            TrayAction::ToggleAccentFromCover => {
                let mut next = self.settings.clone();
                next.accent_from_cover = !next.accent_from_cover;
                self.apply_updated_settings(next).await;
            }
            TrayAction::Quit => self.emit_platform_window(WindowAction::Quit),
        }
    }

    fn emit_platform_window(&self, action: WindowAction) {
        self.emit(EventKind::Platform(event::platform::Event::WindowCommand(
            protocol_window_action(action),
        )));
    }

    pub(crate) fn set_mpris_position(&self, seconds: f64) {
        self.platform
            .publish_position((seconds.max(0.0) * 1_000_000.0) as i64);
    }

    /// Discord presence follows playback, so it is refreshed next to every media-session publish.
    pub(crate) fn sync_discord_rpc(&self) {
        let Some(rpc) = &self.discord_rpc else {
            return;
        };
        let track = self.queue.current();
        let status = if track.is_none() || (self.mpv_loaded_track_id.is_none() && !self.is_playing)
        {
            DiscordPlaybackStatus::Stopped
        } else if self.is_playing {
            DiscordPlaybackStatus::Playing
        } else {
            DiscordPlaybackStatus::Paused
        };
        let source = match track {
            Some(PlayableTrack::YouTubeMusic(y)) => PresenceSource::YouTubeMusic {
                video_id: y.video_id.clone(),
            },
            _ => PresenceSource::Local,
        };
        let direct_artwork_url = track
            .and_then(|t| t.ytm_track())
            .and_then(|y| y.artwork_url.clone());
        rpc.update_presence(DiscordPresence {
            status,
            source,
            title: track.map(|t| t.title().to_owned()).unwrap_or_default(),
            artist: track.map(|t| t.artist().to_owned()).unwrap_or_default(),
            album: track.map(|t| t.album().to_owned()).unwrap_or_default(),
            position_s: self.position_s.max(0.0),
            duration_s: self.duration_s.max(0.0),
            artwork_url: None,
            direct_artwork_url,
            show_source_button: self.settings.ytm_discord_button,
        });
    }

    /// Publishes the current track, playback state and controls to the OS media session.
    pub(crate) fn sync_mpris(&self) {
        self.sync_discord_rpc();
        let track = self.queue.current();
        let status = if track.is_none() || (self.mpv_loaded_track_id.is_none() && !self.is_playing)
        {
            PlaybackStatus::Stopped
        } else if self.is_playing {
            PlaybackStatus::Playing
        } else {
            PlaybackStatus::Paused
        };
        let art_url = track.and_then(|t| match t {
            azurose_core::PlayableTrack::Local(local) => local
                .cover_full_path
                .as_deref()
                .or(local.cover_thumb_path.as_deref())
                .map(CoverPaths::to_file_url),
            azurose_core::PlayableTrack::YouTubeMusic(ytm) => {
                let path = CoverPaths::ytm_art_path(&ytm.video_id);
                if path.exists() {
                    Some(CoverPaths::to_file_url(&path))
                } else {
                    ytm.artwork_url.clone()
                }
            }
        });
        self.platform.publish_media_session(MediaSession {
            status,
            track_id: track.map(|t| t.runtime_key().to_owned()),
            title: track.map(|t| t.title().to_owned()),
            artist: track.map(|t| t.artist().to_owned()),
            album: track.map(|t| t.album().to_owned()),
            art_url,
            length_us: (self.duration_s * 1_000_000.0) as i64,
            position_us: (self.position_s * 1_000_000.0) as i64,
            volume: self.shared_vol,
            can_go_next: self.queue.can_go_next(),
            can_go_previous: self.queue.can_go_previous(),
            can_play: true,
            can_pause: true,
            can_seek: track.is_some(),
            loop_status: loop_status_of(self.queue.repeat()),
            shuffle: self.queue.shuffle(),
        });
    }

    pub(crate) fn sync_tray(&self) {
        let title = self
            .queue
            .current()
            .map(|t| format!("Azurose — {} - {}", t.artist(), t.title()))
            .unwrap_or_else(|| "Azurose".to_owned());
        self.platform.publish_tray_title(title);
    }

    pub(crate) fn sync_tray_toggles(&self) {
        self.platform.publish_tray_toggles(TrayToggles {
            minimize_to_tray: self.settings.minimize_to_tray != Some(false),
            watch_folders: self.settings.watch_folders,
            accent_from_cover: self.settings.accent_from_cover,
        });
    }
}

fn protocol_window_action(action: WindowAction) -> crate::protocol::types::WindowAction {
    match action {
        WindowAction::Raise => crate::protocol::types::WindowAction::Raise,
        WindowAction::Toggle => crate::protocol::types::WindowAction::Toggle,
        WindowAction::ToggleMiniPlayer => crate::protocol::types::WindowAction::ToggleMiniPlayer,
        WindowAction::Quit => crate::protocol::types::WindowAction::Quit,
    }
}

fn loop_status_of(mode: RepeatMode) -> LoopStatus {
    match mode {
        RepeatMode::Off => LoopStatus::None,
        RepeatMode::All => LoopStatus::Playlist,
        RepeatMode::One => LoopStatus::Track,
    }
}

fn repeat_from_loop_status(status: LoopStatus) -> RepeatMode {
    match status {
        LoopStatus::None => RepeatMode::Off,
        LoopStatus::Playlist => RepeatMode::All,
        LoopStatus::Track => RepeatMode::One,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeat_and_loop_status_round_trip() {
        for mode in [RepeatMode::Off, RepeatMode::All, RepeatMode::One] {
            assert_eq!(repeat_from_loop_status(loop_status_of(mode)), mode);
        }
        assert_eq!(loop_status_of(RepeatMode::Off), LoopStatus::None);
        assert_eq!(loop_status_of(RepeatMode::All), LoopStatus::Playlist);
        assert_eq!(loop_status_of(RepeatMode::One), LoopStatus::Track);
    }

    #[test]
    fn every_window_action_has_a_protocol_equivalent() {
        for (platform, protocol) in [
            (
                WindowAction::Raise,
                crate::protocol::types::WindowAction::Raise,
            ),
            (
                WindowAction::Toggle,
                crate::protocol::types::WindowAction::Toggle,
            ),
            (
                WindowAction::ToggleMiniPlayer,
                crate::protocol::types::WindowAction::ToggleMiniPlayer,
            ),
            (
                WindowAction::Quit,
                crate::protocol::types::WindowAction::Quit,
            ),
        ] {
            assert_eq!(protocol_window_action(platform), protocol);
        }
    }
}
