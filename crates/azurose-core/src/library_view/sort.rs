//! Library sort keys and the stable album, artist and track orders.
//!
//! One implementation for every platform (WP3.5). It is the frozen desktop
//! (`legacy/desktop-iced/src/playback/library_view.rs`) plus the Android modes desktop lacks:
//!
//! | Area | Desktop | Android 1.0.1 | Merged behaviour |
//! |---|---|---|---|
//! | Sort keys | 12 `LibrarySort` variants, `SPECS` table with labels | the same 12 variants, no table | desktop `SPECS` (keys, labels), `LIBRARY_SORT_KEYS` stays the stored source |
//! | Sort + order sub-bar | `SortField` / `SortOrder` / `from_parts` / `with_field` / `toggle_order` | absent | desktop types, kept |
//! | Track order | `sort_tracks` | absent | desktop `sort_tracks`, kept |
//! | Album `YearAsc` | year 0 (unknown) sorts last | year 0 sorts first | desktop (unknown last) |
//! | Artist orders | `sort_artists`, per-artist album walks | `sort_library` with one shared plays table | `sort_library` and both single-list functions; same orders, the shared plays table is kept |
//! | `group_artists`, `fold`, `contains_folded`, `artist_key`, `search_*` | absent | present | Android implementation, kept |
//! | Sort labels | ASCII `Name (A-Z)` | ASCII `Name (A-Z)` | desktop `SPECS` (the parked core copy used an en dash) |

use std::cmp::Reverse;

use crate::models::{Album, ArtistSummary};
use crate::settings::{LIBRARY_SORT_KEYS, canonical_library_sort};
use crate::stats::PlayStats;

use super::search::fold;

/// The sort field of the library sub-bar; the order is separate ([`SortOrder`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortField {
    #[default]
    Added,
    Name,
    Artist,
    Year,
    Played,
    Plays,
}

impl SortField {
    pub const ALL: [Self; 6] = [
        Self::Added,
        Self::Name,
        Self::Artist,
        Self::Year,
        Self::Played,
        Self::Plays,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Added => "Date added",
            Self::Name => "Name",
            Self::Artist => "Artist",
            Self::Year => "Year",
            Self::Played => "Last played",
            Self::Plays => "Play count",
        }
    }
}

/// Ascending or descending, independently of the [`SortField`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortOrder {
    Asc,
    #[default]
    Desc,
}

impl SortOrder {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Asc => "Ascending",
            Self::Desc => "Descending",
        }
    }

    pub const fn toggle(self) -> Self {
        match self {
            Self::Asc => Self::Desc,
            Self::Desc => Self::Asc,
        }
    }
}

/// The library sort: the stored key and the menu label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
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

    /// One table for the stored key and the menu label, in menu order.
    pub const SPECS: [(Self, &'static str, &'static str); 12] = [
        (Self::AddedDesc, "added_desc", "Recently added"),
        (Self::AddedAsc, "added_asc", "Oldest added"),
        (Self::NameAsc, "name_asc", "Name (A-Z)"),
        (Self::NameDesc, "name_desc", "Name (Z-A)"),
        (Self::ArtistAsc, "artist_asc", "Artist (A-Z)"),
        (Self::ArtistDesc, "artist_desc", "Artist (Z-A)"),
        (Self::YearDesc, "year_desc", "Newest"),
        (Self::YearAsc, "year_asc", "Oldest"),
        (Self::PlayedDesc, "played_desc", "Recently played"),
        (Self::PlayedAsc, "played_asc", "Least recently played"),
        (Self::PlaysDesc, "plays_desc", "Most played"),
        (Self::PlaysAsc, "plays_asc", "Least played"),
    ];

    /// The stored key; safe for every variant because each is in [`Self::SPECS`].
    pub fn as_str(self) -> &'static str {
        Self::SPECS
            .iter()
            .find(|(variant, _, _)| *variant == self)
            .map_or(LIBRARY_SORT_KEYS[0], |(_, key, _)| key)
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

    /// The field half of the sort, for the sort + order sub-bar.
    pub const fn field(self) -> SortField {
        match self {
            Self::AddedDesc | Self::AddedAsc => SortField::Added,
            Self::NameAsc | Self::NameDesc => SortField::Name,
            Self::ArtistAsc | Self::ArtistDesc => SortField::Artist,
            Self::YearDesc | Self::YearAsc => SortField::Year,
            Self::PlayedDesc | Self::PlayedAsc => SortField::Played,
            Self::PlaysDesc | Self::PlaysAsc => SortField::Plays,
        }
    }

    /// The order half of the sort, for the sort + order sub-bar.
    pub const fn order(self) -> SortOrder {
        match self {
            Self::AddedAsc
            | Self::NameAsc
            | Self::ArtistAsc
            | Self::YearAsc
            | Self::PlayedAsc
            | Self::PlaysAsc => SortOrder::Asc,
            Self::AddedDesc
            | Self::NameDesc
            | Self::ArtistDesc
            | Self::YearDesc
            | Self::PlayedDesc
            | Self::PlaysDesc => SortOrder::Desc,
        }
    }

    pub const fn from_parts(field: SortField, order: SortOrder) -> Self {
        match (field, order) {
            (SortField::Added, SortOrder::Desc) => Self::AddedDesc,
            (SortField::Added, SortOrder::Asc) => Self::AddedAsc,
            (SortField::Name, SortOrder::Asc) => Self::NameAsc,
            (SortField::Name, SortOrder::Desc) => Self::NameDesc,
            (SortField::Artist, SortOrder::Asc) => Self::ArtistAsc,
            (SortField::Artist, SortOrder::Desc) => Self::ArtistDesc,
            (SortField::Year, SortOrder::Desc) => Self::YearDesc,
            (SortField::Year, SortOrder::Asc) => Self::YearAsc,
            (SortField::Played, SortOrder::Desc) => Self::PlayedDesc,
            (SortField::Played, SortOrder::Asc) => Self::PlayedAsc,
            (SortField::Plays, SortOrder::Desc) => Self::PlaysDesc,
            (SortField::Plays, SortOrder::Asc) => Self::PlaysAsc,
        }
    }

    /// The same order, with another field.
    pub const fn with_field(self, field: SortField) -> Self {
        Self::from_parts(field, self.order())
    }

    /// The same field, with the other order.
    pub const fn toggle_order(self) -> Self {
        Self::from_parts(self.field(), self.order().toggle())
    }

    pub fn label(self) -> &'static str {
        Self::SPECS
            .iter()
            .find(|(variant, _, _)| *variant == self)
            .map_or("", |(_, _, label)| label)
    }

    /// Whether the order reads [`PlayStats`] (a play or a rescan changes it).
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

