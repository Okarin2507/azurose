use super::*;

#[test]
fn merge_mode_deletes_replaced_old_playlist_cover_after_save() {
    let env = TestEnv::new("backup-merge-cover");
    let old_img = env.root.join("cover_old.png");
    let new_img = env.root.join("cover_new.png");
    write_png(&old_img, [40, 200, 120]);
    write_png(&new_img, [220, 40, 120]);
    let old_url = PlaylistCovers::save(&old_img).unwrap();
    let old_full = local_cover_path(&old_url);
    CollectionsStore::try_save(&CollectionsData {
        playlists: vec![PlaylistData {
            id: 10,
            name: "P".to_owned(),
            cover_art: Some(old_url),
            ..Default::default()
        }],
        ..Default::default()
    })
    .unwrap();
    let new_url = PlaylistCovers::save(&new_img).unwrap();
    let new_full = local_cover_path(&new_url);
    let new_name = new_full.file_name().unwrap().to_str().unwrap().to_owned();
    let new_bytes = fs::read(&new_full).unwrap();
    PlaylistCovers::delete(Some(&new_url));
    let bundle = BackupBundle {
        collections_json: Some(format!(
            r#"{{"playlists":[{{"id":10,"name":"P","coverArt":"/home/x/.rustygrade/covers/{new_name}"}}]}}"#
        )),
        playlist_covers: vec![BackupCoverFile {
            name: new_name.clone(),
            bytes: new_bytes,
        }],
        ..Default::default()
    };
    import_bundle(bundle, &[], &opts());
    assert!(!old_full.exists(), "replaced old cover deleted");
    assert!(CoverPaths::cover_dir().join(&new_name).exists());
}

#[test]
fn replace_mode_replaces_collections_stats_and_prunes_old_covers() {
    let env = TestEnv::new("backup-replace");
    let albums = vec![mk_album(
        "A",
        vec![mk_track("/m/A/01.flac", "/m/A/01.flac", "A")],
    )];
    let old_img = env.root.join("cover_old.png");
    let new_img = env.root.join("cover_new.png");
    write_png(&old_img, [40, 200, 120]);
    write_png(&new_img, [10, 90, 220]);
    let old_url = PlaylistCovers::save(&old_img).unwrap();
    let old_full = local_cover_path(&old_url);
    assert!(old_full.exists());
    CollectionsStore::try_save(&CollectionsData {
        liked: vec!["/m/A/01.flac".to_owned()],
        playlists: vec![PlaylistData {
            id: 10,
            name: "Old".to_owned(),
            cover_art: Some(old_url),
            track_ids: vec!["/m/A/01.flac".to_owned()],
            ..Default::default()
        }],
        smart: Some(SmartPlaylists::examples()),
        ..Default::default()
    })
    .unwrap();
    let mut old_stats = PlayStats::default();
    old_stats.record_at("/m/A/01.flac", 10);
    old_stats.try_save().unwrap();
    let new_url = PlaylistCovers::save(&new_img).unwrap();
    let new_full = local_cover_path(&new_url);
    let new_name = new_full.file_name().unwrap().to_str().unwrap().to_owned();
    let new_bytes = fs::read(&new_full).unwrap();
    fs::remove_file(&new_full).unwrap();
    let bundle = BackupBundle {
        collections_json: Some(format!(
            r#"{{
                "liked": [],
                "playlists": [{{"id": 20, "name": "New", "coverArt": "/home/user/.azurose/covers/{new_name}", "trackIds": ["/m/A/01.flac"]}}],
                "smart": []
            }}"#
        )),
        stats_json: Some(r#"{"Tracks":{}}"#.to_owned()),
        playlist_covers: vec![BackupCoverFile {
            name: new_name.clone(),
            bytes: new_bytes,
        }],
        ..Default::default()
    };
    let report = import_bundle(bundle, &albums, &replace_opts());
    assert_eq!(report.covers_restored, 1);
    assert!(!old_full.exists(), "orphaned old cover pruned");
    assert!(CoverPaths::cover_dir().join(&new_name).exists());
    let col = CollectionsStore::load();
    assert!(col.liked.is_empty());
    assert_eq!(col.playlists.len(), 1);
    assert_eq!(col.playlists[0].name, "New");
    assert_eq!(
        CoverPaths::to_local_path(col.playlists[0].cover_art.as_deref()),
        Some(CoverPaths::cover_dir().join(&new_name))
    );
    assert!(PlayStats::load().tracks.is_empty());
}

