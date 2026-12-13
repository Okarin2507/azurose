use super::*;
use crate::collections::CollectionsData;
use crate::models::{Album, Track, UNKNOWN_ARTIST};
use crate::stats::PlayStats;

fn mk_album(name: &str, artist: &str, year: i32, added_at: i64, track_title: &str) -> Album {
    Album {
        name: name.to_owned(),
        artist: artist.to_owned(),
        cover_thumb_path: None,
        cover_full_path: None,
        year,
        added_at,
        tracks: vec![Track {
            id: format!("/m/{name}/01.flac"),
            title: track_title.to_owned(),
            artist: artist.to_owned(),
            album: name.to_owned(),
            duration: 180.0,
            file_path: format!("/m/{name}/01.flac"),
            track_number: 1,
            disc_number: 1,
            codec: "FLAC".to_owned(),
            sample_rate: 44100,
            bits_per_sample: 16,
            channels: 2,
            ..Default::default()
        }],
    }
}

#[test]
fn sorts_searches_and_groups_artists() {
    let albums = vec![
        mk_album("Zebra", "Ado", 2024, 10, "Show"),
        mk_album("alpha", "ado", 2022, 30, "Usseewa"),
        mk_album("Jazz", "Miles", 1959, 20, "So What"),
    ];
    let stats = PlayStats::default();

    assert_eq!(
        sort_albums(&albums, LibrarySort::AddedDesc, &stats),
        vec![1, 2, 0]
    );
    assert_eq!(
        sort_albums(&albums, LibrarySort::NameAsc, &stats),
        vec![1, 2, 0]
    );
    assert_eq!(
        sort_albums(&albums, LibrarySort::NameDesc, &stats),
        vec![0, 2, 1]
    );
    assert_eq!(search_albums(&albums, "jaz"), vec![2]);

    let artists = group_artists(&albums);
    assert_eq!(artists.len(), 2);
    assert_eq!(artists[0].name, "Ado");
    assert_eq!(artists[0].track_count, 2);
    assert_eq!(artists[0].newest_added_at, 30);
    // Newest album first (year, then added): Zebra 2024 before alpha 2022.
    assert_eq!(artists[0].album_indices, vec![0, 1]);
    assert_eq!(search_artists(&artists, "miles"), vec![1]);
    assert_eq!(
        sort_artists(&artists, &albums, LibrarySort::NameDesc, &stats),
        vec![1, 0]
    );
}

#[test]
fn ties_keep_load_order() {
    let albums = vec![
        mk_album("C", "X", 2000, 5, "a"),
        mk_album("A", "Y", 2000, 5, "b"),
        mk_album("B", "Z", 2000, 5, "c"),
    ];
    let stats = PlayStats::default();
    for sort in LibrarySort::ALL {
        if matches!(
            sort,
            LibrarySort::NameAsc
                | LibrarySort::NameDesc
                | LibrarySort::ArtistAsc
                | LibrarySort::ArtistDesc
        ) {
            continue;
        }
        assert_eq!(
            sort_albums(&albums, sort, &stats),
            vec![0, 1, 2],
            "{sort:?}"
        );
    }
}

#[test]
fn year_zero_sorts_last_in_year_ascending() {
    // Desktop behaviour (Android listed year 0 first).
    let albums = vec![
        mk_album("Unk", "X", 0, 1, "a"),
        mk_album("Known", "Y", 1995, 2, "b"),
        mk_album("Newer", "Z", 2005, 3, "c"),
    ];
    let stats = PlayStats::default();
    assert_eq!(
        sort_albums(&albums, LibrarySort::YearAsc, &stats),
        vec![1, 2, 0]
    );
    let tracks = sort_tracks(&albums, LibrarySort::YearAsc, &stats);
    assert_eq!(tracks, vec![(1, 0), (2, 0), (0, 0)]);
}

#[test]
fn sort_field_and_order_cover_every_sort() {
    // Every variant has a unique stored key, and the sort + order sub-bar round-trips.
    let mut keys: Vec<&str> = LibrarySort::ALL.iter().map(|s| s.as_str()).collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), LibrarySort::ALL.len());
    for sort in LibrarySort::ALL {
        assert_eq!(LibrarySort::from_parts(sort.field(), sort.order()), sort);
        assert_eq!(sort.with_field(sort.field()), sort);
        assert_eq!(sort.toggle_order().toggle_order(), sort);
        assert_ne!(sort.toggle_order(), sort);
        assert_eq!(sort.toggle_order().field(), sort.field());
        assert_eq!(
            sort.toggle_order().order(),
            match sort.order() {
                SortOrder::Asc => SortOrder::Desc,
                SortOrder::Desc => SortOrder::Asc,
            }
        );
        assert!(!sort.label().is_empty());
        assert_eq!(sort.label(), LibrarySort::from_key(sort.as_str()).label());
    }
    // Field/order labels cover all variants of the orthogonal sub-bar.
    for field in SortField::ALL {
        assert!(!field.label().is_empty());
        for order in [SortOrder::Asc, SortOrder::Desc] {
            assert!(!order.label().is_empty());
            assert_eq!(order.toggle().toggle(), order);
            assert_eq!(LibrarySort::from_parts(field, order).field(), field);
        }
    }
    assert_eq!(SortOrder::default(), SortOrder::Desc);
    assert_eq!(SortField::default(), SortField::Added);
    assert_eq!(LibrarySort::default(), LibrarySort::AddedDesc);
}

