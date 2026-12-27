//! Page builders: album, artist and track pages from a [`Dataset`] and a [`LibraryFeed`].
//!
//! Every builder runs on a blocking thread, reads only the published `Arc`s (and immutable
//! cached slices released before building DTOs), and copies at most one page of DTOs. Filter
//! predicates live in `filters.rs`, scope playback in `scope.rs` and search in `search.rs`.

use std::borrow::Cow;

use azurose_core::library_view::matches_terms;

use super::cache::{CacheState, LibraryFeed};
use super::dataset::{Dataset, TrackPos};
use super::filters::{album_matches, artist_members, filter_terms, liked_set, now_ms};
use super::scope::scope_positions;
#[cfg(test)]
pub(crate) use super::scope::scope_tracks;
#[cfg(test)]
pub(crate) use super::search::search;
use crate::protocol::query::{
    AlbumFilter, AlbumSummary, ArtistFilter, ArtistSummary, LibrarySort, MAX_PAGE_LIMIT, Page,
    TrackFilter, TrackScope, TrackSummary,
};

/// The window `offset..offset+limit` of a list of `total` rows, clamped to the list and to
/// [`MAX_PAGE_LIMIT`].
pub(crate) fn window(total: usize, offset: u32, limit: u32) -> std::ops::Range<usize> {
    let start = (offset as usize).min(total);
    let take = (limit.min(MAX_PAGE_LIMIT)) as usize;
    start..start.saturating_add(take).min(total)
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
    let selected: Cow<'_, [u32]> = if filter.is_active() || members.is_some() {
        let terms = filter_terms(filter.text.as_deref());
        let liked = liked_set(feed);
        let now = now_ms();
        let index = (!terms.is_empty()).then(|| dataset.search_index());
        Cow::Owned(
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
                .collect(),
        )
    } else {
        Cow::Borrowed(order)
    };
    let range = window(selected.len(), offset, limit);
    Page {
        items: selected[range]
            .iter()
            .map(|&idx| {
                let mut summary = AlbumSummary::from_album(&dataset.albums[idx as usize]);
                summary.artist_key = dataset.existing_artist_key(summary.artist_key);
                summary
            })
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
    let selected: Cow<'_, [u32]> = if filter.is_active() {
        let terms = filter_terms(filter.text.as_deref());
        let index = dataset.search_index();
        Cow::Owned(
            order
                .iter()
                .copied()
                .filter(|&idx| {
                    let entry = &index.artists[idx as usize];
                    matches_terms(&terms, &[entry.primary.as_str()])
                })
                .collect(),
        )
    } else {
        Cow::Borrowed(order)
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
                    let mut summary =
                        TrackSummary::from_track(&album.tracks[t as usize], album);
                    summary.artist_key = dataset.existing_artist_key(summary.artist_key);
                    summary
                })
                .collect(),
            offset,
            total: order.len() as u32,
            generation,
        };
    }
    let dataset = cache.dataset(feed);
    let generation = cache.library_generation();
    let positions = scope_positions(cache, feed, scope, Some(sort), filter, now);
    track_page(&dataset, &positions, offset, limit, generation)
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
                let mut summary =
                    TrackSummary::from_track(&album.tracks[t as usize], album);
                summary.artist_key = dataset.existing_artist_key(summary.artist_key);
                summary
            })
            .collect(),
        offset,
        total: positions.len() as u32,
        generation,
    }
}

