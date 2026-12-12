//! Validation-first import preparation: no store locks, no disk writes, all IDs remapped.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::{Map, Value};

use crate::collections::{CollectionsData, PlaylistData, SmartPlaylistData};
use crate::covers::ImageLimits;
use crate::library::LibraryStore;
use crate::listens::Listen;
use crate::listens::store::parse_year_lines;
use crate::models::Album;
use crate::paths::CoverPaths;
use crate::playlist_io::{
    BackupBundle, BackupCoverFile, BackupListenFile, MAX_BACKUP_COVER_BYTES,
    MAX_BACKUP_COVER_COUNT, MAX_BACKUP_COVERS_TOTAL_BYTES, MAX_BACKUP_JSON_BYTES,
    MAX_BACKUP_LISTEN_FILE_BYTES, MAX_BACKUP_LISTEN_FILES, MAX_BACKUP_LISTENS_TOTAL_BYTES,
    MapOutcome, TrackPathMapper, extract_cover_basename, validate_import_cover_filename,
};
use crate::settings::AppSettings;
use crate::stats::{PlayStat, PlayStats};

use super::merge::merge_stat_entry_indexed;
use super::{BackupError, BackupImportOptions};

const FILE_COLLECTIONS: &str = "native-collections.json";
const FILE_STATS: &str = "native-stats.json";

pub(super) struct PreparedPlaylist {
    pub(super) data: PlaylistData,
    pub(super) raw_cover_basename: Option<String>,
}

pub(super) struct PreparedCollections {
    pub(super) liked: Vec<String>,
    pub(super) playlists: Vec<PreparedPlaylist>,
    pub(super) smart: Option<Vec<SmartPlaylistData>>,
    pub(super) imported_from: Option<String>,
    pub(super) extra: Map<String, Value>,
}

/// Parsed settings plus the raw keys the backup carried, so a missing key never resets the local
/// value (an Android backup has no desktop `PeqProfile`, for example).
pub(super) struct ImportedSettings {
    pub(super) data: AppSettings,
    pub(super) present: Map<String, Value>,
}

/// Validated, pre-remapped import ready to apply with minimal lock hold times.
///
/// Created by [`prepare_backup_import`]. Call [`Self::write_covers`] once, then the `apply_*`
/// methods on the loaded stores, and [`Self::take_listens`] for the listening history. The
/// convenience [`super::import_backup_bundle`] does all of that and runs the cover GC.
pub struct PreparedImport {
    pub(super) collections: Option<PreparedCollections>,
    pub(super) stats: Option<HashMap<String, PlayStat>>,
    pub(super) settings: Option<ImportedSettings>,
    pub(super) settings_skipped: bool,
    pub(super) covers: Vec<BackupCoverFile>,
    pub(super) cover_urls: HashMap<String, String>,
    pub(super) pinned_paths: HashSet<PathBuf>,
    pub(super) restored_cover_paths: Vec<PathBuf>,
    pub(super) covers_restored: usize,
    pub(super) covers_reused: usize,
    pub(super) covers_rejected: usize,
    pub(super) listens: Option<Vec<Listen>>,
    pub(super) source_roots: Vec<String>,
    pub(super) replace: bool,
    pub(super) has_collections: bool,
    pub(super) liked_added: usize,
    pub(super) playlists_imported: usize,
    pub(super) smart_playlists_imported: usize,
    pub(super) stats_imported: bool,
    pub(super) settings_imported: bool,
    pub(super) tracks_exact: usize,
    pub(super) tracks_remapped: usize,
    pub(super) tracks_unmatched: usize,
}

