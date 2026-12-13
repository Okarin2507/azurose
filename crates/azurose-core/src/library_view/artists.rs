//! Artist grouping for the library's artist grid.

use std::cmp::Reverse;
use std::collections::HashMap;

use crate::models::{Album, ArtistSummary, UNKNOWN_ARTIST, split_artists};

use super::search::identity_fold;

/// Groups the albums by individual album artist (splitting multi-artist credits on separators
/// such as `;`, `/`, `、`, `feat.`, ` × `), in the order the artists first appear in the library.
/// Each artist's albums (as indices into `albums`: nothing is copied) are newest first (year, then added).
pub fn group_artists(albums: &[Album]) -> Vec<ArtistSummary> {
    let mut by_key: HashMap<String, usize> = HashMap::new();
    let mut artists: Vec<ArtistSummary> = Vec::new();
    for (album_idx, album) in albums.iter().enumerate() {
        let split = split_artists(&album.artist);
        let names: Vec<&str> = if split.is_empty() {
            vec![UNKNOWN_ARTIST]
        } else {
            split
        };
        for name in names {
            let i = *by_key.entry(identity_fold(name)).or_insert_with(|| {
                artists.push(ArtistSummary {
                    name: name.to_owned(),
                    album_indices: Vec::new(),
                    track_count: 0,
                    newest_added_at: 0,
                });
                artists.len() - 1
            });
            let entry = &mut artists[i];
            entry.track_count += album.tracks.len();
            entry.newest_added_at = entry.newest_added_at.max(album.added_at);
            entry.album_indices.push(album_idx);
        }
    }
    for artist in &mut artists {
        artist
            .album_indices
            .sort_by_key(|&ai| (Reverse(albums[ai].year), Reverse(albums[ai].added_at)));
    }
    artists
}
