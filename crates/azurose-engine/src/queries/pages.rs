//! Page builders: album, artist, track and search pages from a [`Dataset`] and a [`LibraryFeed`].
//!
//! Every builder runs on a blocking thread (the caller holds the cache lock there), reads only
//! the published `Arc`s and copies at most one page of DTOs.

use std::collections::HashSet;

use azurose_core::CoverPaths;
use azurose_core::library_view::{LibrarySort, fold};

use super::cache::{CacheState, LibraryFeed};
use super::dataset::{Dataset, TrackPos};
use crate::protocol::query::{
    AlbumFilter, AlbumSummary, ArtistSummary, MAX_ALBUM_HITS, MAX_ARTIST_HITS, MAX_PAGE_LIMIT,
    MAX_TRACK_HITS, Page, PlaylistHit, SearchResults, TrackScope, TrackSummary,
};

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// The window `offset..offset+limit` of a list of `total` rows, clamped to the list and to
/// [`MAX_PAGE_LIMIT`].
pub(crate) fn window(total: usize, offset: u32, limit: u32) -> std::ops::Range<usize> {
    let start = (offset as usize).min(total);
    let take = (limit.min(MAX_PAGE_LIMIT)) as usize;
    start..start.saturating_add(take).min(total)
}

/// The albums of one artist page, or `None` when the key names no artist.
fn artist_members(dataset: &Dataset, key: &str) -> Option<HashSet<u32>> {
    let idx = *dataset.artist_index.get(key)? as usize;
    Some(
        dataset.artists[idx]
            .album_indices
            .iter()
            .map(|i| *i as u32)
            .collect(),
    )
}

/// One page of the album grid, in `order` (already sorted for the requested sort).
pub(crate) fn albums_page(
    dataset: &Dataset,
    order: &[u32],
    filter: &AlbumFilter,
    offset: u32,
    limit: u32,
    generation: u64,
) -> Page<AlbumSummary> {
    let Some(key) = filter.artist.as_deref() else {
        let range = window(order.len(), offset, limit);
        return Page {
            items: order[range]
                .iter()
                .map(|&idx| AlbumSummary::from_album(&dataset.albums[idx as usize]))
                .collect(),
            offset,
            total: order.len() as u32,
            generation,
        };
    };
    // An artist key with no artist is an empty page, not every album.
    let Some(members) = artist_members(dataset, key) else {
        return Page::empty(offset, 0, generation);
    };
    let selected: Vec<u32> = order
        .iter()
        .copied()
        .filter(|idx| members.contains(idx))
        .collect();
    let range = window(selected.len(), offset, limit);
    Page {
        items: selected[range]
            .iter()
            .map(|&idx| AlbumSummary::from_album(&dataset.albums[idx as usize]))
            .collect(),
        offset,
        total: selected.len() as u32,
        generation,
    }
}

/// One page of the artist grid.
pub(crate) fn artists_page(
    dataset: &Dataset,
    order: &[u32],
    offset: u32,
    limit: u32,
    generation: u64,
) -> Page<ArtistSummary> {
    let range = window(order.len(), offset, limit);
    Page {
        items: order[range]
            .iter()
            .map(|&idx| ArtistSummary::from_summary(&dataset.artists[idx as usize]))
            .collect(),
        offset,
        total: order.len() as u32,
        generation,
    }
}

/// Tracks of a playlist/liked list, resolved through the library in the stored order.
fn resolve_ids(dataset: &Dataset, ids: &[String]) -> Vec<TrackPos> {
    ids.iter()
        .filter_map(|id| dataset.track_positions.get(id).copied())
        .collect()
}

fn track_page(
    dataset: &Dataset,
    positions: &[TrackPos],
    offset: u32,
    limit: u32,
    generation: u64,
) -> Page<TrackSummary> {
    let range = window(positions.len(), offset, limit);
    Page {
        items: positions[range]
            .iter()
            .map(|&(a, t)| TrackSummary::from_track(&dataset.albums[a as usize].tracks[t as usize]))
            .collect(),
        offset,
        total: positions.len() as u32,
        generation,
    }
}

