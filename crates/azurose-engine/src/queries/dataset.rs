//! The immutable library generation a paged query reads.
//!
//! A [`Dataset`] is built once per `Library::Changed` generation, off the coordinator task, and
//! never mutated afterwards. It holds the album slice the coordinator published, the grouped
//! artist list and the flat track positions, plus lazily built search and sort orders in the
//! query cache. Building it is the only expensive step (artist grouping over every album), so it
//! runs in `spawn_blocking` and the result is shared as an `Arc`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use azurose_core::library_view::{artist_key, fold, group_artists};
use azurose_core::{Album, ArtistSummary, Track};

use crate::protocol::query::album_key;

/// `(album index, track index)` into [`Dataset::albums`].
pub(crate) type TrackPos = (u32, u32);

/// The track is a lossless file (`TrackSummary::codec` FLAC, ALAC, WAV/PCM, AIFF, WV or APE).
pub(crate) const TRACK_LOSSLESS: u8 = 1;
/// The track is lossless with bit depth > 16 or sample rate > 48 kHz (UX-D10 "Hi-res").
pub(crate) const TRACK_HI_RES: u8 = 2;
/// The track is DSD (`dsf`/`dff`, codec `DSD64`…).
pub(crate) const TRACK_DSD: u8 = 4;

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
    /// First index into [`positions`](Self::positions) of each album's tracks, plus one final
    /// length sentinel. The flat search index uses the same library order, so this maps a
    /// `(album, track)` pair to its search entry without a second hash map.
    pub(crate) track_offsets: Arc<[u32]>,
    /// Per-track quality chips (`TRACK_LOSSLESS | TRACK_HI_RES | TRACK_DSD`), in library order.
    pub(crate) track_flags: Arc<[u8]>,
    /// Folded search index, built on the first search of this generation and evictable when idle.
    search: Mutex<Option<(Instant, Arc<SearchIndex>)>>,
}

impl Dataset {
    /// Groups the artists and flattens the track positions. Call from `spawn_blocking`.
    pub(crate) fn build(albums: Arc<[Album]>) -> Self {
        let artists = group_artists(&albums);
        let track_count: usize = albums.iter().map(|a| a.tracks.len()).sum();
        let mut positions = Vec::with_capacity(track_count);
        let mut track_flags = Vec::with_capacity(track_count);
        let mut track_offsets = Vec::with_capacity(albums.len() + 1);
        let mut track_positions = HashMap::with_capacity(track_count);
        let mut album_index = HashMap::with_capacity(albums.len());
        let mut artist_index = HashMap::with_capacity(artists.len());
        for (aidx, album) in albums.iter().enumerate() {
            track_offsets.push(positions.len() as u32);
            album_index.insert(album_key(&album.name, &album.artist), aidx as u32);
            for (tidx, track) in album.tracks.iter().enumerate() {
                let pos = (aidx as u32, tidx as u32);
                positions.push(pos);
                track_flags.push(track_flags_of(track));
                track_positions.insert(track.id.clone(), pos);
            }
        }
        track_offsets.push(positions.len() as u32);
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
            track_offsets: Arc::from(track_offsets),
            track_flags: Arc::from(track_flags),
            search: Mutex::new(None),
        }
    }

    /// Keeps a summary's artist key only when an artist page exists for it
    /// (WP5.12 round 2): the index is built from album artists, so a track
    /// artist who is not an album artist anywhere (a guest on a
    /// "Various Artists" album) would otherwise open a not-found page.
    pub(crate) fn existing_artist_key(&self, key: Option<String>) -> Option<String> {
        key.filter(|k| self.artist_index.contains_key(k))
    }

    /// The folded search index for this generation, built lazily and refreshed on access.
    pub(crate) fn search_index(&self) -> Arc<SearchIndex> {
        let mut slot = self.search.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((last_used, index)) = slot.as_mut() {
            *last_used = Instant::now();
            return Arc::clone(index);
        }
        let index = Arc::new(SearchIndex::build(&self.albums, &self.artists));
        *slot = Some((Instant::now(), Arc::clone(&index)));
        index
    }

    /// Drops the cached folded search index if it has not been touched for `max_idle`.
    pub(crate) fn evict_search_index_if_idle(&self, max_idle: Duration) -> bool {
        let Ok(mut slot) = self.search.try_lock() else {
            return false;
        };
        if let Some((last_used, _)) = slot.as_ref()
            && last_used.elapsed() >= max_idle
        {
            *slot = None;
            return true;
        }
        false
    }

    /// The search entry for a library position.
    pub(crate) fn search_track<'a>(
        &self,
        index: &'a SearchIndex,
        (album, track): TrackPos,
    ) -> &'a SearchTrack {
        let flat = self.track_offsets[album as usize] + track;
        &index.tracks[flat as usize]
    }

    /// Whether any track of `album` carries `flag` (`TRACK_LOSSLESS`, …).
    pub(crate) fn album_has_flag(&self, album: u32, flag: u8) -> bool {
        let start = self.track_offsets[album as usize] as usize;
        let end = self.track_offsets[album as usize + 1] as usize;
        self.track_flags[start..end]
            .iter()
            .any(|flags| flags & flag != 0)
    }
}

