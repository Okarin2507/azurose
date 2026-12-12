//! Applying a prepared import to the stores, plus the end-to-end convenience import and the
//! post-import cover GC.

use std::collections::HashSet;
use std::path::PathBuf;

use crate::collections::{CollectionsData, CollectionsStore, PlaylistData};
use crate::covers::{PlaylistCovers, delete_unreferenced_covers_with_extra};
use crate::library::LibraryStore;
use crate::listens::{ListenHistory, ListenStore};
use crate::models::Album;
use crate::paths::CoverPaths;
use crate::playlist_io::dedupe_preserving_order;
use crate::settings::AppSettings;
use crate::smart::SmartPlaylists;
use crate::stats::PlayStats;

use super::import::PreparedImport;
use super::merge::{merge_playlists, merge_settings, merge_smart_playlists};
use super::remap::append_backup_source_roots;
use super::{BackupError, BackupImportOptions, BackupImportReport};

impl PreparedImport {
    /// Applies pre-remapped collections in merge or replace mode. Returns the old playlist cover
    /// URLs that the caller may hand to the cover GC (all replaced ones in replace mode, the
    /// replaced covers in merge mode).
    pub fn apply_collections(&mut self, current: &mut CollectionsData) -> Vec<String> {
        let Some(imported) = self.collections.take() else {
            return Vec::new();
        };
        self.playlists_imported = imported.playlists.len();
        self.smart_playlists_imported = imported.smart.as_ref().map_or(0, Vec::len);
        let cover_dir = CoverPaths::cover_dir();
        let mapped_playlists: Vec<PlaylistData> = imported
            .playlists
            .into_iter()
            .map(|mut prepared| {
                prepared.data.cover_art = prepared.raw_cover_basename.as_deref().and_then(|base| {
                    self.cover_urls
                        .get(&base.to_ascii_lowercase())
                        .cloned()
                        .or_else(|| {
                            let target = cover_dir.join(base);
                            target.is_file().then(|| CoverPaths::to_file_url(&target))
                        })
                });
                prepared.data
            })
            .collect();
        let mut old_replaced_covers = Vec::new();
        if self.replace {
            for playlist in &current.playlists {
                if let Some(url) = &playlist.cover_art {
                    old_replaced_covers.push(url.clone());
                }
            }
            self.liked_added = imported.liked.len();
            current.liked = imported.liked;
            current.playlists = mapped_playlists;
            current.smart = imported.smart;
            if imported.imported_from.is_some() {
                current.imported_from = imported.imported_from;
            }
            for (key, value) in imported.extra {
                current.extra.insert(key, value);
            }
        } else {
            let before_liked: HashSet<String> = current.liked.iter().cloned().collect();
            self.liked_added = imported
                .liked
                .iter()
                .filter(|id| !before_liked.contains(*id))
                .count();
            current.liked =
                dedupe_preserving_order(current.liked.iter().cloned().chain(imported.liked));
            merge_playlists(
                &mut current.playlists,
                mapped_playlists,
                &mut old_replaced_covers,
            );
            if let Some(imported_smart) = imported.smart {
                let existing = current.smart.get_or_insert_with(Vec::new);
                merge_smart_playlists(existing, imported_smart);
            }
            if current.imported_from.is_none() {
                current.imported_from = imported.imported_from;
            }
            for (key, value) in imported.extra {
                current.extra.insert(key, value);
            }
        }
        // Android's `ensure_default_smart_playlists`: a restore of a backup without smart
        // playlists (a single-playlist ZIP has `smart: null`) recreates the built-in examples.
        if current.smart.is_none() {
            current.smart = Some(SmartPlaylists::examples());
        }
        old_replaced_covers
    }

    /// Merges/replaces pre-remapped play stats and invalidates the lazy lookup index.
    /// Returns whether stats were applied.
    pub fn apply_stats(&mut self, current: &mut PlayStats) -> bool {
        let Some(mapped_tracks) = self.stats.take() else {
            return false;
        };
        if self.replace {
            current.tracks = mapped_tracks;
        } else {
            let mut ci_index = super::merge::build_stats_ci_index(&current.tracks);
            for (dst_id, stat) in mapped_tracks {
                super::merge::merge_stat_entry_indexed(
                    &mut current.tracks,
                    &mut ci_index,
                    dst_id,
                    stat,
                );
            }
        }
        current.invalidate_index();
        self.stats_imported = true;
        true
    }

    /// Merges portable settings (keeping every device-local value) and records the backup's
    /// source roots for the post-scan remap. Returns whether settings data was applied.
    pub fn apply_settings(&mut self, current: &mut AppSettings) -> bool {
        let imported = self.settings.take();
        let had_settings = imported.is_some();
        if let Some(imported) = imported {
            merge_settings(current, imported.data, &imported.present, self.replace);
            self.settings_imported = true;
        }
        if !self.source_roots.is_empty() {
            append_backup_source_roots(current, &self.source_roots);
        }
        had_settings
    }

