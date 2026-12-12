//! Full and single-playlist export onto the desktop ZIP bundle layer.

use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use crate::collections::{CollectionsData, PlaylistData};
use crate::covers::ImageLimits;
use crate::listens::ListenStore;
use crate::paths::CoverPaths;
use crate::playlist_io::{
    BackupBundle, BackupCoverFile, BackupListenFile, MAX_BACKUP_COVER_BYTES,
    MAX_BACKUP_COVER_COUNT, MAX_BACKUP_COVERS_TOTAL_BYTES, MAX_BACKUP_JSON_BYTES,
    MAX_BACKUP_LISTEN_FILE_BYTES, MAX_BACKUP_LISTEN_FILES, MAX_BACKUP_LISTENS_TOTAL_BYTES,
    android_export_cover_name, is_android_cover_filename, is_content_cover_filename,
    write_backup_zip, write_file_direct_or_cleanup,
};
use crate::settings::AppSettings;
use crate::stats::PlayStats;

use super::{BackupError, DEVICE_LOCAL_SETTINGS_KEYS};

const FILE_COLLECTIONS: &str = "native-collections.json";
const FILE_STATS: &str = "native-stats.json";
const FILE_SETTINGS: &str = "native-settings.json";

/// Serializes `value`, enforcing the per-file backup JSON budget.
fn json_pretty_checked<T: Serialize>(file: &'static str, value: &T) -> Result<String, BackupError> {
    let json = serde_json::to_string_pretty(value).map_err(|e| BackupError::InvalidJson {
        file,
        message: e.to_string(),
    })?;
    if json.len() > MAX_BACKUP_JSON_BYTES {
        return Err(BackupError::TooLarge {
            what: file,
            limit: "16 MiB".to_owned(),
        });
    }
    Ok(json)
}

/// Settings JSON with the device-local keys removed (tokens and machine-specific fields must never
/// leave the device). `LibraryFolders` stays: it is the path-mapping hint for the import.
fn settings_json_for_backup(settings: &AppSettings) -> Result<String, BackupError> {
    let mut value = serde_json::to_value(settings).map_err(|e| BackupError::InvalidJson {
        file: FILE_SETTINGS,
        message: e.to_string(),
    })?;
    if let Value::Object(map) = &mut value {
        for key in DEVICE_LOCAL_SETTINGS_KEYS {
            map.remove(key);
        }
    }
    json_pretty_checked(FILE_SETTINGS, &value)
}

/// The history as backup entries (`listens/<year>.jsonl`) in the on-disk format. Fails rather
/// than writing a backup that its own import would refuse.
pub fn listen_files_for_backup(store: &ListenStore) -> Result<Vec<BackupListenFile>, BackupError> {
    if let Some(year) = store.poisoned_years().next() {
        return Err(BackupError::ListenYearUnreadable(year));
    }
    let years = store.year_files()?;
    if years.len() > MAX_BACKUP_LISTEN_FILES {
        return Err(BackupError::TooLarge {
            what: "The listening history",
            limit: format!("{MAX_BACKUP_LISTEN_FILES} files"),
        });
    }
    let mut total = 0usize;
    let mut out = Vec::with_capacity(years.len());
    for (year, bytes) in years {
        if bytes.len() > MAX_BACKUP_LISTEN_FILE_BYTES {
            return Err(BackupError::TooLarge {
                what: "A listening-history year",
                limit: "32 MiB".to_owned(),
            });
        }
        total = total.saturating_add(bytes.len());
        if total > MAX_BACKUP_LISTENS_TOTAL_BYTES {
            return Err(BackupError::TooLarge {
                what: "The listening history",
                limit: "128 MiB".to_owned(),
            });
        }
        out.push(BackupListenFile {
            name: format!("{year}.jsonl"),
            bytes,
        });
    }
    Ok(out)
}

/// Exports collections, stats, portable settings and the listening history as a backup bundle.
/// Referenced playlist covers are stored under their own managed name (`c_*` or `native_pl_*`);
/// a corrupt or unreadable cover is dropped from the export instead of failing it.
pub fn export_backup_bundle(
    collections: &CollectionsData,
    stats: &PlayStats,
    settings: &AppSettings,
    listen_store: &ListenStore,
) -> Result<BackupBundle, BackupError> {
    let (exported_collections, playlist_covers) = export_collections_with_covers(collections)?;
    Ok(BackupBundle {
        collections_json: Some(json_pretty_checked(
            FILE_COLLECTIONS,
            &exported_collections,
        )?),
        stats_json: Some(json_pretty_checked(FILE_STATS, stats)?),
        settings_json: Some(settings_json_for_backup(settings)?),
        playlist_covers,
        listen_files: listen_files_for_backup(listen_store)?,
    })
}

