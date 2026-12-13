//! WP5.16b: library text/chip filters, added-at/year on track rows, Unicode word-AND search and
//! key-based scope resolution.

use std::time::{SystemTime, UNIX_EPOCH};

use azurose_core::library_view::artist_key;
use azurose_core::{
    Album, CollectionsData, PlaylistData, PlayStats, SmartPlaylistData, Track, UNKNOWN_ALBUM,
};

use super::{cache, feed_with};
use crate::protocol::query::{
    AlbumFilter, ArtistFilter, LibrarySort, TrackFilter, TrackScope, album_key,
};
use crate::protocol::types::SourceKind;
use crate::queries::{cache::CacheState, pages};

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn track(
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

fn album(name: &str, artist: &str, year: i32, added_at: i64, tracks: Vec<Track>) -> Album {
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

fn library() -> Vec<Album> {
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

fn state_and_feed(
    albums: Vec<Album>,
    collections: CollectionsData,
) -> (CacheState, crate::queries::cache::LibraryFeed) {
    let mut state = cache(albums.clone());
    let feed = feed_with(albums, PlayStats::default(), collections);
    // Prime the dataset for the generation.
    state.dataset(&feed);
    (state, feed)
}

fn album_names(page: crate::protocol::query::Page<crate::protocol::query::AlbumSummary>) -> Vec<String> {
    page.items.into_iter().map(|a| a.name).collect()
}

fn track_titles(page: crate::protocol::query::Page<crate::protocol::query::TrackSummary>) -> Vec<String> {
    page.items.into_iter().map(|t| t.title).collect()
}

#[test]
fn album_text_chips_and_artist_scope_filter_together() {
    let albums = library();
    let collections = CollectionsData {
        liked: vec!["/m/Lemonade/01.flac".to_owned()],
        ..CollectionsData::default()
    };
    let (mut state, feed) = state_and_feed(albums, collections);

    let page = |state: &mut CacheState, filter: AlbumFilter| {
        let dataset = state.dataset(&feed);
        let order = state.album_order(&feed, LibrarySort::NameAsc);
        pages::albums_page(&dataset, &order, &filter, &feed, 0, 100, 1)
    };

    // Case, diacritics and word AND over the album name and album artist.
    let text = AlbumFilter {
        text: Some("beyonce".to_owned()),
        ..AlbumFilter::all()
    };
    assert_eq!(album_names(page(&mut state, text)), ["Lemonade"]);
    let viet = AlbumFilter {
        text: Some("tieng viet".to_owned()),
        ..AlbumFilter::all()
    };
    assert_eq!(album_names(page(&mut state, viet)), ["Tiếng Việt"]);
    let both = AlbumFilter {
        text: Some("ca si viet".to_owned()),
        ..AlbumFilter::all()
    };
    assert_eq!(album_names(page(&mut state, both)), ["Tiếng Việt"]);
    let none = AlbumFilter {
        text: Some("beyonce viet".to_owned()),
        ..AlbumFilter::all()
    };
    assert!(page(&mut state, none).items.is_empty());

    // Chips: favorites, hi-res, lossless, DSD and recently added.
    let favorites = AlbumFilter {
        favorites: true,
        ..AlbumFilter::all()
    };
    assert_eq!(album_names(page(&mut state, favorites)), ["Lemonade"]);
    let hi_res = AlbumFilter {
        hi_res: true,
        ..AlbumFilter::all()
    };
    assert_eq!(album_names(page(&mut state, hi_res)), ["Lemonade"]);
    let lossless = AlbumFilter {
        lossless: true,
        ..AlbumFilter::all()
    };
    assert_eq!(album_names(page(&mut state, lossless)), ["Lemonade", "Tiếng Việt"]);
    let dsd = AlbumFilter {
        dsd: true,
        ..AlbumFilter::all()
    };
    assert_eq!(album_names(page(&mut state, dsd)), ["Sóng"]);
    let recent = AlbumFilter {
        recently_added: true,
        ..AlbumFilter::all()
    };
    assert_eq!(album_names(page(&mut state, recent)), ["Lemonade", "Tiếng Việt"]);

    // Chips combine with AND (a hi-res DSD album is not a lossless one by UX-D10).
    let impossible = AlbumFilter {
        hi_res: true,
        dsd: true,
        ..AlbumFilter::all()
    };
    assert!(page(&mut state, impossible).items.is_empty());

    // The artist scope (artist detail) composes with the text filter.
    let by_artist = AlbumFilter {
        artist: Some(artist_key("Ca Sĩ Việt")),
        text: Some("tieng".to_owned()),
        ..AlbumFilter::all()
    };
    assert_eq!(album_names(page(&mut state, by_artist)), ["Tiếng Việt"]);
    let wrong_artist = AlbumFilter {
        artist: Some(artist_key("Beyoncé")),
        text: Some("tieng".to_owned()),
        ..AlbumFilter::all()
    };
    assert!(page(&mut state, wrong_artist).items.is_empty());
}

#[test]
fn artist_text_filter_is_word_and_and_folded() {
    let albums = library();
    let (mut state, feed) = state_and_feed(albums, CollectionsData::default());
    let page = |state: &mut CacheState, filter: ArtistFilter| {
        let dataset = state.dataset(&feed);
        let order = state.artist_order(&feed, LibrarySort::NameAsc);
        pages::artists_page(&dataset, &order, &filter, 0, 100, 1)
    };
    let names = |page: crate::protocol::query::Page<crate::protocol::query::ArtistSummary>| {
        page.items.into_iter().map(|a| a.name).collect::<Vec<_>>()
    };
    let beyonce = ArtistFilter {
        text: Some("BEYONCE".to_owned()),
    };
    assert_eq!(names(page(&mut state, beyonce)), ["Beyoncé"]);
    let viet = ArtistFilter {
        text: Some("ca si viet".to_owned()),
    };
    assert_eq!(names(page(&mut state, viet)), ["Ca Sĩ Việt"]);
    let none = ArtistFilter {
        text: Some("ca si beyonce".to_owned()),
    };
    assert!(page(&mut state, none).items.is_empty());
    assert_eq!(names(page(&mut state, ArtistFilter::all())).len(), 4);
}

#[test]
fn track_text_chips_and_summary_fields() {
    let albums = library();
    let collections = CollectionsData {
        liked: vec!["/m/Lemonade/01.flac".to_owned()],
        ..CollectionsData::default()
    };
    let (mut state, feed) = state_and_feed(albums, collections);

    let page = |state: &mut CacheState, filter: TrackFilter| {
        pages::tracks_page(
            state,
            &feed,
            &TrackScope::All,
            LibrarySort::NameAsc,
            &filter,
            0,
            100,
        )
    };

    let text = TrackFilter {
        text: Some("beyonce lemonade".to_owned()),
        ..TrackFilter::all()
    };
    // "Lemonade" (title + album) and "Formation" (artist Beyoncé, album Lemonade).
    assert_eq!(track_titles(page(&mut state, text)), ["Formation", "Lemonade"]);
    let album_text = TrackFilter {
        text: Some("tieng viet".to_owned()),
        ..TrackFilter::all()
    };
    assert_eq!(track_titles(page(&mut state, album_text)), ["Đường xa"]);
    let across_fields = TrackFilter {
        text: Some("duong ca si".to_owned()),
        ..TrackFilter::all()
    };
    assert_eq!(track_titles(page(&mut state, across_fields)), ["Đường xa"]);

    let favorites = TrackFilter {
        favorites: true,
        ..TrackFilter::all()
    };
    assert_eq!(track_titles(page(&mut state, favorites)), ["Formation"]);
    let hi_res = TrackFilter {
        hi_res: true,
        ..TrackFilter::all()
    };
    assert_eq!(track_titles(page(&mut state, hi_res)), ["Lemonade"]);
    let lossless = TrackFilter {
        lossless: true,
        ..TrackFilter::all()
    };
    assert_eq!(
        track_titles(page(&mut state, lossless)),
        ["Đường xa", "Formation", "Lemonade"]
    );
    let dsd = TrackFilter {
        dsd: true,
        ..TrackFilter::all()
    };
    assert_eq!(track_titles(page(&mut state, dsd)), ["Sóng"]);
    let recent = TrackFilter {
        recently_added: true,
        ..TrackFilter::all()
    };
    assert_eq!(track_titles(page(&mut state, recent)), ["Đường xa", "Formation", "Lemonade"]);
    let impossible = TrackFilter {
        lossless: true,
        dsd: true,
        ..TrackFilter::all()
    };
    assert!(page(&mut state, impossible).items.is_empty());

    // GAP-Q1: added-at and year travel on every row.
    let page = page(&mut state, TrackFilter::all());
    let lemonade = page
        .items
        .iter()
        .find(|track| track.title == "Lemonade")
        .expect("Lemonade row");
    assert_eq!(lemonade.year, 2016);
    assert!(lemonade.added_at > 0);
}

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
        LibrarySort::NameAsc,
        &TrackFilter::all(),
    );
    assert_eq!(all.source.kind, SourceKind::Library);
    assert_eq!(all.source.title.as_deref(), Some("Library"));
    assert_eq!(all.tracks.len(), 5);

    let artist = pages::scope_tracks(
        &mut state,
        &feed,
        &TrackScope::Artist(artist_key("Beyoncé")),
        LibrarySort::NameAsc,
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
        LibrarySort::NameAsc,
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
        LibrarySort::NameAsc,
        &TrackFilter::all(),
    );
    assert_eq!(smart.source.kind, SourceKind::SmartPlaylist);
    assert_eq!(smart.source.title.as_deref(), Some("Everything"));
    assert_eq!(smart.tracks.len(), 5);

    let liked = pages::scope_tracks(
        &mut state,
        &feed,
        &TrackScope::Liked,
        LibrarySort::NameAsc,
        &TrackFilter::all(),
    );
    assert_eq!(liked.source.kind, SourceKind::Liked);
    assert_eq!(liked.source.title.as_deref(), Some("Liked Songs"));
    assert_eq!(liked.tracks.len(), 1);

    // A scope with a filter builds only the matching tracks in Rust.
    let filtered = pages::scope_tracks(
        &mut state,
        &feed,
        &TrackScope::All,
        LibrarySort::NameAsc,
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
            LibrarySort::NameAsc,
            &TrackFilter::all(),
        );
        assert!(resolved.tracks.is_empty(), "{scope:?}");
    }
}

