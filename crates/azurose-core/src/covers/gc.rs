use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use crate::collections::{CollectionsData, CollectionsStore};
use crate::library::{LibraryError, LibraryMap, LibraryStore, try_delete};
use crate::paths::CoverPaths;

use super::store::{PlaylistCovers, blur_path_for};

/// Collects every playlist cover path (and any `_thumb.jpg` sibling) from `collections`.
pub fn collect_playlist_cover_paths(collections: &CollectionsData, out: &mut HashSet<PathBuf>) {
    for pl in &collections.playlists {
        if let Some(p) = CoverPaths::to_local_path(pl.cover_art.as_deref()) {
            let thumb = PlaylistCovers::thumb_for(&p);
            if thumb != p {
                out.insert(thumb);
            }
            out.insert(p);
        }
    }
}

/// Every cover file path referenced by albums in `library` or playlists in `collections`.
pub fn referenced_cover_paths(
    library: &LibraryMap,
    collections: &CollectionsData,
) -> HashSet<PathBuf> {
    let mut set = HashSet::new();
    for album in library.values() {
        if let Some(p) = CoverPaths::to_local_path(album.cover_art.as_deref()) {
            set.insert(p);
        }
        if let Some(p) = CoverPaths::to_local_path(album.cover_art_full.as_deref()) {
            set.insert(p);
        }
    }
    collect_playlist_cover_paths(collections, &mut set);
    set
}

/// Deletes any managed cover file (and its unreferenced blur cache) in `candidates` that is no
/// longer referenced in `library`, `collections`, or `extra_refs`.
pub fn delete_unreferenced_covers_with_extra(
    candidates: &[PathBuf],
    library: &LibraryMap,
    collections: &CollectionsData,
    extra_refs: &HashSet<PathBuf>,
) {
    if candidates.is_empty() {
        return;
    }
    let mut referenced = referenced_cover_paths(library, collections);
    referenced.extend(extra_refs.iter().cloned());
    let referenced_blurs: HashSet<PathBuf> =
        referenced.iter().filter_map(|p| blur_path_for(p)).collect();
    for p in candidates {
        if CoverPaths::is_managed_cover_file(p) && !referenced.contains(p) {
            try_delete(p);
            if let Some(blur) = blur_path_for(p)
                && !referenced_blurs.contains(&blur)
            {
                try_delete(&blur);
            }
        }
    }
}

/// Deletes any managed cover file in `candidates` that is no longer referenced in `library` or `collections`.
pub fn delete_unreferenced_covers(
    candidates: &[PathBuf],
    library: &LibraryMap,
    collections: &CollectionsData,
) {
    delete_unreferenced_covers_with_extra(candidates, library, collections, &HashSet::new());
}

#[derive(Debug, Clone, Default)]
pub struct CoverDedupResult {
    pub migrated_albums: usize,
    pub removed_files: usize,
    pub changed_paths: Vec<PathBuf>,
}

