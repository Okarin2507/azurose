use super::*;

// ---------------------------------------------------------------------------------------------
// Android 1.0.1 fixtures
// ---------------------------------------------------------------------------------------------

/// The PEQ keys only Android 1.0.1 writes; dropped on load per ADR 0001 C1.
const ANDROID_PEQ_KEYS: [&str; 5] = [
    "PeqEnabled",
    "PeqPreampDb",
    "PeqAutoPreamp",
    "PeqActiveProfile",
    "PeqBands",
];

fn without_peq(v: &Value) -> Value {
    let mut m: Map<String, Value> = v.as_object().unwrap().clone();
    for k in ANDROID_PEQ_KEYS {
        m.remove(k);
    }
    m.remove("PeqProfiles");
    Value::Object(m)
}

#[test]
fn android_settings_non_peq_keys_round_trip() {
    let orig = read_json(ANDROID, "app/native-settings.json");
    let out = settings_round_trip(&orig);
    assert_round_trip(
        "android settings (non-PEQ)",
        &without_peq(&orig),
        &without_peq(&out),
    );
}

#[test]
fn android_settings_peq_comes_back_as_default() {
    // ADR 0001 C1: Android-shaped PeqProfiles are discarded, the load does not fail.
    let orig = read_json(ANDROID, "app/native-settings.json");
    assert!(
        orig["PeqProfiles"]
            .as_array()
            .is_some_and(|p| !p.is_empty()),
        "fixture must contain Android PEQ profiles"
    );
    let parsed = AppSettings::parse_lenient(&orig.to_string()).expect("settings load");
    let default = AppSettings::default();
    assert_eq!(
        serde_json::to_value(&parsed.peq_profiles).unwrap(),
        serde_json::to_value(&default.peq_profiles).unwrap()
    );
    assert_eq!(
        serde_json::to_value(&parsed.peq_profile).unwrap(),
        serde_json::to_value(&default.peq_profile).unwrap()
    );
}

#[test]
fn android_settings_peq_keys_not_written_back() {
    let orig = read_json(ANDROID, "app/native-settings.json");
    let out = settings_round_trip(&orig);
    let kept: Vec<_> = ANDROID_PEQ_KEYS
        .iter()
        .filter(|k| out.get(**k).is_some())
        .collect();
    assert!(kept.is_empty(), "Android PEQ keys written back: {kept:?}");
}

#[test]
fn android_collections_round_trip() {
    let orig = read_json(ANDROID, "app/native-collections.json");
    assert_round_trip("android collections", &orig, &collections_round_trip(&orig));
}

#[test]
fn android_stats_round_trip() {
    let orig = read_json(ANDROID, "app/native-stats.json");
    assert_round_trip("android stats", &orig, &stats_round_trip(&orig));
}

#[test]
fn android_session_round_trip() {
    let orig = read_json(ANDROID, "app/native-session.json");
    assert_round_trip("android session", &orig, &session_round_trip(&orig));
    for q in ["app/native-queue.json", "app/native-queue-original.json"] {
        let orig = read_json(ANDROID, q);
        let ids: Vec<String> = serde_json::from_value(orig.clone()).expect("queue parse");
        assert_round_trip(q, &orig, &serde_json::to_value(ids).unwrap());
    }
}

#[test]
fn android_library_round_trip() {
    let orig = read_json(ANDROID, "app/library.json");
    assert_round_trip("android library", &orig, &library_round_trip(&orig));
}

#[test]
fn android_library_keeps_saf_ids() {
    let ids: Vec<String> = albums(ANDROID)
        .iter()
        .flat_map(|a| a.tracks.iter().map(|t| t.id.clone()))
        .collect();
    assert!(
        ids.iter().any(|id| id.starts_with("/saf/primary:")),
        "{ids:?}"
    );
    assert!(
        ids.iter().any(|id| id.starts_with(ANDROID_MUSIC)),
        "{ids:?}"
    );
}

#[test]
fn android_listens_round_trip() {
    check_listens(ANDROID);
}

#[test]
fn android_backup_zip_round_trip() {
    check_backup_zip_round_trip(ANDROID, "exports/backup.zip");
}

#[test]
fn android_backup_zip_entries_read() {
    check_backup_zip_entries_read(ANDROID, "exports/backup.zip");
}

#[test]
fn android_playlist_zip_reads() {
    check_backup_zip_entries_read(ANDROID, "exports/playlist-fixture-mix.zip");
}

#[test]
fn android_playlist_zip_round_trip() {
    check_backup_zip_round_trip(ANDROID, "exports/playlist-fixture-mix.zip");
}

#[test]
fn android_m3u8_parses_every_entry() {
    let text = read_text(ANDROID, "exports/playlist-fixture-mix.m3u8");
    let parsed = parse_m3u(&text);
    let paths = text.lines().filter(|l| l.starts_with('/')).count();
    assert!(paths > 0);
    assert_eq!(parsed.entries.len(), paths);
}

#[test]
fn android_unknown_keys_survive() {
    let mut orig = read_json(ANDROID, "app/native-collections.json");
    inject_unknown(&mut orig, 0);
    assert_round_trip(
        "android collections + unknown keys",
        &orig,
        &collections_round_trip(&orig),
    );
    let mut orig = read_json(ANDROID, "app/library.json");
    inject_unknown_library(&mut orig);
    assert_round_trip(
        "android library + unknown keys",
        &orig,
        &library_round_trip(&orig),
    );
    let mut orig = without_peq(&read_json(ANDROID, "app/native-settings.json"));
    inject_unknown(&mut orig, 0);
    let out = settings_round_trip(&orig);
    assert_round_trip("android settings + unknown keys", &orig, &without_peq(&out));
}

