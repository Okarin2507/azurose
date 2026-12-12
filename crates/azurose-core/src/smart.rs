use std::collections::HashSet;

use crate::collections::{SmartPlaylistData, SmartRule};
use crate::models::{Album, Track, normalize_codec};
use crate::stats::PlayStat;

#[derive(Debug, Clone)]
pub struct SmartField {
    pub key: &'static str,
    pub label: &'static str,
    pub ops: &'static [&'static str],
    pub hint: &'static str,
}

pub struct SmartPlaylists;

impl SmartPlaylists {
    pub const FIELDS: &'static [SmartField] = &[
        SmartField {
            key: "title",
            label: "Title",
            ops: &["contains", "not_contains", "is"],
            hint: "Text",
        },
        SmartField {
            key: "artist",
            label: "Artist",
            ops: &["contains", "not_contains", "is"],
            hint: "Text",
        },
        SmartField {
            key: "album",
            label: "Album",
            ops: &["contains", "not_contains", "is"],
            hint: "Text",
        },
        SmartField {
            key: "codec",
            label: "Format",
            ops: &["is", "is_not"],
            hint: "FLAC, MP3, AAC...",
        },
        SmartField {
            key: "bits",
            label: "Bit depth",
            ops: &["gte", "lte", "eq"],
            hint: "16, 24...",
        },
        SmartField {
            key: "rate",
            label: "Sample rate",
            ops: &["gte", "lte", "eq"],
            hint: "kHz: 44.1, 96...",
        },
        SmartField {
            key: "year",
            label: "Year",
            ops: &["gte", "lte", "eq"],
            hint: "1999",
        },
        SmartField {
            key: "duration",
            label: "Length",
            ops: &["gte", "lte"],
            hint: "Minutes",
        },
        SmartField {
            key: "plays",
            label: "Plays",
            ops: &["gte", "lte", "eq"],
            hint: "Count",
        },
        SmartField {
            key: "played",
            label: "Last played",
            ops: &["within", "not_within", "never"],
            hint: "Days",
        },
        SmartField {
            key: "added",
            label: "Added",
            ops: &["within", "not_within"],
            hint: "Days",
        },
        SmartField {
            key: "liked",
            label: "Favorite",
            ops: &["yes", "no"],
            hint: "",
        },
    ];

    pub const SORTS: &'static [(&'static str, &'static str)] = &[
        ("album", "Album order"),
        ("added_desc", "Recently added"),
        ("plays_desc", "Most played"),
        ("played_desc", "Recently played"),
        ("title", "Title [A-Z]"),
        ("random", "Random"),
    ];

    pub fn op_label(op: &str) -> &'static str {
        match op {
            "contains" => "Contains",
            "not_contains" => "Doesn't contain",
            "is" => "Is",
            "is_not" => "Is not",
            "gte" => "At least",
            "lte" => "At most",
            "eq" => "Exactly",
            "within" => "In the last",
            "not_within" => "Not in the last",
            "never" => "Never",
            "yes" => "Yes",
            "no" => "No",
            _ => "",
        }
    }

    pub fn field(key: &str) -> &'static SmartField {
        Self::FIELDS
            .iter()
            .find(|f| f.key == key)
            .unwrap_or(&Self::FIELDS[0])
    }

    pub fn needs_value(op: &str) -> bool {
        !matches!(op, "never" | "yes" | "no")
    }

    /// Whether evaluating this list reads play stats, either through a rule or a plays/played
    /// sort (which decides membership when `limit > 0`).
    pub fn uses_stats(playlist: &SmartPlaylistData) -> bool {
        Self::rules_use_stats(&playlist.rules, &playlist.sort)
    }

    /// Rule/sort form, for a smart editor draft that is not a saved `SmartPlaylistData` yet.
    pub fn rules_use_stats(rules: &[SmartRule], sort: &str) -> bool {
        matches!(sort, "plays_desc" | "played_desc")
            || rules
                .iter()
                .any(|rule| matches!(rule.field.as_str(), "plays" | "played"))
    }

    pub fn uses_liked(playlist: &SmartPlaylistData) -> bool {
        Self::rules_use_liked(&playlist.rules)
    }

    pub fn rules_use_liked(rules: &[SmartRule]) -> bool {
        rules.iter().any(|rule| rule.field == "liked")
    }

    pub fn examples() -> Vec<SmartPlaylistData> {
        let id = crate::now_ms().max(1);
        vec![
            SmartPlaylistData {
                id,
                name: "Hi-Res 24 bit".to_owned(),
                rules: vec![SmartRule {
                    field: "bits".to_owned(),
                    op: "gte".to_owned(),
                    value: "24".to_owned(),
                }],
                ..SmartPlaylistData::default()
            },
            SmartPlaylistData {
                id: id + 1,
                name: "Added in 30 days".to_owned(),
                sort: "added_desc".to_owned(),
                rules: vec![SmartRule {
                    field: "added".to_owned(),
                    op: "within".to_owned(),
                    value: "30".to_owned(),
                }],
                ..SmartPlaylistData::default()
            },
            SmartPlaylistData {
                id: id + 2,
                name: "On Repeat".to_owned(),
                sort: "plays_desc".to_owned(),
                limit: 50,
                rules: vec![SmartRule {
                    field: "plays".to_owned(),
                    op: "gte".to_owned(),
                    value: "5".to_owned(),
                }],
                ..SmartPlaylistData::default()
            },
            SmartPlaylistData {
                id: id + 3,
                name: "Forgotten Favorites".to_owned(),
                sort: "random".to_owned(),
                rules: vec![
                    SmartRule {
                        field: "liked".to_owned(),
                        op: "yes".to_owned(),
                        value: String::new(),
                    },
                    SmartRule {
                        field: "played".to_owned(),
                        op: "not_within".to_owned(),
                        value: "90".to_owned(),
                    },
                ],
                ..SmartPlaylistData::default()
            },
        ]
    }

    /// Counts matching tracks without sorting or cloning `Track` values.
    pub fn count<'a, FStats, FLiked>(
        playlist: &SmartPlaylistData,
        library: impl IntoIterator<Item = (&'a Track, &'a Album)>,
        stats: FStats,
        liked: FLiked,
        now_ms: i64,
    ) -> usize
    where
        FStats: Fn(&str) -> Option<&'a PlayStat>,
        FLiked: Fn(&str) -> bool,
    {
        let compiled = compile_rules(&playlist.rules);
        let mut total = 0usize;
        for (track, album) in library {
            if matches_compiled(
                &compiled,
                playlist.match_all,
                track,
                album,
                &stats,
                &liked,
                now_ms,
            ) {
                total += 1;
                if playlist.limit > 0 && total >= playlist.limit {
                    return playlist.limit;
                }
            }
        }
        total
    }

    /// Evaluates a smart playlist over `(Track, Album)` entries at `now_ms` (Unix milliseconds).
    pub fn evaluate<'a, FStats, FLiked>(
        playlist: &SmartPlaylistData,
        library: impl IntoIterator<Item = (&'a Track, &'a Album)>,
        stats: FStats,
        liked: FLiked,
        now_ms: i64,
    ) -> Vec<Track>
    where
        FStats: Fn(&str) -> Option<&'a PlayStat>,
        FLiked: Fn(&str) -> bool,
    {
        let compiled = compile_rules(&playlist.rules);
        let mut hits: Vec<(&'a Track, &'a Album)> = library
            .into_iter()
            .filter(|(track, album)| {
                matches_compiled(
                    &compiled,
                    playlist.match_all,
                    track,
                    album,
                    &stats,
                    &liked,
                    now_ms,
                )
            })
            .collect();

        match playlist.sort.as_str() {
            "added_desc" => hits.sort_by_key(|a| std::cmp::Reverse(a.1.added_at)),
            "plays_desc" => hits.sort_by_cached_key(|(t, _)| {
                let s = stats(&t.id);
                std::cmp::Reverse((s.map_or(0, |st| st.count), s.map_or(0, |st| st.last)))
            }),
            "played_desc" => hits.sort_by_cached_key(|(t, _)| {
                std::cmp::Reverse(stats(&t.id).map_or(0, |st| st.last))
            }),
            "title" => hits.sort_by_cached_key(|(t, _)| t.title.to_lowercase()),
            "random" => {
                let day = now_ms.div_euclid(86_400_000) as u64;
                hits.sort_by_cached_key(|(t, _)| daily_random_key(&t.id, playlist.id as u64, day));
            }
            _ => {}
        }

        let iter = hits.into_iter().map(|(t, _)| t.clone());
        if playlist.limit > 0 {
            iter.take(playlist.limit).collect()
        } else {
            iter.collect()
        }
    }

    /// [`Self::evaluate`] over every track of `albums`, with liked tracks given as a set of IDs
    /// (the Android 1.0.1 entry point).
    pub fn evaluate_albums<'a, FStats>(
        playlist: &SmartPlaylistData,
        albums: &'a [Album],
        stats: FStats,
        liked_ids: &HashSet<String>,
        now_ms: i64,
    ) -> Vec<Track>
    where
        FStats: Fn(&str) -> Option<&'a PlayStat>,
    {
        let entries = albums
            .iter()
            .flat_map(|a| a.tracks.iter().map(move |t| (t, a)));
        Self::evaluate(
            playlist,
            entries,
            stats,
            |id| liked_ids.contains(id),
            now_ms,
        )
    }

    /// Evaluates a smart playlist into `(album_index, track_index)` pairs. Same rules, sort and
    /// limit as [`Self::evaluate`], without cloning every matching `Track`; the UI resolves the
    /// indices only for visible rows.
    pub fn evaluate_indices<'a, FStats, FLiked>(
        playlist: &SmartPlaylistData,
        library: impl IntoIterator<Item = (&'a Track, &'a Album, (u32, u32))>,
        stats: FStats,
        liked: FLiked,
        now_ms: i64,
    ) -> Vec<(u32, u32)>
    where
        FStats: Fn(&str) -> Option<&'a PlayStat>,
        FLiked: Fn(&str) -> bool,
    {
        let compiled = compile_rules(&playlist.rules);
        let mut hits: Vec<((u32, u32), &'a Track, &'a Album)> = library
            .into_iter()
            .filter(|(track, album, _)| {
                matches_compiled(
                    &compiled,
                    playlist.match_all,
                    track,
                    album,
                    &stats,
                    &liked,
                    now_ms,
                )
            })
            .map(|(t, a, i)| (i, t, a))
            .collect();

        match playlist.sort.as_str() {
            "added_desc" => hits.sort_by_key(|a| std::cmp::Reverse(a.2.added_at)),
            "plays_desc" => hits.sort_by_cached_key(|(_, t, _)| {
                let s = stats(&t.id);
                std::cmp::Reverse((s.map_or(0, |st| st.count), s.map_or(0, |st| st.last)))
            }),
            "played_desc" => hits.sort_by_cached_key(|(_, t, _)| {
                std::cmp::Reverse(stats(&t.id).map_or(0, |st| st.last))
            }),
            "title" => hits.sort_by_cached_key(|(_, t, _)| t.title.to_lowercase()),
            "random" => {
                let day = now_ms.div_euclid(86_400_000) as u64;
                hits.sort_by_cached_key(|(_, t, _)| {
                    daily_random_key(&t.id, playlist.id as u64, day)
                });
            }
            _ => {}
        }

        let iter = hits.into_iter().map(|(i, _, _)| i);
        if playlist.limit > 0 {
            iter.take(playlist.limit).collect()
        } else {
            iter.collect()
        }
    }
}