/// One page of a track list.
///
/// `sort` orders the `All`, `Album` and `Artist` scopes. `Playlist`, `Liked` and `SmartPlaylist`
/// keep their collection order: a playlist's stored order is the user's drag order, and a smart
/// playlist's saved sort and limit already define the list.
pub(crate) fn tracks_page(
    cache: &mut CacheState,
    feed: &LibraryFeed,
    scope: &TrackScope,
    sort: LibrarySort,
    offset: u32,
    limit: u32,
) -> Page<TrackSummary> {
    let dataset = cache.dataset(feed);
    let generation = cache.library_generation();
    match scope {
        TrackScope::All => {
            let order = cache.track_order(feed, sort);
            let range = window(order.len(), offset, limit);
            Page {
                items: order[range]
                    .iter()
                    .map(|&(a, t)| {
                        TrackSummary::from_track(&dataset.albums[a as usize].tracks[t as usize])
                    })
                    .collect(),
                offset,
                total: order.len() as u32,
                generation,
            }
        }
        TrackScope::Album(key) => {
            let Some(&aidx) = dataset.album_index.get(key) else {
                return Page::empty(offset, 0, generation);
            };
            let album = &dataset.albums[aidx as usize];
            let mut positions: Vec<TrackPos> =
                (0..album.tracks.len()).map(|t| (aidx, t as u32)).collect();
            cache.sort_subset(feed, &mut positions, sort);
            track_page(&dataset, &positions, offset, limit, generation)
        }
        TrackScope::Artist(key) => {
            let Some(&aidx) = dataset.artist_index.get(key) else {
                return Page::empty(offset, 0, generation);
            };
            let artist = &dataset.artists[aidx as usize];
            let mut positions: Vec<TrackPos> = artist
                .album_indices
                .iter()
                .flat_map(|&album_idx| {
                    let album = &dataset.albums[album_idx];
                    (0..album.tracks.len()).map(move |t| (album_idx as u32, t as u32))
                })
                .collect();
            cache.sort_subset(feed, &mut positions, sort);
            track_page(&dataset, &positions, offset, limit, generation)
        }
        TrackScope::Playlist(id) => {
            let ids = feed
                .collections
                .playlists
                .iter()
                .find(|p| p.id == *id)
                .map(|p| p.track_ids.as_slice())
                .unwrap_or(&[]);
            let positions = resolve_ids(&dataset, ids);
            track_page(&dataset, &positions, offset, limit, generation)
        }
        TrackScope::Liked => {
            let positions = resolve_ids(&dataset, &feed.collections.liked);
            track_page(&dataset, &positions, offset, limit, generation)
        }
        TrackScope::SmartPlaylist(id) => {
            let Some(playlist) = feed
                .collections
                .smart
                .as_deref()
                .unwrap_or_default()
                .iter()
                .find(|p| p.id == *id)
            else {
                return Page::empty(offset, 0, generation);
            };
            let positions = cache.smart_order(feed, playlist, now_ms());
            track_page(&dataset, &positions, offset, limit, generation)
        }
    }
}

/// Search albums, artists and tracks (capped like Android 1.0.1) plus the matching playlists.
pub(crate) fn search(dataset: &Dataset, feed: &LibraryFeed, query: &str) -> SearchResults {
    let q = fold(query.trim());
    let mut results = SearchResults::default();
    if q.is_empty() {
        return results;
    }
    let index = dataset.search_index();

    for entry in &index.albums {
        if entry.primary.contains(&q) || entry.secondary.contains(&q) {
            if results.albums.len() >= MAX_ALBUM_HITS as usize {
                results.truncated.albums = true;
                break;
            }
            results.albums.push(AlbumSummary::from_album(
                &dataset.albums[entry.index as usize],
            ));
        }
    }
    for entry in &index.artists {
        if entry.primary.contains(&q) {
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
        if entry.title.contains(&q) || entry.artist.contains(&q) {
            if results.tracks.len() >= MAX_TRACK_HITS as usize {
                results.truncated.tracks = true;
                break;
            }
            let track = &dataset.albums[entry.album as usize].tracks[entry.track as usize];
            results.tracks.push(TrackSummary::from_track(track));
        }
    }
    for playlist in &feed.collections.playlists {
        if fold(&playlist.name).contains(&q) {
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
        if fold(&smart.name).contains(&q) {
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
