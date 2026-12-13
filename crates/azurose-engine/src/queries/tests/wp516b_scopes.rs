//! WP5.16b: natural-order scope playback and the multi-album scopes.

use azurose_core::library_view::artist_key;
use azurose_core::{CollectionsData, PlaylistData, SmartPlaylistData};

use super::wp516b_support::*;
use crate::protocol::query::{AlbumFilter, LibrarySort, TrackFilter, TrackScope, album_key};
use crate::protocol::types::SourceKind;
use crate::queries::pages;
use crate::queries::filters::{RECENT_WINDOW_MS, recently_added};

#[test]
fn scope_tracks_resolves_keys_playlists_and_sources() {
    let albums = library();
    let mut collections = CollectionsData::default();
    collections.playlists.push(PlaylistData {
        id: 7,
        name: "Road trip".to_owned(),
        cover_art: None,
        track_ids: vec![
            "/m/Sóng/00.flac".to_owned(),
            "/m/Lemonade/00.flac".to_owned(),
            "/m/gone/00.flac".to_owned(),
        ],
        extra: Default::default(),
    });
    collections.liked = vec!["/m/Tiếng Việt/00.flac".to_owned()];
    collections.smart = Some(vec![SmartPlaylistData {
        id: 11,
        name: "Everything".to_owned(),
        rules: Vec::new(),
        match_all: true,
        sort: "name_asc".to_owned(),
        limit: 0,
        ..Default::default()
    }]);
    let (mut state, feed) = state_and_feed(albums, collections);

    let all = pages::scope_tracks(
        &mut state,
        &feed,
        &TrackScope::All,
        Some(LibrarySort::NameAsc),
        &TrackFilter::all(),
    );
    assert_eq!(all.source.kind, SourceKind::Library);
    assert_eq!(all.source.title.as_deref(), Some("Library"));
    assert_eq!(all.tracks.len(), 5);

    let artist = pages::scope_tracks(
        &mut state,
        &feed,
        &TrackScope::Artist(artist_key("Beyoncé")),
        Some(LibrarySort::NameAsc),
        &TrackFilter::all(),
    );
    assert_eq!(artist.source.kind, SourceKind::Artist);
    assert_eq!(artist.source.title.as_deref(), Some("Beyoncé"));
    assert_eq!(artist.tracks.len(), 2);
    assert_eq!(artist.tracks[0].title(), "Formation");

    let playlist = pages::scope_tracks(
        &mut state,
        &feed,
        &TrackScope::Playlist(7),
        Some(LibrarySort::NameAsc),
        &TrackFilter::all(),
    );
    assert_eq!(playlist.source.kind, SourceKind::Playlist);
    assert_eq!(playlist.source.title.as_deref(), Some("Road trip"));
    // Stored order, and the missing id is skipped.
    assert_eq!(
        playlist.tracks.iter().map(|t| t.title()).collect::<Vec<_>>(),
        ["Sóng", "Lemonade"]
    );

    let smart = pages::scope_tracks(
        &mut state,
        &feed,
        &TrackScope::SmartPlaylist(11),
        Some(LibrarySort::NameAsc),
        &TrackFilter::all(),
    );
    assert_eq!(smart.source.kind, SourceKind::SmartPlaylist);
    assert_eq!(smart.source.title.as_deref(), Some("Everything"));
    assert_eq!(smart.tracks.len(), 5);

    let liked = pages::scope_tracks(
        &mut state,
        &feed,
        &TrackScope::Liked,
        Some(LibrarySort::NameAsc),
        &TrackFilter::all(),
    );
    assert_eq!(liked.source.kind, SourceKind::Liked);
    assert_eq!(liked.source.title.as_deref(), Some("Favorites"));
    assert_eq!(liked.tracks.len(), 1);

    // A scope with a filter builds only the matching tracks in Rust.
    let filtered = pages::scope_tracks(
        &mut state,
        &feed,
        &TrackScope::All,
        Some(LibrarySort::NameAsc),
        &TrackFilter {
            text: Some("beyonce".to_owned()),
            ..TrackFilter::all()
        },
    );
    assert_eq!(filtered.tracks.len(), 2);

    for scope in [
        TrackScope::Album(album_key("Nope", "Nobody")),
        TrackScope::Artist("nobody".to_owned()),
        TrackScope::Playlist(99),
        TrackScope::SmartPlaylist(99),
    ] {
        let resolved = pages::scope_tracks(
            &mut state,
            &feed,
            &scope,
            Some(LibrarySort::NameAsc),
            &TrackFilter::all(),
        );
        assert!(resolved.tracks.is_empty(), "{scope:?}");
    }
}

#[test]
fn recently_added_window_boundary() {
    let now = 1_700_000_000_000;
    assert!(recently_added(now - RECENT_WINDOW_MS, now));
    assert!(!recently_added(now - RECENT_WINDOW_MS - 1, now));
    assert!(!recently_added(0, now));
}

