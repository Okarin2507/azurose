//! One-line, JSON-ish rendering of engine events for `--events`.
//!
//! Format: `seq=<n> <domain>.<variant> <json payload>`. The payload is real JSON (built with
//! `serde_json`), so scripts can split once after the variant and parse the rest. Large blobs
//! (cover palettes, collections, stats) are summarised: the line is a trace, not a state store.

use std::path::PathBuf;

use azurose_engine::protocol::Event;
use azurose_engine::protocol::event::{
    EventKind, audio, collections, engine as engine_event, history, library, lyrics, platform,
    settings, tags, transport, ytm,
};
use azurose_engine::protocol::types::{
    AudioFormat, AudioPath, BitPerfectKind, DeviceOption, QueueRef, RepeatMode, TrackRef,
};
use serde_json::{Value, json};

pub(crate) fn format_event(event: &Event) -> String {
    format!(
        "seq={} {}.{} {}",
        event.seq,
        domain(&event.kind),
        variant(&event.kind),
        payload(&event.kind)
    )
}

fn domain(kind: &EventKind) -> &'static str {
    match kind {
        EventKind::Transport(_) => "transport",
        EventKind::Audio(_) => "audio",
        EventKind::Library(_) => "library",
        EventKind::Tags(_) => "tags",
        EventKind::Lyrics(_) => "lyrics",
        EventKind::History(_) => "history",
        EventKind::Settings(_) => "settings",
        EventKind::Collections(_) => "collections",
        EventKind::Ytm(_) => "ytm",
        EventKind::Engine(_) => "engine",
        EventKind::Platform(_) => "platform",
    }
}

fn variant(kind: &EventKind) -> &'static str {
    match kind {
        EventKind::Transport(event) => match event {
            transport::Event::QueueChanged { .. } => "QueueChanged",
            transport::Event::CurrentChanged { .. } => "CurrentChanged",
            transport::Event::PlaybackState { .. } => "PlaybackState",
            transport::Event::Position { .. } => "Position",
            transport::Event::BufferingChanged(_) => "BufferingChanged",
            transport::Event::AccentPaletteChanged { .. } => "AccentPaletteChanged",
        },
        EventKind::Audio(event) => match event {
            audio::Event::VolumeChanged { .. } => "VolumeChanged",
            audio::Event::DevicesUpdated(_) => "DevicesUpdated",
            audio::Event::OutputDeviceLost { .. } => "OutputDeviceLost",
            audio::Event::DirectStatus(_) => "DirectStatus",
            audio::Event::StreamInfoUpdated(_) => "StreamInfoUpdated",
            audio::Event::ReplayGainStatus { .. } => "ReplayGainStatus",
        },
        EventKind::Library(event) => match event {
            library::Event::Changed { .. } => "Changed",
            library::Event::ScanProgress { .. } => "ScanProgress",
            library::Event::ScanFinished { .. } => "ScanFinished",
            library::Event::MissingTracks { .. } => "MissingTracks",
            library::Event::CoversInvalidated(_) => "CoversInvalidated",
            library::Event::CoversResynced(_) => "CoversResynced",
            library::Event::AlbumsDeleteFinished => "AlbumsDeleteFinished",
            library::Event::ArtistPictureChanged { .. } => "ArtistPictureChanged",
        },
        EventKind::Tags(event) => match event {
            tags::Event::Saved { .. } => "Saved",
        },
        EventKind::Lyrics(event) => match event {
            lyrics::Event::Updated { .. } => "Updated",
            lyrics::Event::BatchProgress(_) => "BatchProgress",
            lyrics::Event::BatchFinished(_) => "BatchFinished",
        },
        EventKind::History(event) => match event {
            history::Event::ListensChanged { .. } => "ListensChanged",
            history::Event::RecapDue(_) => "RecapDue",
            history::Event::RecapReady { .. } => "RecapReady",
            history::Event::ListenImportDone { .. } => "ListenImportDone",
        },
        EventKind::Settings(settings::Event::Saved(_)) => "Saved",
        EventKind::Collections(event) => match event {
            collections::Event::Updated => "Updated",
            collections::Event::LikedChanged { .. } => "LikedChanged",
            collections::Event::StatsUpdated => "StatsUpdated",
        },
        EventKind::Ytm(event) => match event {
            ytm::Event::Resolving(_) => "Resolving",
            ytm::Event::VideoState(_) => "VideoState",
            ytm::Event::ToolStatus { .. } => "ToolStatus",
            ytm::Event::AuthImporting(_) => "AuthImporting",
            ytm::Event::AuthUpdated { .. } => "AuthUpdated",
        },
        EventKind::Engine(event) => match event {
            engine_event::Event::Notice { .. } => "Notice",
            engine_event::Event::UndoAvailable { .. } => "UndoAvailable",
            engine_event::Event::UndoExpired { .. } => "UndoExpired",
            engine_event::Event::ShutdownComplete => "ShutdownComplete",
        },
        EventKind::Platform(event) => match event {
            platform::Event::PowerTierChanged { .. } => "PowerTierChanged",
            platform::Event::SystemColorScheme { .. } => "SystemColorScheme",
            platform::Event::TrayAvailable(_) => "TrayAvailable",
            platform::Event::DiscordRpcStatus(_) => "DiscordRpcStatus",
            platform::Event::WindowCommand(_) => "WindowCommand",
        },
    }
}