/// Parses the `listens/<year>.jsonl` entries (names, counts, sizes). `None` when the backup has
/// no history; torn or foreign lines are skipped, like the on-disk loader.
pub fn parse_listen_files(files: &[BackupListenFile]) -> Result<Option<Vec<Listen>>, BackupError> {
    if files.is_empty() {
        return Ok(None);
    }
    if files.len() > MAX_BACKUP_LISTEN_FILES {
        return Err(BackupError::TooLarge {
            what: "The listening history",
            limit: format!("{MAX_BACKUP_LISTEN_FILES} files"),
        });
    }
    let mut total = 0usize;
    let mut listens = Vec::new();
    for file in files {
        if !BackupListenFile::is_valid_name(&file.name) {
            return Err(BackupError::InvalidJson {
                file: "listens/",
                message: format!("unexpected history file name '{}'", file.name),
            });
        }
        if file.bytes.len() > MAX_BACKUP_LISTEN_FILE_BYTES {
            return Err(BackupError::TooLarge {
                what: "A listening-history file",
                limit: "32 MiB".to_owned(),
            });
        }
        total = total.saturating_add(file.bytes.len());
        if total > MAX_BACKUP_LISTENS_TOTAL_BYTES {
            return Err(BackupError::TooLarge {
                what: "The listening history",
                limit: "128 MiB".to_owned(),
            });
        }
        let (parsed, _foreign, _torn) = parse_year_lines(&String::from_utf8_lossy(&file.bytes));
        listens.extend(parsed);
    }
    Ok(Some(listens))
}

fn push_unique_roots(out: &mut Vec<String>, roots: &[String]) {
    for root in roots {
        let trimmed = root.trim();
        if !trimmed.is_empty() && !out.iter().any(|existing| existing == trimmed) {
            out.push(trimmed.to_owned());
        }
    }
}

fn required_cover_names(collections: &CollectionsData) -> HashSet<String> {
    let mut needed = HashSet::new();
    for playlist in &collections.playlists {
        if let Some(base) = extract_cover_basename(playlist.cover_art.as_deref())
            && validate_import_cover_filename(&base).is_ok()
        {
            needed.insert(base.to_ascii_lowercase());
        }
    }
    needed
}

