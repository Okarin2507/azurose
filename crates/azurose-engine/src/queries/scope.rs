//! Key-based scope resolution for playback and queue commands (GAP-B1).

use super::cache::{CacheState, LibraryFeed};
use super::dataset::{Dataset, TrackPos};
use super::filters::{
    album_matches, artist_members, filter_terms, liked_set, now_ms, retain_track_positions,
};
use crate::protocol::query::{
    AlbumFilter, LibrarySort, ResolvedScope, TrackFilter, TrackScope,
};
use crate::protocol::types::{SourceDescriptor, SourceKind};

fn resolve_ids(dataset: &Dataset, ids: &[String]) -> Vec<TrackPos> {
    ids.iter()
        .filter_map(|id| dataset.track_positions.get(id).copied())
        .collect()
}

/// The positions of a track scope, filtered by `filter` for the library scopes.
///
/// `sort` is `None` for a natural order: album → stored disc/track; artist → albums oldest first
/// (year, unknown year last, then added time, like the iced detail page), each in stored order;
/// All → library order. Playlist/liked/smart keep their collection order. `Albums`/`AlbumKeys`
/// carry their own order and ignore the external sort/filter.
pub(crate) fn scope_positions(
    cache: &mut CacheState,
    feed: &LibraryFeed,
    scope: &TrackScope,
    sort: Option<LibrarySort>,
    filter: &TrackFilter,
    now: i64,
) -> Vec<TrackPos> {
    let dataset = cache.dataset(feed);
    let mut positions = match scope {
        TrackScope::All => match sort {
            Some(sort) => cache.track_order(feed, sort).to_vec(),
            None => dataset.positions.to_vec(),
        },
        TrackScope::Album(key) => {
            let Some(&aidx) = dataset.album_index.get(key) else {
                return Vec::new();
            };
            let album = &dataset.albums[aidx as usize];
            let mut positions: Vec<TrackPos> =
                (0..album.tracks.len()).map(|t| (aidx, t as u32)).collect();
            if let Some(sort) = sort {
                cache.sort_subset(feed, &mut positions, sort);
            }
            positions
        }
        TrackScope::Artist(key) => {
            let Some(&aidx) = dataset.artist_index.get(key) else {
                return Vec::new();
            };
            let artist = &dataset.artists[aidx as usize];
            let album_indices: Vec<u32> = match sort {
                Some(_) => artist.album_indices.iter().map(|&i| i as u32).collect(),
                None => natural_artist_albums(&dataset, artist),
            };
            let mut positions: Vec<TrackPos> = album_indices
                .iter()
                .flat_map(|&album_idx| {
                    let album = &dataset.albums[album_idx as usize];
                    (0..album.tracks.len()).map(move |t| (album_idx, t as u32))
                })
                .collect();
            if let Some(sort) = sort {
                cache.sort_subset(feed, &mut positions, sort);
            }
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
        TrackScope::Albums { sort, filter } => {
            albums_scope_positions(cache, feed, *sort, filter, now)
        }
        TrackScope::AlbumKeys(keys) => album_keys_positions(&dataset, keys),
    };
    if matches!(
        scope,
        TrackScope::All | TrackScope::Album(_) | TrackScope::Artist(_)
    ) {
        retain_track_positions(&dataset, &mut positions, filter, feed, now);
    }
    positions
}

/// The artist's albums in the iced detail-page natural order: oldest year first, unknown (0) year
/// last, ties by added time, then library order (stable sort).
fn natural_artist_albums(dataset: &Dataset, artist: &azurose_core::ArtistSummary) -> Vec<u32> {
    let mut albums: Vec<u32> = artist.album_indices.iter().map(|&i| i as u32).collect();
    albums.sort_by_key(|&album_idx| {
        let album = &dataset.albums[album_idx as usize];
        (
            if album.year == 0 {
                i32::MAX
            } else {
                album.year
            },
            album.added_at,
        )
    });
    albums
}

/// Every track of every album the Albums tab currently shows, in the album sort + filter and each
/// album's stored disc/track order (GAP-B1). A chip that shows an album (one favorite track, one
/// hi-res track) plays the whole album, not just the matching tracks.
fn albums_scope_positions(
    cache: &mut CacheState,
    feed: &LibraryFeed,
    sort: LibrarySort,
    filter: &AlbumFilter,
    now: i64,
) -> Vec<TrackPos> {
    let dataset = cache.dataset(feed);
    let order = cache.album_order(feed, sort);
    let terms = filter_terms(filter.text.as_deref());
    let index = (!terms.is_empty()).then(|| dataset.search_index());
    let liked = liked_set(feed);
    let members = match filter.artist.as_deref() {
        Some(key) => match artist_members(&dataset, key) {
            Some(members) => Some(members),
            None => return Vec::new(),
        },
        None => None,
    };
    let mut positions = Vec::new();
    for &album_idx in order.iter() {
        if let Some(members) = &members
            && !members.contains(&album_idx)
        {
            continue;
        }
        if !album_matches(
            &dataset,
            index.as_deref(),
            album_idx,
            &terms,
            filter,
            &liked,
            now,
        ) {
            continue;
        }
        let album = &dataset.albums[album_idx as usize];
        positions.extend((0..album.tracks.len()).map(|track| (album_idx, track as u32)));
    }
    positions
}

/// An explicit selection's albums in the caller's order, each in stored disc/track order.
fn album_keys_positions(dataset: &Dataset, keys: &[String]) -> Vec<TrackPos> {
    let mut positions = Vec::new();
    for key in keys {
        let Some(&album_idx) = dataset.album_index.get(key) else {
            continue;
        };
        let album = &dataset.albums[album_idx as usize];
        positions.extend((0..album.tracks.len()).map(|track| (album_idx, track as u32)));
    }
    positions
}

/// Every track of a scope with its playback source, for key-based playback and queue commands
/// (GAP-B1). The descriptor resolves the display title from the library, so a host never has to
/// send one.
pub(crate) fn scope_tracks(
    cache: &mut CacheState,
    feed: &LibraryFeed,
    scope: &TrackScope,
    sort: Option<LibrarySort>,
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
            title: Some("Favorites".to_owned()),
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
        TrackScope::Albums { .. } | TrackScope::AlbumKeys(_) => SourceDescriptor {
            kind: SourceKind::Library,
            title: Some("Albums".to_owned()),
            key: None,
        },
    }
}

