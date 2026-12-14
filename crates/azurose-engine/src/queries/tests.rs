//! Query unit tests: page boundaries, sort stability, filters, search caps and the synthetic
//! 25 000-track timing check. Engine-level consistency lives in `tests/queries.rs`.

use std::sync::Arc;

use azurose_core::library_view::{LibrarySort, artist_key};
use azurose_core::{
    Album, CollectionsData, PlayStat, PlayStats, SmartPlaylistData, SmartRule, Track,
};

use super::cache::{CacheState, LibraryFeed};
use super::pages;
use crate::protocol::query::{
    AlbumFilter, ArtistFilter, MAX_PAGE_LIMIT, TrackFilter, TrackScope, album_key,
};

fn track(album: &str, idx: usize, title: &str, artist: &str) -> Track {
    Track {
        id: format!("/m/{album}/{idx:02}.flac"),
        title: title.to_owned(),
        artist: artist.to_owned(),
        album: album.to_owned(),
        duration: 180.0,
        file_path: format!("/m/{album}/{idx:02}.flac"),
        track_number: idx as i32 + 1,
        disc_number: 1,
        codec: "FLAC".to_owned(),
        sample_rate: 44_100,
        bits_per_sample: 16,
        channels: 2,
        ..Track::default()
    }
}

fn album(name: &str, artist: &str, year: i32, added_at: i64, titles: &[&str]) -> Album {
    Album {
        name: name.to_owned(),
        artist: artist.to_owned(),
        cover_thumb_path: None,
        cover_full_path: None,
        year,
        added_at,
        tracks: titles
            .iter()
            .enumerate()
            .map(|(i, t)| track(name, i, t, artist))
            .collect(),
    }
}

fn cache(albums: Vec<Album>) -> CacheState {
    CacheState::for_tests(Arc::from(albums), 1)
}

fn feed(albums: Vec<Album>) -> LibraryFeed {
    LibraryFeed {
        feed_id: 1,
        albums: Arc::from(albums),
        library_generation: 1,
        stats: Arc::new(PlayStats::default()),
        stats_generation: 0,
        collections: Arc::new(CollectionsData::default()),
        collections_generation: 0,
    }
}

fn feed_with(albums: Vec<Album>, stats: PlayStats, collections: CollectionsData) -> LibraryFeed {
    LibraryFeed {
        feed_id: 2,
        albums: Arc::from(albums),
        library_generation: 1,
        stats: Arc::new(stats),
        stats_generation: 1,
        collections: Arc::new(collections),
        collections_generation: 1,
    }
}

fn five_albums() -> Vec<Album> {
    vec![
        album("C", "X", 2000, 1, &["c1", "c2"]),
        album("A", "Y", 1999, 2, &["a1"]),
        album("B", "X", 0, 3, &["b1", "b2", "b3"]),
        album("D", "Z", 2001, 4, &["d1"]),
        album("E", "Y", 2002, 5, &["e1"]),
    ]
}

#[test]
fn albums_page_boundaries() {
    let albums = five_albums();
    let mut state = cache(albums.clone());
    let feed = feed(albums);
    let page = |state: &mut CacheState, offset, limit| {
        let dataset = state.dataset(&feed);
        let order = state.album_order(&feed, LibrarySort::AddedDesc);
        pages::albums_page(&dataset, &order, &AlbumFilter::all(), &feed, offset, limit, 1)
    };

    let first = page(&mut state, 0, 2);
    assert_eq!(first.total, 5);
    assert_eq!(first.offset, 0);
    assert_eq!(
        first
            .items
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>(),
        vec!["E", "D"]
    );

    // Exact multiple: the last page is short, not empty, and the next is empty.
    let last = page(&mut state, 4, 2);
    assert_eq!(last.items.len(), 1);
    assert_eq!(last.total, 5);
    assert_eq!(last.offset, 4);
    assert!(page(&mut state, 5, 2).items.is_empty());
    assert_eq!(page(&mut state, 5, 2).total, 5);

    // Past the end keeps the requested offset and the real total.
    let past = page(&mut state, 99, 10);
    assert!(past.items.is_empty());
    assert_eq!(past.offset, 99);
    assert_eq!(past.total, 5);

    // limit 0 is an empty page with the real total.
    let none = page(&mut state, 0, 0);
    assert!(none.items.is_empty());
    assert_eq!(none.total, 5);

    // A page never returns more than MAX_PAGE_LIMIT rows.
    let huge = page(&mut state, 0, MAX_PAGE_LIMIT);
    assert_eq!(huge.items.len(), 5);
}

