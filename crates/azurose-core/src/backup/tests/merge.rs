use super::*;

#[test]
fn merge_is_idempotent_and_preserves_device_local_settings() {
    let _env = TestEnv::new("backup-merge");
    let albums = vec![mk_album(
        "A",
        vec![
            mk_track(
                "/storage/0/Music/A/01.flac",
                "/storage/0/Music/A/01.flac",
                "A",
            ),
            mk_track(
                "/storage/0/Music/A/02.flac",
                "/storage/0/Music/A/02.flac",
                "A",
            ),
        ],
    )];
    let mut local_settings = AppSettings {
        audio_device: "hw:local".to_owned(),
        gpu_preference: GpuPreference::Dgpu,
        display_backend: DisplayBackend::X11,
        direct_volume_bridge: DirectVolumeBridge::HardwareOnly,
        mini_x: Some(3),
        mini_y: Some(4),
        minimize_to_tray: Some(true),
        enable_tray: false,
        show_titlebar: false,
        watch_folders: false,
        discogs_token: "secret-discogs".to_owned(),
        theaudiodb_key: "secret-tadb".to_owned(),
        fanart_key: "secret-fanart".to_owned(),
        library_folders: vec!["/android/local".to_owned()],
        ..AppSettings::default()
    };
    local_settings.extra.insert(
        KEY_SAF_TREES.to_owned(),
        Value::Array(vec![Value::String("content://tree/1".to_owned())]),
    );
    local_settings
        .extra
        .insert("AndroidUseMediaStore".to_owned(), Value::Bool(false));
    local_settings
        .extra
        .insert("AndroidUsbBitPerfect".to_owned(), Value::Bool(true));
    local_settings.try_save().unwrap();
    let mut local_stats = PlayStats::default();
    local_stats.record_at("/storage/0/Music/A/01.flac", 100);
    local_stats.try_save().unwrap();

    let mk_bundle = || BackupBundle {
        collections_json: Some(
            r#"{
                "liked": ["/home/okarin/Music/A/01.flac", "/home/okarin/Music/Missing/99.flac"],
                "playlists": [{
                    "id": 77,
                    "name": "Favorites Mix",
                    "trackIds": ["/home/okarin/Music/A/01.flac", "/home/okarin/Music/A/02.flac"]
                }],
                "smart": null
            }"#
            .to_owned(),
        ),
        stats_json: Some(
            r#"{"Tracks":{"/home/okarin/Music/A/01.flac":{"Count":5,"Last":500}}}"#.to_owned(),
        ),
        settings_json: Some(
            r#"{
                "Volume": 0.85,
                "LibrarySort": "plays_desc",
                "ReplayGain": "album",
                "CrossfadeSeconds": 6,
                "EqEnabled": true,
                "EqPreset": "BASS",
                "EqGains": [4, 3, 0, 0, 0, 0, 0, 0, 0, 0],
                "AccentFromCover": false,
                "LibraryFolders": ["/home/okarin/Music"],
                "AudioDevice": "evil",
                "DiscogsToken": "evil",
                "AndroidSafTrees": ["content://tree/evil"],
                "AndroidUseMediaStore": true,
                "AndroidUsbBitPerfect": false,
                "DiscordClientId": "12345"
            }"#
            .to_owned(),
        ),
        playlist_covers: Vec::new(),
        listen_files: Vec::new(),
    };
    let r1 = import_bundle(mk_bundle(), &albums, &opts());
    assert!(r1.collections_imported && r1.stats_imported && r1.settings_imported);
    assert_eq!(r1.tracks_remapped, 2);
    assert_eq!(r1.tracks_unmatched, 1);
    // Re-importing the exact same backup must be idempotent (counts do NOT become 10!).
    let _r2 = import_bundle(mk_bundle(), &albums, &opts());
    let stats = PlayStats::load();
    assert_eq!(stats.get("/storage/0/Music/A/01.flac").unwrap().count, 5);
    assert_eq!(stats.get("/storage/0/Music/A/01.flac").unwrap().last, 500);
    let col = CollectionsStore::load();
    assert_eq!(
        col.liked,
        vec![
            "/storage/0/Music/A/01.flac".to_owned(),
            "/home/okarin/Music/Missing/99.flac".to_owned(),
        ]
    );
    assert_eq!(col.playlists.len(), 1);
    assert_eq!(col.playlists[0].track_ids.len(), 2);
    let s = AppSettings::load();
    assert_eq!(s.library_folders, vec!["/android/local".to_owned()]);
    assert_eq!(s.audio_device, "hw:local");
    assert_eq!(s.gpu_preference, GpuPreference::Dgpu);
    assert_eq!(s.display_backend, DisplayBackend::X11);
    assert_eq!(s.direct_volume_bridge, DirectVolumeBridge::HardwareOnly);
    assert_eq!((s.mini_x, s.mini_y), (Some(3), Some(4)));
    assert_eq!(s.minimize_to_tray, Some(true));
    assert!(!s.enable_tray && !s.show_titlebar && !s.watch_folders);
    assert_eq!(s.discogs_token, "secret-discogs");
    assert_eq!(s.theaudiodb_key, "secret-tadb");
    assert_eq!(s.fanart_key, "secret-fanart");
    assert_eq!(s.crossfade_seconds, 6);
    assert!(s.eq_enabled && s.eq_preset == "BASS");
    assert_eq!(s.replay_gain, "album");
    assert!(!s.accent_from_cover);
    assert_eq!(
        s.discord_client_id, "12345",
        "typed portable preferences travel too"
    );
    assert_eq!(
        s.extra.get("AndroidSafTrees"),
        Some(&Value::Array(vec![Value::String(
            "content://tree/1".to_owned()
        )]))
    );
    assert_eq!(
        s.extra.get("AndroidUseMediaStore"),
        Some(&Value::Bool(false))
    );
    assert_eq!(
        s.extra.get("AndroidUsbBitPerfect"),
        Some(&Value::Bool(true))
    );
    assert_eq!(
        saved_backup_source_roots(&s),
        vec!["/home/okarin/Music".to_owned()]
    );
}

