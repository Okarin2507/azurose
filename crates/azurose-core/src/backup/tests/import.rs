use super::*;

#[test]
fn import_rejects_bad_json_and_empty_but_drops_bad_covers() {
    let _env = TestEnv::new("backup-validation");
    assert!(matches!(
        prepare_backup_import(BackupBundle::default(), &[], &opts()),
        Err(BackupError::EmptyBackup)
    ));
    CollectionsStore::try_save(&CollectionsData {
        liked: vec!["keep-me".to_owned()],
        ..Default::default()
    })
    .unwrap();
    let corrupt = BackupBundle {
        collections_json: Some("{not valid json".to_owned()),
        stats_json: Some(r#"{"Tracks":{"x":{"Count":1,"Last":1}}}"#.to_owned()),
        ..Default::default()
    };
    assert!(matches!(
        import_backup_bundle(corrupt, &[], &opts()),
        Err(BackupError::InvalidJson {
            file: "native-collections.json",
            ..
        })
    ));
    assert_eq!(CollectionsStore::load().liked, vec!["keep-me".to_owned()]);
    assert!(PlayStats::load().tracks.is_empty());
    let corrupt_stats = BackupBundle {
        stats_json: Some("{not valid json".to_owned()),
        ..Default::default()
    };
    assert!(matches!(
        prepare_backup_import(corrupt_stats, &[], &opts()),
        Err(BackupError::InvalidJson {
            file: "native-stats.json",
            ..
        })
    ));
    let bad_listen_name = BackupBundle {
        listen_files: vec![BackupListenFile {
            name: "../2026.jsonl".to_owned(),
            bytes: Vec::new(),
        }],
        ..Default::default()
    };
    assert!(matches!(
        prepare_backup_import(bad_listen_name, &[], &opts()),
        Err(BackupError::InvalidJson {
            file: "listens/",
            ..
        })
    ));
    // A bad cover only drops that playlist's cover (owner decision 3); the data still imports.
    let traversal = BackupBundle {
        collections_json: Some(
            r#"{"liked":[],"playlists":[{"id":1,"name":"P","coverArt":"covers/../native_pl_1_1_full.jpg","trackIds":[]}]}"#
                .to_owned(),
        ),
        playlist_covers: vec![BackupCoverFile {
            name: "../native_pl_1_1_full.jpg".to_owned(),
            bytes: vec![1, 2, 3],
        }],
        ..Default::default()
    };
    let report = import_bundle(traversal, &[], &opts());
    assert_eq!(report.covers_rejected, 1);
    assert_eq!(report.covers_restored, 0);
    assert!(CollectionsStore::load().playlists[0].cover_art.is_none());
    let bad_img = BackupBundle {
        collections_json: Some(
            r#"{"liked":[],"playlists":[{"id":2,"name":"Q","coverArt":"covers/native_pl_2_2_full.jpg","trackIds":[]}]}"#
                .to_owned(),
        ),
        playlist_covers: vec![BackupCoverFile {
            name: "native_pl_2_2_full.jpg".to_owned(),
            bytes: b"not an image".to_vec(),
        }],
        ..Default::default()
    };
    let report = import_bundle(bad_img, &[], &opts());
    assert_eq!(report.covers_rejected, 1);
    assert_eq!(report.covers_restored, 0);
    assert!(
        !CoverPaths::cover_dir()
            .join("native_pl_2_2_full.jpg")
            .exists()
    );
}

#[test]
fn oversized_json_payloads_and_cover_counts_are_rejected_cleanly() {
    let big = format!(
        "{{\"liked\":[\"{}\"]}}",
        "a".repeat(crate::playlist_io::MAX_BACKUP_JSON_BYTES)
    );
    for bundle in [
        BackupBundle {
            collections_json: Some(big.clone()),
            ..Default::default()
        },
        BackupBundle {
            stats_json: Some(big.clone()),
            ..Default::default()
        },
    ] {
        let err = prepare_backup_import(bundle, &[], &opts())
            .err()
            .expect("too large");
        assert!(matches!(err, BackupError::TooLarge { .. }), "{err}");
        assert!(err.to_string().contains("too large"), "{err}");
    }
    // Oversized settings are skipped (and reported), never fatal.
    let prepared = prepare_backup_import(
        BackupBundle {
            settings_json: Some(big),
            ..Default::default()
        },
        &[],
        &opts(),
    )
    .expect("oversized settings skipped");
    assert!(
        prepared
            .report(&CollectionsData::default(), &PlayStats::default())
            .settings_skipped
    );
    let covers: Vec<BackupCoverFile> = (0..=crate::playlist_io::MAX_BACKUP_COVER_COUNT)
        .map(|i| BackupCoverFile {
            name: format!("native_pl_{i}_1_full.jpg"),
            bytes: vec![0],
        })
        .collect();
    let bundle = BackupBundle {
        collections_json: Some("{}".to_owned()),
        playlist_covers: covers,
        ..Default::default()
    };
    let err = prepare_backup_import(bundle, &[], &opts())
        .err()
        .expect("too many covers");
    assert!(matches!(err, BackupError::TooLarge { .. }), "{err}");
    let ok = BackupBundle {
        collections_json: Some("{}".to_owned()),
        ..Default::default()
    };
    assert!(prepare_backup_import(ok, &[], &opts()).is_ok());
}

#[test]
fn device_local_settings_are_not_exported_and_stay_local_on_import() {
    let _env = TestEnv::new("backup-device-local");
    let mut settings = AppSettings {
        audio_device: "hw:local".to_owned(),
        gpu_preference: GpuPreference::Dgpu,
        display_backend: DisplayBackend::X11,
        direct_volume_bridge: DirectVolumeBridge::HardwareOnly,
        mini_x: Some(11),
        mini_y: Some(12),
        minimize_to_tray: Some(true),
        enable_tray: false,
        show_titlebar: false,
        watch_folders: false,
        discogs_token: "secret-discogs".to_owned(),
        theaudiodb_key: "secret-tadb".to_owned(),
        fanart_key: "secret-fanart".to_owned(),
        library_folders: vec!["/home/user/Music".to_owned()],
        ..AppSettings::default()
    };
    settings.extra.insert(
        KEY_SAF_TREES.to_owned(),
        Value::Array(vec![Value::String("content://tree/local".to_owned())]),
    );
    settings
        .extra
        .insert("AndroidUsbDsdMode".to_owned(), Value::from("dop"));
    settings.extra.insert(
        "AndroidBackupSourceRoots".to_owned(),
        Value::from(vec!["/old"]),
    );
    // UI state (GAP-U1): `ui.` keys are device-local by prefix.
    settings.extra.insert("ui.locale".to_owned(), Value::from("en"));
    settings
        .extra
        .insert("ui.window.size".to_owned(), Value::from("800x600"));
    let bundle = export_backup_bundle(
        &CollectionsData::default(),
        &PlayStats::default(),
        &settings,
        &ListenStore::new(),
    )
    .unwrap();
    let exported: Value = serde_json::from_str(bundle.settings_json.as_deref().unwrap()).unwrap();
    let object = exported.as_object().unwrap();
    for key in DEVICE_LOCAL_SETTINGS_KEYS {
        assert!(
            !object.contains_key(key),
            "{key} must not be exported: {object:?}"
        );
    }
    assert!(
        !object.keys().any(|key| key.starts_with("ui.")),
        "ui.* must not be exported: {object:?}"
    );
    assert_eq!(
        object.get("LibraryFolders"),
        Some(&Value::Array(vec![Value::String(
            "/home/user/Music".to_owned()
        )])),
        "LibraryFolders travels as a path hint"
    );
    assert_eq!(object.get("Volume"), Some(&Value::from(0.5)));

    // Import a foreign backup that tries to set every device-local key: local values win.
    settings.try_save().unwrap();
    let foreign_settings = r#"{
        "Volume": 0.9,
        "AudioDevice": "evil",
        "GpuPreference": "igpu",
        "DisplayBackend": "wayland",
        "DirectVolumeBridge": "virtual-sink",
        "MiniX": 1, "MiniY": 2,
        "MinimizeToTray": false,
        "EnableTray": true,
        "ShowTitlebar": true,
        "WatchFolders": true,
        "DiscogsToken": "evil-discogs",
        "TheaudiodbKey": "evil-tadb",
        "FanartKey": "evil-fanart",
        "LibraryFolders": ["/foreign/Music"],
        "AndroidSafTrees": ["content://tree/evil"],
        "AndroidUseMediaStore": true,
        "AndroidUsbBitPerfect": true,
        "AndroidUsbDsdMode": "pcm",
        "AndroidUsbWarmupMs": 999,
        "AndroidUsbKeepAlive": true,
        "AndroidBackupSourceRoots": ["/foreign"],
        "ui.locale": "vi",
        "ui.recentSearches": ["foreign search"]
    }"#;
    let report = import_bundle(
        BackupBundle {
            settings_json: Some(foreign_settings.to_owned()),
            ..Default::default()
        },
        &[],
        &opts(),
    );
    assert!(report.settings_imported);
    let s = AppSettings::load();
    assert_eq!(s.volume, 0.9, "the portable value is imported");
    assert_eq!(s.audio_device, "hw:local");
    assert_eq!(s.gpu_preference, GpuPreference::Dgpu);
    assert_eq!(s.display_backend, DisplayBackend::X11);
    assert_eq!(s.direct_volume_bridge, DirectVolumeBridge::HardwareOnly);
    assert_eq!((s.mini_x, s.mini_y), (Some(11), Some(12)));
    assert_eq!(s.minimize_to_tray, Some(true));
    assert!(!s.enable_tray && !s.show_titlebar && !s.watch_folders);
    assert_eq!(s.discogs_token, "secret-discogs");
    assert_eq!(s.theaudiodb_key, "secret-tadb");
    assert_eq!(s.fanart_key, "secret-fanart");
    assert_eq!(s.library_folders, vec!["/home/user/Music".to_owned()]);
    assert_eq!(
        s.extra.get("AndroidSafTrees"),
        Some(&Value::Array(vec![Value::String(
            "content://tree/local".to_owned()
        )]))
    );
    assert_eq!(s.extra.get("AndroidUsbDsdMode"), Some(&Value::from("dop")));
    // Decision 5: the backup's source roots are appended to the local remap list (the one
    // device-local exception) while every other device-local value stays local.
    assert_eq!(
        s.extra.get("AndroidBackupSourceRoots"),
        Some(&Value::from(vec!["/old", "/foreign/Music", "/foreign"]))
    );
    // GAP-U1: the foreign backup's ui.* values never overwrote or entered the local ones.
    assert_eq!(s.extra.get("ui.locale"), Some(&Value::from("en")));
    assert_eq!(
        s.extra.get("ui.window.size"),
        Some(&Value::from("800x600"))
    );
    assert!(
        !s.extra.contains_key("ui.recentSearches"),
        "a foreign ui.* key must not arrive: {:?}",
        s.extra.keys().collect::<Vec<_>>()
    );
}

