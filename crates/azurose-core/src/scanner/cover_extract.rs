use std::collections::{HashMap, HashSet};
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use lofty::file::TaggedFileExt;
use lofty::picture::PictureType;

use crate::covers::{ImageLimits, MAX_COVER_FILE_BYTES, save_cover_bytes, sha256};
use crate::error_log;
use crate::library::AlbumDto;
use crate::paths::CoverPaths;

use super::grouping::album_folder;
use super::metadata::read_tagged;
use super::source::{TrackSource, source_for};

/// Folder image files listed during one scan (lowercased `TrackSource::key` -> paths, in the
/// source's preference order), so albums sharing a folder list it once (Android's
/// `FolderImageCache`).
pub(super) type FolderImageCache = HashMap<String, Vec<PathBuf>>;

/// The desktop 1.0.0 rule: at most this many folders are searched for an album cover.
const MAX_COVER_FOLDERS: usize = 8;
/// Stop collecting folder image candidates once this many are known.
const MAX_FOLDER_IMAGES: usize = 32;

pub(super) fn album_cover_missing(album: &AlbumDto) -> bool {
    let Some(thumb) = CoverPaths::to_local_path(album.cover_art.as_deref()) else {
        return true;
    };
    if !thumb.is_file() {
        return true;
    }
    if let Some(full) = CoverPaths::to_local_path(album.cover_art_full.as_deref())
        && !full.is_file()
    {
        return true;
    }
    false
}

pub(super) fn find_and_save_cover(
    album: &AlbumDto,
    picture_source: Option<&str>,
    sources: &[&dyn TrackSource],
    cache: &mut HashMap<[u8; 32], String>,
    folder_cache: &mut FolderImageCache,
) -> Option<(String, String)> {
    let mut data: Option<Vec<u8>> = picture_source
        .and_then(|id| source_for(sources, id).and_then(|source| read_embedded_picture(source, id)));
    let tracks: Vec<&str> = album
        .tracks
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .filter_map(|t| t.file_path.as_deref())
        .collect();

    if data.is_none() {
        for &id in tracks.iter().take(3) {
            if picture_source.is_some_and(|ps| ps.eq_ignore_ascii_case(id)) {
                continue;
            }
            if let Some(bytes) =
                source_for(sources, id).and_then(|source| read_embedded_picture(source, id))
            {
                data = Some(bytes);
                break;
            }
        }
    }

    if data.is_none() {
        // Collect the album's distinct folders first: the track folder and the album folder (the
        // parent of a `CD1`/`Disc 2` directory), deduped by the source's case rule and capped like
        // the desktop 1.0.0 scanner. Listing a folder is then done once per scan, not per track.
        let mut folders: Vec<(String, String)> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        'tracks: for id in tracks {
            let parent = Path::new(id)
                .parent()
                .map(|p| p.to_string_lossy().into_owned());
            let disc_parent = album_folder(id);
            for folder in [parent, Some(disc_parent)] {
                let Some(folder) = folder.filter(|f| !f.is_empty()) else {
                    continue;
                };
                let Some(source) = source_for(sources, &folder) else {
                    continue;
                };
                let key = source.key(&folder);
                if seen.insert(key.clone()) {
                    folders.push((key, folder));
                    if folders.len() >= MAX_COVER_FOLDERS {
                        break 'tracks;
                    }
                }
            }
        }

        let mut images: Vec<PathBuf> = Vec::new();
        for (key, folder) in folders {
            if images.len() >= MAX_FOLDER_IMAGES {
                break;
            }
            let found = folder_cache.entry(key).or_insert_with(|| {
                source_for(sources, &folder)
                    .and_then(|source| source.folder_images(&folder))
                    .unwrap_or_default()
            });
            for image in found {
                if images.len() >= MAX_FOLDER_IMAGES {
                    break;
                }
                if !images.iter().any(|known| known == image) {
                    images.push(image.clone());
                }
            }
        }
        for image in images {
            let image_fs = crate::paths::os_fs_path(&image);
            if fs::metadata(image_fs.as_ref()).is_ok_and(|meta| meta.len() <= MAX_COVER_FILE_BYTES)
                && let Ok(bytes) = fs::read(image_fs.as_ref())
            {
                data = Some(bytes);
                break;
            }
        }
    }

    save_cover(&data?, cache)
}

fn read_embedded_picture(source: &dyn TrackSource, id: &str) -> Option<Vec<u8>> {
    // The same parser as `parse_guarded`, so the same panic guard: a bad file has no cover.
    catch_unwind(AssertUnwindSafe(|| read_embedded_picture_unguarded(source, id))).unwrap_or_else(
        |_| {
            error_log::write("scanner", &format!("panic while reading the cover of {id}"));
            None
        },
    )
}

fn read_embedded_picture_unguarded(source: &dyn TrackSource, id: &str) -> Option<Vec<u8>> {
    let tagged = read_tagged(source, id, true).ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let pic = tag
        .get_picture_type(PictureType::CoverFront)
        .or_else(|| tag.pictures().first())?;
    if pic.data().is_empty() {
        None
    } else {
        Some(pic.data().to_vec())
    }
}

pub(super) fn save_cover(
    data: &[u8],
    cache: &mut HashMap<[u8; 32], String>,
) -> Option<(String, String)> {
    if !ImageLimits::is_sane_bytes(data) {
        return None;
    }
    let raw_hash = sha256(data);
    if let Some(url) = cache.get(&raw_hash) {
        return Some((url.clone(), url.clone()));
    }
    let path = save_cover_bytes(data).ok()?;
    let url = CoverPaths::to_file_url(&path);
    cache.insert(raw_hash, url.clone());
    Some((url.clone(), url))
}
