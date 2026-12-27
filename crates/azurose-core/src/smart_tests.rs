use super::*;

fn sample_track(id: &str, bits: i32, rate: i32, codec: &str, path: &str) -> (Track, Album) {
    let track = Track {
        id: id.to_owned(),
        title: format!("Track {id}"),
        artist: "Ado".to_owned(),
        album: "Kyogen".to_owned(),
        duration: 210.0,
        file_path: path.to_owned(),
        track_number: 1,
        disc_number: 1,
        codec: codec.to_owned(),
        sample_rate: rate,
        bits_per_sample: bits,
        channels: 2,
        bitrate_kbps: 0,
        src: None,
        replay_gain: Default::default(),
        cover_thumb_path: None,
        cover_full_path: None,
    };
    let album = Album {
        name: "Kyogen".to_owned(),
        artist: "Ado".to_owned(),
        cover_thumb_path: None,
        cover_full_path: None,
        year: 2022,
        added_at: 1_700_000_000_000,
        tracks: vec![track.clone()],
    };
    (track, album)
}

#[test]
fn evaluates_hires_and_codec_rules() {
    let (t1, a1) = sample_track("1", 16, 44100, "FLAC", "/music/1.flac");
    let (t2, a2) = sample_track("2", 24, 96000, "FLAC", "/music/2.flac");
    let (t3, a3) = sample_track("3", 16, 44100, "MPEG-4 AAC", "/music/3.m4a");
    let pl = SmartPlaylistData {
        id: 42,
        name: "Hi-Res".to_owned(),
        match_all: true,
        rules: vec![
            SmartRule {
                field: "bits".to_owned(),
                op: "gte".to_owned(),
                value: "24".to_owned(),
            },
            SmartRule {
                field: "rate".to_owned(),
                op: "gte".to_owned(),
                value: "96".to_owned(),
            },
            SmartRule {
                field: "codec".to_owned(),
                op: "is".to_owned(),
                value: "flac".to_owned(),
            },
        ],
        ..SmartPlaylistData::default()
    };
    let hits = SmartPlaylists::evaluate(
        &pl,
        [(&t1, &a1), (&t2, &a2), (&t3, &a3)],
        |_| None,
        |_| false,
        1_700_100_000_000,
    );
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "2");
    assert_eq!(
        SmartPlaylists::count(&pl, [(&t1, &a1), (&t2, &a2)], |_| None, |_| false, 0),
        1
    );

    // Non-ASCII codec rule + MPEG-4 AAC classification must not panic or misclassify as MP3.
    let aac_pl = SmartPlaylistData {
        rules: vec![SmartRule {
            field: "codec".to_owned(),
            op: "is".to_owned(),
            value: "aac".to_owned(),
        }],
        ..SmartPlaylistData::default()
    };
    assert_eq!(
        SmartPlaylists::count(&aac_pl, [(&t3, &a3)], |_| None, |_| false, 0),
        1
    );
    let non_ascii_pl = SmartPlaylistData {
        rules: vec![
            SmartRule {
                field: "codec".to_owned(),
                op: "is".to_owned(),
                value: "日本語テスト".to_owned(),
            },
            SmartRule {
                field: "added".to_owned(),
                op: "not_within".to_owned(),
                value: "NaN".to_owned(),
            },
        ],
        ..SmartPlaylistData::default()
    };
    assert_eq!(
        SmartPlaylists::count(&non_ascii_pl, [(&t3, &a3)], |_| None, |_| false, 0),
        0
    );
}