/// The library grid order: every album, sorted with a stable sort, so albums that tie keep the
/// order they were loaded in.
pub fn sort_albums(albums: &[Album], sort: LibrarySort, stats: &PlayStats) -> Vec<usize> {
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
        // An unknown (0) year sorts last, like the frozen desktop; Android lists it first.
        LibrarySort::YearAsc => idx.sort_by_key(|&i| {
            if albums[i].year > 0 {
                albums[i].year
            } else {
                i32::MAX
            }
        }),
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

/// The artists in the library sort: names alphabetically, dates by the artist's newest album.
/// `albums` is the slice the artists were grouped from.
pub fn sort_artists(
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

/// Flattens every library track as `(album_idx, track_idx)` sorted according to `sort` (the
/// desktop `Tracks` page order; Android 1.0.1 had no track order). Stable: ties keep library order.
pub fn sort_tracks(albums: &[Album], sort: LibrarySort, stats: &PlayStats) -> Vec<(u32, u32)> {
    let total: usize = albums.iter().map(|a| a.tracks.len()).sum();
    let mut idx: Vec<(u32, u32)> = Vec::with_capacity(total);
    for (aidx, album) in albums.iter().enumerate() {
        for tidx in 0..album.tracks.len() {
            idx.push((aidx as u32, tidx as u32));
        }
    }
    sort_track_positions(albums, &mut idx, sort, stats);
    idx
}

/// Orders an arbitrary set of `(album_idx, track_idx)` positions the same way [`sort_tracks`]
/// orders the whole library. Used for an album or artist page, which sorts only its own tracks.
pub fn sort_track_positions(
    albums: &[Album],
    positions: &mut [(u32, u32)],
    sort: LibrarySort,
    stats: &PlayStats,
) {
    let track_artist = |aidx: u32, tidx: u32| -> String {
        let album = &albums[aidx as usize];
        let track = &album.tracks[tidx as usize];
        let raw = if track.artist.trim().is_empty() {
            &album.artist
        } else {
            &track.artist
        };
        fold(raw)
    };
    let track_stat = |aidx: u32, tidx: u32| -> (i64, i32) {
        let tid = &albums[aidx as usize].tracks[tidx as usize].id;
        stats.get(tid).map_or((0, 0), |s| (s.last, s.count))
    };
    match sort {
        LibrarySort::AddedDesc => {
            positions.sort_by_key(|&(a, _)| Reverse(albums[a as usize].added_at))
        }
        LibrarySort::AddedAsc => positions.sort_by_key(|&(a, _)| albums[a as usize].added_at),
        LibrarySort::NameAsc => {
            positions.sort_by_cached_key(|&(a, t)| fold(&albums[a as usize].tracks[t as usize].title))
        }
        LibrarySort::NameDesc => positions.sort_by_cached_key(|&(a, t)| {
            Reverse(fold(&albums[a as usize].tracks[t as usize].title))
        }),
        LibrarySort::ArtistAsc => positions.sort_by_cached_key(|&(a, t)| track_artist(a, t)),
        LibrarySort::ArtistDesc => {
            positions.sort_by_cached_key(|&(a, t)| Reverse(track_artist(a, t)))
        }
        LibrarySort::YearDesc => positions.sort_by_key(|&(a, _)| Reverse(albums[a as usize].year)),
        LibrarySort::YearAsc => positions.sort_by_key(|&(a, _)| {
            let y = albums[a as usize].year;
            if y > 0 { y } else { i32::MAX }
        }),
        LibrarySort::PlayedDesc => positions.sort_by_cached_key(|&(a, t)| {
            let (last, _) = track_stat(a, t);
            (Reverse(last), Reverse(albums[a as usize].added_at))
        }),
        LibrarySort::PlayedAsc => positions.sort_by_cached_key(|&(a, t)| {
            let (last, _) = track_stat(a, t);
            (
                if last > 0 { last } else { i64::MAX },
                albums[a as usize].added_at,
            )
        }),
        LibrarySort::PlaysDesc => positions.sort_by_cached_key(|&(a, t)| {
            let (last, count) = track_stat(a, t);
            (
                Reverse(count),
                Reverse(last),
                Reverse(albums[a as usize].added_at),
            )
        }),
        LibrarySort::PlaysAsc => positions.sort_by_cached_key(|&(a, t)| {
            let (last, count) = track_stat(a, t);
            (
                count,
                if last > 0 { last } else { i64::MAX },
                albums[a as usize].added_at,
            )
        }),
    }
}

/// Both library orders (albums, artists) from one pass over the play stats: the stats-based sorts
/// need every album's plays, which are computed once and shared.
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