fn payload(kind: &EventKind) -> Value {
    match kind {
        EventKind::Transport(event) => match event {
            transport::Event::QueueChanged {
                revision,
                play_next_len,
                source_len,
                play_next_pos,
                upcoming_source_start,
                source_cursor,
                source,
                current,
                shuffle,
                repeat,
                can_next,
                can_previous,
            } => json!({
                "revision": revision,
                "play_next_len": play_next_len,
                "source_len": source_len,
                "play_next_pos": play_next_pos,
                "upcoming_source_start": upcoming_source_start,
                "source_cursor": source_cursor,
                "source": source.as_ref().map(|summary| json!({
                    "title": summary.descriptor.title,
                    "len": summary.len,
                    "cursor": summary.cursor,
                })),
                "current": current.map(queue_ref),
                "shuffle": shuffle,
                "repeat": repeat_label(*repeat),
                "can_next": can_next,
                "can_previous": can_previous,
            }),
            transport::Event::CurrentChanged { track } => {
                json!({ "track": track.as_ref().map(track_ref) })
            }
            transport::Event::PlaybackState {
                playing,
                duration_s,
                buffering,
            } => json!({
                "playing": playing,
                "duration_s": duration_s,
                "buffering": buffering,
            }),
            transport::Event::Position {
                position_s,
                rate,
                at_mono_ms,
            } => json!({
                "position_s": position_s,
                "rate": rate,
                "at_mono_ms": at_mono_ms,
            }),
            transport::Event::BufferingChanged(buffering) => {
                json!({ "buffering": buffering })
            }
            transport::Event::AccentPaletteChanged { palette, track_id } => json!({
                "has_palette": palette.is_some(),
                "track_id": track_id,
            }),
        },
        EventKind::Audio(event) => match event {
            audio::Event::VolumeChanged { volume, muted } => {
                json!({ "volume": volume, "muted": muted })
            }
            audio::Event::DevicesUpdated(devices) => {
                json!({ "devices": devices.iter().map(device).collect::<Vec<_>>() })
            }
            audio::Event::OutputDeviceLost {
                device_id,
                device_name,
            } => json!({ "device_id": device_id, "device_name": device_name }),
            audio::Event::DirectStatus(status) => json!({
                "audio_device": status.audio_device,
                "bit_perfect_status": status.bit_perfect_status,
                "bit_perfect_kind": bit_perfect_label(status.bit_perfect_kind),
                "bit_perfect_reasons": status
                    .bit_perfect_reasons
                    .iter()
                    .map(|r| r.as_str())
                    .collect::<Vec<_>>(),
                "direct_active": status.direct_active,
                "direct_volume_hint": status.direct_volume_hint,
                "audio_path": audio_path(&status.audio_path),
                "pw_bridge_node_id": status.pw_bridge_node_id,
                "direct_mixer_control": status.direct_mixer_control,
            }),
            audio::Event::StreamInfoUpdated(info) => json!({
                "key": info.key,
                "codec": info.codec,
                "bitrate_kbps": info.bitrate_kbps,
                "sample_rate": info.sample_rate,
                "bit_perfect_reasons": info
                    .bit_perfect_reasons
                    .iter()
                    .map(|r| r.as_str())
                    .collect::<Vec<_>>(),
            }),
            audio::Event::ReplayGainStatus { available } => {
                json!({ "available": available })
            }
        },
        EventKind::Library(event) => match event {
            library::Event::Changed {
                generation,
                album_count,
                track_count,
                library_folder_count,
                restored_from_backup,
            } => json!({
                "generation": generation,
                "album_count": album_count,
                "track_count": track_count,
                "library_folder_count": library_folder_count,
                "restored_from_backup": restored_from_backup,
            }),
            library::Event::ScanProgress {
                phase,
                scanned,
                total,
            } => json!({ "phase": phase, "scanned": scanned, "total": total }),
            library::Event::ScanFinished { cancelled } => json!({ "cancelled": cancelled }),
            library::Event::MissingTracks { count, roots } => {
                json!({ "count": count, "roots": path_list(roots) })
            }
            library::Event::CoversInvalidated(paths) => json!({ "count": paths.len() }),
            library::Event::CoversResynced(paths) => json!({ "count": paths.len() }),
            library::Event::AlbumsDeleteFinished => json!({}),
            library::Event::ArtistPictureChanged {
                artist_key,
                path,
                custom,
            } => json!({
                "artist_key": artist_key,
                "path": path.as_ref().map(|p| p.display().to_string()),
                "custom": custom,
            }),
        },
        EventKind::Tags(event) => match event {
            tags::Event::Saved {
                first_path,
                written,
                failed,
            } => json!({
                "first_path": first_path.as_ref().map(|p| p.display().to_string()),
                "written": written,
                "failed": failed.len(),
            }),
        },
        EventKind::Lyrics(event) => match event {
            lyrics::Event::Updated { track_id, lyrics } => json!({
                "track_id": track_id,
                "has_lyrics": lyrics.is_some(),
            }),
            lyrics::Event::BatchProgress(progress) => json!({
                "job_id": progress.job_id,
                "phase": progress.phase,
                "processed": progress.processed,
                "total": progress.discovered_total,
            }),
            lyrics::Event::BatchFinished(summary) => json!({
                "job_id": summary.job_id,
                "total": summary.total,
                "found_synced": summary.found_synced,
                "found_plain": summary.found_plain,
                "cancelled": summary.cancelled,
            }),
        },
        EventKind::History(event) => match event {
            history::Event::ListensChanged { version, count } => {
                json!({ "version": version, "count": count })
            }
            history::Event::RecapDue(period) => json!({ "period": format!("{period:?}") }),
            history::Event::RecapReady { request, period } => {
                json!({ "request": request, "period": format!("{period:?}") })
            }
            history::Event::ListenImportDone {
                files,
                added,
                duplicates,
                matched,
            } => json!({
                "files": files.len(),
                "added": added,
                "duplicates": duplicates,
                "matched": matched,
            }),
        },
        EventKind::Settings(settings::Event::Saved(settings)) => json!({
            "saved": true,
            "volume": settings.volume,
            "audio_device": settings.audio_device,
            "crossfade_seconds": settings.crossfade_seconds,
            "replay_gain": settings.replay_gain,
        }),
        EventKind::Collections(event) => match event {
            collections::Event::Updated => json!({ "updated": true }),
            collections::Event::LikedChanged { added, removed } => {
                json!({ "added": added.len(), "removed": removed.len() })
            }
            collections::Event::StatsUpdated => json!({ "updated": true }),
        },
        EventKind::Ytm(event) => match event {
            ytm::Event::Resolving(key) => json!({ "key": key }),
            ytm::Event::VideoState(state) => json!({
                "key": state.key,
                "available": state.available,
                "shown": state.shown,
            }),
            ytm::Event::ToolStatus {
                ytdlp_version,
                js_runtime,
            } => json!({ "ytdlp_version": ytdlp_version, "js_runtime": js_runtime }),
            ytm::Event::AuthImporting(active) => json!({ "active": active }),
            ytm::Event::AuthUpdated { ui } => json!({
                "signed_in": ui.signed_in,
                "needs_reauth": ui.needs_reauth,
            }),
        },
        EventKind::Engine(event) => match event {
            engine_event::Event::Notice {
                kind,
                text,
                code,
                params,
            } => json!({
                "kind": format!("{kind:?}"),
                "text": text,
                "code": code.map(|c| c.as_str()),
                "params": params
                    .iter()
                    .map(|param| json!({ "key": param.key, "value": param.value }))
                    .collect::<Vec<_>>(),
            }),
            engine_event::Event::UndoAvailable {
                kind,
                token,
                expires_at_ms,
            } => json!({
                "kind": format!("{kind:?}"),
                "token": token,
                "expires_at_ms": expires_at_ms,
            }),
            engine_event::Event::UndoExpired { token } => json!({ "token": token }),
            engine_event::Event::ShutdownComplete => json!({}),
        },
        EventKind::Platform(event) => match event {
            platform::Event::PowerTierChanged { profile, tier } => json!({
                "profile": format!("{profile:?}"),
                "poll_interval_ms": tier.poll_interval_ms,
            }),
            platform::Event::SystemColorScheme { dark } => json!({ "dark": dark }),
            platform::Event::TrayAvailable(available) => json!({ "available": available }),
            platform::Event::DiscordRpcStatus(status) => {
                json!({ "status": format!("{status:?}") })
            }
            platform::Event::WindowCommand(action) => {
                json!({ "action": format!("{action:?}") })
            }
        },
    }
}

