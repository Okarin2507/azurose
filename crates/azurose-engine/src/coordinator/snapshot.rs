//! The attach snapshot: a full state fold taken inside the coordinator actor loop.
//!
//! [`Coordinator::snapshot`] runs on the same task that assigns every `seq`, so no event can be
//! interleaved between reading the fields and reading `Emitter::latest_seq`. `snapshot.seq` is
//! therefore exactly the sequence number of the last emitted event, and every field describes the
//! state that event left behind.

use std::sync::atomic::Ordering;

use azurose_core::LibraryStore;

use super::Coordinator;
use crate::protocol::snapshot::{
    AudioSnapshot, LibraryMeta, PlaybackSnapshot, PowerTierSnapshot, QueueSnapshot, Snapshot,
};

impl Coordinator {
    /// Configured library folders (non-empty entries); zero on a fresh install.
    pub(crate) fn library_folder_count(&self) -> u32 {
        self.settings
            .library_folders
            .iter()
            .filter(|folder| !folder.is_empty())
            .count() as u32
    }

    pub(crate) fn snapshot(&self) -> Snapshot {
        let direct = self.direct_status();
        let track_count: usize = self.albums.iter().map(|album| album.tracks.len()).sum();
        let output_label = self
            .last_devices
            .iter()
            .find(|device| device.id == self.settings.audio_device)
            .map(|device| device.label.clone());

        Snapshot {
            seq: self.emitter.latest_seq(),
            playback: PlaybackSnapshot {
                current: self.queue.current().map(|track| self.track_ref(track)),
                origin: self.queue.current_ref(),
                playing: self.is_playing,
                position_s: self.position_s,
                duration_s: self.duration_s,
                buffering: self.buffering,
            },
            queue: QueueSnapshot {
                revision: self.queue_revision,
                play_next_len: self.queue.play_next_len() as u32,
                play_next_pos: self.queue.play_next_pos() as u32,
                source: self.queue.source_summary(),
                upcoming_source_start: self.queue.upcoming_source_start() as u32,
                shuffle: self.queue.shuffle(),
                repeat: self.queue.repeat(),
                current: self.queue.current_ref(),
                can_next: self.queue.can_go_next(),
                can_previous: self.queue.can_go_previous(),
            },
            audio: AudioSnapshot {
                volume: self.shared_vol,
                muted: self.shared_muted,
                output_id: Some(self.settings.audio_device.clone()),
                output_label,
                is_direct: direct.direct_active,
                bit_perfect_kind: direct.bit_perfect_kind,
                bit_perfect_reasons: direct.bit_perfect_reasons.clone(),
            },
            library: LibraryMeta {
                generation: self.library_generation,
                album_count: self.albums.len() as u32,
                track_count: track_count as u32,
                library_folder_count: self.library_folder_count(),
                restored_from_backup: LibraryStore::restored_from_backup(),
            },
            settings_generation: self.settings_generation.load(Ordering::Relaxed),
            collections_generation: self.collections_generation.load(Ordering::Relaxed),
            stats_generation: self.stats_generation.load(Ordering::Relaxed),
            tick_mode: self.playback_tick_mode,
            devices: self.last_devices.clone(),
            direct_status: direct,
            stream_info: self
                .last_stream_info
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone(),
            system_dark: *self
                .last_system_dark
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
            tray_available: *self
                .last_tray_available
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
            accent: self
                .last_accent
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone(),
            power: self.power_tier_announced.then(|| PowerTierSnapshot {
                profile: protocol_power_profile(self.power_profile),
                tier: protocol_render_tier(self.render_tier),
            }),
            ytm_compiled: cfg!(feature = "ytm"),
            ytm_auth: self.ytm.auth_ui(),
            ytm_auth_importing: self.ytm.auth_importing(),
            ytm_resolving: self.ytm.resolving_key(),
            ytm_video: self.ytm_video.protocol_state(),
        }
    }
}

pub(super) fn protocol_power_profile(
    profile: azurose_core::platform::PowerProfile,
) -> crate::protocol::types::PowerProfile {
    match profile {
        azurose_core::platform::PowerProfile::Performance => {
            crate::protocol::types::PowerProfile::Performance
        }
        azurose_core::platform::PowerProfile::PowerSaver => {
            crate::protocol::types::PowerProfile::PowerSaver
        }
        azurose_core::platform::PowerProfile::Unknown => {
            crate::protocol::types::PowerProfile::Unknown
        }
    }
}