struct CompiledRule<'a> {
    field: &'a str,
    op: &'a str,
    lower_val: String,
    codec_val: String,
    num_val: Option<f64>,
}

fn compile_rules(rules: &[SmartRule]) -> Vec<CompiledRule<'_>> {
    rules
        .iter()
        .filter(|r| !SmartPlaylists::needs_value(&r.op) || !r.value.trim().is_empty())
        .map(|r| {
            let trimmed = r.value.trim();
            let lower_val = trimmed.to_lowercase();
            let codec_val = if r.field == "codec" {
                normalize_codec(trimmed, "")
            } else {
                String::new()
            };
            let num_val = trimmed
                .replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite());
            CompiledRule {
                field: &r.field,
                op: &r.op,
                lower_val,
                codec_val,
                num_val,
            }
        })
        .collect()
}

fn matches_compiled<'a, FStats, FLiked>(
    rules: &[CompiledRule<'_>],
    match_all: bool,
    t: &Track,
    a: &Album,
    stats: &FStats,
    liked: &FLiked,
    now_ms: i64,
) -> bool
where
    FStats: Fn(&str) -> Option<&'a PlayStat>,
    FLiked: Fn(&str) -> bool,
{
    if rules.is_empty() {
        return true;
    }
    if match_all {
        rules
            .iter()
            .all(|r| matches_rule(r, t, a, stats, liked, now_ms))
    } else {
        rules
            .iter()
            .any(|r| matches_rule(r, t, a, stats, liked, now_ms))
    }
}

