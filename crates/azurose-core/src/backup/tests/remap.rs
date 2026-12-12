use super::*;

#[test]
fn post_scan_remap_resolves_unmatched_desktop_ids() {
    let _env = TestEnv::new("backup-post-remap");
    let desktop_bundle = BackupBundle {
        collections_json: Some(
            r#"{
                "liked": ["/home/okarin/Music/flat.flac", "/home/okarin/Music/Alb/01.flac"],
                "playlists": [{
                    "id": 1,
                    "name": "Mix",
                    "trackIds": ["/home/okarin/Music/Alb/01.flac", "/home/okarin/Music/flat.flac"]
                }]
            }"#
            .to_owned(),
        ),
        stats_json: Some(
            r#"{"Tracks":{"/home/okarin/Music/flat.flac":{"Count":8,"Last":200}}}"#.to_owned(),
        ),
        ..Default::default()
    };
    // Import BEFORE scanning: 0 albums -> all IDs stored as raw desktop paths.
    let r1 = import_bundle(
        desktop_bundle,
        &[],
        &BackupImportOptions {
            replace: false,
            source_root_override: Some("/home/okarin/Music".to_owned()),
        },
    );
    assert_eq!(r1.tracks_unmatched, 2);
    let albums = vec![mk_album(
        "Alb",
        vec![
            mk_track(
                "/saf/primary:Music/flat.flac",
                "/saf/primary:Music/flat.flac",
                "Alb",
            ),
            mk_track(
                "/saf/primary:Music/Alb/01.flac",
                "/saf/primary:Music/Alb/01.flac",
                "Alb",
            ),
        ],
    )];
    let settings = AppSettings::load();
    let mapper = TrackPathMapper::from_albums(&albums, &saved_backup_source_roots(&settings));
    let mut col = CollectionsStore::load();
    let remapped_col = remap_stored_collections(&mut col, &mapper);
    assert_eq!(remapped_col, 4);
    assert_eq!(
        col.liked,
        vec![
            "/saf/primary:Music/flat.flac".to_owned(),
            "/saf/primary:Music/Alb/01.flac".to_owned(),
        ]
    );
    assert_eq!(
        col.playlists[0].track_ids,
        vec![
            "/saf/primary:Music/Alb/01.flac".to_owned(),
            "/saf/primary:Music/flat.flac".to_owned(),
        ]
    );
    let mut stats = PlayStats::load();
    let remapped_stats = remap_stored_stats(&mut stats, &mapper);
    assert_eq!(remapped_stats, 1);
    assert_eq!(stats.get("/saf/primary:Music/flat.flac").unwrap().count, 8);
    assert!(stats.get("/home/okarin/Music/flat.flac").is_none());
}

#[test]
fn remapping_stats_keeps_case_insensitive_lookup_fresh() {
    let mut stats = PlayStats::default();
    stats.record_at("/old/Song.flac", 5);
    assert!(stats.get("/old/song.flac").is_some()); // builds the lookup index
    let albums = vec![mk_album(
        "A",
        vec![mk_track("/new/Song.flac", "/new/Song.flac", "A")],
    )];
    let mapper = TrackPathMapper::from_albums(&albums, &["/old".to_owned()]);
    assert_eq!(remap_stored_stats(&mut stats, &mapper), 1);
    assert!(stats.get("/NEW/song.FLAC").is_some());
    assert!(stats.get("/old/song.flac").is_none());
}

// ---------------------------------------------------------------------------------------------
// Owner decision coverage: full backups, device-local settings, raw covers, partial archives
// ---------------------------------------------------------------------------------------------