#[test]
fn stats_dependency_covers_rules_and_sorts() {
    let with_play_rule = SmartPlaylistData {
        rules: vec![SmartRule {
            field: "played".to_owned(),
            op: "within".to_owned(),
            value: "30".to_owned(),
        }],
        ..SmartPlaylistData::default()
    };
    assert!(SmartPlaylists::uses_stats(&with_play_rule));
    assert!(!SmartPlaylists::uses_liked(&with_play_rule));

    let sort_only = SmartPlaylistData {
        sort: "plays_desc".to_owned(),
        limit: 50,
        rules: vec![SmartRule {
            field: "liked".to_owned(),
            op: "yes".to_owned(),
            value: String::new(),
        }],
        ..SmartPlaylistData::default()
    };
    assert!(SmartPlaylists::uses_stats(&sort_only));
    assert!(SmartPlaylists::uses_liked(&sort_only));
    assert!(SmartPlaylists::rules_use_liked(&sort_only.rules));
    assert!(SmartPlaylists::rules_use_stats(
        &sort_only.rules,
        &sort_only.sort
    ));

    let plain = SmartPlaylistData {
        sort: "title".to_owned(),
        rules: vec![SmartRule {
            field: "codec".to_owned(),
            op: "is".to_owned(),
            value: "FLAC".to_owned(),
        }],
        ..SmartPlaylistData::default()
    };
    assert!(!SmartPlaylists::uses_stats(&plain));
    assert!(!SmartPlaylists::rules_use_liked(&plain.rules));
}

#[test]
fn evaluate_indices_matches_evaluate_order_and_limit() {
    let (t1, a1) = sample_track("1", 16, 44100, "FLAC", "/music/1.flac");
    let (t2, a2) = sample_track("2", 24, 96000, "FLAC", "/music/2.flac");
    let (t3, a3) = sample_track("3", 16, 44100, "MPEG-4 AAC", "/music/3.m4a");
    let entries = [
        (&t1, &a1, (0u32, 0u32)),
        (&t2, &a2, (1u32, 0u32)),
        (&t3, &a3, (2u32, 0u32)),
    ];
    let ids_by_index = std::collections::HashMap::from([
        ((0u32, 0u32), "1"),
        ((1u32, 0u32), "2"),
        ((2u32, 0u32), "3"),
    ]);

    let sorted = SmartPlaylistData {
        sort: "title".to_owned(),
        limit: 2,
        ..SmartPlaylistData::default()
    };
    let indices = SmartPlaylists::evaluate_indices(&sorted, entries, |_| None, |_| false, 0);
    assert_eq!(indices, vec![(0, 0), (1, 0)]);
    let tracks = SmartPlaylists::evaluate(
        &sorted,
        entries.iter().map(|(t, a, _)| (*t, *a)),
        |_| None,
        |_| false,
        0,
    );
    assert_eq!(
        tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
        vec!["1", "2"]
    );

    // The random sort must pick the same tracks in the same order from either entry point.
    let random = SmartPlaylistData {
        id: 5,
        sort: "random".to_owned(),
        ..SmartPlaylistData::default()
    };
    let indices = SmartPlaylists::evaluate_indices(&random, entries, |_| None, |_| false, 0);
    let tracks = SmartPlaylists::evaluate(
        &random,
        entries.iter().map(|(t, a, _)| (*t, *a)),
        |_| None,
        |_| false,
        0,
    );
    let expected: Vec<&str> = indices.iter().map(|i| ids_by_index[i]).collect();
    assert_eq!(
        tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
        expected
    );
}

// Ported from the Android core's `smart.rs` tests. The Android test
// `evaluates_hires_and_codec_rules` is already covered above by the desktop test of the same
// name (a superset: it adds a third track, `count` and AAC/non-ASCII coverage).

fn rule(field: &str, op: &str, value: &str) -> SmartRule {
    SmartRule {
        field: field.to_owned(),
        op: op.to_owned(),
        value: value.to_owned(),
    }
}

fn lib_of(n: usize) -> Vec<Album> {
    let mut albums = Vec::new();
    for i in 0..n {
        let (mut t, mut a) = sample_track(
            &format!("{i}"),
            16,
            44100,
            "FLAC",
            &format!("/music/{i}.flac"),
        );
        t.title = format!("T{:02}", (n - i) % 7);
        a.tracks = vec![t];
        a.added_at = 1_700_000_000_000 + i as i64;
        albums.push(a);
    }
    albums
}

