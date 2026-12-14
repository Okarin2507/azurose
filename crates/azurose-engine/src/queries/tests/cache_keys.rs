//! Regression tests for the album key, smart-playlist memoisation, stale-feed guard and search
//! playlist hits. Split out of `tests.rs` to keep each file under the repository limit.

use std::sync::Arc;

use azurose_core::{Album, CollectionsData, PlayStats, SmartPlaylistData, UNKNOWN_ALBUM};

use super::{album, cache, feed, feed_with};
use crate::protocol::query::{AlbumFilter, LibrarySort, TrackFilter, TrackScope, album_key};
use crate::queries::cache::{CacheState, LibraryFeed};
use crate::queries::pages;

/// Gives the tracks of one test album unique ids, so two albums with the same name do not share
/// track identities.
fn rekey(album: &mut Album, prefix: &str) {
    for (i, track) in album.tracks.iter_mut().enumerate() {
        let id = format!("/m/{prefix}/{i:02}.flac");
        track.id = id.clone();
        track.file_path = id;
    }
}

#[test]
fn albums_with_the_same_name_have_distinct_keys_and_scopes() {
    let mut greatest_a = album("Greatest Hits", "Ado", 2001, 1, &["ado only"]);
    let mut greatest_b = album("Greatest Hits", "Miles", 1959, 2, &["miles only"]);
    let mut unknown_a = album(UNKNOWN_ALBUM, "Ado", 0, 3, &["ado unknown"]);
    let mut unknown_b = album(UNKNOWN_ALBUM, "Miles", 0, 4, &["miles unknown"]);
    rekey(&mut greatest_a, "greatest-a");
    rekey(&mut greatest_b, "greatest-b");
    rekey(&mut unknown_a, "unknown-a");
    rekey(&mut unknown_b, "unknown-b");
    let albums = vec![greatest_a, greatest_b, unknown_a, unknown_b];
    let mut state = cache(albums.clone());
    let feed = feed(albums);

    let dataset = state.dataset(&feed);
    let order = state.album_order(&feed, LibrarySort::NameAsc);
    let page = pages::albums_page(&dataset, &order, &AlbumFilter::all(), &feed, 0, 10, 1);
    let greatest: Vec<_> = page
        .items
        .iter()
        .filter(|a| a.name == "Greatest Hits")
        .collect();
    assert_eq!(greatest.len(), 2);
    assert_ne!(greatest[0].key, greatest[1].key);
    let unknown: Vec<_> = page
        .items
        .iter()
        .filter(|a| a.name == UNKNOWN_ALBUM)
        .collect();
    assert_eq!(unknown.len(), 2);
    assert_ne!(unknown[0].key, unknown[1].key);

    // Each key resolves to exactly that album's tracks; the same name plus another artist does
    // not leak into the scope.
    for (name, artist, title) in [
        ("Greatest Hits", "Ado", "ado only"),
        ("Greatest Hits", "Miles", "miles only"),
        (UNKNOWN_ALBUM, "Ado", "ado unknown"),
        (UNKNOWN_ALBUM, "Miles", "miles unknown"),
    ] {
        let tracks = pages::tracks_page(
            &mut state,
            &feed,
            &TrackScope::Album(album_key(name, artist)),
            LibrarySort::NameAsc,
            &TrackFilter::all(),
            0,
            10,
        );
        assert_eq!(tracks.total, 1, "{name} by {artist}");
        assert_eq!(tracks.items[0].title, title);
    }
}