#[test]
fn replace_mode_preserves_content_cover_shared_with_album() {
    let _env = TestEnv::new("backup-replace-album-shared");
    let shared_img = crate::test_util::solid_png(32, 32, [15, 160, 225]);
    let shared_path = save_cover_bytes(&shared_img).unwrap();
    let shared_url = CoverPaths::to_file_url(&shared_path);
    let mut library = LibraryMap::new();
    library.insert(
        "Album Shared".to_owned(),
        AlbumDto {
            name: Some("Album Shared".to_owned()),
            cover_art: Some(shared_url.clone()),
            cover_art_full: Some(shared_url.clone()),
            ..Default::default()
        },
    );
    {
        let _guard = LibraryStore::write_lock()
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        LibraryStore::save_raw(&library).unwrap();
    }
    CollectionsStore::try_save(&CollectionsData {
        playlists: vec![PlaylistData {
            id: 1,
            name: "Old".to_owned(),
            cover_art: Some(shared_url),
            ..Default::default()
        }],
        ..Default::default()
    })
    .unwrap();
    let bundle = bundle_with_collections(r#"{"liked": [], "playlists": []}"#);
    import_bundle(bundle, &[], &replace_opts());
    assert!(
        shared_path.exists(),
        "cover referenced by an album must survive replace import"
    );
}

#[test]
fn desktop_content_addressed_covers_keep_their_name_and_are_pruned_safely() {
    let env = TestEnv::new("backup-content-covers");
    let img = env.root.join("cover.png");
    write_png(&img, [30, 140, 210]);
    let cover_bytes = fs::read(&img).unwrap();
    let ref_hash = "0123456789abcdef01234567";
    let orphan_hash = "fedcba9876543210fedcba98";
    let raw_ref_name = format!("c_{ref_hash}.JPG");
    let bundle = BackupBundle {
        collections_json: Some(format!(
            r#"{{
                "playlists": [{{
                    "id": 42,
                    "name": "Desktop Mix",
                    "coverArt": "file:///home/okarin/.azurose/covers/{raw_ref_name}",
                    "trackIds": ["/home/okarin/Music/01.flac"]
                }}]
            }}"#
        )),
        playlist_covers: vec![
            BackupCoverFile {
                name: raw_ref_name.clone(),
                bytes: cover_bytes.clone(),
            },
            BackupCoverFile {
                name: format!("c_{orphan_hash}.png"),
                bytes: cover_bytes.clone(),
            },
        ],
        ..Default::default()
    };
    let report = import_bundle(bundle, &[], &opts());
    assert_eq!(report.covers_restored, 1);
    assert_eq!(report.covers_rejected, 0);
    assert!(CoverPaths::cover_dir().join(&raw_ref_name).is_file());
    assert!(
        !CoverPaths::cover_dir()
            .join(format!("c_{orphan_hash}.png"))
            .exists(),
        "an unreferenced cover is not written"
    );
    let col = CollectionsStore::load();
    let cover_url = col.playlists[0].cover_art.as_deref().unwrap();
    assert!(cover_url.starts_with("file://"), "{cover_url}");
    assert_eq!(
        CoverPaths::to_local_path(Some(cover_url)),
        Some(CoverPaths::cover_dir().join(&raw_ref_name))
    );
    for bad_name in [
        "c_0123456789abcdef0123456.jpg",
        "c_0123456789ABCDEF01234567.jpg",
        "c_0123456789abcdef01234567.gif",
        "../c_0123456789abcdef01234567.jpg",
        "album_thumb.jpg",
    ] {
        let bad = BackupBundle {
            collections_json: Some("{}".to_owned()),
            playlist_covers: vec![BackupCoverFile {
                name: bad_name.to_owned(),
                bytes: cover_bytes.clone(),
            }],
            ..Default::default()
        };
        let prepared = prepare_backup_import(bad, &[], &opts()).expect("bad cover is dropped");
        assert_eq!(prepared.covers_rejected, 1, "expected rejected {bad_name}");
    }
}

#[test]
fn relative_desktop_cover_path_shared_cover_protection_and_smart_collision_safety() {
    let env = TestEnv::new("backup-rel-cover-shared");
    let img1 = env.root.join("c1.png");
    let img2 = env.root.join("c2.png");
    write_png(&img1, [10, 120, 200]);
    write_png(&img2, [220, 40, 40]);
    let bytes1 = fs::read(&img1).unwrap();
    let bytes2 = fs::read(&img2).unwrap();
    let hash1 = "111111111111111111111111";
    let hash2 = "222222222222222222222222";
    let rel_name1 = format!("c_{hash1}.png");
    let initial_bundle = BackupBundle {
        collections_json: Some(format!(
            r#"{{
                "playlists": [
                    {{"id": 10, "name": "One", "coverArt": "covers/{rel_name1}", "trackIds": []}},
                    {{"id": 20, "name": "Two", "coverArt": "covers/{rel_name1}", "trackIds": []}}
                ],
                "smart": [
                    {{"id": 5, "name": "Local Smart", "matchAll": true, "rules": [], "sort": "album", "limit": 0}}
                ]
            }}"#
        )),
        playlist_covers: vec![BackupCoverFile {
            name: rel_name1.clone(),
            bytes: bytes1.clone(),
        }],
        ..Default::default()
    };
    import_bundle(initial_bundle, &[], &opts());
    let path1 = CoverPaths::cover_dir().join(&rel_name1);
    assert!(path1.is_file());
    let second_bundle = BackupBundle {
        collections_json: Some(format!(
            r#"{{
                "playlists": [
                    {{"id": 10, "name": "One", "coverArt": "covers/c_{hash2}.png", "trackIds": []}},
                    {{"id": 20, "name": "Two", "coverArt": "covers/{rel_name1}", "trackIds": []}}
                ],
                "smart": [
                    {{"id": 5, "name": "Foreign Smart", "matchAll": true, "rules": [], "sort": "title", "limit": 10}}
                ]
            }}"#
        )),
        playlist_covers: vec![
            BackupCoverFile {
                name: format!("c_{hash2}.png"),
                bytes: bytes2,
            },
            BackupCoverFile {
                name: format!("c_{hash1}.png"),
                bytes: fs::read(&img2).unwrap(),
            },
        ],
        ..Default::default()
    };
    import_bundle(second_bundle, &[], &opts());
    assert!(
        path1.is_file(),
        "shared cover still referenced by playlist 20 must remain"
    );
    assert_eq!(
        fs::read(&path1).unwrap(),
        bytes1,
        "existing content cover must not be overwritten"
    );
    assert!(
        CoverPaths::cover_dir()
            .join(format!("c_{hash2}.png"))
            .is_file()
    );
    let col = CollectionsStore::load();
    let smart = col.smart.unwrap();
    assert!(smart.iter().any(|s| s.id == 5 && s.name == "Local Smart"));
    assert!(smart.iter().any(|s| s.id != 5 && s.name == "Foreign Smart"));
}