#[test]
fn report_separates_restored_and_reused_covers() {
    let _env = TestEnv::new("backup-cover-reuse");
    fs::create_dir_all(CoverPaths::cover_dir()).unwrap();
    let existing_name = "c_222222222222222222222222.png";
    let existing = CoverPaths::cover_dir().join(existing_name);
    write_png(&existing, [9, 9, 9]);
    let existing_bytes = fs::read(&existing).unwrap();
    let new_name = "c_111111111111111111111111.png";
    let bundle = BackupBundle {
        collections_json: Some(format!(
            r#"{{"playlists":[
                {{"id":1,"name":"Old","coverArt":"covers/{existing_name}","trackIds":[]}},
                {{"id":2,"name":"New","coverArt":"covers/{new_name}","trackIds":[]}}
            ]}}"#
        )),
        playlist_covers: vec![
            BackupCoverFile {
                name: existing_name.to_owned(),
                bytes: crate::test_util::solid_png(2, 2, [1, 1, 1]),
            },
            BackupCoverFile {
                name: new_name.to_owned(),
                bytes: crate::test_util::solid_png(2, 2, [2, 2, 2]),
            },
        ],
        ..Default::default()
    };
    let report = import_bundle(bundle, &[], &opts());
    assert_eq!(report.covers_restored, 1);
    assert_eq!(report.covers_reused, 1);
    assert_eq!(fs::read(&existing).unwrap(), existing_bytes);
}

