use azurose_audio::AlsaDirect;
use azurose_core::{AppSettings, CoverPaths, DirectVolumeBridge, PlayableTrack};
use azurose_linux::{
    ArtworkProviders, DiscordPlaybackStatus, DiscordPresence, DiscordRpcService, DiscordRpcStatus,
    MprisCommand, MprisState, PresenceSource, TrayCommand, TrayService, TrayToggles,
    resolve_client_id,
};
use tokio::sync::mpsc;

use super::Coordinator;
use super::types::{ControllerEvent, WindowAction};
use crate::playback::RepeatMode;

impl Coordinator {
    pub(super) async fn handle_mpris_command(&mut self, cmd: MprisCommand) {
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
                let _ = self
                    .ui_tx
                    .send(ControllerEvent::WindowCommand(WindowAction::Raise));
            }
            MprisCommand::Quit => {
                let _ = self
                    .ui_tx
                    .send(ControllerEvent::WindowCommand(WindowAction::Quit));
            }
        }
    }

    pub(super) async fn handle_tray_command(&mut self, cmd: TrayCommand) {
        match cmd {
            TrayCommand::ToggleWindow => {
                let _ = self
                    .ui_tx
                    .send(ControllerEvent::WindowCommand(WindowAction::Toggle));
            }
            TrayCommand::ShowWindow => {
                let _ = self
                    .ui_tx
                    .send(ControllerEvent::WindowCommand(WindowAction::Raise));
            }
            TrayCommand::ToggleMiniPlayer => {
                let _ = self.ui_tx.send(ControllerEvent::WindowCommand(
                    WindowAction::ToggleMiniPlayer,
                ));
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
                let _ = self
                    .ui_tx
                    .send(ControllerEvent::WindowCommand(WindowAction::Quit));
            }
        }
    }

    pub(super) async fn apply_updated_settings(&mut self, mut next: AppSettings) {
        let prev = self.settings.clone();
        next.volume = prev.volume;
        next.audio_device = prev.audio_device.clone();
        next.library_folders = prev.library_folders.clone();
        next.eq_enabled = prev.eq_enabled;
        next.peq_profile = prev.peq_profile.clone();
        next.peq_profiles = prev.peq_profiles.clone();
        next.replay_gain = prev.replay_gain.clone();
        next.crossfade_seconds = prev.crossfade_seconds;
        // Coordinator-owned markers: a stale UI copy must not roll them back.
        next.recap_seen_month = prev.recap_seen_month.clone();
        next.recap_seen_year = prev.recap_seen_year;
        self.settings = next.clone();

        if prev.watch_folders != next.watch_folders {
            self.sync_folder_watcher().await;
        }
        if !prev.auto_replay_gain && next.auto_replay_gain {
            self.rsgain_missing_warned = false;
            if self.rsgain_version.is_none() {
                self.spawn_rsgain_probe(true);
            }
        }
        if prev.accent_from_cover != next.accent_from_cover {
            let cur = self.queue.current().cloned();
            self.load_accent_async(cur.as_ref());
        }

        if prev.direct_volume_bridge != next.direct_volume_bridge && self.direct_card.is_some() {
            match next.direct_volume_bridge {
                DirectVolumeBridge::VirtualSink => {
                    let dev = self.settings.audio_device.clone();
                    let desc = tokio::task::spawn_blocking(move || {
                        AlsaDirect::list_devices()
                            .into_iter()
                            .find(|d| d.name == dev)
                            .map(|d| d.description)
                    })
                    .await
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| "ALSA DAC".to_owned());
                    self.start_pw_bridge(&desc).await;
                }
                DirectVolumeBridge::HardwareOnly => self.stop_pw_bridge().await,
            }
            self.emit_direct_status();
        }

        let prev_providers = ArtworkProviders::from_settings(&prev);
        let next_providers = ArtworkProviders::from_settings(&next);
        if prev_providers != next_providers {
            azurose_linux::artwork_lookup::shared_resolver().set_providers(next_providers.clone());
        }
        let next_artists = azurose_linux::artwork_lookup::ArtistSources::from_settings(&next);
        if azurose_linux::artwork_lookup::ArtistSources::from_settings(&prev) != next_artists {
            azurose_linux::artwork_lookup::shared_resolver().set_artist_sources(next_artists);
        }

        if prev.enable_discord_rpc != next.enable_discord_rpc {
            if next.enable_discord_rpc {
                if let Some(old_rpc) = self.discord_rpc.take() {
                    old_rpc.shutdown().await;
                }
                let _ = self.ui_tx.send(ControllerEvent::DiscordRpcStatus(
                    DiscordRpcStatus::WaitingForDiscord,
                ));
                let (tx, rx) = mpsc::unbounded_channel();
                let client_id = resolve_client_id(&next.discord_client_id);
                self.discord_rpc = Some(DiscordRpcService::start(
                    client_id,
                    next.discord_fetch_artwork,
                    next_providers,
                    CoverPaths::app_dir().join("discord-art-cache.json"),
                    tx,
                ));
                self.discord_status_rx = Some(rx);
                self.sync_discord_rpc();
            } else {
                self.discord_status_rx = None;
                if let Some(rpc) = self.discord_rpc.take() {
                    rpc.shutdown().await;
                }
                let _ = self.ui_tx.send(ControllerEvent::DiscordRpcStatus(
                    DiscordRpcStatus::Disabled,
                ));
            }
        } else if let Some(rpc) = &self.discord_rpc {
            if prev.discord_client_id != next.discord_client_id {
                rpc.set_client_id(resolve_client_id(&next.discord_client_id));
            }
            if prev.discord_fetch_artwork != next.discord_fetch_artwork {
                rpc.set_artwork_enabled(next.discord_fetch_artwork);
            }
            if prev_providers != next_providers {
                rpc.set_artwork_providers(next_providers);
            }
        }

        if prev.enable_tray != next.enable_tray {
            if next.enable_tray && self.tray.is_none() {
                if let Ok((svc, rx)) = TrayService::start().await {
                    self.tray = Some(svc);
                    self.tray_rx = Some(rx);
                    self.sync_tray().await;
                }
            } else if !next.enable_tray {
                self.tray_rx = None;
                if let Some(t) = self.tray.take() {
                    t.shutdown().await;
                }
            }
            let _ = self
                .ui_tx
                .send(ControllerEvent::TrayAvailable(self.tray.is_some()));
        }

        self.settings_dirty_since = None;
        self.save_settings_async();
        self.sync_tray_toggles().await;
        let _ = self
            .ui_tx
            .send(ControllerEvent::SettingsSaved(Box::new(next.clone())));
        if prev.ytm_enabled && !next.ytm_enabled {
            self.clear_ytm_runtime_state();
            self.reset_ytm_video();
            let (q_changed, cur_removed) = self.queue.remove_ytm_tracks();
            if cur_removed {
                self.crossfade
                    .cancel(&self.mpv, self.shared_vol, self.shared_muted);
                self.emit_queue();
                self.save_queue_async();
                self.stop_to_idle().await;
            } else if q_changed {
                self.cancel_crossfade_if_target_missing();
                self.emit_queue();
                self.save_queue_async();
                self.sync_mpv_next();
                self.sync_mpris().await;
            }
        } else {
            if prev.ytm_quality != next.ytm_quality {
                self.on_ytm_quality_changed().await;
            }
            if prev.ytm_video_max_height != next.ytm_video_max_height {
                self.on_ytm_video_settings_changed();
            }
            if prev.ytm_discord_button != next.ytm_discord_button {
                self.sync_discord_rpc();
            }
        }
        if (!prev.listening_stats && self.settings.listening_stats)
            || (!prev.recap_popups && self.settings.recap_popups)
        {
            // The UI drops a pending recap while the feature is off: announce it again.
            self.last_due_emitted = None;
            self.check_recap_due();
        }
    }

    pub(super) async fn set_mpris_position(&self, seconds: f64) {
        if let Some(mpris) = &self.mpris {
            mpris
                .update_position((seconds.max(0.0) * 1_000_000.0) as i64)
                .await;
        }
    }

    pub(super) fn sync_discord_rpc(&self) {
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

    pub(super) async fn sync_mpris(&self) {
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

    pub(super) async fn sync_tray(&self) {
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

    pub(super) async fn sync_tray_toggles(&self) {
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
