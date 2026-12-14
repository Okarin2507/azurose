//! Synthetic 25 000-track checks: search caps/truncation and the page-query timing budget.

use std::time::Instant;

use azurose_core::Album;
use azurose_core::library_view::fold;

use super::{album, cache, feed};
use crate::protocol::query::{
    AlbumFilter, LibrarySort, MAX_ALBUM_HITS, MAX_ARTIST_HITS, MAX_TRACK_HITS, TrackFilter,
    TrackScope,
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
    // Track search covers the album name too (UX-D17), so every track matches "album".
    assert!(albums_hit.truncated.tracks);

    let artists_hit = pages::search(&dataset, &feed, "artist");
    assert_eq!(artists_hit.artists.len(), MAX_ARTIST_HITS as usize);
    assert!(artists_hit.truncated.artists);
    // Track search covers the track artist, which is "Artist N" for every row.
    assert!(artists_hit.truncated.tracks);

    // A unique album name also finds its tracks through the album field. Below the cap is not
    // truncated. Word-AND means a term like "0-" alone would also match "10-": substring
    // matching, not an exact phrase.
    let one_album = pages::search(&dataset, &feed, "Album 0001");
    assert_eq!(one_album.albums.len(), 1);
    assert_eq!(one_album.tracks.len(), 10);
    assert!(!one_album.truncated.tracks);

    // Case folding and the empty query.
    assert_eq!(pages::search(&dataset, &feed, "ALBUM 0001").albums.len(), 1);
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
        &TrackFilter::all(),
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
        &TrackFilter::all(),
        20_000,
        100,
    );
    let hot_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(hot.items.len(), 100);

    let started = Instant::now();
    let albums_page = {
        let dataset = state.dataset(&feed);
        let order = state.album_order(&feed, LibrarySort::PlaysDesc);
        pages::albums_page(&dataset, &order, &AlbumFilter::all(), &feed, 0, 100, 1)
    };
    let albums_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(albums_page.total, 2_500);

    let index_build_ms = {
        let dataset = state.dataset(&feed);
        let started = Instant::now();
        let index = dataset.search_index();
        let _ = pages::search(&dataset, &feed, "song 1");
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        let bytes = index.heap_bytes();
        eprintln!(
            "25k-track folded search index: {bytes} bytes heap; built in {elapsed:.1} ms"
        );
        assert!(
            bytes < 8 * 1024 * 1024,
            "the folded search index uses {bytes} bytes"
        );
        elapsed
    };
    let dataset = state.dataset(&feed);
    let search_ms = |query: &str| {
        let started = Instant::now();
        let hits = pages::search(&dataset, &feed, query);
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        assert!(!hits.tracks.is_empty() || !hits.albums.is_empty(), "{query}");
        elapsed
    };
    // Warm keystroke queries: the index exists, so this is the 50 ms budget path (GAP-C1).
    let warm_queries = [
        ("song 1", search_ms("song 1")),
        ("album 0001", search_ms("album 0001")),
        ("tieng viet", search_ms("artist 2")),
    ];
    let filter_ms = {
        let filter = TrackFilter {
            text: Some("song 1".to_owned()),
            ..TrackFilter::all()
        };
        let started = Instant::now();
        let page = pages::tracks_page(
            &mut state,
            &feed,
            &TrackScope::All,
            LibrarySort::NameAsc,
            &filter,
            0,
            100,
        );
        assert!(!page.items.is_empty());
        started.elapsed().as_secs_f64() * 1000.0
    };

    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    eprintln!(
        "25k tracks ({build} build): cold track page {cold_ms:.1} ms, warm {hot_ms:.1} ms, \
         album page {albums_ms:.1} ms, index build {index_build_ms:.1} ms, filtered tracks \
         {filter_ms:.2} ms, warm searches {:?}",
        warm_queries
            .iter()
            .map(|(query, ms)| (*query, format!("{ms:.2} ms")))
            .collect::<Vec<_>>()
    );
    // Generous debug bounds: the 50 ms release budget is far below these. Measured above; the
    // warm path is one page slice plus 100 DTOs.
    assert!(cold_ms < 3_000.0, "cold track page took {cold_ms:.1} ms");
    assert!(hot_ms < 300.0, "warm track page took {hot_ms:.1} ms");
    assert!(albums_ms < 3_000.0, "album page took {albums_ms:.1} ms");
    assert!(index_build_ms < 5_000.0, "index build took {index_build_ms:.1} ms");
    let budget = if cfg!(debug_assertions) { 3_000.0 } else { 50.0 };
    for (query, ms) in warm_queries {
        assert!(ms < budget, "search {query:?} took {ms:.2} ms");
    }
    assert!(filter_ms < budget, "filtered tracks page took {filter_ms:.2} ms");
}

