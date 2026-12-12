use super::*;

#[test]
fn export_bundle_captures_json_and_local_playlist_covers() {
    let env = TestEnv::new("backup-export");
    let img = env.root.join("pl.png");
    write_png(&img, [255, 100, 10]);
    let cover_url = PlaylistCovers::save(&img).unwrap();
    let cover_path = local_cover_path(&cover_url);
    let cover_name = cover_path.file_name().unwrap().to_str().unwrap().to_owned();
    let collections = CollectionsData {
        liked: vec!["/m/01.flac".to_owned()],
        playlists: vec![PlaylistData {
            id: 1,
            name: "Test".to_owned(),
            cover_art: Some(cover_url),
            track_ids: vec!["/m/01.flac".to_owned()],
            ..Default::default()
        }],
        smart: Some(SmartPlaylists::examples()),
        ..Default::default()
    };
    let mut stats = PlayStats::default();
    stats.record_at("/m/01.flac", 12345);
    let settings = AppSettings::default();
    let bundle =
        export_backup_bundle(&collections, &stats, &settings, &ListenStore::new()).unwrap();
    assert!(bundle.collections_json.is_some());
    assert!(bundle.stats_json.is_some());
    assert!(bundle.settings_json.is_some());
    assert_eq!(
        bundle.playlist_covers.len(),
        1,
        "single content-addressed cover exported"
    );
    assert_eq!(bundle.playlist_covers[0].name, cover_name);
    let parsed: CollectionsData =
        serde_json::from_str(bundle.collections_json.as_deref().unwrap()).unwrap();
    assert_eq!(
        parsed.playlists[0].cover_art.as_deref(),
        Some(format!("covers/{cover_name}").as_str())
    );
}

#[test]
fn export_playlist_backup_bundle_exports_only_that_playlist_and_its_cover() {
    let _env = TestEnv::new("backup-single-pl-export");
    fs::create_dir_all(CoverPaths::cover_dir()).unwrap();
    let cover_name = "c_0123456789abcdef01234567.png";
    let cover_path = CoverPaths::cover_dir().join(cover_name);
    write_png(&cover_path, [90, 200, 110]);
    let playlist = PlaylistData {
        id: 55,
        name: "Single Export".to_owned(),
        cover_art: Some(CoverPaths::to_file_url(&cover_path)),
        track_ids: vec!["/m/01.flac".to_owned(), "/m/02.flac".to_owned()],
        ..Default::default()
    };
    let bundle = export_playlist_backup_bundle(&playlist).unwrap();
    assert!(bundle.stats_json.is_none());
    assert!(bundle.settings_json.is_none());
    assert!(bundle.listen_files.is_empty());
    assert_eq!(bundle.playlist_covers.len(), 1);
    assert_eq!(bundle.playlist_covers[0].name, cover_name);
    let parsed: CollectionsData =
        serde_json::from_str(bundle.collections_json.as_deref().unwrap()).unwrap();
    assert!(parsed.liked.is_empty());
    assert!(parsed.smart.is_none());
    assert_eq!(parsed.playlists.len(), 1);
    assert_eq!(parsed.playlists[0].id, 55);
    assert_eq!(parsed.playlists[0].name, "Single Export");
    assert_eq!(
        parsed.playlists[0].track_ids,
        vec!["/m/01.flac", "/m/02.flac"]
    );
    assert_eq!(
        parsed.playlists[0].cover_art.as_deref(),
        Some(format!("covers/{cover_name}").as_str())
    );
}

#[test]
fn full_export_writes_all_four_parts() {
    let _env = TestEnv::new("backup-full-export");
    let mut store = ListenStore::new();
    let report = store.merge(vec![listen(1_770_000_000_000, "History")]);
    store
        .save_years(&ListenStore::dir(), &report.years)
        .unwrap();
    let bundle = export_backup_bundle(
        &CollectionsData::default(),
        &PlayStats::default(),
        &AppSettings::default(),
        &store,
    )
    .unwrap();
    assert!(bundle.collections_json.is_some());
    assert!(bundle.stats_json.is_some());
    assert!(bundle.settings_json.is_some());
    assert_eq!(bundle.listen_files.len(), 1);
    let zip = zip_of(&bundle);
    let summary = crate::playlist_io::inspect_backup_zip(Cursor::new(zip)).unwrap();
    assert!(summary.has_collections && summary.has_stats && summary.has_settings);
    assert_eq!(summary.listen_files, 1);
}