#[test]
fn merge_carries_color_scheme_and_normalises_unknown_values() {
    let _env = TestEnv::new("backup-theme");
    let import = |json: &str| {
        let bundle = BackupBundle {
            settings_json: Some(json.to_owned()),
            ..Default::default()
        };
        import_bundle(bundle, &[], &opts());
        AppSettings::load()
    };
    let s = import(r#"{"UiTheme":"legacy-dark","ColorScheme":"light"}"#);
    assert_eq!(s.color_scheme, ColorSchemePref::Light);
    assert_eq!(
        s.extra.get("UiTheme"),
        Some(&Value::String("legacy-dark".to_owned())),
        "legacy theme key rides harmlessly in extra"
    );
    let s = import(r#"{"ColorScheme":"sepia"}"#);
    assert_eq!(s.color_scheme, ColorSchemePref::System);
}

#[test]
fn merge_settings_carries_lyrics_providers() {
    let mut dst = AppSettings::default();
    let src = AppSettings {
        lyrics_lrclib: false,
        lyrics_netease: false,
        lyrics_kugou: true,
        lyrics_ovh: false,
        ..AppSettings::default()
    };
    let imported = settings_fields(&src);
    merge_settings(&mut dst, src, &imported, false);
    assert!(!dst.lyrics_lrclib);
    assert!(!dst.lyrics_netease);
    assert!(dst.lyrics_kugou);
    assert!(!dst.lyrics_ovh);
}

#[test]
fn merge_settings_peq_profiles_respects_replace() {
    let mk_profile = |name: &str, freq: f64| PeqProfile {
        name: name.to_owned(),
        preamp: -3.0,
        auto_preamp: true,
        bands: vec![PeqBand {
            enabled: true,
            filter_type: PeqFilterType::Pk,
            freq,
            gain: 2.0,
            q: 1.41,
            extra: serde_json::Map::new(),
        }],
        extra: serde_json::Map::new(),
    };
    // Merge mode unions local + incoming profiles, with incoming winning on collision.
    let mut dst = AppSettings {
        peq_profiles: vec![mk_profile("LocalOnly", 120.0), mk_profile("HD600", 100.0)],
        ..AppSettings::default()
    };
    let src = AppSettings {
        peq_profiles: vec![mk_profile("hd600", 250.0), mk_profile("FromBackup", 400.0)],
        ..AppSettings::default()
    };
    let imported = settings_fields(&src);
    merge_settings(&mut dst, src, &imported, false);
    let names: Vec<&str> = dst.peq_profiles.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, vec!["LocalOnly", "hd600", "FromBackup"]);
    assert_eq!(dst.peq_profiles[1].bands[0].freq, 250.0);
    // A backup without any settings key leaves the local profiles alone.
    merge_settings(
        &mut dst,
        AppSettings::default(),
        &serde_json::Map::new(),
        false,
    );
    assert_eq!(dst.peq_profiles.len(), 3);
    // Replace mode overwrites local profiles with incoming backup profiles.
    let src_replace = AppSettings {
        peq_profiles: vec![mk_profile("Replaced", 1000.0)],
        ..AppSettings::default()
    };
    let imported = settings_fields(&src_replace);
    merge_settings(&mut dst, src_replace, &imported, true);
    assert_eq!(dst.peq_profiles.len(), 1);
    assert_eq!(dst.peq_profiles[0].name, "Replaced");
}

#[test]
fn partial_settings_payload_keeps_every_missing_local_value() {
    for replace in [false, true] {
        let _env = TestEnv::new("backup-partial-settings");
        let local_profile = PeqProfile {
            name: "Desktop".to_owned(),
            preamp: -2.5,
            ..PeqProfile::flat()
        };
        let local = AppSettings {
            enable_discord_rpc: true,
            discord_client_id: "client-123".to_owned(),
            sidebar_visible: false,
            artwork_discogs: true,
            peq_profile: local_profile.clone(),
            ..AppSettings::default()
        };
        local.try_save().unwrap();
        let bundle = BackupBundle {
            settings_json: Some(r#"{"Volume":0.9,"CrossfadeSeconds":3}"#.to_owned()),
            ..Default::default()
        };
        import_bundle(
            bundle,
            &[],
            &BackupImportOptions {
                replace,
                source_root_override: None,
            },
        );
        let s = AppSettings::load();
        assert_eq!(s.volume, 0.9, "replace={replace}");
        assert_eq!(s.crossfade_seconds, 3, "replace={replace}");
        assert!(s.enable_discord_rpc, "replace={replace}");
        assert_eq!(s.discord_client_id, "client-123", "replace={replace}");
        assert!(!s.sidebar_visible, "replace={replace}");
        assert!(s.artwork_discogs, "replace={replace}");
        assert_eq!(s.peq_profile, local_profile, "replace={replace}");
    }
}

#[test]
fn android_shaped_settings_keep_the_local_desktop_peq_profile() {
    for replace in [false, true] {
        let _env = TestEnv::new("backup-android-settings");
        let local_profile = PeqProfile {
            name: "Desktop".to_owned(),
            preamp: -2.5,
            ..PeqProfile::flat()
        };
        let local = AppSettings {
            peq_profile: local_profile.clone(),
            ..AppSettings::default()
        };
        local.try_save().unwrap();
        let bundle = BackupBundle {
            settings_json: Some(
                r#"{
                    "PermissionGranted": true,
                    "PeqEnabled": true,
                    "PeqPreampDb": -3.0,
                    "PeqAutoPreamp": true,
                    "PeqActiveProfile": "Rock",
                    "PeqBands": []
                }"#
                .to_owned(),
            ),
            ..Default::default()
        };
        import_bundle(
            bundle,
            &[],
            &BackupImportOptions {
                replace,
                source_root_override: None,
            },
        );
        let s = AppSettings::load();
        assert_eq!(s.peq_profile, local_profile, "replace={replace}");
        assert!(
            !s.extra.contains_key("PeqEnabled"),
            "Android PEQ keys are dropped"
        );
    }
}

#[test]
fn large_stats_merge_is_fast_linear_time() {
    let _env = TestEnv::new("backup-large-stats");
    let mut tracks = serde_json::Map::new();
    for i in 0..5_000 {
        tracks.insert(
            format!("/home/okarin/Music/Album{}/track_{i}.flac", i / 10),
            serde_json::json!({"Count": (i % 20) + 1, "Last": 1000 + i}),
        );
    }
    let stats_json = Value::Object({
        let mut map = serde_json::Map::new();
        map.insert("Tracks".to_owned(), Value::Object(tracks));
        map
    })
    .to_string();
    let bundle = BackupBundle {
        stats_json: Some(stats_json),
        ..Default::default()
    };
    let report = import_bundle(bundle, &[], &opts());
    assert_eq!(report.stats_track_count, 5_000);
    assert!(report.stats_imported);
}

#[test]
fn backup_round_trip_preserves_and_sanitizes_peq_settings_and_profiles() {
    let _env = TestEnv::new("backup-peq");
    let bundle = BackupBundle {
        settings_json: Some(
            r#"{
                "EqEnabled": true,
                "EqGains": [4, 99, -99],
                "PeqProfile": {
                    "Name": "Oratory",
                    "Preamp": -99.0,
                    "AutoPreamp": false,
                    "Bands": [{"Enabled": true, "FilterType": "PK", "Freq": 50.0, "Gain": 9.0, "Q": 99.0}]
                },
                "PeqProfiles": [
                    {"Name": "Oratory", "Preamp": -5.5, "AutoPreamp": true, "Bands": [{"Enabled": true, "FilterType": "LP", "Freq": 50000.0, "Gain": 9.0, "Q": 99.0}]}
                ]
            }"#
            .to_owned(),
        ),
        ..Default::default()
    };
    import_bundle(bundle, &[], &opts());
    let s = AppSettings::load();
    assert!(s.eq_enabled);
    assert_eq!(s.eq_gains, vec![4.0, 12.0, -12.0]);
    assert_eq!(s.peq_profile.preamp, -24.0);
    assert!(!s.peq_profile.auto_preamp);
    assert_eq!(s.peq_profile.bands[0].freq, 50.0);
    assert_eq!(s.peq_profile.bands[0].gain, 9.0);
    assert_eq!(s.peq_profile.bands[0].q, 20.0);
    assert_eq!(s.peq_profiles.len(), 1);
    assert_eq!(s.peq_profiles[0].name, "Oratory");
    let exported = export_backup_bundle(
        &CollectionsStore::load(),
        &PlayStats::load(),
        &s,
        &ListenStore::new(),
    )
    .unwrap();
    let raw = exported.settings_json.unwrap();
    assert!(raw.contains("\"PeqProfile\""));
    assert!(raw.contains("\"PeqProfiles\""));
    assert!(!raw.contains("\"PeqPreampDb\""));
    assert!(!raw.contains("\"PeqBands\""));
}

