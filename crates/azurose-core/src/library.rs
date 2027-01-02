use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use indexmap::IndexMap;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use thiserror::Error;

use crate::collections::CollectionsStore;
use crate::covers::{delete_unreferenced_covers, delete_unreferenced_covers_with_extra};
use crate::json_store::{
    LoadStatus, load_with_backup_reader, load_with_backup_reader_locked, save_atomic_writer,
};
use crate::models::{Album, ReplayGain, Track, UNKNOWN_ALBUM, UNKNOWN_ARTIST};
use crate::paths::CoverPaths;
use crate::scanner::{collect_album_cover_candidates, file_stamp, path_key};

#[derive(Debug, Error)]
pub enum LibraryError {
    #[error("I/O error accessing library.json: {0}")]
    Io(#[from] std::io::Error),
    #[error(
        "library.json is damaged and there is no usable backup. It was copied to library.json.corrupt; remove library.json to start a new library."
    )]
    Corrupt,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumDto {
    pub name: Option<String>,
    pub artist: Option<String>,
    pub cover_art: Option<String>,
    pub cover_art_full: Option<String>,
    pub year: i32,
    pub added_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub album_artist: Option<String>,
    pub tracks: Option<Vec<TrackDto>>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackDto {
    pub id: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration: f64,
    pub file_path: Option<String>,
    pub src: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_number: Option<i32>,
    pub disc_number: i32,
    pub codec: Option<String>,
    pub sample_rate: i32,
    pub bits_per_sample: i32,
    pub channels: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mtime: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<i64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Preserves the insertion order of keys in `library.json` (ties in "Recently added" depend on it).
pub type LibraryMap = IndexMap<String, AlbumDto>;

static WRITE_LOCK: Mutex<()> = Mutex::new(());
static RESTORED_FROM_BACKUP: AtomicBool = AtomicBool::new(false);

pub struct LibraryStore;

fn resolve_library_key(library: &LibraryMap, name: &str, artist: &str) -> Option<String> {
    if let Some(a) = library.get(name) {
        let dto_artist = a.artist.as_deref().unwrap_or(UNKNOWN_ARTIST);
        let dto_aa = a.album_artist.as_deref().unwrap_or("");
        if artist.is_empty() || dto_artist == artist || dto_aa == artist {
            return Some(name.to_owned());
        }
    }
    library
        .iter()
        .find(|(k, a)| {
            let dto_name = a.name.as_deref().unwrap_or(k.as_str());
            let dto_artist = a.artist.as_deref().unwrap_or(UNKNOWN_ARTIST);
            dto_name == name && (artist.is_empty() || dto_artist == artist)
        })
        .map(|(k, _)| k.clone())
}

impl LibraryStore {
    pub fn library_path() -> PathBuf {
        CoverPaths::app_dir().join("library.json")
    }

    pub fn backup_path() -> PathBuf {
        CoverPaths::app_dir().join("library.json.bak")
    }

    pub fn damaged_path() -> PathBuf {
        CoverPaths::app_dir().join("library.json.corrupt")
    }

    /// Whether a load this session had to restore `library.json` from its `.bak`.
    pub fn restored_from_backup() -> bool {
        RESTORED_FROM_BACKUP.load(Ordering::Relaxed)
    }

    pub fn write_lock() -> &'static Mutex<()> {
        &WRITE_LOCK
    }

    pub fn load() -> Result<Vec<Album>, LibraryError> {
        let raw = Self::load_raw()?;
        Ok(raw.into_values().map(map_album).collect())
    }

    /// Reads `library.json`. A damaged file is recovered from the backup under the write lock; do
    /// not call this while holding [`Self::write_lock`] (use [`Self::load_raw_locked`] there).
    pub fn load_raw() -> Result<LibraryMap, LibraryError> {
        Self::finish_load(load_with_backup_reader_locked(
            &Self::library_path(),
            &Self::backup_path(),
            &Self::damaged_path(),
            &WRITE_LOCK,
            parse_library_reader,
        ))
    }

    /// [`Self::load_raw`] for callers that already hold [`Self::write_lock`] (a read-modify-write).
    /// Calling `load_raw` / `load` while holding the lock would deadlock as soon as recovery runs.
    pub fn load_raw_locked() -> Result<LibraryMap, LibraryError> {
        Self::finish_load(load_with_backup_reader(
            &Self::library_path(),
            &Self::backup_path(),
            &Self::damaged_path(),
            parse_library_reader,
        ))
    }

    fn finish_load(status: LoadStatus<LibraryMap>) -> Result<LibraryMap, LibraryError> {
        match status {
            LoadStatus::Ok(parsed) => Ok(parsed),
            LoadStatus::Restored(parsed) => {
                RESTORED_FROM_BACKUP.store(true, Ordering::Relaxed);
                Ok(parsed)
            }
            LoadStatus::Missing => Ok(LibraryMap::new()),
            LoadStatus::Corrupt => Err(LibraryError::Corrupt),
        }
    }

    /// Writes `library.json` atomically (keeping the previous one as `.bak`). The caller holds
    /// [`Self::write_lock`]: a load-modify-save cycle must not interleave with another writer.
    pub fn save_raw(library: &LibraryMap) -> Result<(), LibraryError> {
        save_atomic_writer(&Self::library_path(), Some(&Self::backup_path()), |w| {
            serde_json::to_writer(w, library).map_err(std::io::Error::other)
        })?;
        Ok(())
    }

    pub fn delete_albums(
        targets: &[(String, String)],
        extra_pinned_covers: &HashSet<PathBuf>,
    ) -> Result<usize, LibraryError> {
        let _guard = WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut library = Self::load_raw_locked()?;
        let mut removed = 0;
        let mut detached = Vec::new();
        for (name, artist) in targets {
            let Some(key) = resolve_library_key(&library, name, artist) else {
                continue;
            };
            if let Some(album) = library.shift_remove(&key) {
                removed += 1;
                collect_album_cover_candidates(&key, &album, &mut detached);
            }
        }
        if removed > 0 {
            Self::save_raw(&library)?;
            let collections = CollectionsStore::load();
            delete_unreferenced_covers_with_extra(
                &detached,
                &library,
                &collections,
                extra_pinned_covers,
            );
        }
        Ok(removed)
    }

    /// Stores a hand-made track order for `(name, artist)`. Returns whether the album was found.
    pub fn set_album_track_order(
        name: &str,
        artist: &str,
        ids: &[String],
    ) -> Result<bool, LibraryError> {
        let _guard = WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut library = Self::load_raw_locked()?;
        let Some(key) = resolve_library_key(&library, name, artist) else {
            return Ok(false);
        };
        let Some(tracks) = library.get_mut(&key).and_then(|a| a.tracks.as_mut()) else {
            return Ok(false);
        };
        reorder_by_ids(tracks, ids, |t| t.id.as_deref().or(t.file_path.as_deref()));
        Self::save_raw(&library)?;
        Ok(true)
    }

    pub fn clear_covers(
        targets: &[(String, String)],
        extra_pinned_covers: &HashSet<PathBuf>,
    ) -> Result<(), LibraryError> {
        let _guard = WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut library = Self::load_raw_locked()?;
        let mut changed = false;
        let mut detached = Vec::new();
        for (name, artist) in targets {
            let Some(key) = resolve_library_key(&library, name, artist) else {
                continue;
            };
            if let Some(album) = library.get_mut(&key) {
                collect_album_cover_candidates(&key, album, &mut detached);
                album.cover_art = None;
                album.cover_art_full = None;
                changed = true;
            }
        }
        if changed {
            Self::save_raw(&library)?;
            let collections = CollectionsStore::load();
            delete_unreferenced_covers_with_extra(
                &detached,
                &library,
                &collections,
                extra_pinned_covers,
            );
        }
        Ok(())
    }

    /// Undoes a resync from older builds that created `*.resync-old` cover backups. Run at startup.
    pub fn recover_stashed_covers() -> Result<usize, LibraryError> {
        let Ok(entries) = fs::read_dir(CoverPaths::cover_dir()) else {
            return Ok(0);
        };
        let stale: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "resync-old"))
            .collect();
        if stale.is_empty() {
            return Ok(0);
        }
        let _guard = WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for old in &stale {
            let target = old.with_extension("");
            if target.exists() {
                try_delete(old);
            } else {
                let _ = fs::rename(old, &target);
            }
        }
        let mut library = Self::load_raw_locked()?;
        let mut fixed = 0;
        for (name, album) in library.iter_mut() {
            if !album.cover_art.as_deref().unwrap_or("").is_empty() {
                continue;
            }
            let thumb = CoverPaths::thumb_path(name);
            let full = CoverPaths::full_path(name);
            if thumb.exists() && full.exists() {
                album.cover_art = Some(CoverPaths::to_file_url(&thumb));
                album.cover_art_full = Some(CoverPaths::to_file_url(&full));
                fixed += 1;
            }
        }
        if fixed > 0 {
            Self::save_raw(&library)?;
        }
        Ok(fixed)
    }

    /// Updates `(mtime, size)` stamps in `library.json` for `paths` that changed on disk
    /// (for example after external tag writes like `rsgain`) without re-parsing audio metadata.
    ///
    /// This is the path-based desktop path: it stats and keys real filesystem paths. Track IDs that
    /// are not real paths (SAF `/saf/` documents, iOS `root:` IDs) go through their
    /// `scanner::TrackSource`, which owns `stamp` and `key` for them.
    pub fn refresh_file_stamps(paths: &[PathBuf]) -> Result<usize, LibraryError> {
        if paths.is_empty() {
            return Ok(0);
        }
        let mut stamps: HashMap<String, (i64, i64)> = HashMap::with_capacity(paths.len());
        for p in paths {
            if let Some(stamp) = file_stamp(p) {
                stamps.insert(path_key(&p.to_string_lossy()), stamp);
            }
        }
        if stamps.is_empty() {
            return Ok(0);
        }

        let _guard = WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut library = Self::load_raw_locked()?;
        let mut updated = 0usize;
        for album in library.values_mut() {
            let Some(tracks) = album.tracks.as_mut() else {
                continue;
            };
            for track in tracks {
                let Some(fp) = track.file_path.as_deref() else {
                    continue;
                };
                let key = crate::scanner::path_key_ref(fp);
                if let Some(&(mtime, size)) = stamps.get(key.as_ref())
                    && (track.mtime != Some(mtime) || track.size != Some(size))
                {
                    track.mtime = Some(mtime);
                    track.size = Some(size);
                    updated += 1;
                }
            }
        }
        if updated > 0 {
            Self::save_raw(&library)?;
        }
        Ok(updated)
    }

    /// Saves `image_bytes` into the content-addressed cover store and assigns it as the cover of
    /// the album named `album_name` in `library.json`, sweeping any unreferenced old cover files.
    /// Name-only form: the first album with that name wins. Prefer [`Self::set_album_cover_for`]
    /// when the artist is known — two albums can share a title.
    pub fn set_album_cover(
        album_name: &str,
        image_bytes: &[u8],
    ) -> Result<Option<PathBuf>, LibraryError> {
        Self::set_album_cover_for(album_name, "", image_bytes)
    }

    /// Like [`Self::set_album_cover`], but resolves the album by `(name, artist)` through
    /// [`resolve_library_key`] (the same resolution `delete_albums` and `clear_covers` use), so
    /// setting a cover for one of two same-title albums never overwrites the other's. An empty
    /// `artist` matches the first album with that name.
    pub fn set_album_cover_for(
        album_name: &str,
        artist: &str,
        image_bytes: &[u8],
    ) -> Result<Option<PathBuf>, LibraryError> {
        let saved = crate::covers::save_cover_bytes(image_bytes).map_err(|e| {
            LibraryError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e.to_string(),
            ))
        })?;
        let url = CoverPaths::to_file_url(&saved);
        let _guard = WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let mut library = Self::load_raw_locked()?;
        let Some(key) = resolve_library_key(&library, album_name, artist) else {
            return Ok(None);
        };
        let mut candidates = Vec::new();
        let Some(album) = library.get_mut(&key) else {
            return Ok(None);
        };
        collect_album_cover_candidates(&key, album, &mut candidates);
        album.cover_art = Some(url.clone());
        album.cover_art_full = Some(url);
        Self::save_raw(&library)?;
        if !candidates.is_empty() {
            let collections = CollectionsStore::load();
            delete_unreferenced_covers(&candidates, &library, &collections);
        }
        Ok(Some(saved))
    }

    /// Persists scanned ReplayGain values into `library.json` for every matching track id.
    /// Returns the number of tracks updated.
    ///
    /// This is the cache-only form used when no file was written: it keeps the existing stamps and
    /// the write-failed marker. A real apply goes through [`Self::apply_replay_gain_results`],
    /// which also records write failures and refreshes the stamps of a successful write.
    pub fn set_tracks_replay_gain(updates: &[(String, ReplayGain)]) -> Result<usize, LibraryError> {
        let updates: Vec<ReplayGainUpdate> = updates
            .iter()
            .map(|(id, rg)| ReplayGainUpdate {
                id: id.clone(),
                replay_gain: *rg,
                kind: ReplayGainUpdateKind::CacheOnly,
            })
            .collect();
        Self::apply_replay_gain_results(&updates)
    }

    /// Applies measured ReplayGain results to `library.json` in ONE atomic save (ADR 0003 R4):
    /// the gain cache, the write-failed marker, and the `(mtime, size)` stamps of a successful
    /// file write.
    ///
    /// [`ReplayGainUpdateKind::Failed`] (a failed write or a missing permission) sets
    /// [`REPLAY_GAIN_WRITE_FAILED_KEY`], so the scanner keeps the new value over a stale tag until
    /// a write succeeds. [`ReplayGainUpdateKind::Written`] always clears the marker; its stamp
    /// replaces the stored `(mtime, size)` when present and leaves it otherwise.
    /// [`ReplayGainUpdateKind::CacheOnly`] changes neither the marker nor the stamps. Returns the
    /// number of tracks updated.
    pub fn apply_replay_gain_results(
        updates: &[ReplayGainUpdate],
    ) -> Result<usize, LibraryError> {
        if updates.is_empty() {
            return Ok(0);
        }
        let map: HashMap<&str, &ReplayGainUpdate> =
            updates.iter().map(|u| (u.id.as_str(), u)).collect();
        let _guard = WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let mut library = Self::load_raw_locked()?;
        let mut updated = 0usize;
        for album in library.values_mut() {
            let Some(tracks) = album.tracks.as_mut() else {
                continue;
            };
            for t in tracks {
                // Match the stored id first, then the file path, so a caller that keys by path
                // (the desktop scanner's id is the path) still hits an Android-shaped DTO.
                let update = [t.id.as_deref(), t.file_path.as_deref()]
                    .into_iter()
                    .flatten()
                    .find_map(|id| map.get(id).copied());
                let Some(update) = update else {
                    continue;
                };
                write_replay_gain_extra(&mut t.extra, &update.replay_gain);
                match update.kind {
                    ReplayGainUpdateKind::Failed => {
                        t.extra.insert(
                            REPLAY_GAIN_WRITE_FAILED_KEY.to_owned(),
                            Value::Bool(true),
                        );
                    }
                    // A real successful write clears the marker; a cache-only update leaves it.
                    ReplayGainUpdateKind::Written { stamp } => {
                        t.extra.remove(REPLAY_GAIN_WRITE_FAILED_KEY);
                        if let Some((mtime, size)) = stamp {
                            t.mtime = Some(mtime);
                            t.size = Some(size);
                        }
                    }
                    ReplayGainUpdateKind::CacheOnly => {}
                }
                updated += 1;
            }
        }
        if updated > 0 {
            Self::save_raw(&library)?;
        }
        Ok(updated)
    }
}