    /// The report for this import, reading the resulting store state for the "total" counts.
    pub fn report(&self, collections: &CollectionsData, stats: &PlayStats) -> BackupImportReport {
        BackupImportReport {
            collections_imported: self.has_collections,
            liked_added: self.liked_added,
            liked_total: collections.liked.len(),
            playlists_imported: self.playlists_imported,
            playlists_total: collections.playlists.len(),
            smart_playlists_imported: self.smart_playlists_imported,
            smart_playlists_total: collections.smart.as_ref().map_or(0, Vec::len),
            stats_imported: self.stats_imported,
            stats_track_count: stats.tracks.len(),
            settings_imported: self.settings_imported,
            settings_skipped: self.settings_skipped,
            tracks_exact: self.tracks_exact,
            tracks_remapped: self.tracks_remapped,
            tracks_unmatched: self.tracks_unmatched,
            covers_restored: self.covers_restored,
            covers_reused: self.covers_reused,
            covers_rejected: self.covers_rejected,
            listens_in_backup: self.listens_in_backup(),
            listens_added: 0,
        }
    }
}

/// Convenience import for tests and tools: validates and applies a backup bundle onto the stores
/// in `CoverPaths::app_dir()`.
///
/// The engine should not use this. It owns a live [`ListenHistory`] and must use the staged API
/// ([`super::prepare_backup_import`], [`PreparedImport::write_covers`], the `apply_*` methods,
/// [`PreparedImport::take_listens`]) so the imported listens go through that history instead of a
/// second store instance. This function also bypasses the listening-history setting: a backup's
/// listens are restored even when recording is off.
///
/// Stages are applied sequentially, and an error in a later stage leaves earlier stores already
/// saved. Each store keeps its previous file as `.bak`, so the import is recoverable but not
/// atomic across stores.
pub fn import_backup_bundle(
    bundle: crate::playlist_io::BackupBundle,
    albums: &[Album],
    options: &BackupImportOptions,
) -> Result<BackupImportReport, BackupError> {
    let mut prepared = super::prepare_backup_import(bundle, albums, options)?;
    let listens_in_backup = prepared.listens_in_backup();
    prepared.write_covers(None, None)?;
    let mut collections = CollectionsStore::load();
    let old_covers = prepared.apply_collections(&mut collections);
    if prepared.has_collections() {
        CollectionsStore::try_save(&collections)?;
    }
    PlayStats::with_lock(|stats| {
        let imported = prepared.apply_stats(stats);
        if imported {
            stats.try_save()?;
        }
        Ok::<bool, BackupError>(imported)
    })?;
    let mut settings = AppSettings::load();
    let settings_imported = prepared.apply_settings(&mut settings);
    if settings_imported || prepared.has_source_roots() {
        settings.try_save()?;
    }
    let mut listens_added = 0usize;
    if let Some(listens) = prepared.take_listens() {
        let history = ListenHistory::new(ListenStore::dir(), || true);
        let merge_report = if options.replace {
            history.replace(listens)?
        } else {
            history.merge(listens, history.epoch())?.unwrap_or_default()
        };
        listens_added = merge_report.added;
    }
    let stats = PlayStats::load();
    let mut report = prepared.report(&collections, &stats);
    report.listens_in_backup = listens_in_backup;
    report.listens_added = listens_added;
    if prepared.has_collections() {
        gc_after_import(&old_covers, &collections, &prepared.pinned_paths);
    }
    Ok(report)
}

/// Deletes covers no longer referenced after a successful collections import. Only the cover
/// files that the replaced collections pointed at are candidates, in merge and replace mode
/// alike; covers referenced by the new collections, any album in `library`, or `pinned` survive.
/// When `library.json` cannot be loaded (including a corrupt file without a usable backup), the
/// GC is skipped entirely rather than guessing what is still referenced. Do not call this while
/// holding [`LibraryStore::write_lock`]: it takes that lock while deciding and deleting.
pub fn gc_after_import(
    old_cover_urls: &[String],
    collections: &CollectionsData,
    pinned: &HashSet<PathBuf>,
) {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let mut seen = HashSet::new();
    for old_url in old_cover_urls {
        let Some(full) = CoverPaths::to_local_path(Some(old_url)) else {
            continue;
        };
        let thumb = PlaylistCovers::thumb_for(&full);
        if thumb != full && seen.insert(thumb.clone()) {
            candidates.push(thumb);
        }
        if seen.insert(full.clone()) {
            candidates.push(full);
        }
    }
    if candidates.is_empty() {
        return;
    }
    let _guard = LibraryStore::write_lock()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let library = match LibraryStore::load_raw_locked() {
        Ok(library) => library,
        Err(err) => {
            crate::error_log::write("backup", &format!("cover GC skipped: {err}"));
            return;
        }
    };
    delete_unreferenced_covers_with_extra(&candidates, &library, collections, pinned);
}