#[test]
fn gc_only_touches_covers_the_replaced_playlists_referenced() {
    let _env = TestEnv::new("backup-gc-scope");
    let pinned = save_cover_bytes(&crate::test_util::solid_png(32, 32, [10, 20, 30])).unwrap();
    let unpinned = save_cover_bytes(&crate::test_util::solid_png(32, 32, [200, 10, 30])).unwrap();
    let orphan = CoverPaths::cover_dir().join("c_333333333333333333333333.png");
    write_png(&orphan, [40, 50, 60]);
    // A cache file no replaced playlist pointed at is never a GC candidate, even unpinned.
    gc_after_import(
        &[],
        &CollectionsData::default(),
        &HashSet::from([pinned.clone()]),
    );
    assert!(orphan.exists(), "an unreferenced orphan is kept");
    // An old playlist cover that is neither pinned nor re-referenced is deleted.
    let unpinned_url = CoverPaths::to_file_url(&unpinned);
    gc_after_import(
        std::slice::from_ref(&unpinned_url),
        &CollectionsData::default(),
        &HashSet::new(),
    );
    assert!(!unpinned.exists(), "a replaced old cover is deleted");
    // The same candidate survives while it is pinned.
    let pinned_url = CoverPaths::to_file_url(&pinned);
    gc_after_import(
        &[pinned_url],
        &CollectionsData::default(),
        &HashSet::from([pinned.clone()]),
    );
    assert!(pinned.exists(), "a pinned old cover survives");
}

#[test]
fn gc_is_skipped_when_library_json_is_corrupt() {
    let _env = TestEnv::new("backup-gc-corrupt-library");
    let cover = save_cover_bytes(&crate::test_util::solid_png(32, 32, [10, 20, 30])).unwrap();
    fs::write(LibraryStore::library_path(), b"not json").unwrap();
    let _ = fs::remove_file(LibraryStore::backup_path());
    let url = CoverPaths::to_file_url(&cover);
    gc_after_import(&[url], &CollectionsData::default(), &HashSet::new());
    assert!(
        cover.exists(),
        "a corrupt library.json must skip the whole GC"
    );
}

#[test]
fn write_covers_pins_written_and_existing_paths() {
    let _env = TestEnv::new("backup-pins");
    fs::create_dir_all(CoverPaths::cover_dir()).unwrap();
    let existing = CoverPaths::cover_dir().join("c_222222222222222222222222.png");
    fs::write(&existing, b"existing").unwrap();
    let cover_name = "c_0123456789abcdef01234567.png";
    let bundle = BackupBundle {
        collections_json: Some(format!(
            r#"{{"playlists":[{{"id":1,"name":"P","coverArt":"covers/{cover_name}","trackIds":[]}}]}}"#
        )),
        playlist_covers: vec![BackupCoverFile {
            name: cover_name.to_owned(),
            bytes: crate::test_util::solid_png(32, 32, [1, 2, 3]),
        }],
        ..Default::default()
    };
    let live = std::sync::Mutex::new(HashSet::from([existing.clone()]));
    let pending = std::sync::Mutex::new(HashSet::new());
    let mut prepared = prepare_backup_import(bundle, &[], &opts()).unwrap();
    assert_eq!(
        prepared.write_covers(Some(&live), Some(&pending)).unwrap(),
        1
    );
    let written = CoverPaths::cover_dir().join(cover_name);
    assert!(prepared.pinned_paths().contains(&existing));
    assert!(prepared.pinned_paths().contains(&written));
    assert!(live.lock().unwrap().contains(&written));
    assert!(pending.lock().unwrap().contains(&written));
}