#[test]
fn smart_playlist_pages_share_one_evaluation() {
    let albums = vec![
        album("One", "Ado", 2001, 1, &["a", "b"]),
        album("Two", "Miles", 1959, 2, &["c"]),
    ];
    let collections = CollectionsData {
        smart: Some(vec![SmartPlaylistData {
            id: 11,
            name: "Everything".to_owned(),
            rules: Vec::new(),
            match_all: true,
            sort: "album".to_owned(),
            limit: 0,
            ..Default::default()
        }]),
        ..Default::default()
    };
    let mut state = cache(albums.clone());
    let mut feed = feed_with(albums, PlayStats::default(), collections);

    let first = pages::tracks_page(
        &mut state,
        &feed,
        &TrackScope::SmartPlaylist(11),
        LibrarySort::NameAsc,
        &TrackFilter::all(),
        0,
        2,
    );
    let second = pages::tracks_page(
        &mut state,
        &feed,
        &TrackScope::SmartPlaylist(11),
        LibrarySort::NameAsc,
        &TrackFilter::all(),
        2,
        2,
    );
    assert_eq!(first.total, 3);
    assert_eq!(second.total, 3);
    assert_eq!(first.items.len(), 2);
    assert_eq!(second.items.len(), 1);
    assert_eq!(state.smart_evaluations(), 1, "second page re-evaluated");

    // A play changes the stats generation: the cached evaluation is stale.
    let mut stats = PlayStats::default();
    stats.record_at("/m/One/00.flac", 100);
    feed.stats = Arc::new(stats);
    feed.stats_generation += 1;
    feed.feed_id += 1;
    let _ = pages::tracks_page(
        &mut state,
        &feed,
        &TrackScope::SmartPlaylist(11),
        LibrarySort::NameAsc,
        &TrackFilter::all(),
        0,
        2,
    );
    assert_eq!(state.smart_evaluations(), 2);
}

#[test]
fn a_stale_feed_does_not_replace_newer_orders_or_the_dataset() {
    let albums: Arc<[Album]> = Arc::from(vec![
        album("One", "Ado", 2001, 1, &["a"]),
        album("Two", "Miles", 1959, 2, &["b"]),
    ]);
    let mut state = CacheState::for_tests(Arc::clone(&albums), 1);
    let mut fresh = LibraryFeed {
        feed_id: 3,
        albums: Arc::clone(&albums),
        library_generation: 2,
        stats: Arc::new(PlayStats::default()),
        stats_generation: 2,
        collections: Arc::new(CollectionsData::default()),
        collections_generation: 2,
    };
    let dataset = state.dataset(&fresh);
    let order = state.album_order(&fresh, LibrarySort::PlaysDesc);

    // A query that captured the feed before the play still runs, but must not prune the newer
    // stats generation's order or roll the library generation back.
    let mut stale = fresh.clone();
    stale.feed_id = 2;
    stale.stats_generation = 1;
    assert!(Arc::ptr_eq(&dataset, &state.dataset(&stale)));
    let _ = state.album_order(&stale, LibrarySort::PlaysDesc);
    assert_eq!(state.library_generation(), 2);
    assert!(Arc::ptr_eq(
        &order,
        &state.album_order(&fresh, LibrarySort::PlaysDesc)
    ));

    // The next feed that changes the album slice rebuilds after the build, not before.
    let next: Arc<[Album]> = Arc::from(vec![album("Three", "Ado", 2002, 3, &["c"])]);
    fresh.albums = next;
    fresh.library_generation = 3;
    fresh.feed_id += 1;
    assert_eq!(state.dataset(&fresh).albums.len(), 1);
    assert_eq!(state.library_generation(), 3);
}

#[test]
fn search_playlist_hits_count_only_library_tracks_and_carry_the_cover() {
    let albums = vec![album("One", "Ado", 2001, 1, &["a", "b"])];
    let mut collections = CollectionsData::default();
    collections.playlists.push(azurose_core::PlaylistData {
        id: 7,
        name: "Mix".to_owned(),
        cover_art: Some("file:///tmp/playlist-cover.jpg".to_owned()),
        track_ids: vec![
            "/m/One/00.flac".to_owned(),
            "/m/One/01.flac".to_owned(),
            "/m/gone/00.flac".to_owned(),
        ],
        extra: Default::default(),
    });
    let mut state = cache(albums.clone());
    let feed = feed_with(albums, PlayStats::default(), collections);
    let dataset = state.dataset(&feed);
    let results = pages::search(&dataset, &feed, "mix");
    assert_eq!(results.playlists.len(), 1);
    let hit = &results.playlists[0];
    assert_eq!(hit.track_count, Some(2), "missing ids must not be counted");
    assert_eq!(hit.cover_path.as_deref(), Some("/tmp/playlist-cover.jpg"));
}
