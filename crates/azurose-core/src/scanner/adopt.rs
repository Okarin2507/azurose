//! Renaming stored tracks whose source names them differently today.
//!
//! iOS builds before the `root:` IDs (ADR 0002) stored absolute paths, which stop working when the
//! app container moves. Renaming them in place keeps the added date, the album order and the
//! ReplayGain cache; the engine then moves likes, playlists and stats to the new IDs.

use std::collections::HashSet;

use super::source::{TrackSource, is_root_id};
use crate::library::LibraryMap;

fn stored_paths(library: &LibraryMap) -> impl Iterator<Item = &str> {
    library
        .values()
        .flat_map(|album| album.tracks.iter().flatten())
        .filter_map(|track| track.file_path.as_deref())
}

/// Gives every stored track the ID its source uses today and returns how many changed. A track whose
/// new ID is already stored was added twice: only the first one stays.
pub(super) fn adopt_stored_ids(
    library: &mut LibraryMap,
    sources: &[&dyn TrackSource],
    touched: &mut HashSet<String>,
) -> usize {
    let new_id = |stored: &str| sources.iter().find_map(|source| source.adopt(stored));
    // Every platform but iOS stops here.
    if !stored_paths(library).any(|path| new_id(path).is_some()) {
        return 0;
    }
    let mut taken: HashSet<String> = stored_paths(library)
        .filter(|path| is_root_id(path))
        .map(str::to_owned)
        .collect();

    let mut renamed = 0usize;
    for (key, album) in library.iter_mut() {
        let Some(tracks) = &mut album.tracks else {
            continue;
        };
        tracks.retain_mut(|track| {
            let Some(id) = track.file_path.as_deref().and_then(new_id) else {
                return true;
            };
            renamed += 1;
            touched.insert(key.clone());
            if !taken.insert(id.clone()) {
                return false;
            }
            track.id = Some(id.clone());
            track.file_path = Some(id);
            // The old `file://` URL points at the old place; the ID says where the file is now.
            track.src = None;
            true
        });
    }
    renamed
}