fn track_ref(track: &TrackRef) -> Value {
    json!({
        "key": track.key,
        "title": track.title,
        "artist": track.artist,
        "album": track.album,
        "duration_s": track.duration_s,
        "is_local": track.is_local,
    })
}

fn queue_ref(queue_ref: QueueRef) -> Value {
    match queue_ref {
        QueueRef::PlayNext(index) => json!({ "section": "play_next", "index": index }),
        QueueRef::Source(index) => json!({ "section": "source", "index": index }),
    }
}

fn repeat_label(mode: RepeatMode) -> &'static str {
    match mode {
        RepeatMode::Off => "off",
        RepeatMode::All => "all",
        RepeatMode::One => "one",
    }
}

fn bit_perfect_label(kind: BitPerfectKind) -> &'static str {
    match kind {
        BitPerfectKind::Unknown => "unknown",
        BitPerfectKind::Perfect => "perfect",
        BitPerfectKind::Direct => "direct",
        BitPerfectKind::NotPerfect => "not_perfect",
        BitPerfectKind::Inactive => "inactive",
    }
}

fn device(device: &DeviceOption) -> Value {
    json!({
        "id": device.id,
        "label": device.label,
        "is_direct": device.is_direct,
    })
}

fn audio_path(path: &AudioPath) -> Value {
    json!({
        "input": path.input.as_ref().map(audio_format),
        "output": path.output.as_ref().map(audio_format),
    })
}