fn daily_random_key(track_id: &str, playlist_id: u64, day: u64) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ playlist_id ^ day.rotate_left(17);
    for b in track_id.to_lowercase().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^ (h >> 31)
}

fn matches_rule<'a, FStats, FLiked>(
    r: &CompiledRule<'_>,
    t: &Track,
    a: &Album,
    stats: &FStats,
    liked: &FLiked,
    now_ms: i64,
) -> bool
where
    FStats: Fn(&str) -> Option<&'a PlayStat>,
    FLiked: Fn(&str) -> bool,
{
    match r.field {
        "title" => cmp_text(&t.title, r.op, &r.lower_val),
        "artist" => {
            if r.op == "not_contains" {
                cmp_text(&t.artist, r.op, &r.lower_val) && cmp_text(&a.artist, r.op, &r.lower_val)
            } else {
                cmp_text(&t.artist, r.op, &r.lower_val) || cmp_text(&a.artist, r.op, &r.lower_val)
            }
        }
        "album" => cmp_text(&a.name, r.op, &r.lower_val),
        "codec" => {
            let same = t.short_codec().eq_ignore_ascii_case(&r.codec_val);
            match r.op {
                "is" => same,
                "is_not" => !same,
                _ => false,
            }
        }
        "bits" => cmp_number(t.bits_per_sample as f64, r.op, r.num_val, 0.001),
        "rate" => cmp_number(t.sample_rate as f64 / 1000.0, r.op, r.num_val, 0.05),
        "year" => cmp_number(a.year as f64, r.op, r.num_val, 0.001),
        "duration" => cmp_number(t.duration / 60.0, r.op, r.num_val, 0.001),
        "plays" => cmp_number(
            stats(&t.id).map(|s| s.count).unwrap_or(0) as f64,
            r.op,
            r.num_val,
            0.001,
        ),
        "played" => {
            let last = stats(&t.id).map(|s| s.last).unwrap_or(0);
            if r.op == "never" {
                last == 0
            } else {
                within(last, now_ms, r.op, r.num_val)
            }
        }
        "added" => within(a.added_at, now_ms, r.op, r.num_val),
        "liked" => liked(&t.id) == (r.op == "yes"),
        _ => false,
    }
}

fn cmp_text(field: &str, op: &str, needle: &str) -> bool {
    let f = field.to_lowercase();
    match op {
        "contains" => f.contains(needle),
        "not_contains" => !f.contains(needle),
        "is" => f.trim() == needle,
        _ => false,
    }
}

fn cmp_number(field: f64, op: &str, val: Option<f64>, tolerance: f64) -> bool {
    let Some(n) = val else {
        return false;
    };
    match op {
        "gte" => field >= n - tolerance,
        "lte" => field <= n + tolerance,
        "eq" => (field - n).abs() <= tolerance,
        _ => false,
    }
}

fn within(when_ms: i64, now_ms: i64, op: &str, days: Option<f64>) -> bool {
    let Some(days) = days else {
        return false;
    };
    // Saturating: a corrupt stored timestamp must not overflow (Android 1.0.1 did the same).
    let inside = when_ms > 0 && (now_ms.saturating_sub(when_ms) as f64) <= days * 86_400_000.0;
    match op {
        "within" => inside,
        "not_within" => !inside,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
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
            play_uri: String::new(),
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
}
