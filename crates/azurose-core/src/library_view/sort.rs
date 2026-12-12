//! Library sort keys and the stable album/artist orders.

use std::cmp::Reverse;

use crate::models::{Album, ArtistSummary};
use crate::settings::{LIBRARY_SORT_KEYS, canonical_library_sort};
use crate::stats::PlayStats;

use super::search::fold;

/// The library sort: the stored key and the menu label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibrarySort {
    #[default]
    AddedDesc,
    AddedAsc,
    NameAsc,
    NameDesc,
    ArtistAsc,
    ArtistDesc,
    YearDesc,
    YearAsc,
    PlayedDesc,
    PlayedAsc,
    PlaysDesc,
    PlaysAsc,
}

impl LibrarySort {
    /// Menu order (plus ascending played/plays).
    pub const ALL: [Self; 12] = [
        Self::AddedDesc,
        Self::AddedAsc,
        Self::NameAsc,
        Self::NameDesc,
        Self::ArtistAsc,
        Self::ArtistDesc,
        Self::YearDesc,
        Self::YearAsc,
        Self::PlayedDesc,
        Self::PlayedAsc,
        Self::PlaysDesc,
        Self::PlaysAsc,
    ];

    pub fn as_str(self) -> &'static str {
        LIBRARY_SORT_KEYS[Self::ALL.iter().position(|s| *s == self).unwrap_or(0)]
    }

    /// Reads a stored key (old Rust keys and unknown values included, see `canonical_library_sort`).
    pub fn from_key(s: &str) -> Self {
        let key = canonical_library_sort(s);
        Self::ALL
            .iter()
            .copied()
            .find(|v| v.as_str() == key)
            .unwrap_or_default()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::AddedDesc => "Recently added",
            Self::AddedAsc => "Oldest added",
            Self::NameAsc => "Name (A–Z)",
            Self::NameDesc => "Name (Z–A)",
            Self::ArtistAsc => "Artist (A–Z)",
            Self::ArtistDesc => "Artist (Z–A)",
            Self::YearDesc => "Newest",
            Self::YearAsc => "Oldest",
            Self::PlayedDesc => "Recently played",
            Self::PlayedAsc => "Least recently played",
            Self::PlaysDesc => "Most played",
            Self::PlaysAsc => "Least played",
        }
    }

    pub fn uses_stats(self) -> bool {
        matches!(
            self,
            Self::PlayedDesc | Self::PlayedAsc | Self::PlaysDesc | Self::PlaysAsc
        )
    }
}

/// Last play time and total plays of an album's tracks.
fn album_plays(album: &Album, stats: &PlayStats) -> (i64, i64) {
    let mut last = 0;
    let mut count = 0;
    for t in &album.tracks {
        if let Some(s) = stats.get(&t.id) {
            last = last.max(s.last);
            count += i64::from(s.count);
        }
    }
    (last, count)
}

/// `(last played, plays)` of every album, in album order; only built for the stats-based sorts.
fn plays_table(albums: &[Album], stats: &PlayStats) -> Vec<(i64, i64)> {
    albums.iter().map(|a| album_plays(a, stats)).collect()
}

/// The library grid order: every album, sorted like the original's `RebuildLibrary`. The sort is stable, so
/// albums that tie keep the order they were loaded in.
#[cfg(test)]
pub(crate) fn sort_albums(albums: &[Album], sort: LibrarySort, stats: &PlayStats) -> Vec<usize> {
    let plays = sort.uses_stats().then(|| plays_table(albums, stats));
    sort_albums_by(albums, sort, plays.as_deref())
}

/// `plays` is the [`plays_table`] when `sort.uses_stats()`.
fn sort_albums_by(albums: &[Album], sort: LibrarySort, plays: Option<&[(i64, i64)]>) -> Vec<usize> {
    let played = |i: usize| plays.and_then(|p| p.get(i).copied()).unwrap_or((0, 0));
    let mut idx: Vec<usize> = (0..albums.len()).collect();
    match sort {
        LibrarySort::AddedDesc => idx.sort_by_key(|&i| Reverse(albums[i].added_at)),
        LibrarySort::AddedAsc => idx.sort_by_key(|&i| albums[i].added_at),
        LibrarySort::NameAsc => idx.sort_by_cached_key(|&i| fold(&albums[i].name)),
        LibrarySort::NameDesc => idx.sort_by_cached_key(|&i| Reverse(fold(&albums[i].name))),
        LibrarySort::ArtistAsc => idx.sort_by_cached_key(|&i| fold(&albums[i].artist)),
        LibrarySort::ArtistDesc => idx.sort_by_cached_key(|&i| Reverse(fold(&albums[i].artist))),
        LibrarySort::YearDesc => idx.sort_by_key(|&i| Reverse(albums[i].year)),
        LibrarySort::YearAsc => idx.sort_by_key(|&i| albums[i].year),
        // Albums never played keep their added order at the end
        LibrarySort::PlayedDesc => idx.sort_by_cached_key(|&i| {
            let (last, _) = played(i);
            (Reverse(last), Reverse(albums[i].added_at))
        }),
        LibrarySort::PlayedAsc => idx.sort_by_cached_key(|&i| {
            let (last, _) = played(i);
            (if last > 0 { last } else { i64::MAX }, albums[i].added_at)
        }),
        LibrarySort::PlaysDesc => idx.sort_by_cached_key(|&i| {
            let (last, count) = played(i);
            (Reverse(count), Reverse(last), Reverse(albums[i].added_at))
        }),
        LibrarySort::PlaysAsc => idx.sort_by_cached_key(|&i| {
            let (last, count) = played(i);
            (count, last, albums[i].added_at)
        }),
    }
    idx
}

