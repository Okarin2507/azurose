//! WP5.16a playlist-delete undo: exact restore, cover retention and invalidation.
//!
//! Separate from the queue tests (and therefore its own test binary) to keep both files under the
//! §3.8 600-line soft limit. The process-global app dir still serialises on the harness lock and
//! only ever points at a scratch tempdir.
#[path = "support/harness.rs"]
mod harness;
#[path = "support/mock.rs"]
mod mock;
#[path = "support/wp516a.rs"]
mod support;

use azurose_core::{CollectionsData, CollectionsStore, CoverPaths, PlaylistData};
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::collections as collections_command;
use azurose_engine::protocol::command::engine as engine_command;

use harness::*;
use support::{
    wait_collections_updated, wait_undo_available, wait_undo_expired, wait_undo_expired_fast,
};

#[test]
fn a_deleted_playlist_comes_back_byte_identically_with_its_cover() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-playlist");
    CoverPaths::set_app_dir(dir.path().to_path_buf());
    let cover_dir = CoverPaths::cover_dir();
    std::fs::create_dir_all(&cover_dir).expect("create cover dir");
    let cover = cover_dir.join("native_pl_test.jpg");
    std::fs::write(&cover, b"synthetic cover bytes").expect("write cover");
    let cover_url = cover.to_string_lossy().into_owned();
    let seeded = CollectionsData {
        playlists: vec![
            PlaylistData {
                id: 1,
                name: "Keep".to_owned(),
                cover_art: None,
                track_ids: vec!["/m/keep.flac".to_owned()],
                ..PlaylistData::default()
            },
            PlaylistData {
                id: 2,
                name: "Gone".to_owned(),
                cover_art: Some(cover_url),
                track_ids: vec!["/m/one.flac".to_owned(), "/m/two.flac".to_owned()],
                ..PlaylistData::default()
            },
        ],
        ..CollectionsData::default()
    };
    CollectionsStore::save(&seeded);
    let (engine, _handle) = start(&dir, base_settings());
    wait_collections_updated(&engine);
    let before = block_on(engine.collections()).expect("collections").data;

    engine.send(Command::Collections(
        collections_command::Command::DeletePlaylist(2),
    ));
    wait_collections_updated(&engine);
    let (token, _) = wait_undo_available(&engine);
    assert_eq!(
        block_on(engine.collections())
            .expect("collections")
            .data
            .playlists
            .len(),
        1
    );
    assert!(cover.exists(), "the cover is kept for the undo window");

    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_collections_updated(&engine);
    let after = block_on(engine.collections()).expect("collections").data;
    assert_eq!(after.playlists, before.playlists);
    assert_eq!(after.liked, before.liked);
    assert_eq!(after.smart, before.smart);
    assert_eq!(after.playlists[1].id, 2);
    assert_eq!(after.playlists[1].name, "Gone");
    assert_eq!(after.playlists[1].track_ids, ["/m/one.flac", "/m/two.flac"]);
    assert!(cover.exists());

    shutdown(&engine);
    let bytes = std::fs::read(CollectionsStore::file_path()).expect("collections file");
    assert_eq!(
        bytes,
        serde_json::to_vec_pretty(&before).expect("serialize the pre-delete data"),
        "the on-disk format must round-trip exactly"
    );
}

#[test]
fn an_expired_playlist_undo_releases_its_cover() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-cover-expiry");
    CoverPaths::set_app_dir(dir.path().to_path_buf());
    let cover_dir = CoverPaths::cover_dir();
    std::fs::create_dir_all(&cover_dir).expect("create cover dir");
    let cover = cover_dir.join("native_pl_expiring.jpg");
    std::fs::write(&cover, b"synthetic cover bytes").expect("write cover");
    CollectionsStore::save(&CollectionsData {
        playlists: vec![PlaylistData {
            id: 7,
            name: "Expiring".to_owned(),
            cover_art: Some(cover.to_string_lossy().into_owned()),
            ..PlaylistData::default()
        }],
        ..CollectionsData::default()
    });
    let (engine, _handle) =
        start_with_undo_window(&dir, base_settings(), std::time::Duration::from_millis(150));
    wait_collections_updated(&engine);
    engine.send(Command::Collections(
        collections_command::Command::DeletePlaylist(7),
    ));
    let (token, _) = wait_undo_available(&engine);
    wait_undo_expired(&engine, token);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while cover.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert!(
        !cover.exists(),
        "a dropped undo slot must release the deleted playlist's cover"
    );
}

