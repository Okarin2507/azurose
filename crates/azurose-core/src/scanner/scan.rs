use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use rayon::prelude::*;

use super::adopt::adopt_stored_ids;
use super::album_refresh::{AlbumObservations, refresh_album_metadata};
use super::apply::{ApplyContext, apply_parsed};
use super::cover_extract::{FolderImageCache, album_cover_missing, find_and_save_cover};
use super::grouping::merge_split_albums;
use super::metadata::{ParseFailure, Parsed, parse_guarded};
use super::paths::{AUDIO_EXTENSIONS, collect_album_cover_candidates};
use super::prune::{collect_missing, prune_tracks};
use super::source::{DirectoryWalker, RootWalker, TrackSource, Walk, key_of};
use super::types::{PrunePolicy, ScanOptions, ScanPhase, ScanProgress, ScanResult};
use crate::collections::CollectionsStore;
use crate::covers::delete_unreferenced_covers;
use crate::library::{LibraryError, LibraryStore, SCAN_SCHEMA, SCAN_SCHEMA_KEY};
use crate::paths::CoverPaths;

pub struct Scanner;

impl Scanner {
    pub fn is_audio_file(path: &Path) -> bool {
        path.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| AUDIO_EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
    }

    pub fn discover(paths: &[PathBuf]) -> Vec<PathBuf> {
        let walker = DirectoryWalker::new(paths.to_vec());
        walker
            .walk(&|| false)
            .entries
            .into_iter()
            .map(|entry| PathBuf::from(entry.id))
            .collect()
    }

    /// Scans real folders and iOS `root:` folders. Kept as the 1.x entry point: it builds the
    /// walkers and scans them.
    pub fn scan(
        input_paths: &[PathBuf],
        options: ScanOptions,
        cancel: Option<&AtomicBool>,
        progress: Option<&mut (dyn FnMut(ScanProgress) + Send)>,
    ) -> Result<ScanResult, LibraryError> {
        let _span = tracing::debug_span!("scanner_scan", roots = input_paths.len()).entered();
        let roots = RootWalker::new(input_paths);
        let walker = DirectoryWalker::new(input_paths.to_vec());
        Self::scan_sources(&[&roots, &walker], options, cancel, progress)
    }

    /// Scans any combination of [`TrackSource`]s into the library (Android: folders + MediaStore +
    /// SAF trees). Sources are consulted in order; the first source that owns an ID answers its
    /// key, playback URI and I/O.
    pub fn scan_sources(
        sources: &[&dyn TrackSource],
        options: ScanOptions,
        cancel: Option<&AtomicBool>,
        mut progress: Option<&mut (dyn FnMut(ScanProgress) + Send)>,
    ) -> Result<ScanResult, LibraryError> {
        if let Some(cb) = progress.as_deref_mut() {
            cb(ScanProgress {
                phase: ScanPhase::Discovering,
                scanned: 0,
                total: 0,
                current_file: "Discovering files...".to_owned(),
            });
        }

        let cancelled = || cancel.is_some_and(|c| c.load(Ordering::Relaxed));
        let walks: Vec<Walk> = sources.iter().map(|source| source.walk(&cancelled)).collect();
        if cancelled() {
            return Ok(ScanResult {
                cancelled: true,
                ..ScanResult::default()
            });
        }

        let _guard = LibraryStore::write_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        scan_locked(sources, &walks, options, cancel, progress)
    }
}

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
fn scoped_key_of<'a>(sources: &'a [&'a dyn TrackSource]) -> impl Fn(&str) -> String + 'a {
    move |id: &str| key_of(sources, id)
}

fn scan_locked(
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

    let renamed = adopt_stored_ids(&mut library, sources, &mut touched);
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
                        let canon = if super::source::is_root_id(canon_root) {
                            let rel_str = rel.to_string_lossy().replace('\\', "/");
                            format!("{}/{rel_str}", canon_root.trim_end_matches('/'))
                        } else {
                            Path::new(canon_root).join(rel).to_string_lossy().into_owned()
                        };
                        canon_to_existing.insert(key_of(sources, &canon), fp.to_owned());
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
        let process_job = |job: &ParseJob| {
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
        };
        let outcomes: Vec<(String, Result<Parsed, ParseFailure>)> =
            if to_parse.len() <= 2 || threads == 1 {
                to_parse.iter().filter_map(process_job).collect()
            } else {
                let pool = rayon::ThreadPoolBuilder::new()
                    .num_threads(threads)
                    .build()
                    .map_err(std::io::Error::other)?;
                pool.install(|| to_parse.par_iter().filter_map(process_job).collect())
            };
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

    let mut folder_cache = HashMap::new();
    let mut picture_source: HashMap<String, String> = HashMap::new();
    let now_ms = crate::now_ms();

    let mut known_paths: HashSet<String> = HashSet::new();
    for album in library.values() {
        for t in album.tracks.iter().flatten() {
            if let Some(fp) = &t.file_path {
                known_paths.insert(key_of(sources, fp));
            }
        }
    }

    // Album-level metadata observed during this scan, so tag edits refresh the album year/artist.
    let mut observations = AlbumObservations::default();
    let applied = apply_parsed(
        ApplyContext {
            library: &mut library,
            folder_cache: &mut folder_cache,
            by_path: &by_path,
            changed: &changed,
            stamps: &stamps,
            sources,
            now_ms,
            touched: &mut touched,
            in_scan: &mut in_scan,
            known_paths: &mut known_paths,
            observations: &mut observations,
            picture_source: &mut picture_source,
        },
        parsed_results,
    );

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
    let mut folder_image_cache = FolderImageCache::new();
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
            && let Some((thumb, full)) = find_and_save_cover(
                album,
                pic_src,
                sources,
                &mut cover_dedup_cache,
                &mut folder_image_cache,
            )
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
        added_tracks: applied.added,
        new_albums: applied.new_albums,
        covers,
        updated_tracks: applied.updated,
        removed_tracks: removed,
        removed_albums,
        missing_tracks: safe_count,
        suspect_tracks: suspect_count,
        merged_albums: merged,
        renamed_tracks: renamed,
        added_ids: applied.added_ids,
        updated_ids: applied.updated_ids,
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
