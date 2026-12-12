use std::collections::HashMap;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

use lofty::file::TaggedFileExt;
use lofty::picture::PictureType;

use crate::covers::{ImageLimits, MAX_COVER_FILE_BYTES, save_cover_bytes, sha256};
use crate::error_log;
use crate::library::AlbumDto;
use crate::paths::CoverPaths;

use super::metadata::read_tagged;
use super::source::{TrackSource, source_for};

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
        // The source owns which folders may hold a cover (real folders only; SAF and `root:` IDs
        // have none). It returns the image files in preference order, so albums sharing a folder
        // just list it again when they are the ones missing a cover.
        let mut images: Vec<PathBuf> = Vec::new();
        for id in tracks {
            if images.len() >= 32 {
                break;
            }
            if let Some(found) = source_for(sources, id).and_then(|source| source.folder_images(id))
            {
                for image in found {
                    if !images.iter().any(|known| known == &image) {
                        images.push(image);
                    }
                }
            }
        }
        for image in images {
            if fs::metadata(&image).is_ok_and(|meta| meta.len() <= MAX_COVER_FILE_BYTES)
                && let Ok(bytes) = fs::read(&image)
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
