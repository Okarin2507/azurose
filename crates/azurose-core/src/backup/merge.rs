//! Merge rules shared by the import: playlists, smart playlists, play stats and settings.
//!
//! Every merge keeps unknown keys: a local playlist/smart-playlist/profile `extra` key survives
//! unless the incoming object provides the same key.

use std::collections::{HashMap, HashSet};

use crate::collections::{PlaylistData, SmartPlaylistData};
use crate::peq::sanitize_peq_profiles;
use crate::playlist_io::{claim_next_id, dedupe_preserving_order};
use crate::settings::{
    AppSettings, canonical_library_sort, normalize_library_view, normalize_replay_gain,
    sanitize_eq_gains,
};
use crate::stats::PlayStat;

use super::DEVICE_LOCAL_SETTINGS_KEYS;

fn names_compatible(existing_name: &str, imported_name: &str) -> bool {
    let existing = existing_name.trim();
    existing.is_empty() || existing.eq_ignore_ascii_case(imported_name.trim())
}

pub(super) fn merge_playlists(
    existing: &mut Vec<PlaylistData>,
    imported: Vec<PlaylistData>,
    old_replaced_covers: &mut Vec<String>,
) {
    let mut used_ids: HashSet<i64> = existing.iter().map(|playlist| playlist.id).collect();
    for mut imported in imported {
        if imported.id != 0
            && let Some(current) = existing.iter_mut().find(|playlist| {
                playlist.id == imported.id && names_compatible(&playlist.name, &imported.name)
            })
        {
            current.track_ids = dedupe_preserving_order(
                current.track_ids.iter().cloned().chain(imported.track_ids),
            );
            if current.name.trim().is_empty() && !imported.name.trim().is_empty() {
                current.name = imported.name;
            }
            if let Some(new_cover) = imported.cover_art
                && let Some(previous) = current.cover_art.replace(new_cover.clone())
                && previous != new_cover
            {
                old_replaced_covers.push(previous);
            }
            for (key, value) in imported.extra {
                current.extra.insert(key, value);
            }
            continue;
        }
        imported.id = claim_next_id(&mut used_ids, imported.id);
        existing.push(imported);
    }
}

pub(super) fn merge_smart_playlists(
    existing: &mut Vec<SmartPlaylistData>,
    imported: Vec<SmartPlaylistData>,
) {
    let mut used_ids: HashSet<i64> = existing.iter().map(|playlist| playlist.id).collect();
    for mut imported in imported {
        if imported.id != 0
            && let Some(current) = existing.iter_mut().find(|playlist| {
                playlist.id == imported.id && names_compatible(&playlist.name, &imported.name)
            })
        {
            // Keep local unknown keys and let the incoming object win on conflicts.
            let mut merged_extra = std::mem::take(&mut current.extra);
            for (key, value) in imported.extra {
                merged_extra.insert(key, value);
            }
            imported.extra = merged_extra;
            *current = imported;
            continue;
        }
        imported.id = claim_next_id(&mut used_ids, imported.id);
        existing.push(imported);
    }
}

pub(super) fn build_stats_ci_index(map: &HashMap<String, PlayStat>) -> HashMap<String, String> {
    let mut index = HashMap::with_capacity(map.len());
    for key in map.keys() {
        index
            .entry(key.to_lowercase())
            .or_insert_with(|| key.clone());
    }
    index
}

pub(super) fn merge_stat_entry_indexed(
    map: &mut HashMap<String, PlayStat>,
    ci_index: &mut HashMap<String, String>,
    dst_id: String,
    incoming: PlayStat,
) {
    if let Some(entry) = map.get_mut(&dst_id) {
        entry.count = entry.count.max(incoming.count);
        entry.last = entry.last.max(incoming.last);
        return;
    }
    let low = dst_id.to_lowercase();
    if let Some(existing_key) = ci_index.get(&low)
        && let Some(entry) = map.get_mut(existing_key)
    {
        entry.count = entry.count.max(incoming.count);
        entry.last = entry.last.max(incoming.last);
        return;
    }
    ci_index.insert(low, dst_id.clone());
    map.insert(dst_id, incoming);
}