#[test]
fn corrupt_cover_is_dropped_and_counted() {
    let _env = TestEnv::new("backup-corrupt-cover");
    let bundle = BackupBundle {
        collections_json: Some(
            r#"{"liked":[],"playlists":[{"id":1,"name":"P","coverArt":"covers/c_0123456789abcdef01234567.png","trackIds":[]}]}"#
                .to_owned(),
        ),
        playlist_covers: vec![BackupCoverFile {
            name: "c_0123456789abcdef01234567.png".to_owned(),
            bytes: b"not an image".to_vec(),
        }],
        ..Default::default()
    };
    let report = import_bundle(bundle, &[], &opts());
    assert_eq!(report.covers_rejected, 1);
    assert_eq!(report.covers_restored, 0);
    assert!(CollectionsStore::load().playlists[0].cover_art.is_none());
}

#[test]
fn settings_stats_and_listens_only_backups_import_and_inspect_agrees() {
    let _env = TestEnv::new("backup-partial");
    let cases = [
        (
            BackupBundle {
                settings_json: Some(r#"{"Volume":0.8}"#.to_owned()),
                ..Default::default()
            },
            true,
            false,
            0,
        ),
        (
            BackupBundle {
                stats_json: Some(r#"{"Tracks":{"/x.flac":{"Count":1,"Last":1}}}"#.to_owned()),
                ..Default::default()
            },
            false,
            true,
            0,
        ),
        (
            BackupBundle {
                listen_files: vec![BackupListenFile {
                    name: "2026.jsonl".to_owned(),
                    bytes: b"{\"Ts\":1780000000000,\"Title\":\"Only\",\"Artist\":\"A\"}\n".to_vec(),
                }],
                ..Default::default()
            },
            false,
            false,
            1,
        ),
    ];
    for (bundle, has_settings, has_stats, listens) in cases {
        let zip = zip_of(&bundle);
        let summary = crate::playlist_io::inspect_backup_zip(Cursor::new(zip.clone()))
            .expect("inspect partial archive");
        assert_eq!(summary.has_settings, has_settings);
        assert_eq!(summary.has_stats, has_stats);
        assert_eq!(summary.listen_files, listens);
        assert!(!summary.has_collections);
        let read = read_zip(zip);
        let report = import_bundle(read, &[], &opts());
        assert_eq!(report.settings_imported, has_settings);
        assert_eq!(report.stats_imported, has_stats);
        assert_eq!(report.listens_in_backup, listens);
        assert_eq!(report.listens_added, listens);
        assert!(!report.collections_imported);
    }
}

#[test]
fn corrupt_settings_are_skipped_and_reported() {
    let _env = TestEnv::new("backup-bad-settings");
    let bundle = BackupBundle {
        collections_json: Some(r#"{"liked":["keep"]}"#.to_owned()),
        settings_json: Some("{not json".to_owned()),
        ..Default::default()
    };
    let report = import_bundle(bundle, &[], &opts());
    assert!(report.collections_imported);
    assert!(!report.settings_imported);
    assert!(report.settings_skipped);
    assert_eq!(CollectionsStore::load().liked, vec!["keep".to_owned()]);
    assert_eq!(AppSettings::load().volume, 0.5);
}

#[test]
fn listens_round_trip_through_zip_and_import_in_replace_and_merge_mode() {
    let _env = TestEnv::new("backup-listens-round-trip");
    let mut store = ListenStore::new();
    let report = store.merge(vec![listen(1_780_000_000_000, "Song One")]);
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
    assert_eq!(bundle.listen_files.len(), 1);
    assert!(bundle.listen_files[0].name.ends_with(".jsonl"));
    let zip = zip_of(&bundle);
    let summary = crate::playlist_io::inspect_backup_zip(Cursor::new(zip.clone())).unwrap();
    assert_eq!(summary.listen_files, 1);
    let read = read_zip(zip);
    let replace = import_bundle(read, &[], &replace_opts());
    assert_eq!((replace.listens_in_backup, replace.listens_added), (1, 1));
    let loaded = ListenStore::load();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded.iter().next().unwrap().title, "Song One");
    // Merging the same backup again is idempotent.
    let read = read_zip(zip_of(&bundle));
    let merge = import_bundle(read, &[], &opts());
    assert_eq!((merge.listens_in_backup, merge.listens_added), (1, 0));
    assert_eq!(ListenStore::load().len(), 1);
}

#[test]
fn android_fixture_backup_imports() {
    let _env = TestEnv::new("backup-android-fixture");
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../contracts/fixtures/android-1.0.1/exports/backup.zip");
    let bundle = read_backup_zip(std::fs::File::open(path).unwrap()).unwrap();
    let report = import_bundle(bundle, &[], &replace_opts());
    assert!(report.collections_imported);
    assert!(report.stats_imported);
    assert!(report.settings_imported);
    assert!(!report.settings_skipped);
    assert_eq!(report.covers_restored, 2);
    assert_eq!(report.covers_rejected, 0);
    assert_eq!(report.listens_in_backup, 57);
    assert_eq!(report.listens_added, 57);
    let collections = CollectionsStore::load();
    assert_eq!(collections.liked.len(), 5);
    assert_eq!(collections.playlists.len(), 2);
    for playlist in &collections.playlists {
        let url = playlist.cover_art.as_deref().expect("cover restored");
        assert!(local_cover_path(url).is_file());
    }
    let settings = AppSettings::load();
    assert_eq!(settings.audio_device, AppSettings::default().audio_device);
    assert_eq!(
        settings.library_folders,
        AppSettings::default().library_folders
    );
    assert!(
        settings.extra.get(KEY_SAF_TREES).is_none(),
        "device-local Android keys are ignored on import"
    );
    assert!(
        settings.peq_profiles.is_empty(),
        "ADR 0001 C1 drops Android-shaped PEQ profiles"
    );
    assert_eq!(settings.peq_profile, PeqProfile::flat());
    assert_eq!(ListenStore::load().len(), 57);
}
