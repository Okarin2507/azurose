//! Post-scan remap of stored foreign track IDs, and the saved backup source roots.
//!
//! The engine (P3) calls [`remap_stored_collections`], [`remap_stored_stats`] and
//! [`remap_stored_listens`] after a scan with a mapper built from the current library and
//! [`saved_backup_source_roots`]. An ID counts as already local only when it is byte-identical to
//! a library ID; a case-only match is rewritten to the local spelling.

use serde_json::Value;

use crate::collections::CollectionsData;
use crate::listens::Listen;
use crate::playlist_io::{MapOutcome, TrackPathMapper, dedupe_preserving_order};
use crate::settings::AppSettings;
use crate::stats::{PlayStat, PlayStats};

use super::MAX_SAVED_SOURCE_ROOTS;
use super::merge::{build_stats_ci_index, merge_stat_entry_indexed};

/// The local spelling when `raw_id` must be rewritten, else `None`.
fn local_rewrite(mapper: &TrackPathMapper, raw_id: &str) -> Option<String> {
    match mapper.map_id(raw_id) {
        // A case-only (or file_path-to-ID) match still needs the ID written to local spelling.
        MapOutcome::Exact(local) if local != raw_id => Some(local),
        MapOutcome::Remapped(local) => Some(local),
        _ => None,
    }
}

/// Remaps any non-local stored track IDs in `collections` against the current library.
/// Returns how many references changed.
pub fn remap_stored_collections(
    collections: &mut CollectionsData,
    mapper: &TrackPathMapper,
) -> usize {
    let mut remapped = 0usize;
    let mut changed_liked = false;
    let new_liked: Vec<String> = collections
        .liked
        .iter()
        .map(|id| {
            if let Some(local) = local_rewrite(mapper, id) {
                changed_liked = true;
                remapped += 1;
                local
            } else {
                id.clone()
            }
        })
        .collect();
    if changed_liked {
        collections.liked = dedupe_preserving_order(new_liked.into_iter());
    }
    for playlist in &mut collections.playlists {
        let mut changed_playlist = false;
        let new_ids: Vec<String> = playlist
            .track_ids
            .iter()
            .map(|id| {
                if let Some(local) = local_rewrite(mapper, id) {
                    changed_playlist = true;
                    remapped += 1;
                    local
                } else {
                    id.clone()
                }
            })
            .collect();
        if changed_playlist {
            playlist.track_ids = dedupe_preserving_order(new_ids.into_iter());
        }
    }
    remapped
}

/// Remaps the optional track IDs of parsed listens against the current library. Only `Remapped`
/// and case-only matches are rewritten, like [`remap_stored_collections`]; listens without an ID
/// and unmatched IDs are left alone. The engine takes the `ListenHistory` snapshot, runs this on
/// its listens, and hands the result back through `ListenHistory::replace`. Returns how many
/// listens changed.
pub fn remap_stored_listens(listens: &mut [Listen], mapper: &TrackPathMapper) -> usize {
    let mut remapped = 0usize;
    for listen in listens {
        let Some(id) = &listen.id else {
            continue;
        };
        if let Some(local) = local_rewrite(mapper, id) {
            listen.id = Some(local);
            remapped += 1;
        }
    }
    remapped
}

/// Remaps any non-local track IDs in `stats` against the current library in O(n), merging
/// collisions with `max(Count)`/`max(Last)`. Returns how many stat keys were remapped.
pub fn remap_stored_stats(stats: &mut PlayStats, mapper: &TrackPathMapper) -> usize {
    let to_remap: Vec<(String, String)> = stats
        .tracks
        .keys()
        .filter_map(|id| local_rewrite(mapper, id).map(|local| (id.clone(), local)))
        .collect();
    if to_remap.is_empty() {
        return 0;
    }
    let count = to_remap.len();
    let mut moved: Vec<(String, PlayStat)> = Vec::with_capacity(count);
    for (old_key, new_key) in to_remap {
        if let Some(stat) = stats.tracks.remove(&old_key) {
            moved.push((new_key, stat));
        }
    }
    let mut ci_index = build_stats_ci_index(&stats.tracks);
    for (new_key, stat) in moved {
        merge_stat_entry_indexed(&mut stats.tracks, &mut ci_index, new_key, stat);
    }
    stats.invalidate_index();
    count
}

/// The backup source roots remembered in the settings, in insertion order (oldest first).
pub fn saved_backup_source_roots(settings: &AppSettings) -> Vec<String> {
    settings
        .extra
        .get(crate::settings::KEY_BACKUP_SOURCE_ROOTS)
        .and_then(Value::as_array)
        .map(|roots| {
            roots
                .iter()
                .filter_map(|value| value.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// Appends the new roots (trimmed, deduplicated) and keeps the newest
/// [`MAX_SAVED_SOURCE_ROOTS`].
pub(crate) fn append_backup_source_roots(settings: &mut AppSettings, new_roots: &[String]) {
    let mut roots = saved_backup_source_roots(settings);
    for root in new_roots {
        let trimmed = root.trim();
        if !trimmed.is_empty() && !roots.iter().any(|existing| existing == trimmed) {
            roots.push(trimmed.to_owned());
        }
    }
    if roots.len() > MAX_SAVED_SOURCE_ROOTS {
        let drop_count = roots.len() - MAX_SAVED_SOURCE_ROOTS;
        roots.drain(..drop_count);
    }
    settings.extra.insert(
        crate::settings::KEY_BACKUP_SOURCE_ROOTS.to_owned(),
        Value::Array(roots.into_iter().map(Value::String).collect()),
    );
}