#[test]
fn album_sorts_are_stable_and_year_zero_sorts_last() {
    let albums = vec![
        album("C", "X", 2000, 5, &["a"]),
        album("A", "Y", 2000, 5, &["b"]),
        album("B", "Z", 0, 5, &["c"]),
    ];
    let mut state = cache(albums.clone());
    let feed = feed(albums);
    let keys = |state: &mut CacheState, sort| {
        let dataset = state.dataset(&feed);
        let order = state.album_order(&feed, sort);
        pages::albums_page(&dataset, &order, &AlbumFilter::all(), &feed, 0, 100, 1)
            .items
            .into_iter()
            .map(|a| a.name)
            .collect::<Vec<_>>()
    };
    // Ties keep the library order.
    assert_eq!(keys(&mut state, LibrarySort::AddedDesc), ["C", "A", "B"]);
    assert_eq!(keys(&mut state, LibrarySort::NameAsc), ["A", "B", "C"]);
    // Year 0 is "unknown" and sorts last ascending (desktop behaviour).
    assert_eq!(keys(&mut state, LibrarySort::YearAsc), ["C", "A", "B"]);
}

#[test]
fn album_filter_selects_one_artist_and_unknown_is_empty() {
    let albums = vec![
        album("One", "Ado", 2001, 1, &["t1"]),
        album("Two", "Ado", 2002, 2, &["t2"]),
        album("Three", "Miles", 1959, 3, &["t3"]),
    ];
    let mut state = cache(albums.clone());
    let feed = feed(albums);
    let page = |state: &mut CacheState, filter: AlbumFilter| {
        let dataset = state.dataset(&feed);
        let order = state.album_order(&feed, LibrarySort::NameAsc);
        pages::albums_page(&dataset, &order, &filter, &feed, 0, 100, 1)
    };
    let ado = page(&mut state, AlbumFilter::artist(artist_key("ado")));
    assert_eq!(ado.total, 2);
    assert_eq!(
        ado.items
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>(),
        ["One", "Two"]
    );
    let unknown = page(&mut state, AlbumFilter::artist(artist_key("Nobody")));
    assert_eq!(unknown.total, 0);
    assert!(unknown.items.is_empty());
    assert_eq!(page(&mut state, AlbumFilter::all()).total, 3);
}

#[test]
fn artists_page_pages_grouped_artists() {
    let albums = vec![
        album("One", "Ado", 2001, 1, &["t1"]),
        album("Two", "Ado", 2002, 2, &["t2"]),
        album("Three", "Miles", 1959, 3, &["t3"]),
    ];
    let mut state = cache(albums.clone());
    let feed = feed(albums);
    let dataset = state.dataset(&feed);
    let order = state.artist_order(&feed, LibrarySort::NameAsc);
    let first = pages::artists_page(&dataset, &order, &ArtistFilter::all(), 0, 1, 1);
    assert_eq!(first.total, 2);
    assert_eq!(first.items[0].name, "Ado");
    assert_eq!(first.items[0].album_count, 2);
    assert_eq!(first.items[0].track_count, 2);
    assert_eq!(first.items[0].key, artist_key("ado"));
    let second = pages::artists_page(&dataset, &order, &ArtistFilter::all(), 1, 1, 1);
    assert_eq!(second.items[0].name, "Miles");
}