fn run(
    pl: &SmartPlaylistData,
    albums: &[Album],
    stats: &std::collections::HashMap<String, PlayStat>,
    now: i64,
) -> Vec<String> {
    SmartPlaylists::evaluate_albums(pl, albums, |id| stats.get(id), &HashSet::new(), now)
        .into_iter()
        .map(|t| t.id)
        .collect()
}

#[test]
fn every_sort_mode_orders_and_limits() {
    let albums = lib_of(6);
    let mut stats = std::collections::HashMap::new();
    stats.insert(
        "3".to_owned(),
        PlayStat {
            count: 9,
            last: 500,
            ..Default::default()
        },
    );
    stats.insert(
        "1".to_owned(),
        PlayStat {
            count: 9,
            last: 900,
            ..Default::default()
        },
    );
    stats.insert(
        "4".to_owned(),
        PlayStat {
            count: 2,
            last: 1_000,
            ..Default::default()
        },
    );
    let now = 1_700_100_000_000;
    let mk = |sort: &str, limit: usize| SmartPlaylistData {
        id: 7,
        sort: sort.to_owned(),
        limit,
        ..SmartPlaylistData::default()
    };
    // Most played: count desc, ties by most recent; unplayed keep library order after them.
    assert_eq!(
        run(&mk("plays_desc", 0), &albums, &stats, now),
        ["1", "3", "4", "0", "2", "5"]
    );
    assert_eq!(
        run(&mk("played_desc", 0), &albums, &stats, now),
        ["4", "1", "3", "0", "2", "5"]
    );
    assert_eq!(
        run(&mk("added_desc", 3), &albums, &stats, now),
        ["5", "4", "3"]
    );
    // Titles are T00..T06 in a scrambled order; sorted case-insensitively and stable for ties.
    let by_title = run(&mk("title", 0), &albums, &stats, now);
    let titles: Vec<String> = by_title
        .iter()
        .map(|id| {
            albums
                .iter()
                .find(|a| a.tracks[0].id == *id)
                .unwrap()
                .tracks[0]
                .title
                .to_lowercase()
        })
        .collect();
    let mut sorted = titles.clone();
    sorted.sort();
    assert_eq!(titles, sorted);
    // Random is deterministic per day + playlist and keeps every hit.
    let r1 = run(&mk("random", 0), &albums, &stats, now);
    let r2 = run(&mk("random", 0), &albums, &stats, now);
    assert_eq!(r1, r2);
    let mut all = r1.clone();
    all.sort();
    assert_eq!(all, ["0", "1", "2", "3", "4", "5"]);
    // Album order (and unknown sort keys) leave the library order alone.
    assert_eq!(
        run(&mk("album", 0), &albums, &stats, now),
        ["0", "1", "2", "3", "4", "5"]
    );
    assert_eq!(run(&mk("bogus", 2), &albums, &stats, now), ["0", "1"]);
}

#[test]
fn plays_desc_orders_a_large_library_by_play_count() {
    let albums = lib_of(500);
    let mut stats = std::collections::HashMap::new();
    for i in (0..500).step_by(2) {
        stats.insert(
            format!("{i}"),
            PlayStat {
                count: i % 17,
                last: i as i64,
                ..Default::default()
            },
        );
    }
    let pl = SmartPlaylistData {
        sort: "plays_desc".to_owned(),
        ..SmartPlaylistData::default()
    };
    let out = run(&pl, &albums, &stats, 1_700_100_000_000);
    assert_eq!(out.len(), 500);
    let first = &stats[&out[0]];
    assert_eq!(first.count, 16);
}

