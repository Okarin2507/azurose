//! Applying one parse batch to the library.
//!
//! Re-parsed tracks are pulled out of their old albums in one batch: one `retain` per album and one
//! [`AlbumFolders`] rebuild per album, done before the removal so re-added siblings still see its
//! folders. This replaces a `position` + `retain` + `AlbumFolders::from_album` per track, which was
//! O(k²) per album. Tracks that resolve back into their old album are reinserted at their old
//! positions, in position order, so a re-parsed track keeps its slot.

use std::collections::{HashMap, HashSet};

use super::album_refresh::AlbumObservations;
use super::grouping::{AlbumFolders, resolve_album};
use super::metadata::{Parsed, track_extra};
use super::source::{TrackSource, key_of, source_for};
use crate::library::{LibraryMap, TrackDto};

/// Counters and the opaque track IDs (ADR 0002) of one apply batch.
#[derive(Default)]
pub(super) struct AppliedBatch {
    pub added: usize,
    pub updated: usize,
    pub new_albums: usize,
    pub added_ids: Vec<String>,
    pub updated_ids: Vec<String>,
}

/// Everything the apply stage reads or updates besides the parsed results themselves.
pub(super) struct ApplyContext<'a> {
    pub library: &'a mut LibraryMap,
    pub folder_cache: &'a mut HashMap<String, AlbumFolders>,
    pub by_path: &'a HashMap<String, (String, usize)>,
    /// Identity keys the scan scheduled for a re-parse.
    pub changed: &'a HashSet<String>,
    pub stamps: &'a HashMap<String, (i64, i64)>,
    pub sources: &'a [&'a dyn TrackSource],
    pub now_ms: i64,
    pub touched: &'a mut HashSet<String>,
    pub in_scan: &'a mut HashSet<String>,
    pub known_paths: &'a mut HashSet<String>,
    pub observations: &'a mut AlbumObservations,
    pub picture_source: &'a mut HashMap<String, String>,
}

/// Where a pulled-out track used to be.
struct RemovedSlot {
    old_album: String,
    position: usize,
    extra: serde_json::Map<String, serde_json::Value>,
}

/// Applies one sorted-parse batch, refreshing album metadata observations as tracks are added.
pub(super) fn apply_parsed(ctx: ApplyContext<'_>, mut parsed: Vec<Parsed>) -> AppliedBatch {
    let ApplyContext {
        library,
        folder_cache,
        by_path,
        changed,
        stamps,
        sources,
        now_ms,
        touched,
        in_scan,
        known_paths,
        observations,
        picture_source,
    } = ctx;
    let key_fn = |id: &str| key_of(sources, id);

    parsed.sort_by_cached_key(|a| a.key.clone());

    // Group the re-parsed keys by their old album, then pull them out with one pass per album.
    let mut reparsed: HashMap<String, HashSet<String>> = HashMap::new();
    for r in &parsed {
        if changed.contains(&r.key)
            && let Some((old_key, _)) = by_path.get(&r.key)
        {
            reparsed
                .entry(old_key.clone())
                .or_default()
                .insert(r.key.clone());
        }
    }
    let mut reparsed_lows: HashSet<String> = HashSet::new();
    let mut slots: HashMap<String, RemovedSlot> = HashMap::new();
    for (old_key, lows) in &reparsed {
        let Some(old_album) = library.get_mut(old_key) else {
            continue;
        };
        folder_cache.insert(old_key.clone(), AlbumFolders::from_album(old_album));
        if let Some(tracks) = &mut old_album.tracks {
            for (position, track) in tracks.iter().enumerate() {
                let Some(fp) = track.file_path.as_deref() else {
                    continue;
                };
                let low = key_fn(fp);
                if lows.contains(&low) {
                    slots.insert(
                        low,
                        RemovedSlot {
                            old_album: old_key.clone(),
                            position,
                            extra: track.extra.clone(),
                        },
                    );
                }
            }
            tracks.retain(|t| {
                t.file_path
                    .as_deref()
                    .is_none_or(|fp| !lows.contains(&key_fn(fp)))
            });
        }
        touched.insert(old_key.clone());
        observations.edited.insert(old_key.clone());
        for low in lows {
            known_paths.remove(low);
        }
        reparsed_lows.extend(lows.iter().cloned());
    }

    let mut batch = AppliedBatch::default();
    // Tracks that resolve back into their old album and keep their slot; inserted after the loop in
    // old-position order so the batch never shifts a slot it has not restored yet.
    let mut pending_slots: HashMap<String, Vec<(usize, TrackDto)>> = HashMap::new();
    for r in parsed {
        let low = r.key.clone();
        let is_update = reparsed_lows.contains(&low);
        let slot = slots.remove(&low);
        let old_extra = slot.as_ref().map(|slot| slot.extra.clone());
        let old_slot = slot.map(|slot| (slot.old_album, slot.position));
        let (key, created) = resolve_album(library, folder_cache, by_path, &r, now_ms);
        if created {
            batch.new_albums += 1;
        }
        if is_update {
            observations.edited.insert(key.clone());
        }
        observations
            .years
            .entry(key.clone())
            .or_default()
            .push(r.year);
        observations
            .album_artists
            .entry(key.clone())
            .or_default()
            .push(r.album_artist.clone());

        if r.has_picture && !picture_source.contains_key(&key) {
            picture_source.insert(key.clone(), r.id.clone());
        }

        let album = library.get_mut(&key).expect("album just resolved");
        if known_paths.contains(&low) {
            continue;
        }

        let stamp = stamps.get(&low).copied();
        let track = TrackDto {
            id: Some(r.id.clone()),
            title: Some(r.title),
            artist: Some(r.artist),
            album: Some(key.clone()),
            duration: r.duration,
            file_path: Some(r.id.clone()),
            src: source_for(sources, &r.id).and_then(|source| source.play_uri(&r.id)),
            track_number: Some(r.track_number),
            disc_number: if r.disc_number <= 0 { 1 } else { r.disc_number },
            codec: Some(r.codec),
            sample_rate: r.sample_rate,
            bits_per_sample: r.bits_per_sample,
            channels: r.channels,
            mtime: stamp.map(|s| s.0),
            size: stamp.map(|s| s.1),
            extra: track_extra(old_extra, &r.replay_gain),
        };
        match old_slot {
            Some((old_album, position)) if old_album == key => {
                pending_slots
                    .entry(key.clone())
                    .or_default()
                    .push((position, track));
            }
            _ => album.tracks.get_or_insert_with(Vec::new).push(track),
        }
        folder_cache
            .entry(key.clone())
            .or_insert_with(|| AlbumFolders::from_album(album))
            .add(&r.id);
        known_paths.insert(low);
        touched.insert(key.clone());
        in_scan.insert(key);
        if is_update {
            batch.updated += 1;
            batch.updated_ids.push(r.id);
        } else {
            batch.added += 1;
            batch.added_ids.push(r.id);
        }
    }

    for (key, mut pending) in pending_slots {
        pending.sort_by_key(|(position, _)| *position);
        if let Some(tracks) = library
            .get_mut(&key)
            .and_then(|album| album.tracks.as_mut())
        {
            for (position, track) in pending {
                tracks.insert(position.min(tracks.len()), track);
            }
        }
    }
    batch
}