#[test]
fn tracks_page_scopes_and_sorts() {
    let albums = vec![
        album("One", "Ado", 2001, 1, &["Zebra", "Alpha"]),
        album("Two", "Miles", 1959, 2, &["So What"]),
    ];
    let mut collections = CollectionsData::default();
    collections.playlists.push(azurose_core::PlaylistData {
        id: 7,
        name: "Mix".to_owned(),
        cover_art: None,
        track_ids: vec![
            // Stored order differs from every library sort, and one id is missing.
            "/m/Two/00.flac".to_owned(),
            "/m/One/01.flac".to_owned(),
            "/m/gone/00.flac".to_owned(),
        ],
        extra: Default::default(),
    });
    collections.liked = vec!["/m/One/00.flac".to_owned()];
    let mut state = cache(albums.clone());
    let feed = feed_with(albums, PlayStats::default(), collections);

    let all = pages::tracks_page(
        &mut state,
        &feed,
        &TrackScope::All,
        LibrarySort::NameAsc,
        &TrackFilter::all(),
        0,
        10,
    );
    assert_eq!(all.total, 3);
    assert_eq!(
        all.items
            .iter()
            .map(|t| t.title.as_str())
            .collect::<Vec<_>>(),
        ["Alpha", "So What", "Zebra"]
    );

    let one = pages::tracks_page(
        &mut state,
        &feed,
        &TrackScope::Album(album_key("One", "Ado")),
        LibrarySort::NameDesc,
        &TrackFilter::all(),
        0,
        10,
    );
    assert_eq!(one.total, 2);
    assert_eq!(
        one.items
            .iter()
            .map(|t| t.title.as_str())
            .collect::<Vec<_>>(),
        ["Zebra", "Alpha"]
    );

    let ado = pages::tracks_page(
        &mut state,
        &feed,
        &TrackScope::Artist(artist_key("ado")),
        LibrarySort::NameAsc,
        &TrackFilter::all(),
        0,
        10,
    );
    assert_eq!(ado.total, 2);
    assert_eq!(ado.items[0].title, "Alpha");

    // A playlist keeps its stored order and skips ids no longer in the library.
    let mix = pages::tracks_page(
        &mut state,
        &feed,
        &TrackScope::Playlist(7),
        LibrarySort::NameAsc,
        &TrackFilter::all(),
        0,
        10,
    );
    assert_eq!(mix.total, 2);
    assert_eq!(
        mix.items
            .iter()
            .map(|t| t.title.as_str())
            .collect::<Vec<_>>(),
        ["So What", "Alpha"]
    );

    let liked = pages::tracks_page(
        &mut state,
        &feed,
        &TrackScope::Liked,
        LibrarySort::AddedDesc,
        &TrackFilter::all(),
        0,
        10,
    );
    assert_eq!(liked.total, 1);
    assert_eq!(liked.items[0].title, "Zebra");

    // An unknown album/artist/playlist is an empty page, not an error.
    for scope in [
        TrackScope::Album("Nope".to_owned()),
        TrackScope::Artist("nobody".to_owned()),
        TrackScope::Playlist(99),
        TrackScope::SmartPlaylist(99),
    ] {
        let page = pages::tracks_page(&mut state, &feed, &scope, LibrarySort::NameAsc, &TrackFilter::all(), 0, 10);
        assert!(page.items.is_empty(), "{scope:?}");
        assert_eq!(page.total, 0, "{scope:?}");
    }
}

#[test]
fn smart_playlist_scope_keeps_its_saved_sort_and_limit() {
    let albums = vec![
        album("One", "Ado", 2001, 1, &["a", "b", "c"]),
        album("Two", "Miles", 1959, 2, &["d"]),
    ];
    let mut stats = PlayStats::default();
    stats.tracks.insert(
        "/m/One/00.flac".to_owned(),
        PlayStat {
            count: 3,
            last: 10,
            ..Default::default()
        },
    );
    stats.tracks.insert(
        "/m/One/01.flac".to_owned(),
        PlayStat {
            count: 9,
            last: 20,
            ..Default::default()
        },
    );
    let collections = CollectionsData {
        smart: Some(vec![SmartPlaylistData {
            id: 11,
            name: "On Repeat".to_owned(),
            rules: vec![SmartRule {
                field: "plays".to_owned(),
                op: "gte".to_owned(),
                value: "1".to_owned(),
            }],
            match_all: true,
            sort: "plays_desc".to_owned(),
            limit: 1,
            ..Default::default()
        }]),
        ..Default::default()
    };
    let mut state = cache(albums.clone());
    let feed = feed_with(albums, stats, collections);
    let page = pages::tracks_page(
        &mut state,
        &feed,
        &TrackScope::SmartPlaylist(11),
        // Ignored: the saved sort and limit define the list.
        LibrarySort::NameAsc,
        &TrackFilter::all(),
        0,
        10,
    );
    assert_eq!(page.total, 1);
    assert_eq!(page.items[0].title, "b");
}

#[test]
fn tracks_page_boundaries() {
    let albums = vec![album("One", "Ado", 2001, 1, &["a", "b", "c", "d"])];
    let mut state = cache(albums.clone());
    let feed = feed(albums);
    let page = |state: &mut CacheState, offset: u32, limit: u32| {
        pages::tracks_page(
            state,
            &feed,
            &TrackScope::All,
            LibrarySort::NameAsc,
            &TrackFilter::all(),
            offset,
            limit,
        )
    };
    assert_eq!(page(&mut state, 0, 2).total, 4);
    assert_eq!(page(&mut state, 2, 2).items.len(), 2); // exact multiple
    assert!(page(&mut state, 4, 2).items.is_empty());
    assert_eq!(page(&mut state, 4, 2).total, 4);
    assert!(page(&mut state, 0, 0).items.is_empty());
    assert_eq!(page(&mut state, 0, 0).total, 4);
    assert_eq!(page(&mut state, 99, 5).offset, 99);
}