#[test]
fn sort_tracks_handles_title_artist_year_and_stats() {
    let mut albums = vec![
        mk_album("Zebra", "Ado", 2024, 10, "Show"),
        mk_album("alpha", "Zed", 2022, 30, "Alpha"),
        mk_album("ZeroYear", "Miles", 0, 20, "Middle"),
    ];
    let base = albums[0].tracks[0].clone();
    albums[0].tracks.push(Track {
        id: "/m/Zebra/02.flac".to_owned(),
        title: "Bells".to_owned(),
        artist: "Beta".to_owned(),
        ..base
    });
    let mut stats = PlayStats::default();
    stats.tracks.insert(
        "/m/Zebra/02.flac".to_owned(),
        crate::stats::PlayStat {
            count: 5,
            last: 200,
            ..Default::default()
        },
    );
    stats.tracks.insert(
        "/m/alpha/01.flac".to_owned(),
        crate::stats::PlayStat {
            count: 1,
            last: 100,
            ..Default::default()
        },
    );

    assert_eq!(
        sort_tracks(&albums, LibrarySort::NameAsc, &stats),
        vec![(1, 0), (0, 1), (2, 0), (0, 0)]
    );
    assert_eq!(
        sort_tracks(&albums, LibrarySort::NameDesc, &stats),
        vec![(0, 0), (2, 0), (0, 1), (1, 0)]
    );
    assert_eq!(
        sort_tracks(&albums, LibrarySort::YearAsc, &stats),
        vec![(1, 0), (0, 0), (0, 1), (2, 0)]
    );
    assert_eq!(
        sort_tracks(&albums, LibrarySort::PlaysDesc, &stats)[..2],
        [(0, 1), (1, 0)]
    );
    assert_eq!(
        sort_tracks(&albums, LibrarySort::PlayedAsc, &stats)[..2],
        [(1, 0), (0, 1)]
    );
    // Album/artist ascending played puts unplayed last as well.
    assert_eq!(
        sort_albums(&albums, LibrarySort::PlayedAsc, &stats),
        vec![1, 0, 2]
    );
    let artists = group_artists(&albums);
    assert_eq!(
        sort_artists(&artists, &albums, LibrarySort::PlaysDesc, &stats)[0],
        0
    );
}

#[test]
fn track_ties_keep_library_order_in_every_mode() {
    let albums = vec![
        mk_album("C", "X", 2000, 5, "same"),
        mk_album("A", "Y", 2000, 5, "same"),
        mk_album("B", "Z", 2000, 5, "same"),
    ];
    let stats = PlayStats::default();
    for sort in LibrarySort::ALL {
        if matches!(
            sort,
            LibrarySort::NameAsc
                | LibrarySort::NameDesc
                | LibrarySort::ArtistAsc
                | LibrarySort::ArtistDesc
        ) {
            continue;
        }
        assert_eq!(
            sort_tracks(&albums, sort, &stats),
            vec![(0, 0), (1, 0), (2, 0)],
            "{sort:?}"
        );
    }
}

#[test]
fn sort_track_positions_orders_a_subset_like_the_whole_library() {
    let albums = vec![
        mk_album("Zebra", "Ado", 2024, 10, "Show"),
        mk_album("alpha", "Zed", 2022, 30, "Alpha"),
    ];
    let stats = PlayStats::default();
    // One artist page: only alpha's tracks, chosen by name.
    let mut subset = vec![(1u32, 0u32)];
    sort_track_positions(&albums, &mut subset, LibrarySort::NameAsc, &stats);
    assert_eq!(subset, vec![(1, 0)]);
    // And the same positions the whole-library order keeps for those two albums.
    let all = sort_tracks(&albums, LibrarySort::ArtistAsc, &stats);
    let mut two: Vec<(u32, u32)> = all
        .into_iter()
        .filter(|(a, _)| *a == 1 || *a == 0)
        .collect();
    sort_track_positions(&albums, &mut two, LibrarySort::ArtistAsc, &stats);
    assert_eq!(two, vec![(0, 0), (1, 0)]); // "Ado" before "Zed"
}

