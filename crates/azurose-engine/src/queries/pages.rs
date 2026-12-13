//! Page builders: album, artist, track and search pages from a [`Dataset`] and a [`LibraryFeed`].
//!
//! Every builder runs on a blocking thread (the caller holds the cache lock there), reads only
//! the published `Arc`s and copies at most one page of DTOs. Text filters and search share the
//! folded index (GAP-C1); chip filters use the per-track quality flags computed with the dataset.

use std::collections::HashSet;

use azurose_core::CoverPaths;
use azurose_core::library_view::{LibrarySort, fold, folded_terms, matches_terms};

use super::cache::{CacheState, LibraryFeed};
use super::dataset::{
    Dataset, SearchIndex, TRACK_DSD, TRACK_HI_RES, TRACK_LOSSLESS, TrackPos,
};
use crate::protocol::query::{
    AlbumFilter, AlbumSummary, ArtistFilter, ArtistSummary, MAX_ALBUM_HITS, MAX_ARTIST_HITS,
    MAX_PAGE_LIMIT, MAX_TRACK_HITS, Page, PlaylistHit, ResolvedScope, SearchResults, TrackFilter,
    TrackScope, TrackSummary,
};
use crate::protocol::types::{SourceDescriptor, SourceKind};

/// "Recently added" means the album was added within this window (30 days, UX-D10).
pub(crate) const RECENT_WINDOW_MS: i64 = 30 * 24 * 60 * 60 * 1000;

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Whether `added_at` (Unix ms) is inside the "Recently added" window.
pub(crate) fn recently_added(added_at: i64, now_ms: i64) -> bool {
    added_at > 0 && now_ms.saturating_sub(added_at) <= RECENT_WINDOW_MS
}

/// The window `offset..offset+limit` of a list of `total` rows, clamped to the list and to
/// [`MAX_PAGE_LIMIT`].
pub(crate) fn window(total: usize, offset: u32, limit: u32) -> std::ops::Range<usize> {
    let start = (offset as usize).min(total);
    let take = (limit.min(MAX_PAGE_LIMIT)) as usize;
    start..start.saturating_add(take).min(total)
}

/// The liked ids of this feed, as a set for filter checks.
fn liked_set(feed: &LibraryFeed) -> HashSet<&str> {
    feed.collections.liked.iter().map(String::as_str).collect()
}

/// The folded text terms of a filter (empty when the field is absent or blank).
fn filter_terms(text: Option<&str>) -> Vec<String> {
    text.map(folded_terms).unwrap_or_default()
}

fn album_matches(
    dataset: &Dataset,
    index: Option<&SearchIndex>,
    album_idx: u32,
    terms: &[String],
    filter: &AlbumFilter,
    liked: &HashSet<&str>,
    now: i64,
) -> bool {
    let album = &dataset.albums[album_idx as usize];
    if let Some(index) = index {
        let entry = &index.albums[album_idx as usize];
        if !matches_terms(terms, &[entry.primary.as_str(), entry.secondary.as_str()]) {
            return false;
        }
    }
    if filter.favorites
        && !album
            .tracks
            .iter()
            .any(|track| liked.contains(track.id.as_str()))
    {
        return false;
    }
    if filter.hi_res && !dataset.album_has_flag(album_idx, TRACK_HI_RES) {
        return false;
    }
    if filter.lossless && !dataset.album_has_flag(album_idx, TRACK_LOSSLESS) {
        return false;
    }
    if filter.dsd && !dataset.album_has_flag(album_idx, TRACK_DSD) {
        return false;
    }
    if filter.recently_added && !recently_added(album.added_at, now) {
        return false;
    }
    true
}

fn track_matches(
    dataset: &Dataset,
    index: Option<&SearchIndex>,
    position: TrackPos,
    terms: &[String],
    filter: &TrackFilter,
    liked: &HashSet<&str>,
    now: i64,
) -> bool {
    let (album_idx, track_idx) = position;
    let album = &dataset.albums[album_idx as usize];
    let track = &album.tracks[track_idx as usize];
    if let Some(index) = index {
        let entry = dataset.search_track(index, position);
        let album_name = &index.albums[entry.album as usize].primary;
        if !matches_terms(
            terms,
            &[entry.title.as_str(), entry.artist.as_str(), album_name.as_str()],
        ) {
            return false;
        }
    }
    if filter.favorites && !liked.contains(track.id.as_str()) {
        return false;
    }
    if filter.hi_res || filter.lossless || filter.dsd {
        let flat = dataset.track_offsets[album_idx as usize] as usize + track_idx as usize;
        let flags = dataset.track_flags[flat];
        if filter.hi_res && flags & TRACK_HI_RES == 0 {
            return false;
        }
        if filter.lossless && flags & TRACK_LOSSLESS == 0 {
            return false;
        }
        if filter.dsd && flags & TRACK_DSD == 0 {
            return false;
        }
    }
    if filter.recently_added && !recently_added(album.added_at, now) {
        return false;
    }
    true
}