/// Copies every portable settings value with the desktop normalizers/sanitizers. Device-local
/// fields keep the local value; `LibraryFolders` is never written (it is only a path hint).
pub(super) fn merge_settings(dst: &mut AppSettings, src: AppSettings, replace: bool) {
    dst.volume = if src.volume.is_finite() {
        src.volume.clamp(0.0, 1.0)
    } else {
        dst.volume
    };
    dst.library_sort = canonical_library_sort(&src.library_sort).to_owned();
    dst.replay_gain = normalize_replay_gain(&src.replay_gain).to_owned();
    dst.crossfade_seconds = src.crossfade_seconds.clamp(0, 12);
    dst.eq_enabled = src.eq_enabled;
    dst.eq_preset = src.eq_preset;
    dst.eq_gains = sanitize_eq_gains(src.eq_gains);
    dst.peq_profile = src.peq_profile.sanitized();
    dst.peq_profiles = if replace {
        sanitize_peq_profiles(src.peq_profiles.iter())
    } else {
        let existing = std::mem::take(&mut dst.peq_profiles);
        sanitize_peq_profiles(existing.iter().chain(src.peq_profiles.iter()))
    };
    dst.scan_on_startup = src.scan_on_startup;
    dst.auto_replay_gain = src.auto_replay_gain;
    dst.listening_stats = src.listening_stats;
    dst.recap_popups = src.recap_popups;
    // Recaps already seen on either device stay seen, also in replace mode (an older backup must
    // not bring back a recap that was dismissed here).
    if src.recap_seen_month > dst.recap_seen_month {
        dst.recap_seen_month = src.recap_seen_month;
    }
    dst.recap_seen_year = dst.recap_seen_year.max(src.recap_seen_year);
    dst.accent_from_cover = src.accent_from_cover;
    dst.color_scheme = src.color_scheme;
    dst.library_view = normalize_library_view(&src.library_view).to_owned();
    dst.sidebar_visible = src.sidebar_visible;
    dst.enable_animations = src.enable_animations;
    dst.enable_discord_rpc = src.enable_discord_rpc;
    dst.discord_client_id = src.discord_client_id;
    dst.discord_fetch_artwork = src.discord_fetch_artwork;
    dst.artwork_itunes = src.artwork_itunes;
    dst.artwork_deezer = src.artwork_deezer;
    dst.artwork_musicbrainz = src.artwork_musicbrainz;
    dst.artwork_discogs = src.artwork_discogs;
    dst.artist_deezer = src.artist_deezer;
    dst.artist_netease = src.artist_netease;
    dst.artist_theaudiodb = src.artist_theaudiodb;
    dst.artist_fanart = src.artist_fanart;
    dst.artist_discogs = src.artist_discogs;
    dst.lyrics_lrclib = src.lyrics_lrclib;
    dst.lyrics_netease = src.lyrics_netease;
    dst.lyrics_kugou = src.lyrics_kugou;
    dst.lyrics_ovh = src.lyrics_ovh;
    dst.ytm_enabled = src.ytm_enabled;
    dst.ytm_quality = src.ytm_quality;
    dst.ytm_autoplay_radio = src.ytm_autoplay_radio;
    dst.ytm_discord_button = src.ytm_discord_button;
    dst.ytm_connect_banner_dismissed = src.ytm_connect_banner_dismissed;
    dst.ytm_video_max_height = src.ytm_video_max_height;
    dst.ytm_video_panel_hidden = src.ytm_video_panel_hidden;
    dst.ytm_video_panel_hint_shown = src.ytm_video_panel_hint_shown;
    // Untyped keys (desktop-only options and older builds' fields) travel, minus every
    // device-local key (tokens included).
    for (key, value) in src.extra {
        if !DEVICE_LOCAL_SETTINGS_KEYS.contains(&key.as_str()) {
            dst.extra.insert(key, value);
        }
    }
}
