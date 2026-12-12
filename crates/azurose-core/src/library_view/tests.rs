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
