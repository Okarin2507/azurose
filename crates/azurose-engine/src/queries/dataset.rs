//! The immutable library generation a paged query reads.
//!
//! A [`Dataset`] is built once per `Library::Changed` generation, off the coordinator task, and
//! never mutated afterwards. It holds the album slice the coordinator published, the grouped
//! artist list and the flat track positions, plus lazily built search and sort orders in the
//! query cache. Building it is the only expensive step (artist grouping over every album), so it
//! runs in `spawn_blocking` and the result is shared as an `Arc`.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use azurose_core::library_view::{artist_key, fold, group_artists};
use azurose_core::{Album, ArtistSummary};

use crate::protocol::query::album_key;

/// `(album index, track index)` into [`Dataset::albums`].
pub(crate) type TrackPos = (u32, u32);

pub(crate) struct Dataset {
    pub(crate) albums: Arc<[Album]>,
    /// Album artists grouped exactly like the artist grid (`group_artists`).
    pub(crate) artists: Arc<[ArtistSummary]>,
    /// Every library track in library order, for the `All` track page and the search index.
    pub(crate) positions: Arc<[TrackPos]>,
    /// `Track.id` -> position, for playlist/liked resolution.
    pub(crate) track_positions: HashMap<String, TrackPos>,
    /// [`AlbumSummary::key`](crate::protocol::query::AlbumSummary::key) -> album index.
    pub(crate) album_index: HashMap<String, u32>,
    /// `artist_key(name)` -> artist index.
    pub(crate) artist_index: HashMap<String, u32>,
    /// Folded search index, built on the first search of this generation.
    search: OnceLock<Arc<SearchIndex>>,
}

impl Dataset {
    /// Groups the artists and flattens the track positions. Call from `spawn_blocking`.
    pub(crate) fn build(albums: Arc<[Album]>) -> Self {
        let artists = group_artists(&albums);
        let track_count: usize = albums.iter().map(|a| a.tracks.len()).sum();
        let mut positions = Vec::with_capacity(track_count);
        let mut track_positions = HashMap::with_capacity(track_count);
        let mut album_index = HashMap::with_capacity(albums.len());
        let mut artist_index = HashMap::with_capacity(artists.len());
        for (aidx, album) in albums.iter().enumerate() {
            album_index.insert(album_key(&album.name, &album.artist), aidx as u32);
            for (tidx, track) in album.tracks.iter().enumerate() {
                let pos = (aidx as u32, tidx as u32);
                positions.push(pos);
                track_positions.insert(track.id.clone(), pos);
            }
        }
        for (idx, artist) in artists.iter().enumerate() {
            artist_index.insert(artist_key(&artist.name), idx as u32);
        }
        Self {
            albums,
            artists: Arc::from(artists),
            positions: Arc::from(positions),
            track_positions,
            album_index,
            artist_index,
            search: OnceLock::new(),
        }
    }

    /// The folded search index for this generation, built once.
    pub(crate) fn search_index(&self) -> Arc<SearchIndex> {
        Arc::clone(
            self.search
                .get_or_init(|| Arc::new(SearchIndex::build(&self.albums, &self.artists))),
        )
    }
}

/// One folded name of an album or artist row.
pub(crate) struct SearchName {
    pub(crate) index: u32,
    /// Album/artist name, folded.
    pub(crate) primary: String,
    /// Album artist, folded (empty for artists).
    pub(crate) secondary: String,
}

/// One folded track row.
pub(crate) struct SearchTrack {
    pub(crate) album: u32,
    pub(crate) track: u32,
    pub(crate) title: String,
    pub(crate) artist: String,
}

/// Folded album/track/artist fields, built once per library generation.
pub(crate) struct SearchIndex {
    pub(crate) albums: Vec<SearchName>,
    /// Artists sorted by folded name, like `search_artists`.
    pub(crate) artists: Vec<SearchName>,
    /// Library order (album, then track), like Android 1.0.1's track search.
    pub(crate) tracks: Vec<SearchTrack>,
}

impl SearchIndex {
    fn build(albums: &[Album], artists: &[ArtistSummary]) -> Self {
        let track_count = albums.iter().map(|a| a.tracks.len()).sum();
        let mut names = Vec::with_capacity(albums.len());
        let mut tracks = Vec::with_capacity(track_count);
        for (aidx, album) in albums.iter().enumerate() {
            names.push(SearchName {
                index: aidx as u32,
                primary: fold(&album.name),
                secondary: fold(&album.artist),
            });
            for (tidx, track) in album.tracks.iter().enumerate() {
                tracks.push(SearchTrack {
                    album: aidx as u32,
                    track: tidx as u32,
                    title: fold(&track.title),
                    artist: fold(&track.artist),
                });
            }
        }
        let mut artist_names: Vec<SearchName> = artists
            .iter()
            .enumerate()
            .map(|(idx, artist)| SearchName {
                index: idx as u32,
                primary: fold(&artist.name),
                secondary: String::new(),
            })
            .collect();
        artist_names.sort_by(|a, b| a.primary.cmp(&b.primary));
        Self {
            albums: names,
            artists: artist_names,
            tracks,
        }
    }
}