/// Validates every JSON payload and cover file and remaps all track IDs in memory before any
/// disk writes or store locks are taken.
pub fn prepare_backup_import(
    bundle: BackupBundle,
    albums: &[Album],
    options: &BackupImportOptions,
) -> Result<PreparedImport, BackupError> {
    if bundle.collections_json.is_none()
        && bundle.stats_json.is_none()
        && bundle.settings_json.is_none()
        && bundle.listen_files.is_empty()
    {
        return Err(BackupError::EmptyBackup);
    }
    let parsed_listens = parse_listen_files(&bundle.listen_files)?;
    let parsed_collections = match &bundle.collections_json {
        Some(raw) => {
            if raw.len() > MAX_BACKUP_JSON_BYTES {
                return Err(BackupError::TooLarge {
                    what: FILE_COLLECTIONS,
                    limit: "16 MiB".to_owned(),
                });
            }
            Some(serde_json::from_str::<CollectionsData>(raw).map_err(|e| {
                BackupError::InvalidJson {
                    file: FILE_COLLECTIONS,
                    message: e.to_string(),
                }
            })?)
        }
        None => None,
    };
    let parsed_stats = match &bundle.stats_json {
        Some(raw) => {
            if raw.len() > MAX_BACKUP_JSON_BYTES {
                return Err(BackupError::TooLarge {
                    what: FILE_STATS,
                    limit: "16 MiB".to_owned(),
                });
            }
            Some(
                serde_json::from_str::<PlayStats>(raw).map_err(|e| BackupError::InvalidJson {
                    file: FILE_STATS,
                    message: e.to_string(),
                })?,
            )
        }
        None => None,
    };
    // Settings are optional and never sink the rest of the backup: an oversized or non-object
    // payload is skipped and reported.
    let mut settings_skipped = false;
    let parsed_settings = match &bundle.settings_json {
        Some(raw) if raw.len() <= MAX_BACKUP_JSON_BYTES => {
            let present = serde_json::from_str::<Map<String, Value>>(raw).ok();
            match (present, AppSettings::parse_reporting(raw)) {
                (Some(present), Some((data, _note))) => Some(ImportedSettings { data, present }),
                _ => {
                    settings_skipped = true;
                    None
                }
            }
        }
        Some(_) => {
            settings_skipped = true;
            None
        }
        None => None,
    };

    let needed_covers = parsed_collections
        .as_ref()
        .map(required_cover_names)
        .unwrap_or_default();
    if bundle.playlist_covers.len() > MAX_BACKUP_COVER_COUNT {
        return Err(BackupError::TooLarge {
            what: "The playlist cover set",
            limit: format!("{MAX_BACKUP_COVER_COUNT} files"),
        });
    }
    let mut total_cover_bytes = 0usize;
    let mut validated_covers: HashMap<String, BackupCoverFile> = HashMap::new();
    let mut covers_rejected = 0usize;
    for cover in bundle.playlist_covers {
        // A single bad cover only drops that playlist's cover; the rest still imports.
        if validate_import_cover_filename(&cover.name).is_err()
            || cover.bytes.len() > MAX_BACKUP_COVER_BYTES
            || !ImageLimits::is_sane_bytes(&cover.bytes)
        {
            covers_rejected += 1;
            continue;
        }
        total_cover_bytes = total_cover_bytes.saturating_add(cover.bytes.len());
        if total_cover_bytes > MAX_BACKUP_COVERS_TOTAL_BYTES {
            return Err(BackupError::TooLarge {
                what: "The playlist cover set",
                limit: "50 MiB".to_owned(),
            });
        }
        validated_covers
            .entry(cover.name.to_ascii_lowercase())
            .or_insert(cover);
    }
    let covers: Vec<BackupCoverFile> = validated_covers
        .into_iter()
        .filter(|(key, _)| needed_covers.contains(key))
        .map(|(_, cover)| cover)
        .collect();

    let mut source_roots = Vec::new();
    if let Some(override_root) = options.source_root_override.as_deref() {
        let trimmed = override_root.trim();
        if !trimmed.is_empty() {
            source_roots.push(trimmed.to_owned());
        }
    }
    if let Some(settings) = &parsed_settings {
        push_unique_roots(&mut source_roots, &settings.data.library_folders);
        if let Some(Value::Array(roots)) = settings
            .data
            .extra
            .get(crate::settings::KEY_BACKUP_SOURCE_ROOTS)
        {
            let roots: Vec<String> = roots
                .iter()
                .filter_map(|value| value.as_str().map(str::to_owned))
                .collect();
            push_unique_roots(&mut source_roots, &roots);
        }
    }

    let mapper = TrackPathMapper::from_albums(albums, &source_roots);
    let mut track_outcomes: HashMap<String, MapOutcome> = HashMap::new();
    let mut resolve_track = |raw_id: &str| -> String {
        track_outcomes
            .entry(raw_id.to_owned())
            .or_insert_with(|| mapper.map_id(raw_id))
            .target_id()
            .to_owned()
    };
    let collections = parsed_collections.map(|imported| {
        let liked = crate::playlist_io::dedupe_preserving_order(
            imported.liked.iter().map(|id| resolve_track(id)),
        );
        let playlists = imported
            .playlists
            .into_iter()
            .map(|mut playlist| {
                playlist.track_ids = crate::playlist_io::dedupe_preserving_order(
                    playlist.track_ids.iter().map(|id| resolve_track(id)),
                );
                let raw_cover_basename = extract_cover_basename(playlist.cover_art.as_deref())
                    .filter(|base| validate_import_cover_filename(base).is_ok());
                playlist.cover_art = None;
                PreparedPlaylist {
                    data: playlist,
                    raw_cover_basename,
                }
            })
            .collect();
        PreparedCollections {
            liked,
            playlists,
            smart: imported.smart,
            imported_from: imported.imported_from,
            extra: imported.extra,
        }
    });
    let stats = parsed_stats.map(|imported| {
        let mut mapped_tracks: HashMap<String, PlayStat> =
            HashMap::with_capacity(imported.tracks.len());
        let mut ci_index: HashMap<String, String> = HashMap::with_capacity(imported.tracks.len());
        for (raw_id, stat) in imported.tracks {
            let dst_id = resolve_track(&raw_id);
            merge_stat_entry_indexed(&mut mapped_tracks, &mut ci_index, dst_id, stat);
        }
        mapped_tracks
    });
    let listens = parsed_listens.map(|mut listens| {
        for listen in &mut listens {
            if let Some(id) = listen.id.take() {
                listen.id = Some(resolve_track(&id));
            }
        }
        listens
    });
    let (mut tracks_exact, mut tracks_remapped, mut tracks_unmatched) = (0, 0, 0);
    for outcome in track_outcomes.values() {
        match outcome {
            MapOutcome::Exact(_) => tracks_exact += 1,
            MapOutcome::Remapped(_) => tracks_remapped += 1,
            MapOutcome::Unmatched(_) => tracks_unmatched += 1,
        }
    }
    let has_collections = collections.is_some();
    Ok(PreparedImport {
        collections,
        stats,
        settings: parsed_settings,
        settings_skipped,
        covers,
        cover_urls: HashMap::new(),
        pinned_paths: HashSet::new(),
        restored_cover_paths: Vec::new(),
        covers_restored: 0,
        covers_reused: 0,
        covers_rejected,
        listens,
        source_roots,
        replace: options.replace,
        has_collections,
        liked_added: 0,
        playlists_imported: 0,
        smart_playlists_imported: 0,
        stats_imported: false,
        settings_imported: false,
        tracks_exact,
        tracks_remapped,
        tracks_unmatched,
    })
}