/// One track's ReplayGain apply result for [`LibraryStore::apply_replay_gain_results`].
#[derive(Debug, Clone, PartialEq)]
pub struct ReplayGainUpdate {
    /// Track id; a DTO without an id falls back to its `file_path`, like the scanner's ids.
    pub id: String,
    /// New gain cache value (set even when the file write failed).
    pub replay_gain: ReplayGain,
    /// What the file write did, which decides the write-failed marker and the stamps.
    pub kind: ReplayGainUpdateKind,
}

/// The file-write result carried by a [`ReplayGainUpdate`] (ADR 0003 R4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplayGainUpdateKind {
    /// The file was written: the write-failed marker is cleared, and `stamp` replaces the stored
    /// `(mtime, size)` when present (a write that leaves the stored stamps is still a success).
    Written { stamp: Option<(i64, i64)> },
    /// The last tag write failed or lacked permission: the new value is cached with the marker.
    Failed,
    /// No file was written by this caller: the marker and the stamps stay as they are.
    CacheOnly,
}

pub(crate) fn try_delete(path: &Path) {
    if path.exists() {
        let _ = fs::remove_file(path);
    }
}

fn parse_library_reader(reader: std::io::BufReader<std::fs::File>) -> Option<LibraryMap> {
    serde_json::from_reader::<_, LibraryMap>(reader).ok()
}