/// The quality chips a track satisfies (computed once per library generation).
fn track_flags_of(track: &Track) -> u8 {
    let codec = track.short_codec().to_ascii_uppercase();
    let raw = track.codec.to_ascii_uppercase();
    let extension = std::path::Path::new(&track.file_path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let dsd = codec.starts_with("DSD")
        || raw.contains("DSD")
        || extension == "dsf"
        || extension == "dff";
    let lossless = !dsd
        && (matches!(
            codec.as_str(),
            "FLAC" | "ALAC" | "WAV" | "PCM" | "AIFF" | "WV" | "WAVPACK" | "APE"
        ) || raw.contains("WAVPACK")
            || raw.contains("MONKEY"));
    let hi_res = lossless && (track.bits_per_sample > 16 || track.sample_rate > 48_000);
    let mut flags = 0;
    if lossless {
        flags |= TRACK_LOSSLESS;
    }
    if hi_res {
        flags |= TRACK_HI_RES;
    }
    if dsd {
        flags |= TRACK_DSD;
    }
    flags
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
    /// In dataset album order, so an album index addresses its entry directly.
    pub(crate) albums: Vec<SearchName>,
    /// In dataset artist order, so an artist index addresses its entry directly.
    pub(crate) artists: Vec<SearchName>,
    /// Artist indices ordered by folded name (Android's search result order).
    pub(crate) artist_order: Vec<u32>,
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
        let artist_names: Vec<SearchName> = artists
            .iter()
            .enumerate()
            .map(|(idx, artist)| SearchName {
                index: idx as u32,
                primary: fold(&artist.name),
                secondary: String::new(),
            })
            .collect();
        let mut artist_order: Vec<u32> = (0..artist_names.len() as u32).collect();
        artist_order.sort_by(|&a, &b| {
            artist_names[a as usize]
                .primary
                .cmp(&artist_names[b as usize].primary)
        });
        Self {
            albums: names,
            artists: artist_names,
            artist_order,
            tracks,
        }
    }

    /// Approximate heap size of the folded strings and vectors, for the §7.3 memory report.
    #[cfg(test)]
    pub(crate) fn heap_bytes(&self) -> usize {
        fn names_bytes(names: &[SearchName]) -> usize {
            std::mem::size_of_val(names)
                + names
                    .iter()
                    .map(|name| name.primary.capacity() + name.secondary.capacity())
                    .sum::<usize>()
        }
        names_bytes(&self.albums)
            + names_bytes(&self.artists)
            + self.artist_order.capacity() * std::mem::size_of::<u32>()
            + self.tracks.capacity() * std::mem::size_of::<SearchTrack>()
            + self
                .tracks
                .iter()
                .map(|track| track.title.capacity() + track.artist.capacity())
                .sum::<usize>()
    }
}
