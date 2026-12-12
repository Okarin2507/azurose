use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use rayon::prelude::*;

use super::cover_extract::{album_cover_missing, find_and_save_cover};
use super::album_refresh::{AlbumObservations, refresh_album_metadata};
use super::grouping::{AlbumFolders, merge_split_albums, resolve_album};
use super::metadata::{ParseFailure, Parsed, parse_guarded, track_extra};
use super::prune::{collect_missing, prune_tracks};
use super::source::{TrackSource, Walk, source_for};
use super::{
    PrunePolicy, ScanOptions, ScanPhase, ScanProgress, ScanResult, collect_album_cover_candidates,
    path_key,
};
use crate::collections::CollectionsStore;
use crate::covers::delete_unreferenced_covers;
use crate::library::{LibraryError, LibraryStore, SCAN_SCHEMA, SCAN_SCHEMA_KEY, TrackDto};
use crate::paths::CoverPaths;

/// One file due for a (re-)parse.
struct ParseJob {
    source_idx: usize,
    /// The ID the source walked (the canonical path on desktop).
    disk_id: String,
    /// The ID stored in the library (the aliased path when a symlinked root translated it).
    stored_id: String,
    /// The identity key of `stored_id`.
    key: String,
}

/// The identity key of a stored ID: the first source that owns it owns its key rule.
fn key_of(sources: &[&dyn TrackSource], id: &str) -> String {
    source_for(sources, id).map_or_else(|| path_key(id), |source| source.key(id))
}