// ---------------------------------------------------------------------------------------------
// Cross-import (path_mapper): desktop backup -> Android library, and back
// ---------------------------------------------------------------------------------------------

#[test]
fn cross_import_desktop_backup_into_android_library() {
    let android = albums(ANDROID);
    let bundle = read_zip(DESKTOP, "exports/backup.zip");
    let src: CollectionsData =
        serde_json::from_str(bundle.collections_json.as_deref().unwrap()).unwrap();
    let (col, _, report) = import_into(bundle, &android);
    assert_eq!(report.tracks_unmatched, 0, "{report:?}");
    // Every desktop ID maps to the Android file with the same path below the music root.
    let src_ids = all_track_ids(&src);
    let dst_ids = all_track_ids(&col);
    assert!(!src_ids.is_empty());
    assert_eq!(src_ids.len(), dst_ids.len());
    for (s, d) in src_ids.iter().zip(&dst_ids) {
        let rel = rel_under(s, DESKTOP_MUSIC).unwrap_or_else(|| panic!("desktop id {s}"));
        assert_eq!(d, &format!("{ANDROID_MUSIC}/{rel}"), "{s}");
    }
    assert_eq!(col.playlists.len(), src.playlists.len());
    for p in &col.playlists {
        if src
            .playlists
            .iter()
            .any(|q| q.name == p.name && q.cover_art.is_some())
        {
            assert!(p.cover_art.is_some(), "playlist {} lost its cover", p.name);
        }
    }
    // Smart playlists hold rules, not track IDs: they must arrive unchanged.
    assert!(src.smart.as_ref().is_some_and(|s| !s.is_empty()));
    assert_eq!(
        serde_json::to_value(&col.smart).unwrap(),
        serde_json::to_value(&src.smart).unwrap()
    );
}

#[test]
fn cross_import_android_backup_into_desktop_library() {
    let desktop = albums(DESKTOP);
    let bundle = read_zip(ANDROID, "exports/backup.zip");
    let src: CollectionsData =
        serde_json::from_str(bundle.collections_json.as_deref().unwrap()).unwrap();
    let src_stats: PlayStats = serde_json::from_str(
        bundle
            .stats_json
            .as_deref()
            .expect("Android backup has stats"),
    )
    .unwrap();
    let (col, stats, _) = import_into(bundle, &desktop);
    let mapper = TrackPathMapper::from_albums(&desktop, &[]);
    let src_ids = all_track_ids(&src);
    let dst_ids = all_track_ids(&col);
    assert!(!src_ids.is_empty());
    assert_eq!(src_ids.len(), dst_ids.len());
    for (s, d) in src_ids.iter().zip(&dst_ids) {
        match rel_under(s, ANDROID_MUSIC) {
            // MediaStore files exist on the desktop under the same relative path.
            Some(rel) => assert_eq!(d, &format!("{DESKTOP_MUSIC}/{rel}"), "{s}"),
            // `/saf/` tracks (SAF Corner) exist only on the phone: they stay unmatched.
            None => {
                assert!(s.starts_with("/saf/"), "{s}");
                assert!(matches!(mapper.map_id(s), MapOutcome::Unmatched(_)), "{s}");
                assert_eq!(d, s);
            }
        }
    }
    for id in stats.tracks.keys() {
        assert!(
            id.starts_with(DESKTOP_MUSIC) || id.starts_with("/saf/"),
            "stats id not remapped: {id}"
        );
    }
    // Play counts and last-played times move with the ID; nothing is lost or merged.
    assert!(!src_stats.tracks.is_empty());
    assert_eq!(stats.tracks.len(), src_stats.tracks.len());
    for (id, stat) in &src_stats.tracks {
        let mapped = match rel_under(id, ANDROID_MUSIC) {
            Some(rel) => format!("{DESKTOP_MUSIC}/{rel}"),
            None => id.clone(),
        };
        let got = stats
            .tracks
            .get(&mapped)
            .unwrap_or_else(|| panic!("stats lost for {id}"));
        assert_eq!((got.count, got.last), (stat.count, stat.last), "{id}");
    }
}

#[test]
fn cross_import_desktop_to_android_and_back() {
    let android = albums(ANDROID);
    let desktop = albums(DESKTOP);
    let bundle = read_zip(DESKTOP, "exports/backup.zip");
    let src: CollectionsData =
        serde_json::from_str(bundle.collections_json.as_deref().unwrap()).unwrap();
    let (on_android, _, _) = import_into(bundle, &android);
    // Export again from the "Android" side and import on the desktop.
    let exported = export_backup_bundle(
        &on_android,
        &PlayStats::default(),
        &AppSettings::default(),
        &ListenStore::new(),
    )
    .expect("export bundle");
    let zip = write_backup_zip(Cursor::new(Vec::new()), &exported)
        .unwrap()
        .into_inner();
    let back_bundle = read_backup_zip(Cursor::new(zip)).unwrap();
    let (back, _, report) = import_into(back_bundle, &desktop);
    assert_eq!(report.tracks_unmatched, 0, "{report:?}");
    assert!(!all_track_ids(&src).is_empty());
    assert_eq!(all_track_ids(&back), all_track_ids(&src));
    assert_eq!(
        serde_json::to_value(&back.smart).unwrap(),
        serde_json::to_value(&src.smart).unwrap()
    );
    let names = |c: &CollectionsData| {
        c.playlists
            .iter()
            .map(|p| p.name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&back), names(&src));
}