/// Exports a single custom playlist and its referenced cover(s) in the desktop-compatible backup
/// format (`liked: []`, `smart: null`, no stats, settings or history).
pub fn export_playlist_backup_bundle(playlist: &PlaylistData) -> Result<BackupBundle, BackupError> {
    let single = CollectionsData {
        liked: Vec::new(),
        playlists: vec![playlist.clone()],
        smart: None,
        imported_from: None,
        extra: serde_json::Map::new(),
    };
    let (exported, playlist_covers) = export_collections_with_covers(&single)?;
    Ok(BackupBundle {
        collections_json: Some(json_pretty_checked(FILE_COLLECTIONS, &exported)?),
        stats_json: None,
        settings_json: None,
        playlist_covers,
        listen_files: Vec::new(),
    })
}

/// Rewrites `coverArt` to the relative `covers/<name>` form and returns the deduplicated cover
/// bytes. The stored name is kept when it is already a valid backup name; other managed names get
/// a deterministic `native_pl_*` name. A cover that fails readability or image sanity is dropped;
/// more covers than the reader accepts fail the export instead of producing an unrestorable ZIP.
fn export_collections_with_covers(
    collections: &CollectionsData,
) -> Result<(CollectionsData, Vec<BackupCoverFile>), BackupError> {
    let mut exported = collections.clone();
    let mut seen_names = HashSet::new();
    let mut playlist_covers = Vec::new();
    let mut total_cover_bytes = 0usize;
    let cover_dir = CoverPaths::cover_dir();
    let canon_cover_dir = fs::canonicalize(&cover_dir).ok();
    for playlist in &mut exported.playlists {
        let Some(local) = CoverPaths::to_local_path(playlist.cover_art.as_deref()) else {
            playlist.cover_art = None;
            continue;
        };
        if !CoverPaths::is_managed_cover_file(&local) {
            playlist.cover_art = None;
            continue;
        }
        if let Some(ref dir) = canon_cover_dir {
            let Ok(canon) = fs::canonicalize(&local) else {
                playlist.cover_art = None;
                continue;
            };
            if !canon.starts_with(dir) {
                playlist.cover_art = None;
                continue;
            }
        }
        let Ok(meta) = fs::metadata(&local) else {
            playlist.cover_art = None;
            continue;
        };
        if !meta.is_file() || meta.len() > MAX_BACKUP_COVER_BYTES as u64 {
            playlist.cover_art = None;
            continue;
        }
        let Ok(bytes) = fs::read(&local) else {
            playlist.cover_art = None;
            continue;
        };
        if bytes.len() > MAX_BACKUP_COVER_BYTES || !ImageLimits::is_sane_bytes(&bytes) {
            playlist.cover_art = None;
            continue;
        }
        let base = local.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let export_name = if is_android_cover_filename(base) || is_content_cover_filename(base) {
            base.to_owned()
        } else {
            android_export_cover_name(&local, &bytes)
        };
        if seen_names.contains(&export_name) {
            playlist.cover_art = Some(format!("covers/{export_name}"));
            continue;
        }
        if playlist_covers.len() >= MAX_BACKUP_COVER_COUNT {
            return Err(BackupError::TooLarge {
                what: "The playlist cover set",
                limit: format!("{MAX_BACKUP_COVER_COUNT} files"),
            });
        }
        if total_cover_bytes.saturating_add(bytes.len()) > MAX_BACKUP_COVERS_TOTAL_BYTES {
            playlist.cover_art = None;
            continue;
        }
        total_cover_bytes += bytes.len();
        seen_names.insert(export_name.clone());
        playlist.cover_art = Some(format!("covers/{export_name}"));
        playlist_covers.push(BackupCoverFile {
            name: export_name,
            bytes,
        });
    }
    Ok((exported, playlist_covers))
}

/// Writes a full backup ZIP directly to `dest`. Returns the number of covers written.
pub fn export_backup_zip_file(
    dest: &Path,
    collections: &CollectionsData,
    stats: &PlayStats,
    settings: &AppSettings,
    listen_store: &ListenStore,
) -> Result<usize, BackupError> {
    let bundle = export_backup_bundle(collections, stats, settings, listen_store)?;
    let cover_count = bundle.playlist_covers.len();
    write_file_direct_or_cleanup(dest, |file| {
        let mut file = write_backup_zip(file, &bundle)?;
        file.flush()?;
        Ok(())
    })?;
    Ok(cover_count)
}

/// Writes a single-playlist backup ZIP directly to `dest`. Returns the number of covers written.
pub fn export_playlist_zip_file(
    dest: &Path,
    playlist: &PlaylistData,
) -> Result<usize, BackupError> {
    let bundle = export_playlist_backup_bundle(playlist)?;
    let cover_count = bundle.playlist_covers.len();
    write_file_direct_or_cleanup(dest, |file| {
        let mut file = write_backup_zip(file, &bundle)?;
        file.flush()?;
        Ok(())
    })?;
    Ok(cover_count)
}