/// Key under which scanned ReplayGain tags live in a track's `extra` (kept by the desktop app too).
pub const REPLAY_GAIN_KEY: &str = "replayGain";
/// Marker for a track whose last ReplayGain tag write failed (or lacked write access): the gain
/// cache stays authoritative over a stale tag in the file until a write succeeds. Absent = false.
pub const REPLAY_GAIN_WRITE_FAILED_KEY: &str = "replayGainWriteFailed";
/// Bumped when the scanner starts reading more tags: older library entries are re-parsed once.
pub const SCAN_SCHEMA_KEY: &str = "scanSchema";
pub const SCAN_SCHEMA: u64 = 2;

/// Writes `rg` into a track's `extra` under [`REPLAY_GAIN_KEY`], removing the key when `rg` is
/// empty. Non-finite gains and negative/non-finite peaks are dropped. Shared by the scanner (fresh
/// and re-parsed tracks) and [`LibraryStore::set_tracks_replay_gain`], so both writes agree.
pub(crate) fn write_replay_gain_extra(extra: &mut Map<String, Value>, rg: &ReplayGain) {
    if rg.is_empty() {
        extra.remove(REPLAY_GAIN_KEY);
        return;
    }
    let mut obj = Map::new();
    if let Some(v) = rg.track_gain_db.filter(|x| x.is_finite()) {
        obj.insert("trackGain".to_owned(), serde_json::json!(v));
    }
    if let Some(v) = rg.track_peak.filter(|x| x.is_finite() && *x >= 0.0) {
        obj.insert("trackPeak".to_owned(), serde_json::json!(v));
    }
    if let Some(v) = rg.album_gain_db.filter(|x| x.is_finite()) {
        obj.insert("albumGain".to_owned(), serde_json::json!(v));
    }
    if let Some(v) = rg.album_peak.filter(|x| x.is_finite() && *x >= 0.0) {
        obj.insert("albumPeak".to_owned(), serde_json::json!(v));
    }
    extra.insert(REPLAY_GAIN_KEY.to_owned(), Value::Object(obj));
}

fn replay_gain_from_extra(extra: &Map<String, Value>) -> ReplayGain {
    let Some(rg) = extra.get(REPLAY_GAIN_KEY).and_then(Value::as_object) else {
        return ReplayGain::default();
    };
    let get = |k: &str| rg.get(k).and_then(Value::as_f64).map(|v| v as f32);
    ReplayGain {
        track_gain_db: get("trackGain"),
        track_peak: get("trackPeak"),
        album_gain_db: get("albumGain"),
        album_peak: get("albumPeak"),
    }
}

pub fn map_album(a: AlbumDto) -> Album {
    let name = a
        .name
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| UNKNOWN_ALBUM.to_owned());
    let album_artist = a
        .artist
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| UNKNOWN_ARTIST.to_owned());
    let thumb = CoverPaths::to_local_path(a.cover_art.as_deref());
    let full = CoverPaths::to_local_path(a.cover_art_full.as_deref()).or_else(|| thumb.clone());

    let tracks = a
        .tracks
        .unwrap_or_default()
        .into_iter()
        .filter_map(|t| {
            let file_path = t.file_path?;
            if file_path.is_empty() {
                return None;
            }
            let title = match t.title {
                Some(s) if !s.is_empty() => s,
                _ => Path::new(&file_path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Unknown")
                    .to_owned(),
            };
            let id = match t.id {
                Some(s) if !s.is_empty() => s,
                _ => file_path.clone(),
            };
            let artist = match t.artist {
                Some(s) if !s.is_empty() => s,
                _ => album_artist.clone(),
            };
            let replay_gain = replay_gain_from_extra(&t.extra);
            Some(Track {
                id,
                title,
                artist,
                album: name.clone(),
                duration: t.duration,
                file_path,
                src: t.src.clone().filter(|s| !s.is_empty()),
                replay_gain,
                track_number: t.track_number.unwrap_or(0),
                disc_number: if t.disc_number <= 0 { 1 } else { t.disc_number },
                codec: t.codec.unwrap_or_default(),
                sample_rate: t.sample_rate,
                bits_per_sample: t.bits_per_sample,
                channels: t.channels,
                bitrate_kbps: t
                    .size
                    .filter(|size| *size > 0)
                    .filter(|_| t.duration > 0.0)
                    .map(|size| (size as f64 * 8.0 / t.duration / 1000.0).round() as i32)
                    .unwrap_or(0),
                cover_thumb_path: thumb.clone(),
                cover_full_path: full.clone(),
            })
        })
        .collect();

    Album {
        name,
        artist: album_artist,
        cover_thumb_path: thumb,
        cover_full_path: full,
        year: a.year,
        added_at: a.added_at,
        tracks,
    }
}

