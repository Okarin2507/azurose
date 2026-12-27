use super::*;
use crate::test_util::TempDir;

fn at(y: i32, m: u32, d: u32, h: u32) -> i64 {
    time::local_midnight_ms(y, m, d) + h as i64 * 3_600_000 + 1_800_000
}

fn l(ts: i64, title: &str, artist: &str, src: ListenSource) -> Listen {
    Listen {
        ts,
        title: title.into(),
        artist: artist.into(),
        src,
        ..Default::default()
    }
}

#[test]
fn merge_with_extreme_timestamps_does_not_overflow() {
    let mut st = ListenStore::new();
    st.merge(vec![l(i64::MAX, "S", "A", ListenSource::Local)]);
    st.merge(vec![l(i64::MIN, "S", "A", ListenSource::Local)]);
    let r = st.merge(vec![l(i64::MAX - 1, "S", "A", ListenSource::Spotify)]);
    assert_eq!(r.added + r.duplicates, 1);
}

#[test]
fn append_and_load_round_trip() {
    let dir = TempDir::new("listens-rt");
    let a = l(at(2024, 5, 1, 10), "Song", "Artist", ListenSource::Local);
    let b = l(at(2025, 1, 2, 10), "Other", "Artist", ListenSource::Local);
    ListenStore::append_to_disk(&dir, &b).unwrap();
    ListenStore::append_to_disk(&dir, &a).unwrap();
    let s = ListenStore::load_from(&dir);
    assert_eq!(s.len(), 2);
    assert_eq!(
        s.iter().cloned().collect::<Vec<_>>(),
        vec![a.clone(), b.clone()]
    );
    assert_eq!(s.first_ts(), Some(a.ts));
    assert_eq!(s.last_ts(), Some(b.ts));
}

#[test]
fn torn_last_line_is_skipped() {
    let dir = TempDir::new("listens-torn");
    let a = l(at(2024, 5, 1, 10), "Song", "Artist", ListenSource::Local);
    ListenStore::append_to_disk(&dir, &a).unwrap();
    let path = year_file(&dir, 2024);
    let mut f = fs::OpenOptions::new().append(true).open(&path).unwrap();
    f.write_all(b"\n{\"Ts\":123,\"Title\":\"Tor").unwrap();
    let s = ListenStore::load_from(&dir);
    assert_eq!(s.len(), 1);
}

#[test]
fn merge_is_idempotent_and_dedupes_in_batch() {
    let mut s = ListenStore::new();
    let batch = vec![
        l(at(2024, 5, 1, 10), "Song", "A", ListenSource::Spotify),
        l(at(2024, 5, 1, 11), "Song", "A", ListenSource::Spotify),
        l(at(2024, 5, 1, 11), "SONG", "a", ListenSource::Spotify),
    ];
    let r = s.merge(batch.clone());
    assert_eq!((r.added, r.duplicates), (2, 1));
    assert_eq!(r.years, vec![2024]);
    let r = s.merge(batch);
    assert_eq!((r.added, r.duplicates), (0, 3));
    assert!(r.years.is_empty());
    assert_eq!(s.len(), 2);
}

#[test]
fn cross_source_window_and_id_copy() {
    let mut s = ListenStore::new();
    let t = at(2024, 5, 1, 10);
    s.merge(vec![l(t, "Song", "A & B", ListenSource::LastFm)]);
    let mut sp = l(t + 120_000, "Song", "A", ListenSource::Spotify);
    sp.id = Some("/m/song.flac".into());
    let r = s.merge(vec![sp.clone()]);
    assert_eq!((r.added, r.duplicates), (0, 1));
    assert_eq!(r.years, vec![2024]);
    assert_eq!(s.iter().next().unwrap().id.as_deref(), Some("/m/song.flac"));
    // Outside the window it is a new listen.
    sp.ts = t + 400_000;
    assert_eq!(s.merge(vec![sp]).added, 1);
    // Different song never matches.
    let r = s.merge(vec![l(t, "Else", "A", ListenSource::Spotify)]);
    assert_eq!(r.added, 1);
}

#[test]
fn save_years_removes_empty_year_and_remove_source() {
    let dir = TempDir::new("listens-save");
    let mut s = ListenStore::new();
    s.merge(vec![
        l(at(2023, 5, 1, 10), "S", "A", ListenSource::Spotify),
        l(at(2024, 5, 1, 10), "S", "A", ListenSource::Local),
    ]);
    s.save_years(&dir, &[2023, 2024]).unwrap();
    assert!(year_file(&dir, 2023).exists());
    let touched = s.remove_source(ListenSource::Spotify);
    assert_eq!(touched, vec![2023]);
    s.save_years(&dir, &touched).unwrap();
    assert!(!year_file(&dir, 2023).exists());
    assert!(year_file(&dir, 2024).exists());
    assert_eq!(ListenStore::load_from(&dir).len(), 1);
    ListenStore::clear(&dir).unwrap();
    assert!(!year_file(&dir, 2024).exists());
}