/// The artists in the library sort (`SortedArtists` of the original): names alphabetically, dates by the
/// artist's newest album. `albums` is the slice the artists were grouped from.
#[cfg(test)]
pub(crate) fn sort_artists(
    artists: &[ArtistSummary],
    albums: &[Album],
    sort: LibrarySort,
    stats: &PlayStats,
) -> Vec<usize> {
    let plays = sort.uses_stats().then(|| plays_table(albums, stats));
    sort_artists_by(artists, albums, sort, plays.as_deref())
}

fn sort_artists_by(
    artists: &[ArtistSummary],
    albums: &[Album],
    sort: LibrarySort,
    plays: Option<&[(i64, i64)]>,
) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..artists.len()).collect();
    let plays_of = |a: &ArtistSummary| {
        a.album_indices
            .iter()
            .map(|&ai| plays.and_then(|p| p.get(ai).copied()).unwrap_or((0, 0)))
            .fold((0i64, 0i64), |(l, c), (al, ac)| (l.max(al), c + ac))
    };
    match sort {
        LibrarySort::NameAsc | LibrarySort::ArtistAsc => {
            idx.sort_by_cached_key(|&i| fold(&artists[i].name))
        }
        LibrarySort::NameDesc | LibrarySort::ArtistDesc => {
            idx.sort_by_cached_key(|&i| Reverse(fold(&artists[i].name)))
        }
        // Keys walk each artist's albums: compute them once per artist, not once per comparison.
        LibrarySort::AddedAsc => idx.sort_by_cached_key(|&i| {
            artists[i]
                .albums(albums)
                .map(|a| a.added_at)
                .min()
                .unwrap_or(0)
        }),
        LibrarySort::YearDesc => idx.sort_by_cached_key(|&i| {
            Reverse(artists[i].albums(albums).map(|a| a.year).max().unwrap_or(0))
        }),
        LibrarySort::YearAsc => idx.sort_by_cached_key(|&i| {
            artists[i]
                .albums(albums)
                .map(|a| a.year)
                .filter(|y| *y > 0)
                .min()
                .unwrap_or(i32::MAX)
        }),
        LibrarySort::PlayedDesc => {
            idx.sort_by_cached_key(|&i| (Reverse(plays_of(&artists[i]).0), fold(&artists[i].name)))
        }
        LibrarySort::PlayedAsc => idx.sort_by_cached_key(|&i| {
            let last = plays_of(&artists[i]).0;
            (
                if last > 0 { last } else { i64::MAX },
                fold(&artists[i].name),
            )
        }),
        LibrarySort::PlaysDesc => {
            idx.sort_by_cached_key(|&i| (Reverse(plays_of(&artists[i]).1), fold(&artists[i].name)))
        }
        LibrarySort::PlaysAsc => idx.sort_by_cached_key(|&i| {
            let (last, count) = plays_of(&artists[i]);
            (count, last, fold(&artists[i].name))
        }),
        LibrarySort::AddedDesc => idx.sort_by_key(|&i| Reverse(artists[i].newest_added_at)),
    }
    idx
}

/// Both library orders (albums, artists) from one pass over the play stats: the stats-based sorts need
/// every album's plays, which are computed once and shared.
pub fn sort_library(
    albums: &[Album],
    artists: &[ArtistSummary],
    sort: LibrarySort,
    stats: &PlayStats,
) -> (Vec<usize>, Vec<usize>) {
    let plays = sort.uses_stats().then(|| plays_table(albums, stats));
    (
        sort_albums_by(albums, sort, plays.as_deref()),
        sort_artists_by(artists, albums, sort, plays.as_deref()),
    )
}
