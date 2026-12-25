//! Settings application: engine-owned fields stay authoritative over a stale UI copy.
//!
//! Port of `legacy/desktop-iced/src/controller/integrations.rs:104-263`.

use azurose_core::{AppSettings, CoverPaths};
use azurose_online::{ArtworkProviders, DiscordRpcService, resolve_client_id};
use tokio::sync::mpsc;

use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};

impl Coordinator {
    pub(crate) async fn apply_updated_settings(&mut self, mut next: AppSettings) {
        let prev = self.settings.clone();
        next.volume = prev.volume;
        next.audio_device = prev.audio_device.clone();
        next.library_folders = prev.library_folders.clone();
        next.eq_enabled = prev.eq_enabled;
        next.peq_profile = prev.peq_profile.clone();
        next.peq_profiles = prev.peq_profiles.clone();
        next.replay_gain = prev.replay_gain.clone();
        next.crossfade_seconds = prev.crossfade_seconds;
        // Unknown keys belong to newer builds (and round-trip through `extra`): a save from an
        // older host that does not know them must never drop them.
        next.extra = prev.extra.clone();
        // Coordinator-owned markers: a stale UI copy must not roll them back.
        next.recap_seen_month = prev.recap_seen_month.clone();
        next.recap_seen_year = prev.recap_seen_year;
        self.settings = next.clone();

        if prev.watch_folders != next.watch_folders {
            self.sync_folder_watcher().await;
        }
        if !prev.auto_replay_gain && next.auto_replay_gain {
            self.replaygain.missing_warned = false;
            self.spawn_rsgain_probe(true);
        }
        if prev.accent_from_cover != next.accent_from_cover {
            let cur = self.queue.current().cloned();
            self.load_accent_async(cur.as_ref());
        }

        if prev.direct_volume_bridge != next.direct_volume_bridge
            && self.output_status.direct_active
        {
            // Re-select the same Direct card: the backend starts or stops the bridge for the
            // new `DirectVolumeBridge` setting without interrupting playback.
            let id = crate::backend::OutputId::from_setting(&self.settings.audio_device);
            let request = super::audio::output_request(
                &self.settings,
                id,
                true,
                self.is_playing,
                self.shared_vol,
                self.shared_muted,
            );
            match self.backend.select_output(request).await {
                Ok(change) => self.apply_output_change(change),
                Err(err) => {
                    self.notice(
                        crate::protocol::types::NoticeKind::Warn,
                        format!("Direct output · the volume bridge could not start: {err}"),
                    );
                }
            }
            self.emit_direct_status();
        }

        let prev_providers = ArtworkProviders::from_settings(&prev);
        let next_providers = ArtworkProviders::from_settings(&next);
        if prev_providers != next_providers {
            azurose_online::artwork_lookup::shared_resolver().set_providers(next_providers.clone());
        }
        let next_artists = azurose_online::artwork_lookup::ArtistSources::from_settings(&next);
        if azurose_online::artwork_lookup::ArtistSources::from_settings(&prev) != next_artists {
            azurose_online::artwork_lookup::shared_resolver().set_artist_sources(next_artists);
        }

        if prev.enable_discord_rpc != next.enable_discord_rpc {
            if next.enable_discord_rpc {
                if let Some(old_rpc) = self.discord_rpc.take() {
                    old_rpc.shutdown().await;
                }
                self.emit(EventKind::Platform(
                    event::platform::Event::DiscordRpcStatus(
                        crate::protocol::types::DiscordRpcStatus::WaitingForDiscord,
                    ),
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
                self.emit(EventKind::Platform(
                    event::platform::Event::DiscordRpcStatus(
                        crate::protocol::types::DiscordRpcStatus::Disabled,
                    ),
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
            // The platform starts/stops the tray and reports availability back as an event.
            self.platform.set_tray_enabled(next.enable_tray);
            if next.enable_tray {
                self.sync_tray();
            }
        }

        self.settings_dirty_since = None;
        self.save_settings_async();
        self.sync_tray_toggles();
        self.emit(EventKind::Settings(event::settings::Event::Saved(
            Box::new(next.clone()),
        )));
        if prev.ytm_enabled && !next.ytm_enabled {
            self.clear_ytm_runtime_state();
            self.reset_ytm_video();
            let (q_changed, cur_removed) = self.queue.remove_ytm_tracks();
            // The undo snapshot can hold YTM tracks even when the live queue no longer does.
            self.drop_queue_undo();
            if cur_removed {
                self.crossfade
                    .cancel(&mut *self.backend, self.shared_vol, self.shared_muted);
                self.emit_queue();
                self.save_queue_async();
                self.stop_to_idle().await;
            } else if q_changed {
                self.cancel_crossfade_if_target_missing();
                self.emit_queue();
                self.save_queue_async();
                self.sync_mpv_next();
                self.sync_mpris();
            }
        } else {
            if (!prev.ytm_enabled && next.ytm_enabled)
                || (prev.ytm_quality != next.ytm_quality
                    && next.ytm_quality == azurose_core::YtmQuality::High)
            {
                self.warm_ytm_player_if_needed();
            }
            if prev.ytm_quality != next.ytm_quality {
                self.on_ytm_quality_changed().await;
            }
            if prev.ytm_video_max_height != next.ytm_video_max_height {
                self.on_ytm_video_settings_changed();
            }
            if prev.ytm_video_autoplay != next.ytm_video_autoplay
                || (!prev.ytm_enabled && next.ytm_enabled)
            {
                self.on_ytm_video_autoplay_changed().await;
            }
            if prev.ytm_discord_button != next.ytm_discord_button {
                self.sync_discord_rpc();
            }
        }
        if (!prev.listening_stats && self.settings.listening_stats)
            || (!prev.recap_popups && self.settings.recap_popups)
        {
            // The UI drops a pending recap while the feature is off: announce it again.
            self.recheck_recap_setting();
        }
    }

    /// Applies a UI-state patch (GAP-U1) to `settings.extra` under the `ui.` prefix.
    ///
    /// The bridge validates keys and JSON before sending; the engine re-checks both so a raw
    /// protocol caller cannot smuggle typed settings through `extra`. Invalid entries are
    /// dropped. A patch that changes nothing emits no `Settings::Saved`.
    pub(crate) fn apply_ui_state_patch(&mut self, patch: Vec<(String, Option<String>)>) {
        let parsed = AppSettings::parse_ui_state_patch(&patch);
        if parsed.is_empty() {
            return;
        }
        let before = self.settings.ui_state_entries();
        if self.settings.apply_ui_state_patch(&parsed).is_err() {
            return;
        }
        if self.settings.ui_state_entries() == before {
            return;
        }
        self.settings_dirty_since = None;
        self.save_settings_async();
        self.emit(EventKind::Settings(event::settings::Event::Saved(
            Box::new(self.settings.clone()),
        )));
    }
}