#[test]
fn range_bounds_and_push_local() {
    let mut s = ListenStore::new();
    let ts: Vec<i64> = vec![at(2023, 12, 31, 23), at(2024, 1, 1, 1), at(2024, 6, 1, 1)];
    for (i, &t) in ts.iter().enumerate().rev() {
        s.push_local(l(t, &format!("t{i}"), "A", ListenSource::Local));
    }
    assert_eq!(s.iter().map(|x| x.ts).collect::<Vec<_>>(), ts);
    let r: Vec<i64> = s.range(ts[1], ts[2]).map(|x| x.ts).collect();
    assert_eq!(r, vec![ts[1]]);
    assert_eq!(s.range(i64::MIN, i64::MAX).count(), 3);
    assert_eq!(s.range(ts[2], ts[0]).count(), 0);
    assert!(s.version() >= 3);
}

fn utc(y: i32, m: u32, d: u32, h: i64) -> i64 {
    time::days_from_civil(y, m, d) * 86_400_000 + h * 3_600_000
}

#[test]
fn append_after_torn_tail_keeps_new_listen() {
    let dir = TempDir::new("listens-torn-append");
    let a = l(utc(2024, 5, 1, 10), "Song", "Artist", ListenSource::Local);
    let path = year_file(&dir, 2024);
    fs::write(&path, b"{\"Ts\":123,\"Title\":\"Tor").unwrap();
    ListenStore::append_to_disk(&dir, &a).unwrap();
    let s = ListenStore::load_from(&dir);
    assert_eq!(s.iter().cloned().collect::<Vec<_>>(), vec![a]);
}

#[test]
fn year_files_use_utc_year_and_range_crosses_buckets() {
    let dir = TempDir::new("listens-utc");
    let late = l(utc(2023, 12, 31, 23), "A", "X", ListenSource::Local);
    let early = l(utc(2024, 1, 1, 0), "B", "X", ListenSource::Local);
    ListenStore::append_to_disk(&dir, &late).unwrap();
    ListenStore::append_to_disk(&dir, &early).unwrap();
    assert!(year_file(&dir, 2023).exists());
    assert!(year_file(&dir, 2024).exists());
    let s = ListenStore::load_from(&dir);
    // A range spanning the UTC year boundary (any local offset) sees both buckets.
    let r: Vec<i64> = s
        .range(utc(2023, 12, 31, 12), utc(2024, 1, 1, 12))
        .map(|x| x.ts)
        .collect();
    assert_eq!(r, vec![late.ts, early.ts]);
}

#[test]
fn unparsed_lines_survive_rewrite_and_backup_is_kept() {
    let dir = TempDir::new("listens-raw");
    let a = l(utc(2024, 5, 1, 10), "Song", "Artist", ListenSource::Local);
    let future = "{\"Ts\":1714557600000,\"Title\":\"New\",\"Src\":\"tidal\"}";
    let mut text = serde_json::to_string(&a).unwrap();
    text.push('\n');
    text.push_str(future);
    text.push('\n');
    text.push_str("{\"Ts\":5,\"Title\":\"Torn");
    fs::write(year_file(&dir, 2024), &text).unwrap();
    let mut s = ListenStore::load_from(&dir);
    assert_eq!(s.len(), 1);
    let b = l(
        utc(2024, 6, 1, 10),
        "Other",
        "Artist",
        ListenSource::Spotify,
    );
    s.merge(vec![b]);
    s.save_years(&dir, &[2024]).unwrap();
    let out = fs::read_to_string(year_file(&dir, 2024)).unwrap();
    assert!(out.contains(future));
    assert!(!out.contains("Torn"));
    assert!(year_backup(&dir, 2024).exists());
    assert_eq!(ListenStore::load_from(&dir).len(), 2);
    // `.bak` is not loaded as a year file and is removed by clear.
    ListenStore::clear(&dir).unwrap();
    assert!(!year_backup(&dir, 2024).exists());
}

#[test]
fn unreadable_year_is_never_rewritten() {
    let dir = TempDir::new("listens-poison");
    // A directory named like a year file makes `fs::read` fail with a non-NotFound error.
    fs::create_dir_all(year_file(&dir, 2022)).unwrap();
    let mut s = ListenStore::load_from(&dir);
    s.merge(vec![l(utc(2022, 3, 1, 1), "S", "A", ListenSource::Local)]);
    assert!(s.save_years(&dir, &[2022]).is_err());
    assert!(year_file(&dir, 2022).is_dir());
}

#[test]
fn cross_source_match_is_one_to_one() {
    let mut s = ListenStore::new();
    let t = utc(2024, 5, 1, 10);
    s.merge(vec![l(t, "Song", "A", ListenSource::LastFm)]);
    let r = s.merge(vec![
        l(t + 1_000, "Song", "A", ListenSource::Spotify),
        l(t + 60_000, "Song", "A", ListenSource::Spotify),
        l(t + 120_000, "Song", "A", ListenSource::Spotify),
    ]);
    assert_eq!((r.added, r.duplicates), (2, 1));
    // The nearest one was absorbed.
    assert!(s.iter().all(|x| x.ts != t + 1_000));
    // Re-importing the same Spotify file adds nothing.
    let r = s.merge(vec![
        l(t + 1_000, "Song", "A", ListenSource::Spotify),
        l(t + 60_000, "Song", "A", ListenSource::Spotify),
        l(t + 120_000, "Song", "A", ListenSource::Spotify),
    ]);
    assert_eq!(r.added, 0);
    assert_eq!(s.len(), 3);
}