pub(super) fn protocol_render_tier(
    tier: azurose_core::platform::RenderTier,
) -> crate::protocol::types::RenderTier {
    crate::protocol::types::RenderTier {
        enable_animations: tier.enable_animations,
        poll_interval_ms: tier.poll_interval_ms,
        scan_threads: tier.scan_threads,
    }
}

pub(super) fn protocol_discord_status(
    status: azurose_online::DiscordRpcStatus,
) -> crate::protocol::types::DiscordRpcStatus {
    match status {
        azurose_online::DiscordRpcStatus::Disabled => {
            crate::protocol::types::DiscordRpcStatus::Disabled
        }
        azurose_online::DiscordRpcStatus::WaitingForDiscord => {
            crate::protocol::types::DiscordRpcStatus::WaitingForDiscord
        }
        azurose_online::DiscordRpcStatus::Connected => {
            crate::protocol::types::DiscordRpcStatus::Connected
        }
        azurose_online::DiscordRpcStatus::Rejected => {
            crate::protocol::types::DiscordRpcStatus::Rejected
        }
    }
}

#[cfg(test)]
mod tests {
    use azurose_core::AppSettings;

    use crate::backend::SilentBackend;
    use crate::emit::Emitter;
    use crate::protocol::event;
    use crate::protocol::event::EventKind;
    use crate::protocol::snapshot::AccentSnapshot;
    use crate::protocol::types::StreamInfo;
    use crate::queries::FeedCell;
    use crate::runtime::EngineOptions;
    use crate::test_util;

    #[test]
    fn the_snapshot_keeps_the_last_accent_and_stream_info() {
        let (_guard, _dir) = test_util::app_dir("snapshot-sporadic");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("test runtime");
        runtime.block_on(async {
            let (emitter, _events) = Emitter::channel();
            let mut startup = EngineOptions::new(Box::new(SilentBackend::new())).with_settings(
                AppSettings {
                    enable_tray: false,
                    enable_discord_rpc: false,
                    watch_folders: false,
                    scan_on_startup: false,
                    // One real folder plus an empty entry: only the real one counts
                    // (first-run detection must not fire for an upgraded install).
                    library_folders: vec!["/music".to_owned(), String::new()],
                    ..AppSettings::default()
                },
            );
            let (platform_tx, platform_rx) =
                tokio::sync::mpsc::unbounded_channel::<azurose_core::platform::PlatformEvent>();
            let platform_events =
                azurose_core::platform::PlatformEventSender::new(move |event| {
                    let _ = platform_tx.send(event);
                });
            let coord = super::super::bootstrap::build(
                &mut startup,
                emitter,
                FeedCell::new(),
                crate::queries::QueryCache::new(),
                platform_events,
                platform_rx,
                std::sync::Arc::new(std::sync::RwLock::new(None)),
            )
            .await;

            // Both payloads are sporadic: they may never fire again, so a late attach must see
            // them in the snapshot instead of waiting for the next occurrence.
            let initial = coord.snapshot();
            assert_eq!(initial.accent, None);
            assert_eq!(initial.stream_info, None);
            assert_eq!(initial.library.library_folder_count, 1);

            let stream_info = StreamInfo {
                key: "ytm:one".to_owned(),
                codec: "opus".to_owned(),
                bitrate_kbps: 128,
                sample_rate: 48_000,
                bit_perfect_reasons: Vec::new(),
            };
            let accent = AccentSnapshot {
                palette: Some(azurose_core::CoverPalette::DEFAULT),
                track_id: Some("ytm:one".to_owned()),
            };
            coord.emit(EventKind::Audio(event::audio::Event::StreamInfoUpdated(
                stream_info.clone(),
            )));
            coord.emit(EventKind::Transport(
                event::transport::Event::AccentPaletteChanged {
                    palette: accent.palette,
                    track_id: accent.track_id.clone(),
                },
            ));

            let snapshot = coord.snapshot();
            assert_eq!(snapshot.stream_info, Some(stream_info));
            assert_eq!(snapshot.accent, Some(accent));
        });
    }
}
