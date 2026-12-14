use super::super::collections::{sync_live_playlist_covers_with_pending, unique_toggle_ids};
use super::*;
use azurose_core::{Album, BackupImportReport, PlayStat, SmartRule};

#[test]
fn liked_toggle_delta_filters_and_dedups_in_input_order() {
    let liked_ids = ["/a".to_owned(), "/b".to_owned()];
    let liked: HashSet<&str> = liked_ids.iter().map(String::as_str).collect();
    let ids = vec![
        "/a".to_owned(),
        "/c".to_owned(),
        "/a".to_owned(),
        "/b".to_owned(),
        "/c".to_owned(),
    ];
    assert_eq!(unique_toggle_ids(&ids, &liked, true), vec!["/a", "/b"]);
    assert_eq!(unique_toggle_ids(&ids, &liked, false), vec!["/c"]);
}

#[test]
fn playlist_import_notices_summarize_counts_and_warn_when_unmatched() {
    let ok = M3uImportResult {
        name: "Roadtrip".to_owned(),
        track_ids: vec!["/a.flac".to_owned(), "/b.flac".to_owned()],
        exact: 1,
        remapped: 1,
        metadata: 0,
        unmatched: 0,
        total_entries: 2,
    };
    let (kind, text, code, params) = format_m3u_import_notice(&ok);
    assert_eq!(code, NoticeCode::PlaylistImported);
    assert!(params.iter().any(|param| param.key == "name" && param.value == "Roadtrip"));
    assert_eq!(kind, NoticeKind::Success);
    assert_eq!(text, "Imported Roadtrip · 2 matched, 1 remapped");

    let partial = M3uImportResult {
        name: "Mixed".to_owned(),
        track_ids: vec!["/a.flac".to_owned()],
        exact: 0,
        remapped: 0,
        metadata: 1,
        unmatched: 2,
        total_entries: 3,
    };
    let (kind, text, _code, _params) = format_m3u_import_notice(&partial);
    assert_eq!(kind, NoticeKind::Warn);
    assert_eq!(text, "Imported Mixed · 1 matched, 1 metadata, 2 unmatched");

    let zip_report = BackupImportReport {
        collections_imported: true,
        liked_added: 3,
        liked_total: 10,
        playlists_imported: 2,
        playlists_total: 4,
        smart_playlists_imported: 1,
        stats_imported: true,
        stats_track_count: 12,
        settings_skipped: true,
        tracks_exact: 5,
        tracks_remapped: 2,
        tracks_unmatched: 1,
        covers_restored: 2,
        ..Default::default()
    };
    let (zkind, ztext, zcode, zparams) = format_zip_import_notice(&zip_report);
    assert_eq!(zcode, NoticeCode::BackupImported);
    assert!(zparams.iter().any(|param| param.key == "playlists" && param.value == "2"));
    assert_eq!(zkind, NoticeKind::Warn);
    assert_eq!(
        ztext,
        "Archive imported · 2 playlists, +3 favorites, 12 play stats, 2 covers, 2 remapped, 1 unmatched, settings skipped"
    );

    let stats_only = BackupImportReport {
        stats_imported: true,
        stats_track_count: 5,
        ..Default::default()
    };
    let (skind, stext, _scode, _sparams) = format_zip_import_notice(&stats_only);
    assert_eq!(skind, NoticeKind::Success);
    assert_eq!(stext, "Archive imported · 5 play stats");
}

#[test]
fn import_panic_guard_delivers_error_on_panic_and_clears_when_sent() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _guard = ImportPanicGuard::m3u(tx.clone());
        panic!("boom m3u");
    }));
    assert!(matches!(
        rx.try_recv().unwrap(),
        PlaylistIoDone::M3u(Err(_))
    ));

    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _guard = ImportPanicGuard::zip(tx.clone(), true);
        panic!("boom zip");
    }));
    assert!(matches!(
        rx.try_recv().unwrap(),
        PlaylistIoDone::Zip { replace: true, result: Err((_, written)) } if written.is_empty()
    ));

    let guard = ImportPanicGuard::m3u(tx);
    guard.send(PlaylistIoDone::M3u(Err(PlaylistIoError::EmptyPlaylist)));
    assert!(rx.try_recv().is_ok() && rx.try_recv().is_err());
}