#[test]
fn a_later_collections_edit_invalidates_a_playlist_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-playlist-invalidated");
    CoverPaths::set_app_dir(dir.path().to_path_buf());
    CollectionsStore::save(&CollectionsData {
        playlists: vec![PlaylistData {
            id: 3,
            name: "Gone".to_owned(),
            ..PlaylistData::default()
        }],
        ..CollectionsData::default()
    });
    let (engine, _handle) = start(&dir, base_settings());
    wait_collections_updated(&engine);
    engine.send(Command::Collections(
        collections_command::Command::DeletePlaylist(3),
    ));
    wait_collections_updated(&engine);
    let (token, _) = wait_undo_available(&engine);

    // Liking a track changes the collections generation: the playlist undo must be refused.
    engine.send(Command::Collections(
        collections_command::Command::ToggleLike("/m/x.flac".to_owned()),
    ));
    wait_collections_updated(&engine);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired(&engine, token);
    let data = block_on(engine.collections()).expect("collections").data;
    assert!(
        data.playlists.is_empty(),
        "the stale undo must not resurrect it"
    );
    assert_eq!(data.liked, ["/m/x.flac"]);
}

#[test]
fn a_newer_delete_with_the_same_cover_keeps_it() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-shared-cover-slot");
    CoverPaths::set_app_dir(dir.path().to_path_buf());
    let cover_dir = CoverPaths::cover_dir();
    std::fs::create_dir_all(&cover_dir).expect("create cover dir");
    let cover = cover_dir.join("native_pl_shared_slot.jpg");
    std::fs::write(&cover, b"synthetic shared cover").expect("write cover");
    let cover_url = cover.to_string_lossy().into_owned();
    let playlist = |id: i64, name: &str| PlaylistData {
        id,
        name: name.to_owned(),
        cover_art: Some(cover_url.clone()),
        ..PlaylistData::default()
    };
    CollectionsStore::save(&CollectionsData {
        playlists: vec![playlist(1, "First"), playlist(2, "Second")],
        ..CollectionsData::default()
    });
    let (engine, _handle) = start(&dir, base_settings());
    wait_collections_updated(&engine);

    engine.send(Command::Collections(
        collections_command::Command::DeletePlaylist(1),
    ));
    let (first, _) = wait_undo_available(&engine);
    // The second delete replaces the slot. Releasing the first slot must not collect the cover
    // the second slot still holds.
    engine.send(Command::Collections(
        collections_command::Command::DeletePlaylist(2),
    ));
    let (second, _) = wait_undo_available(&engine);
    assert_ne!(first, second);
    std::thread::sleep(std::time::Duration::from_millis(250));
    assert!(
        cover.exists(),
        "the replacement slot still needs the shared cover"
    );
    assert!(engine.send(Command::Engine(engine_command::Command::Undo {
        token: second
    })));
    wait_collections_updated(&engine);
    let data = block_on(engine.collections()).expect("collections").data;
    let restored = data
        .playlists
        .iter()
        .find(|playlist| playlist.id == 2)
        .expect("the second playlist");
    assert_eq!(restored.name, "Second");
    assert_eq!(restored.cover_art.as_deref(), Some(cover_url.as_str()));
    assert!(cover.exists());
}

#[test]
fn a_backup_restore_withdraws_the_playlist_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-backup-restore");
    CoverPaths::set_app_dir(dir.path().to_path_buf());
    CollectionsStore::save(&CollectionsData {
        playlists: vec![PlaylistData {
            id: 9,
            name: "Backed up".to_owned(),
            track_ids: vec!["/m/backed.flac".to_owned()],
            ..PlaylistData::default()
        }],
        ..CollectionsData::default()
    });
    let (engine, _handle) =
        start_with_undo_window(&dir, base_settings(), std::time::Duration::from_secs(60));
    wait_collections_updated(&engine);
    let backup = dir.path().join("collections.zip");
    engine.send(Command::Playlists(
        azurose_engine::protocol::command::playlists::Command::ExportCollectionsZip {
            dest: backup.clone(),
        },
    ));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !backup.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(backup.exists(), "the collections backup was not written");

    engine.send(Command::Collections(
        collections_command::Command::DeletePlaylist(9),
    ));
    let (token, _) = wait_undo_available(&engine);
    engine.send(Command::Playlists(
        azurose_engine::protocol::command::playlists::Command::ImportCollectionsZip {
            path: backup,
            replace: true,
        },
    ));
    wait_undo_expired_fast(&engine, token);
    assert!(
        engine.send(Command::Engine(engine_command::Command::Undo { token })),
        "the import already applied the backup; the stale undo is refused"
    );
    wait_undo_expired_fast(&engine, token);
    let data = block_on(engine.collections()).expect("collections").data;
    assert!(
        data.playlists.iter().any(|playlist| playlist.id == 9),
        "the backup restored the playlist"
    );
}