#[test]
fn search_folds_diacritics_fullwidth_and_requires_every_word() {
    let albums = library();
    let mut collections = CollectionsData::default();
    collections.playlists.push(PlaylistData {
        id: 3,
        name: "Đường về".to_owned(),
        cover_art: None,
        track_ids: Vec::new(),
        extra: Default::default(),
    });
    let (mut state, feed) = state_and_feed(albums, collections);
    let dataset = state.dataset(&feed);
    let search = |query: &str| pages::search(&dataset, &feed, query);

    // Diacritics, case and full-width forms.
    let beyonce = search("beyonce");
    assert_eq!(beyonce.tracks.len(), 2);
    assert_eq!(beyonce.albums.len(), 1);
    assert_eq!(beyonce.artists.len(), 1);
    assert_eq!(search("ＢＥＹＯＮＣＥ").tracks.len(), 2);
    assert_eq!(search("tieng viet").tracks.len(), 1);
    assert_eq!(search("duong ve").playlists.len(), 1);
    // đ has no canonical decomposition; the table maps it.
    assert_eq!(search("duong xa").tracks.len(), 1);

    // Every word must match some field: "beyonce lemonade" matches through artist + title/album,
    // "beyonce old" does not.
    assert_eq!(search("beyonce lemonade").tracks.len(), 2);
    assert!(search("beyonce old").tracks.is_empty());

    // Hiragana and katakana are one script for matching; dakuten still distinguishes words.
    let mut japanese = library();
    for (name, title) in [
        ("がっこう", "がっこうのうた"),
        ("ガッコウ", "ガッコウのうた"),
    ] {
        japanese.push(album(
            name,
            name,
            2022,
            now_ms(),
            vec![track(name, 0, title, name, "FLAC", 16, 44_100)],
        ));
    }
    for (name, title, artist) in [
        ("さくら", "さくらのうた", "かな"),
        ("サクラ", "サクラのうた", "カナ"),
        ("桜", "桜のうた", "和風"),
        ("sakura", "sakura song", "Romaji"),
    ] {
        japanese.push(album(
            name,
            artist,
            2022,
            now_ms(),
            vec![track(name, 0, title, artist, "FLAC", 16, 44_100)],
        ));
    }
    let (mut jstate, jfeed) = state_and_feed(japanese, CollectionsData::default());
    let jdataset = jstate.dataset(&jfeed);
    assert_eq!(pages::search(&jdataset, &jfeed, "がっこう").tracks.len(), 2);
    assert_eq!(pages::search(&jdataset, &jfeed, "ｶﾞｯｺｳ").tracks.len(), 2);
    assert!(pages::search(&jdataset, &jfeed, "かっこう").tracks.is_empty());
    assert_eq!(pages::search(&jdataset, &jfeed, "さくら").tracks.len(), 2);
    assert_eq!(pages::search(&jdataset, &jfeed, "サクラ").tracks.len(), 2);
    // Kanji and romaji are never transliterated.
    assert_eq!(pages::search(&jdataset, &jfeed, "桜").tracks.len(), 1);
    assert_eq!(pages::search(&jdataset, &jfeed, "sakura").tracks.len(), 1);
}

#[test]
fn recently_added_window_boundary() {
    let now = 1_700_000_000_000;
    assert!(pages::recently_added(now - pages::RECENT_WINDOW_MS, now));
    assert!(!pages::recently_added(now - pages::RECENT_WINDOW_MS - 1, now));
    assert!(!pages::recently_added(0, now));
}