fn retain_track_positions(
    dataset: &Dataset,
    positions: &mut Vec<TrackPos>,
    filter: &TrackFilter,
    feed: &LibraryFeed,
    now: i64,
) {
    if !filter.is_active() {
        return;
    }
    let terms = filter_terms(filter.text.as_deref());
    let index = (!terms.is_empty()).then(|| dataset.search_index());
    let liked = liked_set(feed);
    positions.retain(|&position| {
        track_matches(
            dataset,
            index.as_deref(),
            position,
            &terms,
            filter,
            &liked,
            now,
        )
    });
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
    feed: &LibraryFeed,
    offset: u32,
    limit: u32,
    generation: u64,
) -> Page<AlbumSummary> {
    let members = match filter.artist.as_deref() {
        Some(key) => match artist_members(dataset, key) {
            Some(members) => Some(members),
            // An artist key with no artist is an empty page, not every album.
            None => return Page::empty(offset, 0, generation),
        },
        None => None,
    };
    let selected: Vec<u32> = if filter.is_active() || members.is_some() {
        let terms = filter_terms(filter.text.as_deref());
        let liked = liked_set(feed);
        let now = now_ms();
        let index = (!terms.is_empty()).then(|| dataset.search_index());
        order
            .iter()
            .copied()
            .filter(|idx| members.as_ref().is_none_or(|m| m.contains(idx)))
            .filter(|&idx| {
                album_matches(
                    dataset,
                    index.as_deref(),
                    idx,
                    &terms,
                    filter,
                    &liked,
                    now,
                )
            })
            .collect()
    } else {
        order.to_vec()
    };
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
    filter: &ArtistFilter,
    offset: u32,
    limit: u32,
    generation: u64,
) -> Page<ArtistSummary> {
    let selected: Vec<u32> = if filter.is_active() {
        let terms = filter_terms(filter.text.as_deref());
        let index = dataset.search_index();
        order
            .iter()
            .copied()
            .filter(|&idx| {
                let entry = &index.artists[idx as usize];
                matches_terms(&terms, &[entry.primary.as_str()])
            })
            .collect()
    } else {
        order.to_vec()
    };
    let range = window(selected.len(), offset, limit);
    Page {
        items: selected[range]
            .iter()
            .map(|&idx| ArtistSummary::from_summary(&dataset.artists[idx as usize]))
            .collect(),
        offset,
        total: selected.len() as u32,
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
            .map(|&(a, t)| {
                let album = &dataset.albums[a as usize];
                TrackSummary::from_track(&album.tracks[t as usize], album)
            })
            .collect(),
        offset,
        total: positions.len() as u32,
        generation,
    }
}