#[test]
fn unicode_case_folds_and_sort_keys_roundtrip() {
    let albums = vec![
        mk_album("Élan", "Äther", 2001, 1, "x"),
        mk_album("b", "äther", 2002, 2, "y"),
    ];
    assert_eq!(group_artists(&albums).len(), 1);
    assert_eq!(search_albums(&albums, &fold("ÉLAN")), vec![0]);
    for s in LibrarySort::ALL {
        assert_eq!(LibrarySort::from_key(s.as_str()), s);
    }
    assert_eq!(LibrarySort::from_key("title_asc"), LibrarySort::NameAsc);
    assert_eq!(LibrarySort::from_key("bogus"), LibrarySort::AddedDesc);
}

#[test]
fn initializes_default_smart_playlists_only_once() {
    let mut c = CollectionsData::default();
    assert!(ensure_default_smart_playlists(&mut c));
    assert_eq!(c.smart.as_ref().unwrap().len(), 4);
    assert!(!ensure_default_smart_playlists(&mut c));
}

#[test]
fn stats_sorts_have_concrete_orders_including_ascending_variants() {
    let albums = vec![
        mk_album("One", "A1", 2000, 1, "t1"),
        mk_album("Two", "A2", 2001, 2, "t2"),
        mk_album("Three", "A1", 2002, 3, "t3"),
    ];
    let mut stats = PlayStats::default();
    stats.record_at("/m/Two/01.flac", 500);
    stats.record_at("/m/Two/01.flac", 600);
    stats.record_at("/m/Three/01.flac", 900);
    let artists = group_artists(&albums);

    // (sort, expected album order, expected artist order).
    let cases: [(LibrarySort, &[usize], &[usize]); 12] = [
        (LibrarySort::AddedDesc, &[2, 1, 0], &[0, 1]),
        (LibrarySort::AddedAsc, &[0, 1, 2], &[0, 1]),
        (LibrarySort::NameAsc, &[0, 2, 1], &[0, 1]),
        (LibrarySort::NameDesc, &[1, 2, 0], &[1, 0]),
        (LibrarySort::ArtistAsc, &[0, 2, 1], &[0, 1]),
        (LibrarySort::ArtistDesc, &[1, 0, 2], &[1, 0]),
        (LibrarySort::YearDesc, &[2, 1, 0], &[0, 1]),
        (LibrarySort::YearAsc, &[0, 1, 2], &[0, 1]),
        (LibrarySort::PlayedDesc, &[2, 1, 0], &[0, 1]),
        // Ascending played puts unplayed albums last.
        (LibrarySort::PlayedAsc, &[1, 2, 0], &[1, 0]),
        (LibrarySort::PlaysDesc, &[1, 2, 0], &[1, 0]),
        (LibrarySort::PlaysAsc, &[0, 2, 1], &[0, 1]),
    ];
    for (sort, albums_expected, artists_expected) in cases {
        let (albums_order, artists_order) = sort_library(&albums, &artists, sort, &stats);
        assert_eq!(albums_order, albums_expected, "{sort:?} albums");
        assert_eq!(albums_order, sort_albums(&albums, sort, &stats), "{sort:?}");
        assert_eq!(artists_order, artists_expected, "{sort:?} artists");
        assert_eq!(
            artists_order,
            sort_artists(&artists, &albums, sort, &stats),
            "{sort:?}"
        );
    }
}

#[test]
fn group_artists_splits_collaborations_and_merges_shared_artists() {
    let albums = vec![
        mk_album(
            "SMT III",
            "アトラスサウンドチーム; ATLUS GAME MUSIC",
            2003,
            10,
            "Fierce Battle",
        ),
        mk_album("PGR 1", "战双帕弥什/GhostFinal", 2022, 20, "Lamia"),
        mk_album(
            "PGR 2",
            "战双帕弥什/Kinoko蘑菇/GhostFinal/Vanguard Sound",
            2023,
            30,
            "Hikari",
        ),
        mk_album("Back in Black", "AC/DC", 1980, 5, "Hells Bells"),
        mk_album("Empty", "   ", 0, 1, "Track"),
    ];
    let artists = group_artists(&albums);
    let names: Vec<&str> = artists.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "アトラスサウンドチーム",
            "ATLUS GAME MUSIC",
            "战双帕弥什",
            "GhostFinal",
            "Kinoko蘑菇",
            "Vanguard Sound",
            "AC/DC",
            UNKNOWN_ARTIST,
        ]
    );
    // Shared artists collect both albums, newest first.
    let pgr = artists.iter().find(|a| a.name == "战双帕弥什").unwrap();
    assert_eq!(pgr.album_indices, vec![2, 1]);
    assert_eq!(pgr.track_count, 2);
    assert_eq!(pgr.newest_added_at, 30);
    let gf = artists.iter().find(|a| a.name == "GhostFinal").unwrap();
    assert_eq!(gf.album_indices, vec![2, 1]);
    assert_eq!(gf.track_count, 2);
}