/// Puts `items` in the order of `ids` (matched through `id_of`); items whose id is not listed keep
/// their relative order after the listed ones, and listed ids with no item are skipped.
pub fn reorder_by_ids<T>(items: &mut Vec<T>, ids: &[String], id_of: impl Fn(&T) -> Option<&str>) {
    let rank: HashMap<&str, usize> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();
    let mut keyed: Vec<(usize, usize, T)> = std::mem::take(items)
        .into_iter()
        .enumerate()
        .map(|(pos, item)| {
            let r = id_of(&item)
                .and_then(|id| rank.get(id).copied())
                .unwrap_or(usize::MAX);
            (r, pos, item)
        })
        .collect();
    keyed.sort_by_key(|(r, pos, _)| (*r, *pos));
    items.extend(keyed.into_iter().map(|(_, _, item)| item));
}

/// `albums` with `(name, artist)`'s tracks put in the order of `ids` (see [`reorder_by_ids`]).
pub fn with_album_track_order(
    albums: &[Album],
    name: &str,
    artist: &str,
    ids: &[String],
) -> Vec<Album> {
    albums
        .iter()
        .map(|a| {
            let mut a = a.clone();
            if a.name == name && (artist.is_empty() || a.artist == artist) {
                reorder_by_ids(&mut a.tracks, ids, |t| Some(t.id.as_str()));
            }
            a
        })
        .collect()
}

/// Track id -> `(album index, track index)` into the album slice it was built from. Positions, not
/// clones: an album owns all its tracks, so cloning `(Track, Album)` per track was O(K²) per album.
pub type TrackIndex = HashMap<String, (usize, usize)>;

pub fn build_track_index(albums: &[Album]) -> TrackIndex {
    let mut map = HashMap::with_capacity(albums.iter().map(|a| a.tracks.len()).sum());
    for (ai, album) in albums.iter().enumerate() {
        for (ti, track) in album.tracks.iter().enumerate() {
            map.insert(track.id.clone(), (ai, ti));
        }
    }
    map
}

/// A [`TrackIndex`] bound to the albums it indexes.
#[derive(Clone, Copy)]
pub struct TrackLookup<'a> {
    albums: &'a [Album],
    index: &'a TrackIndex,
}

impl<'a> TrackLookup<'a> {
    pub fn new(albums: &'a [Album], index: &'a TrackIndex) -> Self {
        Self { albums, index }
    }

    pub fn get(&self, id: &str) -> Option<&'a Track> {
        let &(ai, ti) = self.index.get(id)?;
        self.albums.get(ai)?.tracks.get(ti)
    }

    pub fn contains(&self, id: &str) -> bool {
        self.index.contains_key(id)
    }
}

pub fn build_track_map(albums: &[Album]) -> HashMap<&str, &Track> {
    let total = albums.iter().map(|a| a.tracks.len()).sum();
    let mut map = HashMap::with_capacity(total);
    for album in albums {
        for track in &album.tracks {
            map.insert(track.id.as_str(), track);
        }
    }
    map
}

struct LenientI32(i32);
impl<'de> Deserialize<'de> for LenientI32 {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Self(de_opt_i32_lenient(d)?.unwrap_or(0)))
    }
}

struct LenientOptI32(Option<i32>);
impl<'de> Deserialize<'de> for LenientOptI32 {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Self(de_opt_i32_lenient(d)?))
    }
}

struct LenientI64(i64);
impl<'de> Deserialize<'de> for LenientI64 {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Self(de_opt_i64_lenient(d)?.unwrap_or(0)))
    }
}

struct LenientOptI64(Option<i64>);
impl<'de> Deserialize<'de> for LenientOptI64 {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Self(de_opt_i64_lenient(d)?))
    }
}

struct LenientF64(f64);
impl<'de> Deserialize<'de> for LenientF64 {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Self(de_f64_lenient(d)?))
    }
}

// Custom Visitors avoid serde's `#[serde(flatten)]` intermediate Content buffer,
// and match known field keys directly without heap-allocating a `String` per key,
// cutting peak RAM and parse time substantially on large `library.json` files.
enum AlbumField {
    Name,
    Artist,
    CoverArt,
    CoverArtFull,
    Year,
    AddedAt,
    AlbumArtist,
    Tracks,
    Extra(String),
}

impl<'de> Deserialize<'de> for AlbumField {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct FieldVisitor;
        impl<'de> serde::de::Visitor<'de> for FieldVisitor {
            type Value = AlbumField;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("an album field name")
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                Ok(match v {
                    "name" => AlbumField::Name,
                    "artist" => AlbumField::Artist,
                    "coverArt" => AlbumField::CoverArt,
                    "coverArtFull" => AlbumField::CoverArtFull,
                    "year" => AlbumField::Year,
                    "addedAt" => AlbumField::AddedAt,
                    "albumArtist" => AlbumField::AlbumArtist,
                    "tracks" => AlbumField::Tracks,
                    other => AlbumField::Extra(other.to_owned()),
                })
            }
            fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Self::Value, E> {
                Ok(match v.as_str() {
                    "name" => AlbumField::Name,
                    "artist" => AlbumField::Artist,
                    "coverArt" => AlbumField::CoverArt,
                    "coverArtFull" => AlbumField::CoverArtFull,
                    "year" => AlbumField::Year,
                    "addedAt" => AlbumField::AddedAt,
                    "albumArtist" => AlbumField::AlbumArtist,
                    "tracks" => AlbumField::Tracks,
                    _ => AlbumField::Extra(v),
                })
            }
        }
        deserializer.deserialize_identifier(FieldVisitor)
    }
}

impl<'de> Deserialize<'de> for AlbumDto {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct AlbumDtoVisitor;