/// The positions of a track scope, filtered by `filter` for the library scopes.
///
/// Playlist, liked and smart-playlist scopes keep their collection order (the saved drag order or
/// smart sort/limit); the library filter belongs to the Library pages and is not applied there.
fn scope_positions(
    cache: &mut CacheState,
    feed: &LibraryFeed,
    scope: &TrackScope,
    sort: LibrarySort,
    filter: &TrackFilter,
    now: i64,
) -> Vec<TrackPos> {
    let dataset = cache.dataset(feed);
    let mut positions = match scope {
        TrackScope::All => cache.track_order(feed, sort).to_vec(),
        TrackScope::Album(key) => {
            let Some(&aidx) = dataset.album_index.get(key) else {
                return Vec::new();
            };
            let album = &dataset.albums[aidx as usize];
            let mut positions: Vec<TrackPos> =
                (0..album.tracks.len()).map(|t| (aidx, t as u32)).collect();
            cache.sort_subset(feed, &mut positions, sort);
            positions
        }
        TrackScope::Artist(key) => {
            let Some(&aidx) = dataset.artist_index.get(key) else {
                return Vec::new();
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
            positions
        }
        TrackScope::Playlist(id) => {
            let ids = feed
                .collections
                .playlists
                .iter()
                .find(|p| p.id == *id)
                .map(|p| p.track_ids.as_slice())
                .unwrap_or(&[]);
            resolve_ids(&dataset, ids)
        }
        TrackScope::Liked => resolve_ids(&dataset, &feed.collections.liked),
        TrackScope::SmartPlaylist(id) => {
            let Some(playlist) = feed
                .collections
                .smart
                .as_deref()
                .unwrap_or_default()
                .iter()
                .find(|p| p.id == *id)
            else {
                return Vec::new();
            };
            cache.smart_order(feed, playlist, now).to_vec()
        }
    };
    if matches!(
        scope,
        TrackScope::All | TrackScope::Album(_) | TrackScope::Artist(_)
    ) {
        retain_track_positions(&dataset, &mut positions, filter, feed, now);
    }
    positions
}

/// One page of a track list.
///
/// `sort` orders the `All`, `Album` and `Artist` scopes; `filter` (text and chips) applies to the
/// same three scopes. `Playlist`, `Liked` and `SmartPlaylist` keep their collection order: a
/// playlist's stored order is the user's drag order, and a smart playlist's saved sort and limit
/// already define the list.
pub(crate) fn tracks_page(
    cache: &mut CacheState,
    feed: &LibraryFeed,
    scope: &TrackScope,
    sort: LibrarySort,
    filter: &TrackFilter,
    offset: u32,
    limit: u32,
) -> Page<TrackSummary> {
    let now = now_ms();
    // The whole-library path keeps the cached order slice when no filter is active: a page is
    // then just a window and 100 DTOs, never a copy of 25 000 positions.
    if let TrackScope::All = scope
        && !filter.is_active()
    {
        let dataset = cache.dataset(feed);
        let generation = cache.library_generation();
        let order = cache.track_order(feed, sort);
        let range = window(order.len(), offset, limit);
        return Page {
            items: order[range]
                .iter()
                .map(|&(a, t)| {
                    let album = &dataset.albums[a as usize];
                    TrackSummary::from_track(&album.tracks[t as usize], album)
                })
                .collect(),
            offset,
            total: order.len() as u32,
            generation,
        };
    }
    let dataset = cache.dataset(feed);
    let generation = cache.library_generation();
    let positions = scope_positions(cache, feed, scope, sort, filter, now);
    track_page(&dataset, &positions, offset, limit, generation)
}

/// Every track of a scope with its playback source, for key-based playback and queue commands
/// (GAP-B1). The descriptor resolves the display title from the library, so a host never has to
/// send one.
pub(crate) fn scope_tracks(
    cache: &mut CacheState,
    feed: &LibraryFeed,
    scope: &TrackScope,
    sort: LibrarySort,
    filter: &TrackFilter,
) -> ResolvedScope {
    let now = now_ms();
    let positions = scope_positions(cache, feed, scope, sort, filter, now);
    let dataset = cache.dataset(feed);
    let source = scope_source(&dataset, feed, scope);
    let tracks = positions
        .into_iter()
        .map(|(a, t)| {
            azurose_core::PlayableTrack::Local(
                dataset.albums[a as usize].tracks[t as usize].clone(),
            )
        })
        .collect();
    ResolvedScope { source, tracks }
}

fn scope_source(dataset: &Dataset, feed: &LibraryFeed, scope: &TrackScope) -> SourceDescriptor {
    match scope {
        TrackScope::All => SourceDescriptor {
            kind: SourceKind::Library,
            title: Some("Library".to_owned()),
            key: None,
        },
        TrackScope::Album(key) => {
            let title = dataset
                .album_index
                .get(key)
                .map(|&idx| dataset.albums[idx as usize].name.clone())
                .or_else(|| key.split_once('\u{1f}').map(|(name, _)| name.to_owned()));
            SourceDescriptor {
                kind: SourceKind::Album,
                title,
                key: Some(key.clone()),
            }
        }
        TrackScope::Artist(key) => {
            let title = dataset
                .artist_index
                .get(key)
                .map(|&idx| dataset.artists[idx as usize].name.clone());
            SourceDescriptor {
                kind: SourceKind::Artist,
                title,
                key: Some(key.clone()),
            }
        }
        TrackScope::Playlist(id) => SourceDescriptor {
            kind: SourceKind::Playlist,
            title: feed
                .collections
                .playlists
                .iter()
                .find(|playlist| playlist.id == *id)
                .map(|playlist| playlist.name.clone()),
            key: Some(id.to_string()),
        },
        TrackScope::Liked => SourceDescriptor {
            kind: SourceKind::Liked,
            title: Some("Liked Songs".to_owned()),
            key: None,
        },
        TrackScope::SmartPlaylist(id) => SourceDescriptor {
            kind: SourceKind::SmartPlaylist,
            title: feed
                .collections
                .smart
                .as_deref()
                .unwrap_or_default()
                .iter()
                .find(|playlist| playlist.id == *id)
                .map(|playlist| playlist.name.clone()),
            key: Some(id.to_string()),
        },
    }
}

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
            results.albums.push(AlbumSummary::from_album(
                &dataset.albums[entry.index as usize],
            ));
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
            results.tracks.push(TrackSummary::from_track(
                &album.tracks[entry.track as usize],
                album,
            ));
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
