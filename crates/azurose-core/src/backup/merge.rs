//! Merge rules shared by the import: playlists, smart playlists, play stats and settings.
//!
//! Every merge keeps unknown keys: a local playlist/smart-playlist/profile `extra` key survives
//! unless the incoming object provides the same key.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value};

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

/// Copies every portable settings value with the desktop normalizers/sanitizers. Only keys that
/// the backup actually carries are touched: a field missing from `imported` keeps the local value
/// (an Android backup, for example, has no desktop `PeqProfile`). Device-local fields keep the
/// local value; `LibraryFolders` is never written (it is only a path hint).
pub(super) fn merge_settings(
    dst: &mut AppSettings,
    mut src: AppSettings,
    imported: &Map<String, Value>,
    replace: bool,
) {
    if src.volume.is_finite() {
        src.volume = src.volume.clamp(0.0, 1.0);
    }
    src.library_sort = canonical_library_sort(&src.library_sort).to_owned();
    src.replay_gain = normalize_replay_gain(&src.replay_gain).to_owned();
    src.crossfade_seconds = src.crossfade_seconds.clamp(0, 12);
    src.eq_gains = sanitize_eq_gains(src.eq_gains);
    src.peq_profile = src.peq_profile.sanitized();
    src.library_view = normalize_library_view(&src.library_view).to_owned();

    // A typed field is applied only when the backup names it. The keys come from serde itself
    // (PascalCase renames), so this stays in sync with `AppSettings` instead of duplicating its
    // 40+ field names here. Device-local values and the path hint never travel.
    let Ok(Value::Object(dst_value)) = serde_json::to_value(&*dst) else {
        return;
    };
    let Ok(Value::Object(mut src_value)) = serde_json::to_value(&src) else {
        return;
    };
    if !src.volume.is_finite() {
        src_value.remove("Volume");
    }
    src_value.retain(|key, _| {
        imported.contains_key(key)
            && key != "LibraryFolders"
            && key != "PeqProfiles"
            && key != "RecapSeenMonth"
            && key != "RecapSeenYear"
            && !DEVICE_LOCAL_SETTINGS_KEYS.contains(&key.as_str())
    });
    let mut updated = dst_value;
    for (key, value) in src_value {
        updated.insert(key, value);
    }
    let Ok(mut updated) = serde_json::from_value::<AppSettings>(Value::Object(updated)) else {
        return;
    };

    if imported.contains_key("PeqProfiles") {
        updated.peq_profiles = if replace {
            sanitize_peq_profiles(src.peq_profiles.iter())
        } else {
            let existing = std::mem::take(&mut updated.peq_profiles);
            sanitize_peq_profiles(existing.iter().chain(src.peq_profiles.iter()))
        };
    }
    // Recaps already seen on either device stay seen, also in replace mode (an older backup must
    // not bring back a recap that was dismissed here).
    if src.recap_seen_month > updated.recap_seen_month {
        updated.recap_seen_month = src.recap_seen_month;
    }
    updated.recap_seen_year = updated.recap_seen_year.max(src.recap_seen_year);
    *dst = updated;
}