fn smart(id: i64, name: &str) -> azurose_core::SmartPlaylistData {
    azurose_core::SmartPlaylistData {
        id,
        name: name.to_owned(),
        rules: vec![azurose_core::SmartRule {
            field: "artist".to_owned(),
            op: "contains".to_owned(),
            value: name.to_owned(),
        }],
        ..azurose_core::SmartPlaylistData::default()
    }
}

#[test]
fn a_deleted_smart_playlist_comes_back_in_place() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-smart-playlist");
    CoverPaths::set_app_dir(dir.path().to_path_buf());
    CollectionsStore::save(&CollectionsData {
        smart: Some(vec![smart(101, "First"), smart(102, "Gone"), smart(103, "Last")]),
        ..CollectionsData::default()
    });
    let (engine, _handle) = start(&dir, base_settings());
    wait_collections_updated(&engine);
    let before = block_on(engine.collections()).expect("collections").data;
    let smart_before = before.smart.clone().expect("smart playlists");
    let gone_at = smart_before
        .iter()
        .position(|sp| sp.id == 102)
        .expect("seeded smart playlist");

    engine.send(Command::Collections(
        collections_command::Command::DeleteSmartPlaylist(102),
    ));
    wait_collections_updated(&engine);
    let (token, kind) = wait_undo_available(&engine);
    assert_eq!(kind, azurose_engine::protocol::types::UndoKind::DeletePlaylist);
    let during = block_on(engine.collections()).expect("collections").data;
    assert!(!during.smart.unwrap_or_default().iter().any(|sp| sp.id == 102));

    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_collections_updated(&engine);
    let after = block_on(engine.collections()).expect("collections").data;
    assert_eq!(after.smart, before.smart, "same playlist, same position");
    assert_eq!(after.smart.as_ref().unwrap()[gone_at].id, 102);
    assert_eq!(after.playlists, before.playlists);

    shutdown(&engine);
    let bytes = std::fs::read(CollectionsStore::file_path()).expect("collections file");
    assert_eq!(
        bytes,
        serde_json::to_vec_pretty(&before).expect("serialize the pre-delete data"),
        "the on-disk format must round-trip exactly"
    );
}

#[test]
fn a_later_collections_edit_invalidates_a_smart_playlist_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-smart-invalidated");
    CoverPaths::set_app_dir(dir.path().to_path_buf());
    CollectionsStore::save(&CollectionsData {
        smart: Some(vec![smart(201, "Gone")]),
        ..CollectionsData::default()
    });
    let (engine, _handle) =
        start_with_undo_window(&dir, base_settings(), std::time::Duration::from_secs(60));
    wait_collections_updated(&engine);
    engine.send(Command::Collections(
        collections_command::Command::DeleteSmartPlaylist(201),
    ));
    let (token, _) = wait_undo_available(&engine);
    engine.send(Command::Collections(
        collections_command::Command::SaveSmartPlaylist(smart(0, "New")),
    ));
    wait_undo_expired_fast(&engine, token);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired_fast(&engine, token);
    let data = block_on(engine.collections()).expect("collections").data;
    assert!(
        !data.smart.unwrap_or_default().iter().any(|sp| sp.id == 201),
        "a stale smart-playlist undo is refused"
    );
}

#[test]
fn a_backup_restore_withdraws_the_smart_playlist_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-smart-backup");
    CoverPaths::set_app_dir(dir.path().to_path_buf());
    CollectionsStore::save(&CollectionsData {
        smart: Some(vec![smart(301, "Backed up")]),
        ..CollectionsData::default()
    });
    let (engine, _handle) =
        start_with_undo_window(&dir, base_settings(), std::time::Duration::from_secs(60));
    wait_collections_updated(&engine);
    let backup = dir.path().join("collections.zip");
    engine.send(Command::Playlists(
        azurose_engine::protocol::command::playlists::Command::ExportCollectionsZip {
            dest: backup.clone(),
        },
    ));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !backup.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(backup.exists(), "the collections backup was not written");
    engine.send(Command::Collections(
        collections_command::Command::DeleteSmartPlaylist(301),
    ));
    let (token, _) = wait_undo_available(&engine);
    engine.send(Command::Playlists(
        azurose_engine::protocol::command::playlists::Command::ImportCollectionsZip {
            path: backup,
            replace: true,
        },
    ));
    wait_undo_expired_fast(&engine, token);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired_fast(&engine, token);
    let data = block_on(engine.collections()).expect("collections").data;
    let restored = data.smart.unwrap_or_default();
    assert_eq!(
        restored.iter().filter(|sp| sp.id == 301).count(),
        1,
        "the backup restored the smart playlist once; the stale undo added no copy"
    );
}
