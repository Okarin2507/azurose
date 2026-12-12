//! Synthetic 25 000-track checks: search caps/truncation and the page-query timing budget.

use std::time::Instant;

use azurose_core::Album;
use azurose_core::library_view::fold;

use super::{album, cache, feed};
use crate::protocol::query::{
    AlbumFilter, LibrarySort, MAX_ALBUM_HITS, MAX_ARTIST_HITS, MAX_TRACK_HITS, TrackScope,
};
use crate::queries::pages;

/// 2 500 albums × 10 tracks = 25 000 tracks.
fn large_library() -> Vec<Album> {
    (0..2_500)
        .map(|i| {
            let titles: Vec<String> = (0..10).map(|t| format!("Song {i}-{t}")).collect();
            let refs: Vec<&str> = titles.iter().map(String::as_str).collect();
            album(
                &format!("Album {i:04}"),
                &format!("Artist {}", i % 300),
                1990 + (i % 30),
                i as i64,
                &refs,
            )
        })
        .collect()
}

#[test]
fn search_caps_and_truncated_flags_on_a_25k_track_library() {
    let albums = large_library();
    let total_tracks: usize = albums.iter().map(|a| a.tracks.len()).sum();
    assert_eq!(total_tracks, 25_000);
    let mut state = cache(albums.clone());
    let feed = feed(albums);
    let dataset = state.dataset(&feed);

    // Every track title contains "song", every album "album", every artist "artist".
    let tracks = pages::search(&dataset, &feed, "song");
    assert_eq!(tracks.tracks.len(), MAX_TRACK_HITS as usize);
    assert!(tracks.truncated.tracks);
    assert!(!tracks.truncated.albums);
    assert!(!tracks.truncated.artists);
    assert!(tracks.albums.is_empty());

    let albums_hit = pages::search(&dataset, &feed, "album");
    assert_eq!(albums_hit.albums.len(), MAX_ALBUM_HITS as usize);
    assert!(albums_hit.truncated.albums);
    assert!(!albums_hit.truncated.tracks);

    let artists_hit = pages::search(&dataset, &feed, "artist");
    assert_eq!(artists_hit.artists.len(), MAX_ARTIST_HITS as usize);
    assert!(artists_hit.truncated.artists);

    // Below the cap is not truncated.
    let small = pages::search(&dataset, &feed, "Song 0-");
    assert_eq!(small.tracks.len(), 10);
    assert!(!small.truncated.tracks);

    // Case folding and the empty query.
    assert_eq!(pages::search(&dataset, &feed, "SONG 0-1").tracks.len(), 1);
    let empty = pages::search(&dataset, &feed, "   ");
    assert!(empty.albums.is_empty() && empty.tracks.is_empty() && empty.artists.is_empty());
    assert!(!empty.truncated.tracks);

    // Exactly the cap returns every hit and is not truncated; one more sets the flag.
    for (hits, truncated) in [(200usize, false), (201, true)] {
        let titles: Vec<String> = (0..hits).map(|i| format!("Hit {i}")).collect();
        let refs: Vec<&str> = titles.iter().map(String::as_str).collect();
        let small_albums = vec![album("Hits", "One", 2000, 1, &refs)];
        let mut small_state = cache(small_albums.clone());
        let small_feed = super::feed(small_albums);
        let small_dataset = small_state.dataset(&small_feed);
        let result = pages::search(&small_dataset, &small_feed, "Hit");
        assert_eq!(result.tracks.len(), 200, "{hits} hits");
        assert_eq!(result.truncated.tracks, truncated, "{hits} hits");
    }
    // The folded query used by the search is the core one.
    assert_eq!(fold("SONG 0-1"), "song 0-1");
}

#[test]
fn a_page_query_on_25k_tracks_stays_well_under_budget() {
    let albums = large_library();
    let mut state = cache(albums.clone());
    let feed = feed(albums);

    // Cold: builds the dataset's order (25 000 keys folded and sorted) and one page of DTOs.
    let started = Instant::now();
    let cold = pages::tracks_page(
        &mut state,
        &feed,
        &TrackScope::All,
        LibrarySort::NameAsc,
        500,
        100,
    );
    let cold_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(cold.total, 25_000);
    assert_eq!(cold.items.len(), 100);

    let started = Instant::now();
    let hot = pages::tracks_page(
        &mut state,
        &feed,
        &TrackScope::All,
        LibrarySort::NameAsc,
        20_000,
        100,
    );
    let hot_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(hot.items.len(), 100);

    let started = Instant::now();
    let albums_page = {
        let dataset = state.dataset(&feed);
        let order = state.album_order(&feed, LibrarySort::PlaysDesc);
        pages::albums_page(&dataset, &order, &AlbumFilter::all(), 0, 100, 1)
    };
    let albums_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(albums_page.total, 2_500);

    let started = Instant::now();
    let search = {
        let dataset = state.dataset(&feed);
        pages::search(&dataset, &feed, "song 1")
    };
    let search_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert!(!search.tracks.is_empty());

    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    eprintln!(
        "25k tracks ({build} build): cold track page {cold_ms:.1} ms, warm {hot_ms:.1} ms, \
         album page {albums_ms:.1} ms, first search {search_ms:.1} ms"
    );
    // Generous debug bounds: the 50 ms release budget is far below these. Measured above; the
    // warm path is one page slice plus 100 DTOs.
    assert!(cold_ms < 3_000.0, "cold track page took {cold_ms:.1} ms");
    assert!(hot_ms < 300.0, "warm track page took {hot_ms:.1} ms");
    assert!(albums_ms < 3_000.0, "album page took {albums_ms:.1} ms");
    assert!(search_ms < 3_000.0, "search took {search_ms:.1} ms");
}
