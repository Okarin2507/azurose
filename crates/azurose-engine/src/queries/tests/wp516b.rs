//! WP5.16b: library text/chip filters, added-at/year on track rows, Unicode word-AND search and
//! key-based scope resolution.

use azurose_core::library_view::artist_key;
use azurose_core::{CollectionsData, PlaylistData};

use super::wp516b_support::*;
use crate::protocol::query::{
    AlbumFilter, ArtistFilter, LibrarySort, TrackFilter, TrackScope,
};
use crate::queries::{cache::CacheState, pages};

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
fn track_and_album_summaries_carry_the_engine_artist_key() {
    // The DTO key is the engine's own single-artist key (WP5.12 review): one
    // part after `split_artists` keeps its preserved band name whole, a
    // collaboration credit has no key, and the lowercase is Rust's Unicode
    // lowercase (`İ` -> `i` + combining dot, word-final `Σ` -> `ς`), which
    // Dart cannot reproduce.
    use crate::protocol::query::{AlbumSummary, TrackSummary};

    let cases: &[(&str, Option<&str>)] = &[
        ("İpek", Some("i\u{307}pek")),
        ("ΟΔΟΣ", Some("\u{3bf}\u{3b4}\u{3bf}\u{3c2}")),
        ("AC/DC", Some("ac/dc")),
        ("Florence + The Machine", Some("florence + the machine")),
        ("Tyler, The Creator", Some("tyler, the creator")),
        ("Singer feat. Guest", None),
        ("Singer featuring Guest", None),
        ("Singer (feat. Guest)", None),
        ("A & B", None),
        // Separators only: the index files the credit as unknown artist.
        ("  / ; ", Some("unknown artist")),
    ];
    for (artist, expected) in cases {
        let album = album("Keys", artist, 2024, 1, vec![
            track("Keys", 0, "Song", artist, "FLAC", 16, 44_100),
        ]);
        let summary = TrackSummary::from_track(&album.tracks[0], &album);
        assert_eq!(
            summary.artist_key.as_deref(),
            *expected,
            "track artist {artist:?}",
        );
        let album_summary = AlbumSummary::from_album(&album);
        assert_eq!(
            album_summary.artist_key.as_deref(),
            *expected,
            "album artist {artist:?}",
        );
    }
}

#[test]
fn summaries_drop_artist_keys_with_no_artist_page() {
    // The artist index is grouped from album artists only (round 2): a
    // track artist who is not an album artist anywhere gets no key, on
    // search hits and on track pages alike, or "Go to artist" would open
    // the not-found state.
    let albums = vec![album(
        "Compilation",
        "Various Artists",
        2024,
        1,
        vec![
            track("Compilation", 0, "Song", "Ado", "FLAC", 16, 44_100),
            track("Compilation", 1, "Other", "Various Artists", "FLAC", 16, 44_100),
        ],
    )];
    let (mut state, feed) = state_and_feed(albums, CollectionsData::default());
    let dataset = state.dataset(&feed);

    let found = pages::search(&dataset, &feed, "ado");
    assert_eq!(found.tracks.len(), 1);
    assert_eq!(found.tracks[0].artist, "Ado");
    assert_eq!(found.tracks[0].artist_key, None);

    let found = pages::search(&dataset, &feed, "various");
    assert_eq!(found.albums.len(), 1);
    assert_eq!(found.albums[0].artist_key.as_deref(), Some("various artists"));
    let own = found
        .tracks
        .iter()
        .find(|track| track.title == "Other")
        .expect("the Various Artists track");
    assert_eq!(own.artist_key.as_deref(), Some("various artists"));

    let page = pages::tracks_page(
        &mut state,
        &feed,
        &TrackScope::All,
        LibrarySort::NameAsc,
        &TrackFilter::all(),
        0,
        100,
    );
    let ado = page.items.iter().find(|track| track.title == "Song").unwrap();
    assert_eq!(ado.artist_key, None);
    let other = page.items.iter().find(|track| track.title == "Other").unwrap();
    assert_eq!(other.artist_key.as_deref(), Some("various artists"));
}
