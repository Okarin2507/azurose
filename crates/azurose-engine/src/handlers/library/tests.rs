use super::*;
use azurose_core::{Album, CoverPaths, Track};

use super::scan::library_roots;

fn album_at(paths: &[&str]) -> Album {
    Album {
        name: "A".to_owned(),
        artist: "Artist".to_owned(),
        cover_thumb_path: None,
        cover_full_path: None,
        year: 0,
        added_at: 0,
        tracks: paths
            .iter()
            .map(|p| Track {
                id: (*p).to_owned(),
                title: String::new(),
                artist: String::new(),
                album: "A".to_owned(),
                duration: 0.0,
                file_path: (*p).to_owned(),
                track_number: 0,
                disc_number: 0,
                codec: String::new(),
                sample_rate: 0,
                bits_per_sample: 0,
                channels: 0,
                bitrate_kbps: 0,
                cover_thumb_path: None,
                cover_full_path: None,
                ..Default::default()
            })
            .collect(),
    }
}

#[test]
fn resolve_open_uri_handles_plain_paths_file_urls_and_missing() {
    let dir = std::env::temp_dir().join(format!("azurose-open-uri-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("a b.flac");
    std::fs::write(&file, b"x").unwrap();
    let canon = azurose_core::paths::canonicalize_clean(&file).unwrap();

    assert_eq!(
        resolve_open_uri(file.to_str().unwrap()),
        Some(canon.clone())
    );
    assert_eq!(
        resolve_open_uri(&CoverPaths::to_file_url(&file)),
        Some(canon)
    );
    assert_eq!(
        resolve_open_uri(dir.join("missing.flac").to_str().unwrap()),
        None
    );
    assert_eq!(resolve_open_uri("file:///definitely/not/here.flac"), None);
    assert_eq!(resolve_open_uri("   "), None);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn library_roots_merge_folders_and_track_dirs_without_nesting() {
    let folders = vec!["/music".to_owned(), "/music/Rock".to_owned(), String::new()];
    let albums = vec![
        album_at(&["/music/Rock/A/01.flac", "/music/Rock/A/02.flac"]),
        album_at(&["/mnt/usb/Jazz/B/01.flac"]),
        album_at(&["/musicbox/D/01.flac"]),
    ];
    assert_eq!(
        library_roots(&folders, &albums),
        vec![
            PathBuf::from("/music"),
            PathBuf::from("/musicbox/D"),
            PathBuf::from("/mnt/usb/Jazz/B"),
        ]
    );
    assert!(library_roots(&[], &[]).is_empty());
}

#[test]
fn reconcile_queue_with_library_drops_missing_and_refreshes_surviving_tracks() {
    let old_thumb = Some(PathBuf::from("/tmp/old_thumb.jpg"));
    let new_cover = Some(PathBuf::from("/tmp/c_migrated.jpg"));
    let mk = |id: &str, title: &str, cov: Option<PathBuf>| Track {
        id: id.to_owned(),
        title: title.to_owned(),
        cover_thumb_path: cov.clone(),
        cover_full_path: cov,
        ..album_at(&[id]).tracks.into_iter().next().unwrap()
    };
    let mut queue = crate::queue::PlaybackQueue::default();
    queue.set_source(
        Default::default(),
        vec![
            PlayableTrack::Local(mk("/music/01.flac", "Removed", old_thumb.clone())),
            PlayableTrack::Local(mk("/music/02.flac", "Old Title", old_thumb)),
        ],
        Some(0),
        None,
    );
    let updated = Album {
        tracks: vec![mk("/music/02.flac", "New Title", new_cover.clone())],
        cover_thumb_path: new_cover.clone(),
        cover_full_path: new_cover.clone(),
        ..album_at(&[])
    };
    let albums = [updated];
    let map = build_track_map(&albums);
    let (q_changed, cur_removed) = reconcile_queue_with_library(&mut queue, &map);
    assert!(q_changed && cur_removed);
    assert_eq!(queue.source_tracks().len(), 1);
    assert_eq!(queue.source_tracks()[0].title(), "New Title");
    assert_eq!(
        queue.source_tracks()[0]
            .local_track()
            .unwrap()
            .cover_full_path,
        new_cover
    );
}

#[test]
fn failed_track_rescan_target_respects_library_roots_and_walks_up() {
    let base = std::env::temp_dir().join(format!("azurose-failed-rescan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let lib_root = base.join("Music");
    let existing_album = lib_root.join("ExistingAlbum");
    let deleted_album = lib_root.join("DeletedAlbum");
    let outside_dir = base.join("Outside");
    std::fs::create_dir_all(&existing_album).unwrap();
    std::fs::create_dir_all(&outside_dir).unwrap();

    let folders = vec![
        lib_root.to_string_lossy().into_owned(),
        base.join("MissingRoot").to_string_lossy().into_owned(),
    ];
    assert_eq!(
        std::fs::canonicalize(
            failed_track_rescan_target(&existing_album.join("01.flac"), &folders).unwrap()
        )
        .unwrap(),
        std::fs::canonicalize(&existing_album).unwrap()
    );
    assert_eq!(
        std::fs::canonicalize(
            failed_track_rescan_target(&deleted_album.join("01.flac"), &folders).unwrap()
        )
        .unwrap(),
        std::fs::canonicalize(&lib_root).unwrap()
    );
    assert_eq!(
        failed_track_rescan_target(&outside_dir.join("loose.flac"), &folders),
        None
    );
    assert_eq!(
        failed_track_rescan_target(&base.join("MissingRoot/Album/01.flac"), &folders),
        None
    );

    let _ = std::fs::remove_dir_all(&base);
}

/// iOS: the folder of a missing file is rescanned by its `root:` ID (ADR 0002).
#[test]
fn failed_track_rescan_target_names_an_ios_root() {
    let base = std::env::temp_dir().join(format!("azurose-failed-root-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("Album")).unwrap();
    assert!(TrackLocator::open_root("failed-root", &base));

    let folders = vec!["root:failed-root".to_owned()];
    let target = |id: &str| failed_track_rescan_target(&TrackLocator::path(id), &folders);
    assert_eq!(
        target("root:failed-root/Album/01.flac"),
        Some(PathBuf::from("root:failed-root/Album"))
    );
    assert_eq!(
        target("root:failed-root/Gone/01.flac"),
        Some(PathBuf::from("root:failed-root"))
    );

    TrackLocator::close_root("failed-root");
    assert_eq!(target("root:failed-root/Album/01.flac"), None, "nothing to scan");
    let _ = std::fs::remove_dir_all(&base);
}