/// 1 000 Japanese + 1 000 Vietnamese albums × 10 tracks = 20 000 tracks.
fn multilingual_library() -> Vec<Album> {
    let mut albums = Vec::with_capacity(2_000);
    for i in 0..1_000 {
        let titles: Vec<String> = (0..10)
            .map(|t| {
                if i % 2 == 0 {
                    format!("さくらのうた {i}-{t}")
                } else {
                    format!("サクラのうた {i}-{t}")
                }
            })
            .collect();
        let refs: Vec<&str> = titles.iter().map(String::as_str).collect();
        albums.push(album(
            &format!("さくら {i:04}"),
            "宇多田 ヒカル",
            2000 + (i % 20),
            i as i64,
            &refs,
        ));
    }
    for i in 0..1_000 {
        let titles: Vec<String> = (0..10)
            .map(|t| format!("Đường xa {i}-{t}"))
            .collect();
        let refs: Vec<&str> = titles.iter().map(String::as_str).collect();
        albums.push(album(
            &format!("Tiếng Việt {i:04}"),
            &format!("Ca Sĩ {}", i % 50),
            1990 + (i % 30),
            i as i64,
            &refs,
        ));
    }
    albums
}

#[test]
fn multilingual_search_folds_japanese_and_vietnamese_under_budget() {
    let albums = multilingual_library();
    assert_eq!(albums.iter().map(|a| a.tracks.len()).sum::<usize>(), 20_000);
    let mut state = cache(albums.clone());
    let feed = feed(albums);
    let dataset = state.dataset(&feed);
    let started = Instant::now();
    let index = dataset.search_index();
    let build_ms = started.elapsed().as_secs_f64() * 1000.0;
    let bytes = index.heap_bytes();

    let timed = |query: &str| {
        let started = Instant::now();
        let hits = pages::search(&dataset, &feed, query);
        (
            hits.albums.len() + hits.tracks.len(),
            started.elapsed().as_secs_f64() * 1000.0,
        )
    };
    // Hiragana matches both syllabaries; the unique suffix makes a full 20k scan with few hits.
    let (kana_hits, kana_ms) = timed("さくら");
    let (katakana_hits, katakana_ms) = timed("サクラ");
    let (unique_kana_hits, unique_kana_ms) = timed("さくらのうた 999");
    let (viet_hits, viet_ms) = timed("duong xa 999-9");
    let (viet_folded_hits, viet_folded_ms) = timed("tieng viet 999");
    assert!(kana_hits > 0 && katakana_hits > 0);
    assert!(unique_kana_hits >= 10);
    assert_eq!(viet_hits, 1);
    assert!(viet_folded_hits > 0);

    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    eprintln!(
        "20k multilingual tracks ({build} build): index {bytes} bytes in {build_ms:.1} ms; \
         さくら {kana_ms:.2} ms ({kana_hits}), サクラ {katakana_ms:.2} ms ({katakana_hits}), \
         さくら…999 {unique_kana_ms:.2} ms ({unique_kana_hits}), \
         duong xa…999-9 {viet_ms:.2} ms ({viet_hits}), \
         tieng viet…999 {viet_folded_ms:.2} ms ({viet_folded_hits})"
    );
    let budget = if cfg!(debug_assertions) { 3_000.0 } else { 50.0 };
    for (query, ms) in [
        ("さくら", kana_ms),
        ("サクラ", katakana_ms),
        ("さくらのうた 999", unique_kana_ms),
        ("duong xa 999-9", viet_ms),
        ("tieng viet 999", viet_folded_ms),
    ] {
        assert!(ms < budget, "{query} took {ms:.2} ms");
    }
}