fn scoped_key_of<'a>(sources: &'a [&'a dyn TrackSource]) -> impl Fn(&str) -> String + 'a {
    move |id: &str| key_of(sources, id)
}

pub(super) fn scan_locked(
    sources: &[&dyn TrackSource],
    walks: &[Walk],
    options: ScanOptions,
    cancel: Option<&AtomicBool>,
    mut progress: Option<&mut (dyn FnMut(ScanProgress) + Send)>,
) -> Result<ScanResult, LibraryError> {
    let mut library = LibraryStore::load_raw_locked()?;
    let mut dirty = false;
    let mut touched: HashSet<String> = HashSet::new();
    let mut mixed: HashSet<String> = HashSet::new();
    let mut detached_covers: Vec<PathBuf> = Vec::new();
    let mut removed_albums = 0usize;

    let merged = merge_split_albums(&mut library, &mut touched, &mut mixed, &mut detached_covers);

    let mut by_path: HashMap<String, (String, usize)> = HashMap::new();
    for (key, album) in &library {
        if let Some(tracks) = &album.tracks {
            for (idx, t) in tracks.iter().enumerate() {
                if let Some(fp) = &t.file_path {
                    by_path
                        .entry(key_of(sources, fp))
                        .or_insert((key.clone(), idx));
                }
            }
        }
    }

    // Map canonical symlinked paths back to any pre-existing symlinked path stored in `library`.
    let mut canon_to_existing: HashMap<String, String> = HashMap::new();
    for walk in walks {
        if walk.aliases.is_empty() {
            continue;
        }
        for (canon_root, raw_root) in &walk.aliases {
            for album in library.values() {
                for t in album.tracks.iter().flatten() {
                    let Some(fp) = t.file_path.as_deref() else {
                        continue;
                    };
                    if let Ok(rel) = Path::new(fp).strip_prefix(raw_root) {
                        let canon = Path::new(canon_root).join(rel);
                        canon_to_existing.insert(
                            key_of(sources, &canon.to_string_lossy()),
                            fp.to_owned(),
                        );
                    }
                }
            }
        }
    }

    let mut to_parse: Vec<ParseJob> = Vec::new();
    let mut changed: HashSet<String> = HashSet::new();
    let mut stamps: HashMap<String, (i64, i64)> = HashMap::new();
    let mut in_scan: HashSet<String> = HashSet::new();
    let mut seen_keys: HashSet<String> = HashSet::new();

    for (si, walk) in walks.iter().enumerate() {
        for entry in &walk.entries {
            let disk_key = key_of(sources, &entry.id);
            let stored_id = canon_to_existing
                .get(&disk_key)
                .cloned()
                .unwrap_or_else(|| entry.id.clone());
            let key_str = key_of(sources, &stored_id);
            // A file reached twice through overlapping inputs (a root and its sub-folder, an
            // explicit file also walked as a directory entry) is parsed once.
            if !seen_keys.insert(key_str.clone()) {
                continue;
            }
            let Some(stamp) = entry.stamp else {
                continue;
            };
            stamps.insert(key_str.clone(), stamp);

            if let Some((album_key, track_idx)) = by_path.get(&key_str) {
                in_scan.insert(album_key.clone());
                if let Some(album) = library.get_mut(album_key)
                    && let Some(tracks) = &mut album.tracks
                    && let Some(track) = tracks.get_mut(*track_idx)
                {
                    // Entries written before the scanner read ReplayGain are re-parsed once.
                    let stale_schema =
                        track.extra.get(SCAN_SCHEMA_KEY).and_then(|v| v.as_u64())
                            != Some(SCAN_SCHEMA);
                    if track.mtime.is_none() || track.size.is_none() {
                        track.mtime = Some(stamp.0);
                        track.size = Some(stamp.1);
                        dirty = true;
                        if options.force || stale_schema {
                            to_parse.push(ParseJob {
                                source_idx: si,
                                disk_id: entry.id.clone(),
                                stored_id,
                                key: key_str.clone(),
                            });
                            changed.insert(key_str);
                        }
                    } else if options.force
                        || stale_schema
                        || track.mtime != Some(stamp.0)
                        || track.size != Some(stamp.1)
                    {
                        to_parse.push(ParseJob {
                            source_idx: si,
                            disk_id: entry.id.clone(),
                            stored_id,
                            key: key_str.clone(),
                        });
                        changed.insert(key_str);
                    }
                }
            } else {
                to_parse.push(ParseJob {
                    source_idx: si,
                    disk_id: entry.id.clone(),
                    stored_id,
                    key: key_str,
                });
            }
        }
    }

    let missing_tracks = collect_missing(&library, &by_path, sources, walks, &seen_keys);
    let safe_count = missing_tracks.safe.len();
    let suspect_count = missing_tracks.suspect.len();
    let key_fn = scoped_key_of(sources);
    let removed = match options.prune {
        PrunePolicy::Never => 0,
        PrunePolicy::Safe => {
            prune_tracks(&mut library, &missing_tracks.safe, &mut touched, &key_fn)
        }
        PrunePolicy::ForceAll => {
            let mut all_gone = missing_tracks.safe;
            all_gone.extend(missing_tracks.suspect);
            prune_tracks(&mut library, &all_gone, &mut touched, &key_fn)
        }
    };

    let mut parsed_results: Vec<Parsed> = Vec::new();
    // Files that opened but whose tags cannot be read (source identity keys).
    let mut unparseable: HashSet<String> = HashSet::new();
    if !to_parse.is_empty() {
        let total = to_parse.len();
        if let Some(cb) = progress.as_deref_mut() {
            cb(ScanProgress {
                phase: ScanPhase::Scanning,
                scanned: 0,
                total,
                current_file: String::new(),
            });
        }
        let threads = options
            .max_threads
            .unwrap_or_else(|| {
                std::thread::available_parallelism()
                    .map(|n| n.get())
                    .unwrap_or(4)
                    .min(4)
            })
            .max(1);
        let _parse_span = tracing::debug_span!("scanner_parse", files = total).entered();
        let done = AtomicUsize::new(0);
        let last_emit = Mutex::new(Instant::now());
        let cb_lock = progress.as_deref_mut().map(Mutex::new);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .map_err(std::io::Error::other)?;
        let outcomes: Vec<(String, Result<Parsed, ParseFailure>)> = pool.install(|| {
            to_parse
                .par_iter()
                .filter_map(|job| {
                    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                        return None;
                    }
                    let res = parse_guarded(
                        sources[job.source_idx],
                        &job.disk_id,
                        &job.stored_id,
                        &job.key,
                    );
                    let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if let Some(ref lock) = cb_lock
                        && (n == total || n.is_multiple_of(16))
                        && let Ok(mut t) = last_emit.try_lock()
                        && (n == total || t.elapsed() >= Duration::from_millis(80))
                    {
                        *t = Instant::now();
                        if let Ok(mut cb) = lock.lock() {
                            cb(ScanProgress {
                                phase: ScanPhase::Scanning,
                                scanned: n,
                                total,
                                current_file: job.stored_id.clone(),
                            });
                        }
                    }
                    Some((job.key.clone(), res))
                })
                .collect()
        });
        for (low, outcome) in outcomes {
            match outcome {
                Ok(parsed) => parsed_results.push(parsed),
                Err(ParseFailure::Unparseable) => {
                    unparseable.insert(low);
                }
                // The file could not be opened (a race with a delete, a permission blip, a SAF
                // provider without an opener): it may well parse next time, so nothing is recorded.
                Err(ParseFailure::Unavailable) => {}
            }
        }
    }

    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return Ok(ScanResult {
            cancelled: true,
            ..ScanResult::default()
        });
    }

    // A file that was due for a re-parse and opened, but whose tags cannot be read (corrupt), must
    // not be retried on every scan: record the stamp and schema so it waits for the file to change.
    // Files that could not even be opened are left alone and retried.
    if !changed.is_empty() {
        for low in changed.iter().filter(|low| unparseable.contains(*low)) {
            let Some((album_key, _)) = by_path.get(low) else {
                continue;
            };
            let stamp = stamps.get(low).copied();
            let Some(tracks) = library.get_mut(album_key).and_then(|a| a.tracks.as_mut()) else {
                continue;
            };
            for t in tracks.iter_mut().filter(|t| {
                t.file_path
                    .as_deref()
                    .is_some_and(|fp| key_fn(fp) == *low)
            }) {
                t.extra.insert(
                    SCAN_SCHEMA_KEY.to_owned(),
                    serde_json::Value::from(SCAN_SCHEMA),
                );
                if let Some((m, s)) = stamp {
                    t.mtime = Some(m);
                    t.size = Some(s);
                }
                dirty = true;
            }
        }
    }

    let _apply_span =
        tracing::debug_span!("scanner_apply", parsed = parsed_results.len()).entered();
    parsed_results.sort_by_cached_key(|a| a.key.clone());

    let mut folder_cache: HashMap<String, AlbumFolders> = HashMap::new();
    let mut picture_source: HashMap<String, String> = HashMap::new();
    let mut added = 0usize;
    let mut updated = 0usize;
    let mut new_albums = 0usize;
    let mut added_paths: Vec<PathBuf> = Vec::new();
    let mut updated_paths: Vec<PathBuf> = Vec::new();
    let now_ms = crate::now_ms();

    let mut known_paths: HashSet<String> = HashSet::new();
    for album in library.values() {
        for t in album.tracks.iter().flatten() {
            if let Some(fp) = &t.file_path {
                known_paths.insert(key_of(sources, fp));
            }
        }
    }

    // Track per-album metadata observed during this scan so tag edits refresh album year/artist/album_artist.
    let mut edited_albums: HashSet<String> = HashSet::new();
    let mut parsed_years: HashMap<String, Vec<i32>> = HashMap::new();
    let mut parsed_album_artists: HashMap<String, Vec<Option<String>>> = HashMap::new();

    for r in parsed_results {
        let low = r.key.clone();
        let mut is_update = false;
        let mut old_slot: Option<(String, usize)> = None;
        let mut old_extra = None;
        if changed.contains(&low)
            && let Some((old_key, _)) = by_path.get(&low).cloned()
            && let Some(old_album) = library.get_mut(&old_key)
            && let Some(tracks) = &mut old_album.tracks
        {
            if let Some(pos) = tracks
                .iter()
                .position(|t| t.file_path.as_deref().is_some_and(|fp| key_fn(fp) == low))
            {
                old_slot = Some((old_key.clone(), pos));
                old_extra = Some(tracks[pos].extra.clone());
            }
            tracks.retain(|t| t.file_path.as_deref().is_none_or(|fp| key_fn(fp) != low));
            folder_cache.remove(&old_key);
            touched.insert(old_key.clone());
            edited_albums.insert(old_key);
            known_paths.remove(&low);
            is_update = true;
        }

        let (key, created) = resolve_album(&mut library, &mut folder_cache, &by_path, &r, now_ms);
        if created {
            new_albums += 1;
        }
        if is_update {
            edited_albums.insert(key.clone());
        }
        parsed_years.entry(key.clone()).or_default().push(r.year);
        parsed_album_artists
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

        let track_path = PathBuf::from(&r.id);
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
        let tracks = album.tracks.get_or_insert_with(Vec::new);
        match old_slot {
            Some((old_key, pos)) if old_key == key => tracks.insert(pos.min(tracks.len()), track),
            _ => tracks.push(track),
        }
        folder_cache
            .entry(key.clone())
            .or_insert_with(|| AlbumFolders::from_album(album))
            .add(&r.id);
        known_paths.insert(low);
        touched.insert(key.clone());
        in_scan.insert(key);
        if is_update {
            updated += 1;
            updated_paths.push(track_path);
        } else {
            added += 1;
            added_paths.push(track_path);
        }
    }

    let observations = AlbumObservations {
        edited: edited_albums,
        years: parsed_years,
        album_artists: parsed_album_artists,
    };
    refresh_album_metadata(&mut library, &touched, &mut mixed, &observations);

    if options.prune != PrunePolicy::Never {
        for (key, album) in &library {
            if album.tracks.as_ref().is_none_or(|t| t.is_empty()) {
                touched.insert(key.clone());
            }
        }
    }

    for key in &touched {
        let empty = library
            .get(key)
            .is_some_and(|a| a.tracks.as_ref().is_none_or(|t| t.is_empty()));
        if empty {
            if let Some(removed_album) = library.shift_remove(key) {
                removed_albums += 1;
                collect_album_cover_candidates(key, &removed_album, &mut detached_covers);
            }
            continue;
        }
        if let Some(album) = library.get_mut(key)
            && let Some(tracks) = &mut album.tracks
        {
            tracks.sort_by(|a, b| {
                let da = if a.disc_number <= 0 { 1 } else { a.disc_number };
                let db = if b.disc_number <= 0 { 1 } else { b.disc_number };
                da.cmp(&db).then_with(|| {
                    a.track_number
                        .unwrap_or(0)
                        .cmp(&b.track_number.unwrap_or(0))
                })
            });
        }
    }

    let needing: Vec<String> = in_scan
        .into_iter()
        .filter(|k| {
            library
                .get(k)
                .is_some_and(|a| options.resync_covers || album_cover_missing(a))
        })
        .collect();
    let mut covers = 0usize;
    let mut cancelled_in_covers = false;
    let mut cover_dedup_cache: HashMap<[u8; 32], String> = HashMap::new();
    let total_covers = needing.len();
    for (i, key) in needing.into_iter().enumerate() {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            cancelled_in_covers = true;
            break;
        }
        if let Some(cb) = progress.as_deref_mut() {
            cb(ScanProgress {
                phase: ScanPhase::Covers,
                scanned: i,
                total: total_covers,
                current_file: key.clone(),
            });
        }
        let pic_src = picture_source.get(&key).map(String::as_str);
        if let Some(album) = library.get(&key)
            && let Some((thumb, full)) =
                find_and_save_cover(album, pic_src, sources, &mut cover_dedup_cache)
            && let Some(album_mut) = library.get_mut(&key)
        {
            let new_thumb_local = CoverPaths::to_local_path(Some(&thumb));
            let new_full_local = CoverPaths::to_local_path(Some(&full));
            if let Some(old) = CoverPaths::to_local_path(album_mut.cover_art.as_deref())
                && new_thumb_local.as_ref() != Some(&old)
            {
                detached_covers.push(old);
            }
            if let Some(old) = CoverPaths::to_local_path(album_mut.cover_art_full.as_deref())
                && new_full_local.as_ref() != Some(&old)
            {
                detached_covers.push(old);
            }
            if album_mut.cover_art.as_deref() != Some(thumb.as_str())
                || album_mut.cover_art_full.as_deref() != Some(full.as_str())
            {
                dirty = true;
            }
            album_mut.cover_art = Some(thumb);
            album_mut.cover_art_full = Some(full);
            covers += 1;
        }
    }

    let result = ScanResult {
        added_tracks: added,
        new_albums,
        covers,
        updated_tracks: updated,
        removed_tracks: removed,
        removed_albums,
        missing_tracks: safe_count,
        suspect_tracks: suspect_count,
        merged_albums: merged,
        added_paths,
        updated_paths,
        cancelled: cancelled_in_covers,
    };
    if !mixed.is_empty() || !observations.edited.is_empty() {
        dirty = true;
    }
    if result.changed() || dirty {
        LibraryStore::save_raw(&library)?;
        if !detached_covers.is_empty() {
            let collections = CollectionsStore::load();
            delete_unreferenced_covers(&detached_covers, &library, &collections);
        }
    }
    Ok(result)
}