#[test]
fn pending_import_covers_survive_collection_sync_until_cleared() {
    let live = std::sync::Mutex::new(HashSet::new());
    let pending = std::sync::Mutex::new(HashSet::new());
    let undo = std::sync::Mutex::new(HashSet::new());
    let existing_path = PathBuf::from("/tmp/covers/c_111111111111111111111111.png");
    let imported_path = PathBuf::from("/tmp/covers/c_222222222222222222222222.png");
    let held_path = PathBuf::from("/tmp/covers/c_333333333333333333333333.png");

    let mut collections = CollectionsData {
        playlists: vec![PlaylistData {
            id: 1,
            name: "Existing".to_owned(),
            cover_art: Some(CoverPaths::to_file_url(&existing_path)),
            track_ids: vec![],
            extra: Default::default(),
        }],
        ..Default::default()
    };
    live.lock().unwrap().insert(imported_path.clone());
    pending.lock().unwrap().insert(imported_path.clone());
    undo.lock().unwrap().insert(held_path.clone());
    collections.liked.push("/music/song.flac".to_owned());

    sync_live_playlist_covers_with_pending(&collections, &live, &pending, &undo);
    let snap = live.lock().unwrap().clone();
    assert!(
        snap.contains(&existing_path)
            && snap.contains(&imported_path)
            && snap.contains(&held_path)
    );

    clear_pending_and_sync_live_covers(&collections, &live, &pending, &undo);
    let after = live.lock().unwrap().clone();
    assert!(
        pending.lock().unwrap().is_empty()
            && after.contains(&existing_path)
            && after.contains(&held_path)
            && !after.contains(&imported_path)
    );
}

#[test]
fn resolve_m3u_export_from_handles_liked_custom_and_smart_playlists() {
    let mk = |id: &str| Track {
        id: id.to_owned(),
        title: id.to_owned(),
        artist: "Art".to_owned(),
        album: "Alb".to_owned(),
        duration: 180.0,
        file_path: id.to_owned(),
        track_number: 1,
        disc_number: 1,
        codec: "FLAC".to_owned(),
        sample_rate: 44100,
        bits_per_sample: 16,
        channels: 2,
        bitrate_kbps: 0,
        cover_thumb_path: None,
        cover_full_path: None,
        ..Default::default()
    };
    let albums = vec![Album {
        name: "Alb".to_owned(),
        artist: "Art".to_owned(),
        cover_thumb_path: None,
        cover_full_path: None,
        year: 2024,
        added_at: 1,
        tracks: vec![mk("/m/1.flac"), mk("/m/2.flac")],
    }];
    let collections = CollectionsData {
        liked: vec!["/m/2.flac".into()],
        playlists: vec![PlaylistData {
            id: 7,
            name: "Mix".into(),
            cover_art: None,
            track_ids: vec!["/m/1.flac".into(), "/m/2.flac".into()],
            extra: Default::default(),
        }],
        smart: Some(vec![azurose_core::SmartPlaylistData {
            id: 3,
            name: "Frequent".into(),
            match_all: true,
            rules: vec![SmartRule {
                field: "plays".into(),
                op: "gte".into(),
                value: "2".into(),
            }],
            sort: "album".into(),
            limit: 0,
            extra: Default::default(),
        }]),
        ..Default::default()
    };
    let mut stats = PlayStats::default();
    stats.tracks.insert(
        "/m/1.flac".into(),
        PlayStat {
            count: 5,
            last: 100,
            ..Default::default()
        },
    );

    assert_eq!(
        resolve_m3u_export_from(
            &albums,
            &collections,
            &stats,
            PlaylistExportTarget::Liked,
            1000
        )
        .unwrap()
        .1
        .len(),
        1
    );
    assert_eq!(
        resolve_m3u_export_from(
            &albums,
            &collections,
            &stats,
            PlaylistExportTarget::Custom(7),
            1000
        )
        .unwrap()
        .1
        .len(),
        2
    );
    let (name, smart_tracks) = resolve_m3u_export_from(
        &albums,
        &collections,
        &stats,
        PlaylistExportTarget::Smart(3),
        1000,
    )
    .unwrap();
    assert_eq!(name, "Frequent");
    assert_eq!(smart_tracks[0].id, "/m/1.flac");
    assert!(
        resolve_m3u_export_from(
            &albums,
            &collections,
            &stats,
            PlaylistExportTarget::Custom(999),
            1000
        )
        .is_err()
    );
}