impl PreparedImport {
    /// Whether the backup replaces local data (rather than merging into it).
    pub fn is_replace(&self) -> bool {
        self.replace
    }

    /// Whether the backup carries play stats.
    pub fn has_stats(&self) -> bool {
        self.stats.is_some()
    }

    /// Whether the backup carries collections.
    pub fn has_collections(&self) -> bool {
        self.has_collections
    }

    /// Whether the import learned source roots (used to decide whether settings must be saved).
    pub fn has_source_roots(&self) -> bool {
        !self.source_roots.is_empty()
    }

    /// Cover paths captured from the caller's pin sets and written by [`Self::write_covers`].
    /// Staged callers pass this to [`super::gc_after_import`] after saving the collections.
    pub fn pinned_paths(&self) -> &HashSet<PathBuf> {
        &self.pinned_paths
    }

    /// The number of listens carried by the backup (before [`Self::take_listens`]).
    pub fn listens_in_backup(&self) -> usize {
        self.listens.as_ref().map_or(0, Vec::len)
    }

    /// The backup's listening history (ids remapped), once; `None` when it had none.
    pub fn take_listens(&mut self) -> Option<Vec<Listen>> {
        self.listens.take()
    }

    /// Writes validated playlist covers into `CoverPaths::cover_dir()` as their stored name,
    /// without overwriting an existing non-empty file, under [`LibraryStore::write_lock`].
    /// Pins the resulting paths into `live_refs`/`pending_refs` (when given) for the cover GC.
    /// Returns the number of covers newly written; existing files count in
    /// [`crate::backup::BackupImportReport::covers_reused`].
    pub fn write_covers(
        &mut self,
        live_refs: Option<&Mutex<HashSet<PathBuf>>>,
        pending_refs: Option<&Mutex<HashSet<PathBuf>>>,
    ) -> Result<usize, BackupError> {
        if let Some(refs) = live_refs
            && let Ok(guard) = refs.lock()
        {
            self.pinned_paths.extend(guard.iter().cloned());
        }
        if let Some(refs) = pending_refs
            && let Ok(guard) = refs.lock()
        {
            self.pinned_paths.extend(guard.iter().cloned());
        }
        if self.covers.is_empty() {
            return Ok(0);
        }
        let cover_dir = CoverPaths::cover_dir();
        std::fs::create_dir_all(&cover_dir)?;
        let _guard = LibraryStore::write_lock()
            .lock()
            .map_err(|_| BackupError::Io(std::io::Error::other("library write lock poisoned")))?;
        for cover in &self.covers {
            let dest = cover_dir.join(&cover.name);
            let exists_non_empty =
                std::fs::metadata(&dest).is_ok_and(|meta| meta.is_file() && meta.len() > 0);
            if exists_non_empty {
                self.covers_reused += 1;
            } else {
                crate::json_store::write_atomic(&dest, &cover.bytes)?;
                self.covers_restored += 1;
            }
            self.pinned_paths.insert(dest.clone());
            if !self.restored_cover_paths.contains(&dest) {
                self.restored_cover_paths.push(dest.clone());
            }
            self.cover_urls.insert(
                cover.name.to_ascii_lowercase(),
                CoverPaths::to_file_url(&dest),
            );
        }
        let pin = |path: &PathBuf| {
            if let Some(pending) = pending_refs
                && let Ok(mut guard) = pending.lock()
            {
                guard.insert(path.clone());
            }
            if let Some(refs) = live_refs
                && let Ok(mut guard) = refs.lock()
            {
                guard.insert(path.clone());
            }
        };
        for path in &self.restored_cover_paths {
            pin(path);
        }
        Ok(self.covers_restored)
    }
}