#[test]
fn case_only_remap_rewrites_to_the_local_spelling() {
    let albums = vec![mk_album(
        "A",
        vec![mk_track(
            "/Music/Album/Song.flac",
            "/Music/Album/Song.flac",
            "A",
        )],
    )];
    let mapper = TrackPathMapper::from_albums(&albums, &[]);
    let mut collections = CollectionsData {
        liked: vec![
            "/music/album/song.FLAC".to_owned(),
            "/Music/Album/Song.flac".to_owned(),
        ],
        playlists: vec![PlaylistData {
            id: 1,
            name: "P".to_owned(),
            track_ids: vec!["/MUSIC/ALBUM/SONG.FLAC".to_owned()],
            ..Default::default()
        }],
        ..Default::default()
    };
    assert_eq!(remap_stored_collections(&mut collections, &mapper), 2);
    assert_eq!(collections.liked, vec!["/Music/Album/Song.flac".to_owned()]);
    assert_eq!(
        collections.playlists[0].track_ids,
        vec!["/Music/Album/Song.flac".to_owned()]
    );
    let mut stats = PlayStats::default();
    stats.record_at("/MUSIC/ALBUM/SONG.FLAC", 1);
    assert_eq!(remap_stored_stats(&mut stats, &mapper), 1);
    assert!(stats.tracks.contains_key("/Music/Album/Song.flac"));
    let mut listens = vec![
        Listen {
            id: Some("/MUSIC/ALBUM/SONG.FLAC".to_owned()),
            ..listen(1, "case")
        },
        Listen {
            id: Some("/Music/Album/Song.flac".to_owned()),
            ..listen(2, "local")
        },
        listen(3, "no id"),
        Listen {
            id: Some("/elsewhere/other.flac".to_owned()),
            ..listen(4, "unmatched")
        },
    ];
    assert_eq!(remap_stored_listens(&mut listens, &mapper), 1);
    assert_eq!(
        listens[0].id.as_deref(),
        Some("/Music/Album/Song.flac"),
        "case-only listen IDs are rewritten"
    );
    assert_eq!(listens[1].id.as_deref(), Some("/Music/Album/Song.flac"));
    assert_eq!(listens[2].id, None);
    assert_eq!(listens[3].id.as_deref(), Some("/elsewhere/other.flac"));
}

#[test]
fn stored_listens_remap_foreign_source_roots() {
    let albums = vec![mk_album(
        "A",
        vec![mk_track("/new/Song.flac", "/new/Song.flac", "A")],
    )];
    let mapper = TrackPathMapper::from_albums(&albums, &["/old".to_owned()]);
    let mut listens = vec![
        Listen {
            id: Some("/old/Song.flac".to_owned()),
            ..listen(1, "remap")
        },
        Listen {
            id: Some("/NEW/song.FLAC".to_owned()),
            ..listen(2, "case")
        },
    ];
    assert_eq!(remap_stored_listens(&mut listens, &mapper), 2);
    assert_eq!(listens[0].id.as_deref(), Some("/new/Song.flac"));
    assert_eq!(listens[1].id.as_deref(), Some("/new/Song.flac"));
}

#[test]
fn source_roots_are_capped_at_32_keeping_the_newest() {
    let mut settings = AppSettings::default();
    let roots: Vec<String> = (0..32).map(|i| format!("/old/{i}")).collect();
    append_backup_source_roots(&mut settings, &roots);
    assert_eq!(saved_backup_source_roots(&settings).len(), 32);
    append_backup_source_roots(&mut settings, &["/new".to_owned(), "/new".to_owned()]);
    let saved = saved_backup_source_roots(&settings);
    assert_eq!(saved.len(), 32);
    assert_eq!(saved[0], "/old/1");
    assert_eq!(saved[31], "/new");
}

// ---------------------------------------------------------------------------------------------
// Listening history and the full ZIP round trip
// ---------------------------------------------------------------------------------------------

#[test]
fn listens_are_remapped_with_the_same_mapper_as_collections() {
    let _env = TestEnv::new("backup-listens-remap");
    let albums = vec![mk_album(
        "Album",
        vec![mk_track(
            "/storage/0/Music/Artist/Album/01.flac",
            "/storage/0/Music/Artist/Album/01.flac",
            "Album",
        )],
    )];
    let bundle = BackupBundle {
        settings_json: Some(r#"{"LibraryFolders":["/home/okarin/Music"]}"#.to_owned()),
        listen_files: vec![BackupListenFile {
            name: "2026.jsonl".to_owned(),
            bytes: br#"{"Ts":1780000000000,"Title":"Song","Artist":"Artist","Id":"/home/okarin/Music/Artist/Album/01.flac"}
"#
            .to_vec(),
        }],
        ..Default::default()
    };
    let report = import_bundle(bundle, &albums, &replace_opts());
    assert_eq!(report.tracks_remapped, 1);
    assert_eq!(report.listens_added, 1);
    let loaded = ListenStore::load();
    let stored = loaded.iter().next().unwrap();
    assert_eq!(
        stored.id.as_deref(),
        Some("/storage/0/Music/Artist/Album/01.flac")
    );
}