        impl<'de> serde::de::Visitor<'de> for AlbumDtoVisitor {
            type Value = AlbumDto;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("an album object")
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Self::Value, A::Error> {
                let mut dto = AlbumDto::default();
                while let Some(field) = map.next_key::<AlbumField>()? {
                    match field {
                        AlbumField::Name => dto.name = map.next_value()?,
                        AlbumField::Artist => dto.artist = map.next_value()?,
                        AlbumField::CoverArt => dto.cover_art = map.next_value()?,
                        AlbumField::CoverArtFull => dto.cover_art_full = map.next_value()?,
                        AlbumField::Year => dto.year = map.next_value::<LenientI32>()?.0,
                        AlbumField::AddedAt => dto.added_at = map.next_value::<LenientI64>()?.0,
                        AlbumField::AlbumArtist => dto.album_artist = map.next_value()?,
                        AlbumField::Tracks => dto.tracks = map.next_value()?,
                        AlbumField::Extra(key) => {
                            let val = map.next_value::<Value>()?;
                            dto.extra.insert(key, val);
                        }
                    }
                }
                Ok(dto)
            }
        }

        deserializer.deserialize_map(AlbumDtoVisitor)
    }
}

enum TrackField {
    Id,
    Title,
    Artist,
    Album,
    Duration,
    FilePath,
    Src,
    TrackNumber,
    DiscNumber,
    Codec,
    SampleRate,
    BitsPerSample,
    Channels,
    Mtime,
    Size,
    Extra(String),
}

impl<'de> Deserialize<'de> for TrackField {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct FieldVisitor;
        impl<'de> serde::de::Visitor<'de> for FieldVisitor {
            type Value = TrackField;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a track field name")
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                Ok(match v {
                    "id" => TrackField::Id,
                    "title" => TrackField::Title,
                    "artist" => TrackField::Artist,
                    "album" => TrackField::Album,
                    "duration" => TrackField::Duration,
                    "filePath" => TrackField::FilePath,
                    "src" => TrackField::Src,
                    "trackNumber" => TrackField::TrackNumber,
                    "discNumber" => TrackField::DiscNumber,
                    "codec" => TrackField::Codec,
                    "sampleRate" => TrackField::SampleRate,
                    "bitsPerSample" => TrackField::BitsPerSample,
                    "channels" => TrackField::Channels,
                    "mtime" => TrackField::Mtime,
                    "size" => TrackField::Size,
                    other => TrackField::Extra(other.to_owned()),
                })
            }
            fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Self::Value, E> {
                Ok(match v.as_str() {
                    "id" => TrackField::Id,
                    "title" => TrackField::Title,
                    "artist" => TrackField::Artist,
                    "album" => TrackField::Album,
                    "duration" => TrackField::Duration,
                    "filePath" => TrackField::FilePath,
                    "src" => TrackField::Src,
                    "trackNumber" => TrackField::TrackNumber,
                    "discNumber" => TrackField::DiscNumber,
                    "codec" => TrackField::Codec,
                    "sampleRate" => TrackField::SampleRate,
                    "bitsPerSample" => TrackField::BitsPerSample,
                    "channels" => TrackField::Channels,
                    "mtime" => TrackField::Mtime,
                    "size" => TrackField::Size,
                    _ => TrackField::Extra(v),
                })
            }
        }
        deserializer.deserialize_identifier(FieldVisitor)
    }
}

impl<'de> Deserialize<'de> for TrackDto {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct TrackDtoVisitor;

        impl<'de> serde::de::Visitor<'de> for TrackDtoVisitor {
            type Value = TrackDto;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a track object")
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Self::Value, A::Error> {
                let mut dto = TrackDto::default();
                while let Some(field) = map.next_key::<TrackField>()? {
                    match field {
                        TrackField::Id => dto.id = map.next_value()?,
                        TrackField::Title => dto.title = map.next_value()?,
                        TrackField::Artist => dto.artist = map.next_value()?,
                        TrackField::Album => dto.album = map.next_value()?,
                        TrackField::Duration => dto.duration = map.next_value::<LenientF64>()?.0,
                        TrackField::FilePath => dto.file_path = map.next_value()?,
                        TrackField::Src => dto.src = map.next_value()?,
                        TrackField::TrackNumber => {
                            dto.track_number = map.next_value::<LenientOptI32>()?.0
                        }
                        TrackField::DiscNumber => {
                            dto.disc_number = map.next_value::<LenientI32>()?.0
                        }
                        TrackField::Codec => dto.codec = map.next_value()?,
                        TrackField::SampleRate => {
                            dto.sample_rate = map.next_value::<LenientI32>()?.0
                        }
                        TrackField::BitsPerSample => {
                            dto.bits_per_sample = map.next_value::<LenientI32>()?.0
                        }
                        TrackField::Channels => dto.channels = map.next_value::<LenientI32>()?.0,
                        TrackField::Mtime => dto.mtime = map.next_value::<LenientOptI64>()?.0,
                        TrackField::Size => dto.size = map.next_value::<LenientOptI64>()?.0,
                        TrackField::Extra(key) => {
                            let val = map.next_value::<Value>()?;
                            dto.extra.insert(key, val);
                        }
                    }
                }
                Ok(dto)
            }
        }

        deserializer.deserialize_map(TrackDtoVisitor)
    }
}

fn de_opt_i32_lenient<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i32>, D::Error> {
    struct V;
    impl<'de> serde::de::Visitor<'de> for V {
        type Value = Option<i32>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("an optional integer or numeric string")
        }
        fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
            Ok(Some(v as i32))
        }
        fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
            Ok(Some(v as i32))
        }
        fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E> {
            Ok(Some(v as i32))
        }
        fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
            Ok(v.trim().parse::<i32>().ok())
        }
        fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
            Ok(None)
        }
        fn visit_none<E>(self) -> Result<Self::Value, E> {
            Ok(None)
        }
        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(None)
        }
        fn visit_some<D2: Deserializer<'de>>(self, d: D2) -> Result<Self::Value, D2::Error> {
            d.deserialize_any(self)
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
            Ok(None)
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            while map
                .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                .is_some()
            {}
            Ok(None)
        }
    }
    d.deserialize_any(V)
}

fn de_opt_i64_lenient<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
    struct V;
    impl<'de> serde::de::Visitor<'de> for V {
        type Value = Option<i64>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("an optional i64 or numeric string")
        }
        fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
            Ok(Some(v))
        }
        fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
            Ok(i64::try_from(v).ok().or(Some(v as i64)))
        }
        fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E> {
            Ok(Some(v as i64))
        }
        fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
            Ok(v.trim().parse::<i64>().ok())
        }
        fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
            Ok(None)
        }
        fn visit_none<E>(self) -> Result<Self::Value, E> {
            Ok(None)
        }
        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(None)
        }
        fn visit_some<D2: Deserializer<'de>>(self, d: D2) -> Result<Self::Value, D2::Error> {
            d.deserialize_any(self)
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
            Ok(None)
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            while map
                .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                .is_some()
            {}
            Ok(None)
        }
    }
    d.deserialize_any(V)
}

