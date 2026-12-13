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
    SourceSummary,
};
use crate::protocol::types::TrackRef;

impl Coordinator {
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
                current: self.queue.current().map(TrackRef::from),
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
                source: SourceSummary {
                    descriptor: self.queue.source_descriptor().clone(),
                    len: self.queue.source_len() as u32,
                    cursor: self.queue.source_cursor() as u32,
                },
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
            },
            library: LibraryMeta {
                generation: self.library_generation,
                album_count: self.albums.len() as u32,
                track_count: track_count as u32,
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
                profile: super::protocol_power_profile(self.power_profile),
                tier: super::protocol_render_tier(self.render_tier),
            }),
        }
    }
}
