//! Album-level metadata refresh after a parse batch.

use std::collections::{HashMap, HashSet};

use crate::library::LibraryMap;

use super::grouping::{common_artist, normalize_artist, same_artist};

/// Album-level metadata observed during one scan pass.
#[derive(Default)]
pub(super) struct AlbumObservations {
    /// Albums whose track tags were edited and re-read this pass.
    pub edited: HashSet<String>,
    /// Album key -> parsed years.
    pub years: HashMap<String, Vec<i32>>,
    /// Album key -> parsed AlbumArtist values (one per re-read track).
    pub album_artists: HashMap<String, Vec<Option<String>>>,
}

/// Refreshes album-level year, album_artist and artist for newly populated or edited albums after
/// the parse batch, and clears the album artist of mixed albums. Albums already flagged mixed are
/// normalized too, even when no track of theirs was re-read this pass.
pub(super) fn refresh_album_metadata(
    library: &mut LibraryMap,
    touched: &HashSet<String>,
    mixed: &mut HashSet<String>,
    observations: &AlbumObservations,
) {
    // Refresh album-level year, album_artist, and artist across newly populated or edited albums.
    for key in touched {
        let Some(album) = library.get_mut(key) else {
            continue;
        };
        let track_count = album.tracks.as_ref().map_or(0, Vec::len);
        let all_reparsed = observations
            .years
            .get(key)
            .is_some_and(|ys| ys.len() == track_count && track_count > 0);
        let was_edited = observations.edited.contains(key);

        if let Some(ys) = observations.years.get(key) {
            let first_nonzero = ys.iter().copied().find(|&y| y > 0);
            if all_reparsed {
                // Follow a changed non-zero year from the tags, but never clear a stored year
                // just because the files no longer carry one.
                if let Some(y) = first_nonzero {
                    album.year = y;
                }
            } else if was_edited && let Some(y) = first_nonzero {
                album.year = y;
            } else if album.year == 0
                && let Some(y) = first_nonzero
            {
                album.year = y;
            }
        }

        if let Some(aas) = observations.album_artists.get(key) {
            let non_empty: Vec<&str> = aas
                .iter()
                .filter_map(|aa| aa.as_deref().map(str::trim).filter(|s| !s.is_empty()))
                .collect();
            let all_same_aa =
                !non_empty.is_empty() && non_empty.iter().all(|a| same_artist(non_empty[0], a));

            if all_reparsed {
                if non_empty.is_empty() || !all_same_aa {
                    album.album_artist = None;
                } else {
                    album.album_artist = Some(non_empty[0].to_owned());
                }
            } else if !mixed.contains(key)
                && let Some(&first_aa) = non_empty.first()
            {
                if !all_same_aa {
                    mixed.insert(key.clone());
                } else if let Some(existing_aa) = album
                    .album_artist
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                {
                    if !same_artist(existing_aa, first_aa) {
                        mixed.insert(key.clone());
                    }
                } else {
                    album.album_artist = Some(first_aa.to_owned());
                }
            }
        }

        if let Some(tracks) = &album.tracks
            && !tracks.is_empty()
        {
            if let Some(aa) = album
                .album_artist
                .as_deref()
                .filter(|s| !s.trim().is_empty())
            {
                album.artist = Some(aa.to_owned());
            } else if was_edited || mixed.contains(key) {
                let distinct: HashSet<String> = tracks
                    .iter()
                    .map(|t| normalize_artist(t.artist.as_deref().unwrap_or("")))
                    .collect();
                if distinct.len() > 1 {
                    album.artist = Some(common_artist(tracks.iter().map(|t| t.artist.as_deref())));
                } else if let Some(only) = tracks
                    .first()
                    .and_then(|t| t.artist.as_deref())
                    .filter(|s| !s.trim().is_empty())
                {
                    album.artist = Some(only.to_owned());
                }
            } else if tracks.len() > 1 {
                let distinct: HashSet<String> = tracks
                    .iter()
                    .map(|t| normalize_artist(t.artist.as_deref().unwrap_or("")))
                    .collect();
                if distinct.len() > 1 {
                    mixed.insert(key.clone());
                    album.album_artist = None;
                    album.artist = Some(common_artist(tracks.iter().map(|t| t.artist.as_deref())));
                }
            }
        }

        // A partially re-read album whose edited AlbumArtist disagrees with the stored one is a
        // mixed album: drop the album artist and fall back to the common track artist.
        if mixed.contains(key)
            && !all_reparsed
            && let Some(tracks) = &album.tracks
            && !tracks.is_empty()
        {
            let artist = common_artist(tracks.iter().map(|t| t.artist.as_deref()));
            album.album_artist = None;
            album.artist = Some(artist);
        }
    }
    for key in mixed.iter() {
        if touched.contains(key) {
            continue;
        }
        if let Some(album) = library.get_mut(key)
            && let Some(tracks) = &album.tracks
            && !tracks.is_empty()
        {
            album.album_artist = None;
            album.artist = Some(common_artist(tracks.iter().map(|t| t.artist.as_deref())));
        }
    }
}