#[test]
fn blank_artists_group_under_unknown() {
    let albums = vec![mk_album("X", "  ", 0, 1, "t"), mk_album("Y", "", 0, 2, "t")];
    let artists = group_artists(&albums);
    assert_eq!(artists.len(), 1);
    assert_eq!(artists[0].name, "Unknown Artist");
    assert_eq!(artist_key("  "), "unknown artist");
}

#[test]
fn fold_removes_latin_diacritics_and_compatibility_forms() {
    assert_eq!(fold("Beyoncé"), "beyonce");
    assert_eq!(fold("Tiếng Việt"), "tieng viet");
    assert_eq!(fold("Đường"), "duong");
    assert_eq!(fold("Straße"), "strasse");
    assert_eq!(fold("Smørrebrød"), "smorrebrod");
    assert_eq!(fold("ＢＥＹＯＮＣＥ"), "beyonce");
    assert_eq!(fold("ＦＵＬＬ　ＷＩＤＴＨ"), "full width");
    assert_eq!(fold("İstanbul"), "istanbul");
    // Stacked marks after a Latin base must all be dropped, not just the first.
    assert_eq!(fold("q\u{0307}\u{0303}"), "q");
    // NFKC folds half-width katakana to full-width kana, then kana folds to Katakana.
    assert_eq!(fold("ｶﾞｯｺｳ"), "ガッコウ");
    assert_eq!(fold("さくら"), fold("サクラ"));
    assert_eq!(fold("さくら"), "サクラ");
    assert_eq!(fold("ゔぁ"), fold("ヴァ"));
    // Kanji and romaji are not transliterated; they are different text, not a kana width.
    assert_eq!(fold("桜"), "桜");
    assert_ne!(fold("桜"), "sakura");
    assert_ne!(fold("さくら"), "sakura");
    assert_ne!(fold("桜"), fold("さくら"));
}

#[test]
fn fold_keeps_non_latin_marks_significant() {
    // Japanese dakuten still distinguish words: kana folds across the two syllabaries, but a
    // plain kana search must not match the voiced one.
    assert_eq!(fold("がっこう"), "ガッコウ");
    assert_ne!(fold("がっこう"), fold("かっこう"));
    // Thai vowels and tone marks are part of the word, not decorative diacritics.
    assert_eq!(fold("เพลง"), "เพลง");
    assert_ne!(fold("เพลง"), fold("พลง"));
    // Arabic vowel marks (harakat) are preserved too.
    assert_ne!(fold("كَتَبَ"), fold("كتب"));
}

#[test]
fn word_and_matching_requires_every_term_in_some_field() {
    let terms = folded_terms("  Beyonce   LEMONADE ");
    assert_eq!(terms, vec!["beyonce", "lemonade"]);
    let fields = ["lemonade", "beyonce"];
    assert!(matches_terms(&terms, &fields));
    assert!(!matches_terms(&terms, &["lemonade", "someone else"]));
    // Every term may match a different field, and an empty query matches everything.
    assert!(matches_terms(&folded_terms("beyonce"), &["lemonade", "beyonce"]));
    assert!(matches_terms(&[], &["anything"]));
}

#[test]
fn artist_identity_stays_on_the_1_0_lowercase_key() {
    // Custom artist pictures and misses.json are keyed by this exact string (1.0), so folding
    // diacritics or kana here would orphan them.
    assert_eq!(artist_key("Beyoncé"), "beyoncé");
    assert_eq!(artist_key("  Beyoncé  "), "beyoncé");
    let albums = vec![
        mk_album("A", "Beyonce", 2020, 1, "a"),
        mk_album("B", "Beyoncé", 2020, 2, "b"),
        mk_album("C", "さくら", 2020, 3, "c"),
        mk_album("D", "サクラ", 2020, 4, "d"),
    ];
    let artists = group_artists(&albums);
    assert_eq!(artists.len(), 4);
    assert_eq!(
        artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
        ["Beyonce", "Beyoncé", "さくら", "サクラ"]
    );
    // Sort order does use the search fold (coordinator decision 2026-12-14): "Élan" reads as
    // "elan" and hiragana/katakana compare equal.
    let sorted = vec![
        mk_album("Zebra", "z", 0, 0, "z"),
        mk_album("Élan", "e", 0, 0, "e"),
        mk_album("apple", "a", 0, 0, "a"),
        mk_album("さくら", "k", 0, 0, "k"),
        mk_album("サクラ", "k", 0, 0, "k"),
    ];
    let order = sort_albums(&sorted, LibrarySort::NameAsc, &PlayStats::default());
    assert_eq!(
        order
            .iter()
            .map(|&i| sorted[i].name.as_str())
            .collect::<Vec<_>>(),
        ["apple", "Élan", "Zebra", "さくら", "サクラ"]
    );
}