/// `native_pl_*` covers are valid backup names and stay untouched by the export renamer.
#[test]
fn cover_cap_round_trips_at_the_limit_and_fails_above_it() {
    let _env = TestEnv::new("backup-cover-cap");
    fs::create_dir_all(CoverPaths::cover_dir()).unwrap();
    let png = crate::test_util::solid_png(2, 2, [1, 2, 3]);
    let mut playlists = Vec::new();
    for i in 0..crate::playlist_io::MAX_BACKUP_COVER_COUNT {
        let name = format!("c_{i:024x}.png");
        let path = CoverPaths::cover_dir().join(&name);
        fs::write(&path, &png).unwrap();
        playlists.push(PlaylistData {
            id: (i + 1) as i64,
            name: format!("P{i}"),
            cover_art: Some(CoverPaths::to_file_url(&path)),
            ..Default::default()
        });
    }
    let collections = CollectionsData {
        playlists,
        ..Default::default()
    };
    let bundle = export_backup_bundle(
        &collections,
        &PlayStats::default(),
        &AppSettings::default(),
        &ListenStore::new(),
    )
    .expect("export at the cover cap");
    assert_eq!(
        bundle.playlist_covers.len(),
        crate::playlist_io::MAX_BACKUP_COVER_COUNT
    );
    let read = read_zip(zip_of(&bundle));
    assert_eq!(
        read.playlist_covers.len(),
        crate::playlist_io::MAX_BACKUP_COVER_COUNT
    );
    // The source files already exist; remove them so the import must write all covers again.
    for cover in &read.playlist_covers {
        fs::remove_file(CoverPaths::cover_dir().join(&cover.name)).unwrap();
    }
    let report = import_bundle(read, &[], &opts());
    assert_eq!(
        report.covers_restored,
        crate::playlist_io::MAX_BACKUP_COVER_COUNT
    );
    assert_eq!(report.covers_reused, 0);

    // One more cover must fail the export instead of producing an unrestorable ZIP.
    let extra_name = format!("c_{:024x}.png", crate::playlist_io::MAX_BACKUP_COVER_COUNT);
    let extra_path = CoverPaths::cover_dir().join(&extra_name);
    fs::write(&extra_path, &png).unwrap();
    let mut too_many = collections;
    too_many.playlists.push(PlaylistData {
        id: 9999,
        name: "Extra".to_owned(),
        cover_art: Some(CoverPaths::to_file_url(&extra_path)),
        ..Default::default()
    });
    let err = export_backup_bundle(
        &too_many,
        &PlayStats::default(),
        &AppSettings::default(),
        &ListenStore::new(),
    )
    .unwrap_err();
    match err {
        BackupError::TooLarge { what, limit } => {
            assert_eq!(what, "The playlist cover set");
            assert_eq!(limit, "500 files");
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn export_keeps_legacy_android_cover_names() {
    let _env = TestEnv::new("backup-legacy-export-name");
    fs::create_dir_all(CoverPaths::cover_dir()).unwrap();
    let name = "native_pl_mix.png".to_owned();
    let path = CoverPaths::cover_dir().join(&name);
    write_png(&path, [1, 2, 3]);
    let playlist = PlaylistData {
        id: 1,
        name: "Legacy".to_owned(),
        cover_art: Some(CoverPaths::to_file_url(&path)),
        ..Default::default()
    };
    let bundle = export_playlist_backup_bundle(&playlist).unwrap();
    assert_eq!(bundle.playlist_covers[0].name, name);
}

#[test]
fn export_enforces_the_json_size_limits() {
    let big = "x".repeat(crate::playlist_io::MAX_BACKUP_JSON_BYTES);
    let collections = CollectionsData {
        liked: vec![big.clone()],
        ..Default::default()
    };
    assert!(matches!(
        export_backup_bundle(
            &collections,
            &PlayStats::default(),
            &AppSettings::default(),
            &ListenStore::new(),
        ),
        Err(BackupError::TooLarge {
            what: "native-collections.json",
            ..
        })
    ));
    let mut stats = PlayStats::default();
    stats
        .extra
        .insert("Future".to_owned(), Value::String(big.clone()));
    assert!(matches!(
        export_backup_bundle(
            &CollectionsData::default(),
            &stats,
            &AppSettings::default(),
            &ListenStore::new(),
        ),
        Err(BackupError::TooLarge {
            what: "native-stats.json",
            ..
        })
    ));
    let mut settings = AppSettings::default();
    settings
        .extra
        .insert("Future".to_owned(), Value::String(big));
    assert!(matches!(
        export_backup_bundle(
            &CollectionsData::default(),
            &PlayStats::default(),
            &settings,
            &ListenStore::new(),
        ),
        Err(BackupError::TooLarge {
            what: "native-settings.json",
            ..
        })
    ));
}

#[test]
fn export_zip_file_helpers_write_readable_archives() {
    let env = TestEnv::new("backup-file-helpers");
    let dest = env.root.join("backup.zip");
    let collections = CollectionsData {
        liked: vec!["/m/01.flac".to_owned()],
        ..Default::default()
    };
    let covers = export_backup_zip_file(
        &dest,
        &collections,
        &PlayStats::default(),
        &AppSettings::default(),
        &ListenStore::new(),
    )
    .unwrap();
    assert_eq!(covers, 0);
    let bundle = read_backup_zip(std::fs::File::open(&dest).unwrap()).unwrap();
    assert!(bundle.collections_json.is_some());

    let single_dest = env.root.join("single.zip");
    let playlist = PlaylistData {
        id: 7,
        name: "One".to_owned(),
        ..Default::default()
    };
    export_playlist_zip_file(&single_dest, &playlist).unwrap();
    let single = read_backup_zip(std::fs::File::open(&single_dest).unwrap()).unwrap();
    let parsed: CollectionsData =
        serde_json::from_str(single.collections_json.as_deref().unwrap()).unwrap();
    assert_eq!(parsed.playlists[0].id, 7);
    assert!(single.stats_json.is_none() && single.settings_json.is_none());
}

#[test]
fn export_fails_when_a_listen_year_cannot_be_read() {
    let _env = TestEnv::new("backup-listen-poisoned");
    let dir = ListenStore::dir();
    fs::create_dir_all(&dir).unwrap();
    // A directory named like a year file makes the read fail, poisoning that year.
    fs::create_dir_all(dir.join("2025.jsonl")).unwrap();
    let store = ListenStore::load_from(&dir);
    let err = listen_files_for_backup(&store).unwrap_err();
    assert!(
        matches!(err, BackupError::ListenYearUnreadable(2025)),
        "{err:?}"
    );
    assert!(err.to_string().contains("listens/2025.jsonl"), "{err}");
    let err = export_backup_bundle(
        &CollectionsData::default(),
        &PlayStats::default(),
        &AppSettings::default(),
        &store,
    )
    .unwrap_err();
    assert!(
        matches!(err, BackupError::ListenYearUnreadable(2025)),
        "{err:?}"
    );
}

#[test]
fn export_drops_a_corrupt_playlist_cover() {
    let _env = TestEnv::new("backup-export-bad-cover");
    fs::create_dir_all(CoverPaths::cover_dir()).unwrap();
    let name = "c_0123456789abcdef01234567.png";
    let path = CoverPaths::cover_dir().join(name);
    fs::write(&path, b"not an image").unwrap();
    let collections = CollectionsData {
        playlists: vec![PlaylistData {
            id: 1,
            name: "Bad".to_owned(),
            cover_art: Some(CoverPaths::to_file_url(&path)),
            ..Default::default()
        }],
        ..Default::default()
    };
    let bundle = export_backup_bundle(
        &collections,
        &PlayStats::default(),
        &AppSettings::default(),
        &ListenStore::new(),
    )
    .unwrap();
    assert!(bundle.playlist_covers.is_empty());
    let parsed: CollectionsData =
        serde_json::from_str(bundle.collections_json.as_deref().unwrap()).unwrap();
    assert!(parsed.playlists[0].cover_art.is_none());
}