fn audio_format(format: &AudioFormat) -> Value {
    json!({
        "format": format.format,
        "rate": format.rate,
        "channels": format.channels,
    })
}

fn path_list(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|p| p.display().to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_changed_is_one_json_line() {
        let event = Event {
            seq: 7,
            kind: EventKind::Transport(transport::Event::CurrentChanged {
                track: Some(TrackRef {
                    key: "/tmp/a.wav".to_owned(),
                    title: "A \"quoted\" title".to_owned(),
                    artist: "Artist".to_owned(),
                    album: "Album".to_owned(),
                    duration_s: 1.5,
                    is_local: true,
                    codec: "WAV".to_owned(),
                    sample_rate: 44_100,
                    bits_per_sample: 16,
                    bitrate_kbps: 1_411,
                    album_key: None,
                    artist_key: None,
                }),
            }),
        };
        let line = format_event(&event);
        assert_eq!(line.lines().count(), 1);
        assert!(
            line.starts_with("seq=7 transport.CurrentChanged {"),
            "{line}"
        );
        assert!(line.contains("\"key\":\"/tmp/a.wav\""), "{line}");
        assert!(line.contains("quoted"), "{line}");
    }

    #[test]
    fn shutdown_is_a_line_too() {
        let event = Event {
            seq: 9,
            kind: EventKind::Engine(engine_event::Event::ShutdownComplete),
        };
        assert_eq!(format_event(&event), "seq=9 engine.ShutdownComplete {}");
    }
}