#[test]
fn text_number_date_and_play_rules_match() {
    let (t, mut a) = sample_track("9", 24, 96000, "FLAC", "/music/9.flac");
    a.added_at = 1_700_000_000_000;
    let now = a.added_at + 10 * 86_400_000;
    let stat = PlayStat {
        count: 5,
        last: now - 40 * 86_400_000,
        ..Default::default()
    };
    let eval = |rules: Vec<SmartRule>, match_all: bool| {
        let pl = SmartPlaylistData {
            match_all,
            rules,
            ..SmartPlaylistData::default()
        };
        !SmartPlaylists::evaluate(&pl, [(&t, &a)], |_| Some(&stat), |_| true, now).is_empty()
    };
    assert!(eval(vec![rule("title", "contains", "TRACK")], true));
    assert!(eval(vec![rule("artist", "is", "ado")], true));
    assert!(!eval(vec![rule("album", "not_contains", "kyo")], true));
    assert!(eval(vec![rule("codec", "is_not", "mp3")], true));
    assert!(eval(
        vec![rule("plays", "gte", "5"), rule("plays", "lte", "5")],
        true
    ));
    assert!(eval(vec![rule("year", "eq", "2022")], true));
    assert!(eval(vec![rule("duration", "gte", "3")], true));
    assert!(eval(vec![rule("added", "within", "30")], true));
    assert!(eval(vec![rule("played", "not_within", "30")], true));
    assert!(!eval(vec![rule("played", "within", "30")], true));
    assert!(!eval(vec![rule("played", "never", "")], true));
    assert!(eval(vec![rule("liked", "yes", "")], true));
    // Any-match mode: one failing rule is enough to keep the track when another passes.
    assert!(eval(
        vec![rule("title", "is", "nope"), rule("year", "eq", "2022")],
        false
    ));
    assert!(!eval(
        vec![rule("title", "is", "nope"), rule("year", "eq", "2022")],
        true
    ));
}

#[test]
fn within_survives_non_finite_days_and_extreme_timestamps() {
    // Non-finite day counts compile to no number, so "within" and "not_within" match nothing.
    let nan = [rule("added", "within", "NaN")];
    let compiled = compile_rules(&nan);
    assert_eq!(compiled.len(), 1);
    assert_eq!(compiled[0].num_val, None);
    let infinity = [rule("played", "not_within", "inf")];
    let compiled = compile_rules(&infinity);
    assert_eq!(compiled[0].num_val, None);
    let decimal_comma = [rule("added", "within", "1,5")];
    let compiled = compile_rules(&decimal_comma);
    assert_eq!((compiled[0].field, compiled[0].op), ("added", "within"));
    assert_eq!(compiled[0].num_val, Some(1.5));
    // i64::MIN as a stored timestamp is "never happened", and must not overflow.
    assert!(!within(i64::MIN, i64::MAX, "within", Some(30.0)));
    // A future timestamp far beyond `now` saturates instead of overflowing.
    assert!(within(i64::MAX, i64::MIN, "within", Some(30.0)));
    assert!(within(1_000, 2_000, "within", Some(1.0)));
    // No day count at all also matches nothing.
    assert!(!within(1_000, 2_000, "within", None));
}

#[test]
fn short_codec_never_panics_on_non_ascii_descriptions() {
    assert_eq!(normalize_codec("あいうえおかきくけこ", ""), "あいうえおかきく");
    assert_eq!(normalize_codec("音楽", ""), "音楽");
    assert_eq!(normalize_codec("Ünïcödé Cödëc Nämé", ""), "ÜNïCöDé");
    assert_eq!(normalize_codec("あいう", "/x/y.xyz"), "XYZ");
    assert_eq!(normalize_codec("", "/x/y.flac"), "FLAC");
    // Behaviour difference: Android `Codecs::short("", "/x/noext")` is "AUDIO"; the desktop
    // `normalize_codec` returns "" when there is neither a codec nor an extension.
    assert_eq!(normalize_codec("Apple Lossless", ""), "ALAC");
    assert_eq!(normalize_codec("Windows Media Audio", ""), "WMA");
    // A smart rule with a non-ASCII value goes through the same path.
    let (t, a) = sample_track("1", 16, 44100, "FLAC", "/music/1.flac");
    let pl = SmartPlaylistData {
        rules: vec![rule("codec", "is", "あいうえおかきくけこ")],
        ..SmartPlaylistData::default()
    };
    assert!(SmartPlaylists::evaluate(&pl, [(&t, &a)], |_| None, |_| false, 0).is_empty());
}