#[test]
fn cross_source_in_batch_absorbs_once() {
    let mut s = ListenStore::new();
    let t = utc(2024, 5, 1, 10);
    let r = s.merge(vec![
        l(t, "Song", "A", ListenSource::Spotify),
        l(t + 30_000, "Song", "A", ListenSource::LastFm),
        l(t + 60_000, "Song", "A", ListenSource::LastFm),
    ]);
    assert_eq!((r.added, r.duplicates), (2, 1));
}

#[test]
fn live_ytm_listen_uses_local_source_dedupes_takeout_and_survives_clear() {
    let dir = TempDir::new("listens-ytm-live");
    let t = utc(2026, 3, 1, 14);
    let mut live = l(t, "Usseewa", "Ado", ListenSource::Local);
    live.vid = Some("Qp3b-RXtz4w".into());
    live.ms = 180_000;

    let json = serde_json::to_string(&live).unwrap();
    assert!(json.contains(r#""Vid":"Qp3b-RXtz4w""#));
    let plain = l(t, "Plain", "Ado", ListenSource::Local);
    assert!(!serde_json::to_string(&plain).unwrap().contains("\"Vid\""));

    let mut s = ListenStore::new();
    s.push_local(live.clone());

    // Google Takeout import of the same listen within 5 min dedupes cleanly across sources.
    let takeout = l(t + 90_000, "Usseewa", "Ado", ListenSource::YouTubeMusic);
    let r = s.merge(vec![takeout]);
    assert_eq!((r.added, r.duplicates), (0, 1));

    // Another separate Takeout entry outside 5 min is removed by clear imported: YouTube Music,
    // while the live YTM listen (`src: Local`) survives.
    let old_takeout = l(t - 600_000, "Odo", "Ado", ListenSource::YouTubeMusic);
    assert_eq!(s.merge(vec![old_takeout]).added, 1);
    assert_eq!(s.len(), 2);

    let touched = s.remove_source(ListenSource::YouTubeMusic);
    assert_eq!(touched, vec![2026]);
    assert_eq!(s.len(), 1);
    let remaining = s.iter().next().unwrap();
    assert_eq!(remaining.src, ListenSource::Local);
    assert_eq!(remaining.vid.as_deref(), Some("Qp3b-RXtz4w"));

    s.save_years(&dir, &[2026]).unwrap();
    let reloaded = ListenStore::load_from(&dir);
    assert_eq!(reloaded.len(), 1);
    assert_eq!(
        reloaded.iter().next().unwrap().vid.as_deref(),
        Some("Qp3b-RXtz4w")
    );
}

#[test]
fn parse_year_lines_keeps_valid_json_non_listens_and_drops_garbage() {
    let a = l(utc(2024, 5, 1, 10), "Song", "Artist", ListenSource::Local);
    let b = l(utc(2025, 6, 2, 11), "Other", "Artist", ListenSource::Spotify);
    // Valid JSON from a newer build (unknown source), not a listen this build can model.
    let future = "{\"Ts\":1714557600000,\"Title\":\"New\",\"Src\":\"tidal\"}";
    let text = format!(
        "{}\n\n{}\n{future}\n\n{{not json\n",
        serde_json::to_string(&a).unwrap(),
        serde_json::to_string(&b).unwrap()
    );
    let (listens, raw, dropped) = parse_year_lines(&text);
    assert_eq!(listens, vec![a, b]);
    assert_eq!(raw, vec![future.to_string()]);
    assert_eq!(dropped, 1);
}

#[test]
fn year_files_match_saved_files_and_skip_poisoned_years() {
    let dir = TempDir::new("listens-year-files");
    // A directory named like a year file makes `fs::read` fail, poisoning 2022.
    fs::create_dir_all(year_file(&dir, 2022)).unwrap();
    let mut s = ListenStore::load_from(&dir);
    let a = l(utc(2023, 5, 1, 10), "A", "X", ListenSource::Local);
    let b = l(utc(2024, 6, 1, 10), "B", "X", ListenSource::Spotify);
    let old = l(utc(2022, 3, 1, 1), "Old", "X", ListenSource::Local);
    s.merge(vec![a, b, old]);
    assert!(s.save_years(&dir, &[2022]).is_err());

    s.save_years(&dir, &[2023, 2024]).unwrap();
    let files = s.year_files().unwrap();
    assert_eq!(
        files.iter().map(|(y, _)| *y).collect::<Vec<_>>(),
        vec![2023, 2024]
    );
    for (year, bytes) in &files {
        assert_eq!(bytes, &fs::read(year_file(&dir, *year)).unwrap());
    }
}