#[test]
fn merging_playlists_with_the_largest_id_does_not_panic() {
    let mk = |id: i64, name: &str| PlaylistData {
        id,
        name: name.to_owned(),
        ..Default::default()
    };
    let mut existing = vec![mk(i64::MAX, "max")];
    let mut replaced = Vec::new();
    merge_playlists(
        &mut existing,
        vec![mk(7, "seven"), mk(0, "zero")],
        &mut replaced,
    );
    let ids: HashSet<i64> = existing.iter().map(|p| p.id).collect();
    assert_eq!(ids.len(), 3);
    let mut smart = vec![SmartPlaylistData {
        id: i64::MAX,
        ..Default::default()
    }];
    merge_smart_playlists(
        &mut smart,
        vec![SmartPlaylistData {
            id: 0,
            ..Default::default()
        }],
    );
    assert_eq!(smart.len(), 2);
}

#[test]
fn merge_playlists_avoids_merging_unrelated_playlists_with_colliding_id() {
    let mk = |id: i64, name: &str, tracks: &[&str]| PlaylistData {
        id,
        name: name.to_owned(),
        track_ids: tracks.iter().map(|s| (*s).to_owned()).collect(),
        ..Default::default()
    };
    let mut existing = vec![mk(1, "Gym", &["/a.flac"]), mk(2, "   ", &["/d.flac"])];
    let mut replaced = Vec::new();
    merge_playlists(
        &mut existing,
        vec![
            mk(1, "Chill", &["/b.flac"]),
            mk(1, "gym", &["/c.flac"]),
            mk(2, "Adopted Name", &["/e.flac"]),
        ],
        &mut replaced,
    );
    assert_eq!(existing.len(), 3);
    let gym = existing.iter().find(|p| p.id == 1).unwrap();
    assert_eq!(gym.name, "Gym");
    assert_eq!(gym.track_ids, vec!["/a.flac", "/c.flac"]);
    let chill = existing.iter().find(|p| p.name == "Chill").unwrap();
    assert_ne!(chill.id, 1);
    assert_ne!(chill.id, 2);
    assert_eq!(chill.track_ids, vec!["/b.flac"]);
    let adopted = existing.iter().find(|p| p.id == 2).unwrap();
    assert_eq!(adopted.name, "Adopted Name");
    assert_eq!(adopted.track_ids, vec!["/d.flac", "/e.flac"]);
}

