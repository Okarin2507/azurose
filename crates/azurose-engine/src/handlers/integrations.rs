//! Desktop integrations: MPRIS, tray and Discord presence.
//!
//! Port of `legacy/desktop-iced/src/controller/integrations.rs:14-102` and `:265-382`.
//!
//! TEMPORARY(WP3.4): these handlers will become thin calls into `PlatformServices`; the concrete
//! services are driven directly for now.

use azurose_core::{CoverPaths, PlayableTrack};
use azurose_online::{DiscordPlaybackStatus, DiscordPresence, PresenceSource};
use azurose_platform_linux::{MprisCommand, MprisState, TrayCommand, TrayToggles};

use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{RepeatMode, WindowAction};

impl Coordinator {
    pub(crate) async fn handle_mpris_command(&mut self, cmd: MprisCommand) {
        match cmd {
            MprisCommand::Play => self.play_or_resume().await,
            MprisCommand::Pause => {
                if self.crossfade.is_active() {
                    self.crossfade
                        .cancel(&self.mpv, self.shared_vol, self.shared_muted);
                }
                if !self.set_ytm_resolving_paused(true) {
                    self.mpv.set_paused(true);
                }
            }
            MprisCommand::PlayPause => self.toggle_play_pause().await,
            MprisCommand::Stop => {
                self.crossfade
                    .cancel(&self.mpv, self.shared_vol, self.shared_muted);
                self.mpv.stop_playback();
                self.stop_playback_keep_track(true, true).await;
            }
            MprisCommand::Next => self.next_track().await,
            MprisCommand::Previous => self.previous_track().await,
            MprisCommand::SeekOffsetUs(off) => {
                let target = (self.position_s + off as f64 / 1_000_000.0).max(0.0);
                self.seek_seconds(target).await;
            }
            MprisCommand::SetPositionUs(pos) => {
                self.seek_seconds((pos as f64 / 1_000_000.0).max(0.0)).await;
            }
            MprisCommand::SetVolume(vol) => self.apply_volume(vol, true).await,
            MprisCommand::SetLoopStatus(status) => {
                self.set_repeat_mode(RepeatMode::from_mpris_loop_status(&status))
                    .await;
            }
            MprisCommand::SetShuffle(shuffle) => self.set_shuffle_mode(shuffle).await,
            MprisCommand::Raise => {
                self.emit(EventKind::Platform(event::platform::Event::WindowCommand(
                    WindowAction::Raise,
                )));
            }
            MprisCommand::Quit => {
                self.emit(EventKind::Platform(event::platform::Event::WindowCommand(
                    WindowAction::Quit,
                )));
            }
        }
    }

    pub(crate) async fn handle_tray_command(&mut self, cmd: TrayCommand) {
        match cmd {
            TrayCommand::ToggleWindow => {
                self.emit(EventKind::Platform(event::platform::Event::WindowCommand(
                    WindowAction::Toggle,
                )));
            }
            TrayCommand::ShowWindow => {
                self.emit(EventKind::Platform(event::platform::Event::WindowCommand(
                    WindowAction::Raise,
                )));
            }
            TrayCommand::ToggleMiniPlayer => {
                self.emit(EventKind::Platform(event::platform::Event::WindowCommand(
                    WindowAction::ToggleMiniPlayer,
                )));
            }
            TrayCommand::RescanLibrary => self.rescan_library(),
            TrayCommand::ToggleMinimizeToTray => {
                let on = self.settings.minimize_to_tray != Some(false);
                let mut next = self.settings.clone();
                next.minimize_to_tray = Some(!on);
                self.apply_updated_settings(next).await;
            }
            TrayCommand::ToggleWatchFolders => {
                let mut next = self.settings.clone();
                next.watch_folders = !next.watch_folders;
                self.apply_updated_settings(next).await;
            }
            TrayCommand::ToggleAccentFromCover => {
                let mut next = self.settings.clone();
                next.accent_from_cover = !next.accent_from_cover;
                self.apply_updated_settings(next).await;
            }
            TrayCommand::Quit => {
                self.emit(EventKind::Platform(event::platform::Event::WindowCommand(
                    WindowAction::Quit,
                )));
            }
        }
    }

    pub(crate) async fn set_mpris_position(&self, seconds: f64) {
        if let Some(mpris) = &self.mpris {
            mpris
                .update_position((seconds.max(0.0) * 1_000_000.0) as i64)
                .await;
        }
    }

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

    pub(crate) async fn sync_mpris(&self) {
        self.sync_discord_rpc();
        let Some(mpris) = &self.mpris else {
            return;
        };
        let track = self.queue.current();
        let status = if track.is_none() || (self.mpv_loaded_track_id.is_none() && !self.is_playing)
        {
            "Stopped"
        } else if self.is_playing {
            "Playing"
        } else {
            "Paused"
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
        let state = MprisState {
            playback_status: status.to_owned(),
            track_id: track.map(|t| t.runtime_key().to_owned()),
            title: track.map(|t| t.title().to_owned()),
            artist: track.map(|t| t.artist().to_owned()),
            album: track.map(|t| t.album().to_owned()),
            art_url,
            length_us: (self.duration_s * 1_000_000.0) as i64,
            position_us: (self.position_s * 1_000_000.0) as i64,
            volume: self.current_vol,
            can_go_next: self.queue.can_go_next(),
            can_go_previous: self.queue.can_go_previous(),
            can_play: true,
            can_pause: true,
            can_seek: track.is_some(),
            loop_status: self.queue.repeat().mpris_loop_status().to_owned(),
            shuffle: self.queue.shuffle(),
        };
        mpris.update_state(state).await;
    }

    pub(crate) async fn sync_tray(&self) {
        let Some(tray) = &self.tray else {
            return;
        };
        let title = self
            .queue
            .current()
            .map(|t| format!("Azurose — {} - {}", t.artist(), t.title()))
            .unwrap_or_else(|| "Azurose".to_owned());
        tray.update_title(title).await;
    }

    pub(crate) async fn sync_tray_toggles(&self) {
        let Some(tray) = &self.tray else {
            return;
        };
        tray.update_toggles(TrayToggles {
            minimize_to_tray: self.settings.minimize_to_tray != Some(false),
            watch_folders: self.settings.watch_folders,
            accent_from_cover: self.settings.accent_from_cover,
        })
        .await;
    }
}
