//! Shared text/chip filter predicates for the library pages and scope playback.

use std::collections::HashSet;

use azurose_core::library_view::{folded_terms, matches_terms};

use super::cache::LibraryFeed;
use super::dataset::{Dataset, SearchIndex, TRACK_DSD, TRACK_HI_RES, TRACK_LOSSLESS, TrackPos};
use crate::protocol::query::{AlbumFilter, TrackFilter};

/// "Recently added" means the album was added within this window (30 days, UX-D10).
pub(crate) const RECENT_WINDOW_MS: i64 = 30 * 24 * 60 * 60 * 1000;

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Whether `added_at` (Unix ms) is inside the "Recently added" window.
pub(crate) fn recently_added(added_at: i64, now_ms: i64) -> bool {
    added_at > 0 && now_ms.saturating_sub(added_at) <= RECENT_WINDOW_MS
}

/// The liked ids of this feed, as a set for filter checks.
pub(crate) fn liked_set(feed: &LibraryFeed) -> HashSet<&str> {
    feed.collections.liked.iter().map(String::as_str).collect()
}

/// The folded text terms of a filter (empty when the field is absent or blank).
pub(crate) fn filter_terms(text: Option<&str>) -> Vec<String> {
    text.map(folded_terms).unwrap_or_default()
}

pub(crate) fn album_matches(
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

pub(crate) fn track_matches(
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

pub(crate) fn retain_track_positions(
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
pub(crate) fn artist_members(dataset: &Dataset, key: &str) -> Option<HashSet<u32>> {
    let idx = *dataset.artist_index.get(key)? as usize;
    Some(
        dataset.artists[idx]
            .album_indices
            .iter()
            .map(|i| *i as u32)
            .collect(),
    )
}