#[test]
fn replace_import_creates_default_smart_playlists_when_absent() {
    let _env = TestEnv::new("backup-default-smart");
    CollectionsStore::try_save(&CollectionsData {
        smart: None,
        ..Default::default()
    })
    .unwrap();
    import_bundle(
        bundle_with_collections(r#"{"liked":[],"playlists":[],"smart":null}"#),
        &[],
        &replace_opts(),
    );
    let smart = CollectionsStore::load().smart.expect("defaults created");
    assert_eq!(smart.len(), SmartPlaylists::examples().len());
    assert!(smart.iter().any(|playlist| playlist.name == "On Repeat"));
}

#[test]
fn smart_playlist_merge_keeps_local_unknown_keys() {
    let _env = TestEnv::new("backup-smart-extra");
    let mut extra = serde_json::Map::new();
    extra.insert("Pinned".to_owned(), Value::Bool(true));
    CollectionsStore::try_save(&CollectionsData {
        smart: Some(vec![SmartPlaylistData {
            id: 5,
            name: "On Repeat".to_owned(),
            sort: "plays_desc".to_owned(),
            extra,
            ..Default::default()
        }]),
        ..Default::default()
    })
    .unwrap();
    let bundle = bundle_with_collections(
        r#"{"liked":[],"playlists":[],"smart":[{"id":5,"name":"on repeat","matchAll":true,"rules":[],"sort":"title","limit":10,"Incoming":1}]}"#,
    );
    import_bundle(bundle, &[], &opts());
    let col = CollectionsStore::load();
    let playlist = col.smart.unwrap().into_iter().find(|p| p.id == 5).unwrap();
    assert_eq!(playlist.sort, "title");
    assert_eq!(playlist.extra.get("Pinned"), Some(&Value::Bool(true)));
    assert_eq!(playlist.extra.get("Incoming"), Some(&Value::from(1)));
}

// ---------------------------------------------------------------------------------------------
// Remap details (case-only IDs, source-root window)
// ---------------------------------------------------------------------------------------------
