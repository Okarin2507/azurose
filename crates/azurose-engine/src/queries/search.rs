//! Search over the folded library index (GAP-C1, UX-D17).

use azurose_core::CoverPaths;
use azurose_core::library_view::{fold, folded_terms, matches_terms};

use super::cache::LibraryFeed;
use super::dataset::Dataset;
use crate::protocol::query::{
    AlbumSummary, ArtistSummary, MAX_ALBUM_HITS, MAX_ARTIST_HITS, MAX_TRACK_HITS, PlaylistHit,
    SearchResults, TrackSummary,
};

/// Search albums, artists and tracks (capped like Android 1.0.1) plus the matching playlists.
///
/// Every whitespace-separated word has to match at least one field of a row (AND); case,
/// diacritics and compatibility forms are folded first (GAP-C1, UX-D17).
pub(crate) fn search(dataset: &Dataset, feed: &LibraryFeed, query: &str) -> SearchResults {
    let terms = folded_terms(query);
    let mut results = SearchResults::default();
    if terms.is_empty() {
        return results;
    }
    let index = dataset.search_index();

    for entry in &index.albums {
        if matches_terms(&terms, &[entry.primary.as_str(), entry.secondary.as_str()]) {
            if results.albums.len() >= MAX_ALBUM_HITS as usize {
                results.truncated.albums = true;
                break;
            }
            let mut summary =
                AlbumSummary::from_album(&dataset.albums[entry.index as usize]);
            summary.artist_key = dataset.existing_artist_key(summary.artist_key);
            results.albums.push(summary);
        }
    }
    for &idx in &index.artist_order {
        let entry = &index.artists[idx as usize];
        if matches_terms(&terms, &[entry.primary.as_str()]) {
            if results.artists.len() >= MAX_ARTIST_HITS as usize {
                results.truncated.artists = true;
                break;
            }
            results.artists.push(ArtistSummary::from_summary(
                &dataset.artists[entry.index as usize],
            ));
        }
    }
    for entry in &index.tracks {
        let album = &dataset.albums[entry.album as usize];
        let album_name = &index.albums[entry.album as usize].primary;
        if matches_terms(
            &terms,
            &[entry.title.as_str(), entry.artist.as_str(), album_name.as_str()],
        ) {
            if results.tracks.len() >= MAX_TRACK_HITS as usize {
                results.truncated.tracks = true;
                break;
            }
            let mut summary =
                TrackSummary::from_track(&album.tracks[entry.track as usize], album);
            summary.artist_key = dataset.existing_artist_key(summary.artist_key);
            results.tracks.push(summary);
        }
    }
    for playlist in &feed.collections.playlists {
        let name = fold(&playlist.name);
        if matches_terms(&terms, &[name.as_str()]) {
            results.playlists.push(PlaylistHit {
                id: playlist.id,
                name: playlist.name.clone(),
                smart: false,
                // A playlist keeps ids of tracks that may have left the library; the page
                // resolves only the present ones, so the hit count must match it.
                track_count: Some(
                    playlist
                        .track_ids
                        .iter()
                        .filter(|id| dataset.track_positions.contains_key(*id))
                        .count() as u32,
                ),
                cover_path: CoverPaths::to_local_path(playlist.cover_art.as_deref())
                    .map(|p| p.to_string_lossy().into_owned()),
            });
        }
    }
    for smart in feed.collections.smart.as_deref().unwrap_or_default() {
        let name = fold(&smart.name);
        if matches_terms(&terms, &[name.as_str()]) {
            results.playlists.push(PlaylistHit {
                id: smart.id,
                name: smart.name.clone(),
                smart: true,
                track_count: None,
                cover_path: None,
            });
        }
    }
    results
}