#[test]
fn natural_scope_order_and_multi_album_scopes() {
    let natural = |name: &str, year: i32, added_at: i64, titles: &[&str]| {
        album(
            name,
            "Natural Artist",
            year,
            added_at,
            titles
                .iter()
                .enumerate()
                .map(|(i, title)| {
                    track(
                        name,
                        i,
                        title,
                        "Natural Artist",
                        "FLAC",
                        16,
                        44_100,
                    )
                })
                .collect(),
        )
    };
    let albums = vec![
        natural("Zeta", 2020, 5, &["Z side B", "Z side A"]),
        natural("Alpha", 2019, 9, &["A second", "A first"]),
        natural("No Year", 0, 1, &["Unknown year"]),
        // Ten tracks: one favorite must still play the whole album.
        album(
            "Ten",
            "Natural Artist",
            2018,
            10,
            (0..10)
                .map(|i| {
                    track(
                        "Ten",
                        i,
                        &format!("Ten {i}"),
                        "Natural Artist",
                        "FLAC",
                        16,
                        44_100,
                    )
                })
                .collect(),
        ),
    ];
    let collections = CollectionsData {
        liked: vec!["/m/Ten/03.flac".to_owned()],
        ..CollectionsData::default()
    };
    let (mut state, feed) = state_and_feed(albums, collections);

    let natural_artist = pages::scope_tracks(
        &mut state,
        &feed,
        &TrackScope::Artist(artist_key("Natural Artist")),
        None,
        &TrackFilter::all(),
    );
    assert_eq!(
        natural_artist
            .tracks
            .iter()
            .map(|track| track.title())
            .collect::<Vec<_>>(),
        [
            "Ten 0", "Ten 1", "Ten 2", "Ten 3", "Ten 4", "Ten 5", "Ten 6", "Ten 7",
            "Ten 8", "Ten 9", "A second", "A first", "Z side B", "Z side A", "Unknown year",
        ],
        "artist natural order: oldest albums first, unknown year last, stored order inside",
    );

    let natural_album = pages::scope_tracks(
        &mut state,
        &feed,
        &TrackScope::Album(album_key("Zeta", "Natural Artist")),
        None,
        &TrackFilter::all(),
    );
    assert_eq!(
        natural_album
            .tracks
            .iter()
            .map(|track| track.title())
            .collect::<Vec<_>>(),
        ["Z side B", "Z side A"],
        "album natural order is the stored disc/track order"
    );

    // The Albums tab plays every matching album in the grid's order, each album in stored order.
    let favorite_albums = pages::scope_tracks(
        &mut state,
        &feed,
        &TrackScope::Albums {
            sort: LibrarySort::NameAsc,
            filter: AlbumFilter {
                favorites: true,
                ..AlbumFilter::all()
            },
        },
        None,
        &TrackFilter::all(),
    );
    assert_eq!(favorite_albums.tracks.len(), 10, "one favorite shows the album");
    assert_eq!(favorite_albums.source.title.as_deref(), Some("Albums"));
    assert_eq!(
        favorite_albums
            .tracks
            .iter()
            .map(|track| track.title())
            .collect::<Vec<_>>(),
        (0..10).map(|i| format!("Ten {i}")).collect::<Vec<_>>()
    );

    // An unknown artist key in TrackScope::Albums matches nothing (mirrors albums_page).
    let unknown_artist_albums = pages::scope_tracks(
        &mut state,
        &feed,
        &TrackScope::Albums {
            sort: LibrarySort::NameAsc,
            filter: AlbumFilter {
                artist: Some("no-such-artist".to_owned()),
                ..AlbumFilter::all()
            },
        },
        None,
        &TrackFilter::all(),
    );
    assert!(
        unknown_artist_albums.tracks.is_empty(),
        "unknown filter.artist must not fall back to the whole library"
    );

    // The same scope with a text filter uses the album name/artist fold.
    let filtered_albums = pages::scope_tracks(
        &mut state,
        &feed,
        &TrackScope::Albums {
            sort: LibrarySort::NameAsc,
            filter: AlbumFilter {
                text: Some("alpha".to_owned()),
                ..AlbumFilter::all()
            },
        },
        None,
        &TrackFilter::all(),
    );
    assert_eq!(
        filtered_albums
            .tracks
            .iter()
            .map(|track| track.title())
            .collect::<Vec<_>>(),
        ["A second", "A first"]
    );

    // An explicit selection keeps the caller's album order.
    let selection = pages::scope_tracks(
        &mut state,
        &feed,
        &TrackScope::AlbumKeys(vec![
            album_key("Zeta", "Natural Artist"),
            album_key("Alpha", "Natural Artist"),
            "missing\u{1f}Nobody".to_owned(),
        ]),
        None,
        &TrackFilter::all(),
    );
    assert_eq!(
        selection
            .tracks
            .iter()
            .map(|track| track.title())
            .collect::<Vec<_>>(),
        ["Z side B", "Z side A", "A second", "A first"]
    );
}