fn de_f64_lenient<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    struct V;
    impl<'de> serde::de::Visitor<'de> for V {
        type Value = f64;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a float or numeric string")
        }
        fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
            Ok(v as f64)
        }
        fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
            Ok(v as f64)
        }
        fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E> {
            Ok(v)
        }
        fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
            Ok(v.trim().parse::<f64>().unwrap_or(0.0))
        }
        fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
            Ok(0.0)
        }
        fn visit_none<E>(self) -> Result<Self::Value, E> {
            Ok(0.0)
        }
        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(0.0)
        }
        fn visit_some<D2: Deserializer<'de>>(self, d: D2) -> Result<Self::Value, D2::Error> {
            d.deserialize_any(self)
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
            Ok(0.0)
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            while map
                .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                .is_some()
            {}
            Ok(0.0)
        }
    }
    d.deserialize_any(V)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::covers::save_cover_bytes;
    use crate::test_util::{TempDir, TestEnv, solid_png};

    #[test]
    fn reorder_by_ids_puts_listed_first_and_keeps_the_rest() {
        let mut v = vec!["a", "b", "c", "d", "e"];
        let ids: Vec<String> = ["d", "x", "b", "a"].iter().map(|s| s.to_string()).collect();
        reorder_by_ids(&mut v, &ids, |s| Some(*s));
        assert_eq!(v, ["d", "b", "a", "c", "e"]);
    }

    #[test]
    fn delete_albums_preserves_shared_cover_until_last_reference_is_removed() {
        let dir = TempDir::new("lib-del");
        crate::paths::with_test_app_dir(&dir, || {
            let cover_path = save_cover_bytes(&solid_png(64, 64, [0, 0, 0])).unwrap();
            let cover_url = CoverPaths::to_file_url(&cover_path);

            let mut lib = LibraryMap::new();
            for (name, artist) in [("Album 1", "Art A"), ("Album 2", "Art B")] {
                lib.insert(
                    name.to_owned(),
                    AlbumDto {
                        name: Some(name.to_owned()),
                        artist: Some(artist.to_owned()),
                        cover_art: Some(cover_url.clone()),
                        cover_art_full: Some(cover_url.clone()),
                        ..Default::default()
                    },
                );
            }
            LibraryStore::save_raw(&lib).unwrap();

            assert_eq!(
                LibraryStore::delete_albums(
                    &[("Album 1".to_owned(), "Art A".to_owned())],
                    &HashSet::new(),
                )
                .unwrap(),
                1
            );
            assert!(
                cover_path.exists(),
                "Album 2 still references the shared cover"
            );

            assert_eq!(
                LibraryStore::delete_albums(
                    &[("Album 2".to_owned(), "Art B".to_owned())],
                    &HashSet::new(),
                )
                .unwrap(),
                1
            );
            assert!(
                !cover_path.exists(),
                "shared cover must be removed when last album is deleted"
            );
        });
    }

    #[test]
    fn refresh_file_stamps_updates_changed_files_and_skips_matching_stamps() {
        let dir = TempDir::new("lib-stamps");
        let app_dir = dir.join("app");
        let music_dir = dir.join("music");
        fs::create_dir_all(&music_dir).unwrap();
        let file = music_dir.join("01.flac");
        fs::write(&file, crate::test_util::minimal_flac_bytes()).unwrap();

        crate::paths::with_test_app_dir(&app_dir, || {
            let fp_str = file.to_string_lossy().into_owned();
            let mut lib = LibraryMap::new();
            lib.insert(
                "Album A".to_owned(),
                AlbumDto {
                    name: Some("Album A".to_owned()),
                    artist: Some("Artist".to_owned()),
                    cover_art: Some("file:///cover.jpg".to_owned()),
                    tracks: Some(vec![TrackDto {
                        id: Some(fp_str.clone()),
                        title: Some("Track One".to_owned()),
                        file_path: Some(fp_str),
                        mtime: Some(1),
                        size: Some(1),
                        ..Default::default()
                    }]),
                    ..Default::default()
                },
            );
            LibraryStore::save_raw(&lib).unwrap();

            let expected = file_stamp(&file).unwrap();
            assert_eq!(
                LibraryStore::refresh_file_stamps(std::slice::from_ref(&file)).unwrap(),
                1
            );
            let after = LibraryStore::load_raw().unwrap();
            let alb = &after["Album A"];
            assert_eq!(alb.cover_art.as_deref(), Some("file:///cover.jpg"));
            let track = &alb.tracks.as_ref().unwrap()[0];
            assert_eq!(track.title.as_deref(), Some("Track One"));
            assert_eq!(track.mtime, Some(expected.0));
            assert_eq!(track.size, Some(expected.1));

            assert_eq!(
                LibraryStore::refresh_file_stamps(std::slice::from_ref(&file)).unwrap(),
                0
            );
            assert_eq!(
                LibraryStore::refresh_file_stamps(&[dir.join("missing.flac")]).unwrap(),
                0
            );
        });
    }

    fn track(id: &str, album: &str) -> Track {
        Track {
            id: id.to_owned(),
            title: id.to_owned(),
            artist: "A".to_owned(),
            album: album.to_owned(),
            duration: 1.0,
            file_path: id.to_owned(),
            ..Default::default()
        }
    }

    fn album(name: &str, ids: &[&str]) -> Album {
        Album {
            name: name.to_owned(),
            artist: "A".to_owned(),
            cover_thumb_path: None,
            cover_full_path: None,
            year: 0,
            added_at: 0,
            tracks: ids.iter().map(|id| track(id, name)).collect(),
        }
    }

    fn library_json(name: &str) -> String {
        format!(
            r#"{{"{name}":{{"name":"{name}","artist":"X","tracks":[{{"id":"/m/{name}.flac","filePath":"/m/{name}.flac"}}]}}}}"#
        )
    }

    #[test]
    fn track_index_maps_ids_to_positions() {
        let albums = vec![
            album("One", &["/a/1", "/a/2"]),
            album("Two", &["/b/1"]),
        ];
        let index = build_track_index(&albums);
        assert_eq!(index.len(), 3);
        assert_eq!(index["/b/1"], (1, 0));
        let lookup = TrackLookup::new(&albums, &index);
        assert_eq!(lookup.get("/a/2").unwrap().album, "One");
        assert!(lookup.get("/nope").is_none());
        assert!(lookup.contains("/a/1") && !lookup.contains("/zzz"));
    }

    #[test]
    fn damaged_library_is_restored_from_the_backup_and_flagged() {
        let env = TestEnv::new("library-recover");
        fs::write(LibraryStore::backup_path(), library_json("Saved")).unwrap();
        fs::write(LibraryStore::library_path(), "{ truncated").unwrap();
        let albums = LibraryStore::load().unwrap();
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].name, "Saved");
        assert!(LibraryStore::damaged_path().exists());
        // Process-global: only assert that it became true, never that it is false.
        assert!(LibraryStore::restored_from_backup());
        // The live file is valid again.
        assert!(
            serde_json::from_slice::<LibraryMap>(
                &fs::read(env.app_dir.join("library.json")).unwrap()
            )
            .is_ok()
        );
    }

    #[test]
    fn damaged_library_without_a_backup_is_an_error_and_is_kept_aside() {
        let _env = TestEnv::new("library-corrupt");
        fs::write(LibraryStore::library_path(), "not json").unwrap();
        assert!(matches!(
            LibraryStore::load_raw(),
            Err(LibraryError::Corrupt)
        ));
        assert_eq!(
            fs::read_to_string(LibraryStore::damaged_path()).unwrap(),
            "not json"
        );
        // A missing library is just empty.
        fs::remove_file(LibraryStore::library_path()).unwrap();
        assert!(LibraryStore::load_raw().unwrap().is_empty());
    }

    #[test]
    fn save_raw_keeps_the_previous_version_as_backup() {
        let _env = TestEnv::new("library-save");
        {
            let _g = LibraryStore::write_lock()
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            let first: LibraryMap = serde_json::from_str(&library_json("First")).unwrap();
            let second: LibraryMap = serde_json::from_str(&library_json("Second")).unwrap();
            LibraryStore::save_raw(&first).unwrap();
            LibraryStore::save_raw(&second).unwrap();
            assert!(
                LibraryStore::load_raw_locked()
                    .unwrap()
                    .contains_key("Second")
            );
        }
        let backup: LibraryMap =
            serde_json::from_slice(&fs::read(LibraryStore::backup_path()).unwrap()).unwrap();
        assert!(backup.contains_key("First"));
    }

    #[test]
    fn delete_albums_takes_the_lock_once_and_removes_entries() {
        let _env = TestEnv::new("library-delete");
        {
            let _g = LibraryStore::write_lock()
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            let lib: LibraryMap = serde_json::from_str(&library_json("Gone")).unwrap();
            LibraryStore::save_raw(&lib).unwrap();
        }
        assert_eq!(
            LibraryStore::delete_albums(
                &[
                    ("Gone".to_owned(), "X".to_owned()),
                    ("Nope".to_owned(), "X".to_owned()),
                ],
                &HashSet::new(),
            )
            .unwrap(),
            1
        );
        assert!(LibraryStore::load().unwrap().is_empty());
    }

    #[test]
    fn map_album_reads_replay_gain_and_the_play_uri() {
        let dto: AlbumDto = serde_json::from_value(serde_json::json!({
            "name": "Mapped",
            "artist": "A",
            "tracks": [
                {
                    "id": "/m/a.flac",
                    "filePath": "/m/a.flac",
                    "src": "content://music/1",
                    "replayGain": {
                        "trackGain": -6.5,
                        "trackPeak": 0.5,
                        "albumGain": -3.25,
                        "albumPeak": 0.75
                    }
                },
                { "id": "/m/b.flac", "filePath": "/m/b.flac" }
            ]
        }))
        .unwrap();
        let album = map_album(dto);
        assert_eq!(album.tracks.len(), 2);

        let with_src = &album.tracks[0];
        assert_eq!(with_src.play_uri(), "content://music/1");
        assert_eq!(
            with_src.replay_gain,
            ReplayGain {
                track_gain_db: Some(-6.5),
                track_peak: Some(0.5),
                album_gain_db: Some(-3.25),
                album_peak: Some(0.75),
            }
        );

        let plain = &album.tracks[1];
        assert_eq!(
            plain.play_uri(),
            CoverPaths::to_file_url(Path::new("/m/b.flac"))
        );
        assert_eq!(plain.replay_gain, ReplayGain::default());
    }

    #[test]
    fn set_tracks_replay_gain_writes_camel_case_keys_and_skips_non_finite() {
        let _env = TestEnv::new("library-replay-gain");
        let lib: LibraryMap = serde_json::from_str(
            r#"{
                "Album": {
                    "name": "Album",
                    "artist": "A",
                    "tracks": [
                        {"id": "/m/a.flac", "filePath": "/m/a.flac"},
                        {"id": "/m/b.flac", "filePath": "/m/b.flac"},
                        {
                            "id": "/m/c.flac",
                            "filePath": "/m/c.flac",
                            "replayGain": {"trackGain": 1.0}
                        }
                    ]
                }
            }"#,
        )
        .unwrap();
        LibraryStore::save_raw(&lib).unwrap();

        let updates = [
            (
                "/m/a.flac".to_owned(),
                ReplayGain {
                    track_gain_db: Some(-6.5),
                    track_peak: Some(0.5),
                    album_gain_db: Some(-3.25),
                    album_peak: Some(0.75),
                },
            ),
            (
                "/m/b.flac".to_owned(),
                ReplayGain {
                    track_gain_db: Some(f32::NAN),
                    track_peak: Some(f32::INFINITY),
                    album_gain_db: Some(-3.0),
                    album_peak: Some(0.5),
                },
            ),
            ("/m/c.flac".to_owned(), ReplayGain::default()),
            ("/m/missing.flac".to_owned(), ReplayGain::default()),
        ];
        assert_eq!(LibraryStore::set_tracks_replay_gain(&updates).unwrap(), 3);

        let after = LibraryStore::load_raw().unwrap();
        let tracks = after["Album"].tracks.as_ref().unwrap();
        let by_id = |id: &str| tracks.iter().find(|t| t.id.as_deref() == Some(id)).unwrap();

        let a = by_id("/m/a.flac").extra.get(REPLAY_GAIN_KEY).unwrap();
        let a = a.as_object().unwrap();
        assert_eq!(a.len(), 4);
        assert_eq!(a["trackGain"], serde_json::json!(-6.5));
        assert_eq!(a["trackPeak"], serde_json::json!(0.5));
        assert_eq!(a["albumGain"], serde_json::json!(-3.25));
        assert_eq!(a["albumPeak"], serde_json::json!(0.75));

        let b = by_id("/m/b.flac").extra.get(REPLAY_GAIN_KEY).unwrap();
        let b = b.as_object().unwrap();
        assert_eq!(b.len(), 2, "non-finite values are skipped: {b:?}");
        assert_eq!(b["albumGain"], serde_json::json!(-3.0));
        assert_eq!(b["albumPeak"], serde_json::json!(0.5));

        assert!(
            !by_id("/m/c.flac").extra.contains_key(REPLAY_GAIN_KEY),
            "an empty ReplayGain removes the cached object"
        );
    }

    #[test]
    fn apply_replay_gain_results_sets_and_clears_the_write_failed_marker_and_stamps() {
        let _env = TestEnv::new("library-rg-apply");
        let lib: LibraryMap = serde_json::from_str(
            r#"{"Album": {"tracks": [{"id": "/m/a.flac", "filePath": "/m/a.flac", "mtime": 10, "size": 20}]}}"#,
        )
        .unwrap();
        LibraryStore::save_raw(&lib).unwrap();

        let gain = ReplayGain {
            track_gain_db: Some(-7.0),
            track_peak: Some(0.5),
            album_gain_db: None,
            album_peak: None,
        };
        let failed = [ReplayGainUpdate {
            id: "/m/a.flac".to_owned(),
            replay_gain: gain,
            kind: ReplayGainUpdateKind::Failed,
        }];
        assert_eq!(
            LibraryStore::apply_replay_gain_results(&failed).unwrap(),
            1
        );
        let raw = LibraryStore::load_raw().unwrap();
        let track = &raw["Album"].tracks.as_ref().unwrap()[0];
        assert_eq!(
            track.extra[REPLAY_GAIN_KEY]["trackGain"],
            serde_json::json!(-7.0)
        );
        assert_eq!(
            track.extra[REPLAY_GAIN_WRITE_FAILED_KEY],
            serde_json::json!(true)
        );
        assert_eq!(
            (track.mtime, track.size),
            (Some(10), Some(20)),
            "a failed write keeps the stored stamps"
        );

        // The cache-only wrapper must not clear the marker: no file was written.
        assert_eq!(
            LibraryStore::set_tracks_replay_gain(&[(
                "/m/a.flac".to_owned(),
                ReplayGain {
                    track_gain_db: Some(-7.5),
                    ..gain
                }
            )])
            .unwrap(),
            1
        );
        let raw = LibraryStore::load_raw().unwrap();
        let track = &raw["Album"].tracks.as_ref().unwrap()[0];
        assert_eq!(
            track.extra[REPLAY_GAIN_KEY]["trackGain"],
            serde_json::json!(-7.5)
        );
        assert_eq!(
            track.extra[REPLAY_GAIN_WRITE_FAILED_KEY],
            serde_json::json!(true),
            "a cache-only update is not a successful write"
        );
        assert_eq!((track.mtime, track.size), (Some(10), Some(20)));

        let ok = [ReplayGainUpdate {
            id: "/m/a.flac".to_owned(),
            replay_gain: gain,
            kind: ReplayGainUpdateKind::Written {
                stamp: Some((99, 100)),
            },
        }];
        assert_eq!(LibraryStore::apply_replay_gain_results(&ok).unwrap(), 1);
        let raw = LibraryStore::load_raw().unwrap();
        let track = &raw["Album"].tracks.as_ref().unwrap()[0];
        assert!(
            !track.extra.contains_key(REPLAY_GAIN_WRITE_FAILED_KEY),
            "a successful write clears the marker"
        );
        assert_eq!((track.mtime, track.size), (Some(99), Some(100)));
    }

    #[test]
    fn set_album_cover_assigns_a_file_url_and_returns_the_path() {
        let env = TestEnv::new("library-cover");
        let mut lib = LibraryMap::new();
        lib.insert(
            "Covered".to_owned(),
            AlbumDto {
                name: Some("Covered".to_owned()),
                artist: Some("A".to_owned()),
                ..Default::default()
            },
        );
        LibraryStore::save_raw(&lib).unwrap();

        let png = solid_png(16, 16, [10, 20, 30]);
        let saved = LibraryStore::set_album_cover("Covered", &png)
            .unwrap()
            .expect("cover saved");
        assert!(
            saved.starts_with(env.app_dir.join("covers")),
            "{saved:?} is not in the cover store"
        );
        assert!(saved.is_file());

        let url = CoverPaths::to_file_url(&saved);
        let after = LibraryStore::load_raw().unwrap();
        let covered = &after["Covered"];
        assert_eq!(covered.cover_art.as_deref(), Some(url.as_str()));
        assert_eq!(covered.cover_art_full.as_deref(), Some(url.as_str()));

        assert_eq!(LibraryStore::set_album_cover("Unknown", &png).unwrap(), None);
    }

    #[test]
    fn set_album_cover_for_only_touches_the_named_artists_same_title_album() {
        let _env = TestEnv::new("library-cover-for");
        let mut lib = LibraryMap::new();
        // Two albums sharing the DTO title "Greatest Hits": the map key for Artist B's album is
        // suffixed, so a name-only lookup would always hit Artist A's entry.
        lib.insert(
            "Greatest Hits".to_owned(),
            AlbumDto {
                name: Some("Greatest Hits".to_owned()),
                artist: Some("Artist A".to_owned()),
                cover_art: Some("file:///cover-a.jpg".to_owned()),
                cover_art_full: Some("file:///cover-a.jpg".to_owned()),
                ..Default::default()
            },
        );
        lib.insert(
            "Greatest Hits (Artist B)".to_owned(),
            AlbumDto {
                name: Some("Greatest Hits".to_owned()),
                artist: Some("Artist B".to_owned()),
                ..Default::default()
            },
        );
        LibraryStore::save_raw(&lib).unwrap();

        let png = solid_png(16, 16, [30, 20, 10]);
        let saved = LibraryStore::set_album_cover_for("Greatest Hits", "Artist B", &png)
            .unwrap()
            .expect("cover saved");
        let url = CoverPaths::to_file_url(&saved);

        let after = LibraryStore::load_raw().unwrap();
        assert_eq!(
            after["Greatest Hits (Artist B)"].cover_art.as_deref(),
            Some(url.as_str()),
            "Artist B's album gets the cover"
        );
        assert_eq!(
            after["Greatest Hits"].cover_art.as_deref(),
            Some("file:///cover-a.jpg"),
            "Artist A's same-title album keeps its own cover"
        );
        assert_eq!(
            after["Greatest Hits"].cover_art_full.as_deref(),
            Some("file:///cover-a.jpg")
        );
    }

    #[test]
    fn custom_dto_deserialize_handles_lenient_fields_nulls_and_extra() {
        let raw = serde_json::json!({
            "name": "Echoes",
            "artist": null,
            "year": "2024",
            "addedAt": 1700000000.0,
            "albumExtra": {"keep": true},
            "tracks": [{
                "id": "t1",
                "duration": "123.5",
                "filePath": "/music/echoes.flac",
                "trackNumber": "7",
                "discNumber": null,
                "sampleRate": 48000.0,
                "bitsPerSample": "24",
                "channels": 2,
                "replayGain": {"trackGain": -6.5}
            }]
        });
        let dto: AlbumDto = serde_json::from_str(&raw.to_string()).unwrap();
        assert_eq!(dto.name.as_deref(), Some("Echoes"));
        assert_eq!(dto.artist, None);
        assert_eq!(dto.year, 2024);
        assert_eq!(dto.added_at, 1700000000);
        assert_eq!(dto.extra["albumExtra"], serde_json::json!({"keep": true}));

        let track = &dto.tracks.as_ref().unwrap()[0];
        assert_eq!(track.duration, 123.5);
        assert_eq!(track.track_number, Some(7));
        assert_eq!(track.disc_number, 0);
        assert_eq!(track.sample_rate, 48000);
        assert_eq!(track.bits_per_sample, 24);
        assert_eq!(track.channels, 2);
        assert_eq!(track.extra["replayGain"]["trackGain"], -6.5);

        let round_trip: AlbumDto = serde_json::from_value(serde_json::to_value(&dto).unwrap()).unwrap();
        assert_eq!(round_trip.year, 2024);
        assert_eq!(round_trip.extra["albumExtra"], serde_json::json!({"keep": true}));
        assert_eq!(
            round_trip.tracks.as_ref().unwrap()[0].extra["replayGain"]["trackGain"],
            -6.5
        );
    }
}