#[test]
fn a_play_keeps_name_orders_and_a_same_slice_bump_keeps_the_dataset() {
    use std::sync::Arc;

    let albums: Arc<[Album]> = Arc::from(vec![
        album("One", "Ado", 2001, 1, &["a"]),
        album("Two", "Miles", 1959, 2, &["b"]),
    ]);
    let mut state = CacheState::for_tests(Arc::clone(&albums), 1);
    let mut feed = LibraryFeed {
        feed_id: 1,
        albums: Arc::clone(&albums),
        library_generation: 1,
        stats: Arc::new(PlayStats::default()),
        stats_generation: 0,
        collections: Arc::new(CollectionsData::default()),
        collections_generation: 0,
    };

    let dataset = state.dataset(&feed);
    let name_order = state.album_order(&feed, LibrarySort::NameAsc);
    let plays_order = state.album_order(&feed, LibrarySort::PlaysDesc);

    // A play: new stats, same library. Only the played/plays orders are dropped.
    let mut stats = PlayStats::default();
    stats.record_at("/m/One/00.flac", 100);
    feed.stats = Arc::new(stats);
    feed.stats_generation += 1;
    feed.feed_id += 1;
    assert!(Arc::ptr_eq(&dataset, &state.dataset(&feed)));
    assert!(Arc::ptr_eq(
        &name_order,
        &state.album_order(&feed, LibrarySort::NameAsc)
    ));
    assert!(!Arc::ptr_eq(
        &plays_order,
        &state.album_order(&feed, LibrarySort::PlaysDesc)
    ));

    // A generation bump that carries the same album slice (a failed reorder reloads anyway)
    // keeps the grouped dataset and its orders.
    feed.library_generation += 1;
    feed.feed_id += 1;
    assert!(Arc::ptr_eq(&dataset, &state.dataset(&feed)));
    assert_eq!(state.library_generation(), 2);
}

#[test]
fn stats_sorts_recompute_when_the_stats_generation_changes() {
    let albums = vec![
        album("One", "Ado", 2001, 1, &["a"]),
        album("Two", "Miles", 1959, 2, &["b"]),
    ];
    let mut state = cache(albums.clone());
    let mut feed = feed(albums);
    let order = |state: &mut CacheState, feed: &LibraryFeed| {
        let dataset = state.dataset(feed);
        let order = state.album_order(feed, LibrarySort::PlaysDesc);
        pages::albums_page(&dataset, &order, &AlbumFilter::all(), feed, 0, 10, 1)
            .items
            .into_iter()
            .map(|a| a.name)
            .collect::<Vec<_>>()
    };
    // No plays: both order by added_at descending.
    assert_eq!(order(&mut state, &feed), ["Two", "One"]);
    // A play changes the order without changing the library generation.
    let mut stats = PlayStats::default();
    stats.record_at("/m/One/00.flac", 100);
    feed.stats = Arc::new(stats);
    feed.stats_generation = 2;
    feed.feed_id += 1;
    assert_eq!(order(&mut state, &feed), ["One", "Two"]);
}

#[test]
fn cache_is_invalidated_by_a_library_generation_change() {
    let mut state = cache(vec![album("One", "Ado", 2001, 1, &["a"])]);
    let mut feed = feed(vec![album("One", "Ado", 2001, 1, &["a"])]);
    let keys = |state: &mut CacheState, feed: &LibraryFeed| {
        let dataset = state.dataset(feed);
        let order = state.album_order(feed, LibrarySort::NameAsc);
        let generation = state.library_generation();
        pages::albums_page(&dataset, &order, &AlbumFilter::all(), feed, 0, 10, generation)
            .items
            .into_iter()
            .map(|a| a.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(keys(&mut state, &feed), ["One"]);

    // A new library generation: a rescan added an album.
    let albums = vec![
        album("One", "Ado", 2001, 1, &["a"]),
        album("Two", "Ado", 2002, 2, &["b"]),
    ];
    feed.albums = Arc::from(albums);
    feed.library_generation = 2;
    feed.feed_id += 1;
    assert_eq!(keys(&mut state, &feed), ["One", "Two"]);
    assert_eq!(state.dataset(&feed).albums.len(), 2);
    assert_eq!(state.library_generation(), 2);
}

mod cache_keys;
mod perf;
mod wp516b;
mod wp516b_scopes;
mod wp516b_support;
