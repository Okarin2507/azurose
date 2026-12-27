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
    if track_id.is_ascii() {
        for b in track_id.bytes() {
            h ^= b.to_ascii_lowercase() as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    } else if !track_id.contains('Σ') {
        for c in track_id.chars() {
            for lc in c.to_lowercase() {
                let mut buf = [0u8; 4];
                for &b in lc.encode_utf8(&mut buf).as_bytes() {
                    h ^= b as u64;
                    h = h.wrapping_mul(0x0100_0000_01b3);
                }
            }
        }
    } else {
        // Fall back to `str::to_lowercase` for Greek context-sensitive Final_Sigma ('Σ' -> 'ς').
        for b in track_id.to_lowercase().bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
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
#[path = "smart_tests.rs"]
mod tests;