/// Sweeps unreferenced managed cover files from `cover_dir`, clearing album cover
/// references whose files are gone. Referenced covers are left exactly as they are.
pub fn deduplicate_and_sweep_covers(
    extra_collections: Option<&CollectionsData>,
    extra_refs: Option<&Mutex<HashSet<PathBuf>>>,
) -> Result<CoverDedupResult, LibraryError> {
    let _guard = LibraryStore::write_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let sweep_started = SystemTime::now();
    let pre_collections = CollectionsStore::load();
    let mut library = LibraryStore::load_raw_locked()?;
    let mut result = CoverDedupResult::default();
    let mut changed_seen: HashSet<PathBuf> = HashSet::new();

    for album in library.values_mut() {
        let thumb = CoverPaths::to_local_path(album.cover_art.as_deref());
        let full = CoverPaths::to_local_path(album.cover_art_full.as_deref());
        let any_present = [thumb.as_ref(), full.as_ref()]
            .into_iter()
            .flatten()
            .any(|path| path.is_file());
        if (thumb.is_some() || full.is_some()) && !any_present {
            for old in [thumb, full].into_iter().flatten() {
                if changed_seen.insert(old.clone()) {
                    result.changed_paths.push(old);
                }
            }
            album.cover_art = None;
            album.cover_art_full = None;
            result.migrated_albums += 1;
        }
    }

    if result.migrated_albums > 0 {
        LibraryStore::save_raw(&library)?;
    }

    let post_collections = CollectionsStore::load();
    let mut referenced = referenced_cover_paths(&library, &pre_collections);
    collect_playlist_cover_paths(&post_collections, &mut referenced);
    if let Some(c) = extra_collections {
        collect_playlist_cover_paths(c, &mut referenced);
    }
    if let Some(refs) = extra_refs
        && let Ok(guard) = refs.lock()
    {
        referenced.extend(guard.iter().cloned());
    }

    let referenced_blurs: HashSet<PathBuf> =
        referenced.iter().filter_map(|p| blur_path_for(p)).collect();

    let cutoff = sweep_started.checked_sub(Duration::from_secs(5));
    if let Ok(entries) = fs::read_dir(CoverPaths::cover_dir()) {
        for entry in entries.flatten() {
            let p = entry.path();
            let sweep_cover = CoverPaths::is_managed_cover_file(&p) && !referenced.contains(&p);
            let sweep_blur = CoverPaths::is_blur_cache_file(&p) && !referenced_blurs.contains(&p);
            // A file whose mtime cannot be read is kept (owner decision, WP2.3 item 2).
            if p.is_file() && (sweep_cover || sweep_blur) {
                let old_enough = fs::metadata(&p)
                    .and_then(|m| m.modified())
                    .ok()
                    .is_some_and(|mtime| cutoff.is_some_and(|c| mtime < c));
                if old_enough && fs::remove_file(&p).is_ok() {
                    result.removed_files += 1;
                }
            }
        }
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use std::fs::OpenOptions;

    use super::super::store::save_cover_bytes;
    use super::*;
    use crate::collections::PlaylistData;
    use crate::library::AlbumDto;
    use crate::test_util::{TempDir, solid_png};

    #[test]
    fn referenced_content_addressed_covers_are_preserved_untouched() {
        let dir = TempDir::new("cover-gc-c-addressed");
        crate::paths::with_test_app_dir(&dir, || {
            let cover_dir = CoverPaths::cover_dir();
            fs::create_dir_all(&cover_dir).unwrap();
            // Referenced `c_*` covers are preserved without re-encoding or clearing references.
            let path = cover_dir.join(format!("c_{}.png", "ab".repeat(32)));
            let bytes = solid_png(1000, 1000, [7, 8, 9]);
            fs::write(&path, &bytes).unwrap();
            let url = CoverPaths::to_file_url(&path);

            let mut lib = LibraryMap::new();
            lib.insert(
                "Big".to_owned(),
                AlbumDto {
                    name: Some("Big".to_owned()),
                    cover_art: Some(url.clone()),
                    cover_art_full: Some(url),
                    ..Default::default()
                },
            );
            LibraryStore::save_raw(&lib).unwrap();

            let res = deduplicate_and_sweep_covers(None, None).unwrap();
            assert_eq!(res.migrated_albums, 0);
            assert_eq!(fs::read(&path).unwrap(), bytes);
        });
    }

    #[test]
    fn delete_unreferenced_covers_respects_album_and_playlist_refs() {
        let dir = TempDir::new("cover-refcount");
        crate::paths::with_test_app_dir(&dir, || {
            let shared_path = save_cover_bytes(&solid_png(64, 64, [10, 20, 30])).unwrap();
            let orphan_path = save_cover_bytes(&solid_png(64, 64, [255, 0, 0])).unwrap();
            let shared_url = CoverPaths::to_file_url(&shared_path);

            let mut lib = LibraryMap::new();
            lib.insert(
                "Album 1".to_owned(),
                AlbumDto {
                    cover_art: Some(shared_url.clone()),
                    cover_art_full: Some(shared_url.clone()),
                    ..Default::default()
                },
            );
            let mut cols = CollectionsData {
                playlists: vec![PlaylistData {
                    id: 1,
                    name: "Favs".to_owned(),
                    cover_art: Some(shared_url),
                    ..Default::default()
                }],
                ..Default::default()
            };

            delete_unreferenced_covers(&[shared_path.clone(), orphan_path.clone()], &lib, &cols);
            assert!(shared_path.exists() && !orphan_path.exists());

            lib.shift_remove("Album 1");
            delete_unreferenced_covers(std::slice::from_ref(&shared_path), &lib, &cols);
            assert!(shared_path.exists(), "playlist ref keeps cover alive");

            cols.playlists.clear();
            delete_unreferenced_covers(std::slice::from_ref(&shared_path), &lib, &cols);
            assert!(!shared_path.exists());
        });
    }

    #[test]
    fn sweep_deletes_old_unreferenced_covers_and_keeps_referenced_ones() {
        let dir = TempDir::new("cover-sweep");
        crate::paths::with_test_app_dir(&dir, || {
            let cover_dir = CoverPaths::cover_dir();
            fs::create_dir_all(&cover_dir).unwrap();
            let age = |path: &PathBuf| {
                OpenOptions::new()
                    .write(true)
                    .open(path)
                    .unwrap()
                    .set_modified(SystemTime::now() - Duration::from_secs(60))
                    .unwrap();
            };

            // Referenced: a content-addressed cover, a legacy thumb/full pair, and a
            // playlist cover. None of them are migrated or deleted by the sweep.
            let img = solid_png(64, 64, [40, 50, 60]);
            let ca_path = save_cover_bytes(&img).unwrap();
            let leg_t = CoverPaths::thumb_path("Album B");
            let leg_f = CoverPaths::full_path("Album B");
            fs::write(&leg_t, &img).unwrap();
            fs::write(&leg_f, &img).unwrap();
            let pl_full = cover_dir.join("native_pl_1_999_full.jpg");
            fs::write(&pl_full, &img).unwrap();
            age(&pl_full);

            // Unreferenced: an old managed file is swept; a fresh one is left alone.
            let orphan = cover_dir.join("deadbeef_full.jpg");
            fs::write(&orphan, &img).unwrap();
            age(&orphan);
            let fresh_orphan = cover_dir.join("freshbeef_full.jpg");
            // Blur caches: an old orphan blur is swept, the blur of a referenced cover is kept.
            let orphan_blur = cover_dir.join(format!("c_{}_blur.jpg", "ef".repeat(32)));
            fs::write(&orphan_blur, &img).unwrap();
            age(&orphan_blur);
            let live_blur = super::super::store::blur_path_for(&ca_path).unwrap();
            fs::write(&live_blur, &img).unwrap();
            age(&live_blur);
            fs::write(&fresh_orphan, &img).unwrap();

            let dangling = cover_dir.join(format!("c_{}.jpg", "cd".repeat(32)));
            let mut lib = LibraryMap::new();
            for (name, url) in [
                ("Album A", CoverPaths::to_file_url(&ca_path)),
                ("Album B", CoverPaths::to_file_url(&leg_t)),
                (
                    "Album C",
                    CoverPaths::to_file_url(&dangling),
                ),
            ] {
                lib.insert(
                    name.to_owned(),
                    AlbumDto {
                        name: Some(name.to_owned()),
                        cover_art: Some(url.clone()),
                        cover_art_full: Some(url),
                        ..Default::default()
                    },
                );
            }
            LibraryStore::save_raw(&lib).unwrap();
            let cols = CollectionsData {
                playlists: vec![PlaylistData {
                    id: 1,
                    name: "PL".to_owned(),
                    cover_art: Some(CoverPaths::to_file_url(&pl_full)),
                    ..Default::default()
                }],
                ..Default::default()
            };
            CollectionsStore::save(&cols);

            let res = deduplicate_and_sweep_covers(Some(&cols), None).unwrap();
            assert_eq!(res.migrated_albums, 1, "only the dangling album is cleared");
            assert_eq!(res.removed_files, 2, "the old orphan cover and the old orphan blur");
            assert!(ca_path.exists() && leg_t.exists() && leg_f.exists());
            assert!(pl_full.exists(), "referenced playlist cover survives the sweep");
            assert!(!orphan.exists());
            assert!(fresh_orphan.exists(), "fresh unreferenced files are left for now");
            assert!(!orphan_blur.exists(), "an old orphan blur cache is swept");
            assert!(live_blur.exists(), "the blur of a referenced cover is kept");

            let updated = LibraryStore::load_raw().unwrap();
            assert_eq!(
                updated["Album B"].cover_art,
                Some(CoverPaths::to_file_url(&leg_t))
            );
            assert_eq!(updated["Album C"].cover_art, None);
            assert_eq!(updated["Album C"].cover_art_full, None);
        });
    }
}
