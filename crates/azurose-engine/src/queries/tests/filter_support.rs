//! Shared fixtures for the WP5.16b query tests (filters, search and scopes).

use std::time::{SystemTime, UNIX_EPOCH};

use azurose_core::{Album, CollectionsData, PlayStats, Track, UNKNOWN_ALBUM};

use super::{cache, feed_with};
use crate::queries::cache::CacheState;

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub(crate) fn track(
    album: &str,
    idx: usize,
    title: &str,
    artist: &str,
    codec: &str,
    bits: i32,
    rate: i32,
) -> Track {
    Track {
        id: format!("/m/{album}/{idx:02}.flac"),
        title: title.to_owned(),
        artist: artist.to_owned(),
        album: album.to_owned(),
        duration: 180.0,
        file_path: format!("/m/{album}/{idx:02}.flac"),
        track_number: idx as i32 + 1,
        disc_number: 1,
        codec: codec.to_owned(),
        sample_rate: rate,
        bits_per_sample: bits,
        channels: 2,
        ..Track::default()
    }
}

pub(crate) fn album(name: &str, artist: &str, year: i32, added_at: i64, tracks: Vec<Track>) -> Album {
    Album {
        name: name.to_owned(),
        artist: artist.to_owned(),
        cover_thumb_path: None,
        cover_full_path: None,
        year,
        added_at,
        tracks,
    }
}

pub(crate) fn library() -> Vec<Album> {
    let now = now_ms();
    vec![
        album(
            "Lemonade",
            "Beyoncé",
            2016,
            now - 86_400_000,
            vec![
                track("Lemonade", 0, "Lemonade", "Beyoncé", "FLAC", 24, 96_000),
                track("Lemonade", 1, "Formation", "Beyoncé", "FLAC", 16, 44_100),
            ],
        ),
        album(
            "Tiếng Việt",
            "Ca Sĩ Việt",
            2020,
            now - 2 * 86_400_000,
            vec![track("Tiếng Việt", 0, "Đường xa", "Ca Sĩ Việt", "FLAC", 16, 44_100)],
        ),
        album(
            "Sóng",
            "Ban Nhạc",
            2021,
            now - 40 * 86_400_000,
            vec![track("Sóng", 0, "Sóng", "Ban Nhạc", "DSD64", 1, 2_822_400)],
        ),
        album(
            UNKNOWN_ALBUM,
            "Old Timer",
            0,
            1,
            vec![track(UNKNOWN_ALBUM, 0, "Old Song", "Old Timer", "MP3", 0, 44_100)],
        ),
    ]
}

pub(crate) fn state_and_feed(
    albums: Vec<Album>,
    collections: CollectionsData,
) -> (CacheState, crate::queries::cache::LibraryFeed) {
    let mut state = cache(albums.clone());
    let feed = feed_with(albums, PlayStats::default(), collections);
    // Prime the dataset for the generation.
    state.dataset(&feed);
    (state, feed)
}

pub(crate) fn album_names(page: crate::protocol::query::Page<crate::protocol::query::AlbumSummary>) -> Vec<String> {
    page.items.into_iter().map(|a| a.name).collect()
}

pub(crate) fn track_titles(page: crate::protocol::query::Page<crate::protocol::query::TrackSummary>) -> Vec<String> {
    page.items.into_iter().map(|t| t.title).collect()
}

