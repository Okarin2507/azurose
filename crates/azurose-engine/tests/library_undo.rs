//! WP5.16a round 2: a library reload drops an undo slot only when the slot's snapshot references
//! tracks the new library lost. An additive scan keeps it; a prune withdraws it.
#[path = "support/harness.rs"]
mod harness;
#[path = "support/mock.rs"]
mod mock;
#[path = "support/wp516a.rs"]
mod support;

use std::path::Path;
use std::time::Duration;

use azurose_core::{PlayableTrack, Track};
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::engine as engine_command;
use azurose_engine::protocol::command::library;
use azurose_engine::protocol::command::transport;
use azurose_engine::protocol::event::EventKind;
use azurose_engine::protocol::query::QueueSection;
use azurose_engine::protocol::types::{QueueRef, QueueScope};

use harness::*;
use support::{
    queue_ids, wait_queue_changed, wait_snapshot, wait_undo_available, wait_undo_expired,
};

fn write_silence_wav(path: &Path) {
    let rate: u32 = 8_000;
    let data_len = rate * 2;
    let mut bytes = Vec::with_capacity(44 + data_len as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    bytes.resize(44 + data_len as usize, 0);
    std::fs::write(path, bytes).expect("write wav");
}

fn scanner_track(path: &Path) -> PlayableTrack {
    let id = path.to_string_lossy().into_owned();
    PlayableTrack::Local(Track {
        id: id.clone(),
        title: format!(
            "Track {}",
            path.file_name().unwrap_or_default().to_string_lossy()
        ),
        artist: "Artist".to_owned(),
        album: "Album".to_owned(),
        duration: 1.0,
        file_path: id,
        track_number: 1,
        disc_number: 1,
        codec: "WAV".to_owned(),
        sample_rate: 8_000,
        bits_per_sample: 16,
        channels: 1,
        bitrate_kbps: 0,
        ..Track::default()
    })
}

fn drain_startup_scan(engine: &azurose_engine::Engine) {
    // Startup always runs the cover-dedup pass and announces one ScanFinished.
    assert!(
        wait_for_event(
            engine,
            |kind| matches!(
                kind,
                EventKind::Library(
                    azurose_engine::protocol::event::library::Event::ScanFinished { .. }
                )
            ),
            Duration::from_secs(20)
        )
        .is_some(),
        "the startup scan did not finish"
    );
}

#[test]
fn an_additive_rescan_keeps_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-additive-rescan");
    let audio_dir = dir.path().join("audio");
    std::fs::create_dir_all(&audio_dir).expect("audio dir");
    let a = audio_dir.join("a.wav");
    let b = audio_dir.join("b.wav");
    write_silence_wav(&a);
    write_silence_wav(&b);
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    drain_startup_scan(&engine);
    assert!(
        engine.send(Command::Library(library::Command::ScanFolders(vec![
            audio_dir.clone()
        ])))
    );
    drain_startup_scan(&engine);
    wait_snapshot(&engine, "two scanned tracks", |snapshot| {
        snapshot.library.track_count == 2
    });
    play(&engine, vec![scanner_track(&a), scanner_track(&b)]);
    assert!(
        wait_for_call(
            &handle,
            |call| matches!(call, mock::Call::Load { .. }),
            Duration::from_secs(10)
        )
        .is_some()
    );
    wait_queue_changed(&engine);
    // Remove b but keep a playing: the live queue stays non-empty, so the old unconditional
    // reload drop would be exercised. The slot's snapshot still holds a and b.
    engine.send(Command::Transport(transport::Command::RemoveFromQueue(
        QueueRef::Source(1),
    )));
    let (token, _) = wait_undo_available(&engine);

    // An additive scan loads a third track; the slot's tracks all survive.
    let c = audio_dir.join("c.wav");
    write_silence_wav(&c);
    assert!(engine.send(Command::Library(library::Command::ScanFiles(vec![c]))));
    drain_startup_scan(&engine);
    wait_snapshot(&engine, "three scanned tracks", |snapshot| {
        snapshot.library.track_count == 3
    });
    assert!(
        engine.send(Command::Engine(engine_command::Command::Undo { token })),
        "an additive scan must keep the undo slot"
    );
    wait_snapshot(&engine, "the restored queue", |snapshot| {
        snapshot.queue.source.len == 2
    });
    assert_eq!(
        queue_ids(&engine, QueueSection::Source),
        [
            a.to_string_lossy().into_owned(),
            b.to_string_lossy().into_owned()
        ]
    );
    shutdown(&engine);
}

#[test]
fn a_prune_that_drops_a_slot_track_withdraws_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-prune-rescan");
    let audio_dir = dir.path().join("audio");
    std::fs::create_dir_all(&audio_dir).expect("audio dir");
    let a = audio_dir.join("a.wav");
    let b = audio_dir.join("b.wav");
    write_silence_wav(&a);
    write_silence_wav(&b);
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    drain_startup_scan(&engine);
    assert!(
        engine.send(Command::Library(library::Command::ScanFolders(vec![
            audio_dir.clone()
        ])))
    );
    drain_startup_scan(&engine);
    wait_snapshot(&engine, "two scanned tracks", |snapshot| {
        snapshot.library.track_count == 2
    });
    play(&engine, vec![scanner_track(&a), scanner_track(&b)]);
    assert!(
        wait_for_call(
            &handle,
            |call| matches!(call, mock::Call::Load { .. }),
            Duration::from_secs(10)
        )
        .is_some()
    );
    wait_queue_changed(&engine);
    engine.send(Command::Transport(transport::Command::ClearQueue(
        QueueScope::All,
    )));
    let (token, _) = wait_undo_available(&engine);

    // The prune finds b gone; the slot holds b and must be withdrawn.
    std::fs::remove_file(&b).expect("remove b");
    assert!(
        engine.send(Command::Library(library::Command::PruneMissing {
            roots: vec![audio_dir],
        }))
    );
    wait_undo_expired(&engine, token);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired(&engine, token);
    assert!(
        block_on(engine.snapshot())
            .expect("snapshot")
            .queue
            .source
            .len
            == 0,
        "the pruned track must not come back"
    );
    shutdown(&engine);
}

/// A purge that deletes a track the slot's snapshot holds withdraws the slot.
#[test]
fn an_album_purge_that_hits_the_slot_withdraws_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-purge");
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    let json = serde_json::json!({
        "Album": {
            "name": "Album",
            "artist": "Artist",
            "year": 2020,
            "addedAt": 1,
            "tracks": [{
                "id": "a",
                "title": "a",
                "artist": "Artist",
                "album": "Album",
                "filePath": "/music/a.flac",
                "duration": 180.0
            }]
        }
    });
    std::fs::write(
        dir.path().join("library.json"),
        serde_json::to_vec(&json).expect("json"),
    )
    .expect("write library");
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    drain_startup_scan(&engine);
    wait_snapshot(&engine, "the library track", |snapshot| {
        snapshot.library.track_count == 1
    });
    play(&engine, vec![scanner_track(Path::new("a"))]);
    assert!(
        wait_for_call(
            &handle,
            |call| matches!(call, mock::Call::Load { .. }),
            Duration::from_secs(10)
        )
        .is_some()
    );
    wait_queue_changed(&engine);
    engine.send(Command::Transport(transport::Command::ClearQueue(
        QueueScope::All,
    )));
    let (token, _) = wait_undo_available(&engine);
    assert!(
        engine.send(Command::Library(library::Command::DeleteAlbums(vec![(
            "Album".to_owned(),
            "Artist".to_owned()
        )])))
    );
    wait_undo_expired(&engine, token);
    assert!(engine.send(Command::Engine(engine_command::Command::Undo { token })));
    wait_undo_expired(&engine, token);
}

/// A playlist with stream/offline ids keeps its undo across an additive reload: the reload
/// removed no library track, even though those ids were never in the library.
#[test]
fn a_playlist_with_non_library_ids_survives_an_additive_reload() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-playlist-reload");
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    let cover_dir = azurose_core::CoverPaths::cover_dir();
    std::fs::create_dir_all(&cover_dir).expect("cover dir");
    let cover = cover_dir.join("native_pl_reload.jpg");
    std::fs::write(&cover, b"cover").expect("cover");
    azurose_core::CollectionsStore::save(&azurose_core::CollectionsData {
        playlists: vec![azurose_core::PlaylistData {
            id: 9,
            name: "Streams and drives".to_owned(),
            cover_art: Some(cover.to_string_lossy().into_owned()),
            track_ids: vec![
                "ytm:abcdefghijk".to_owned(),
                "/media/unplugged/track.flac".to_owned(),
            ],
            ..Default::default()
        }],
        ..Default::default()
    });
    let audio_dir = dir.path().join("audio");
    std::fs::create_dir_all(&audio_dir).expect("audio dir");
    let (engine, _handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    drain_startup_scan(&engine);
    assert!(engine.send(Command::Collections(
        azurose_engine::protocol::command::collections::Command::DeletePlaylist(9)
    )));
    let (token, _) = wait_undo_available(&engine);
    let new_track = audio_dir.join("new.wav");
    write_silence_wav(&new_track);
    assert!(
        engine.send(Command::Library(library::Command::ScanFiles(vec![
            new_track
        ])))
    );
    drain_startup_scan(&engine);
    wait_snapshot(&engine, "the additive scan", |snapshot| {
        snapshot.library.track_count == 1
    });
    assert!(
        engine.send(Command::Engine(engine_command::Command::Undo { token })),
        "a reload that removed nothing must keep the playlist undo"
    );
    assert!(
        wait_for_event(
            &engine,
            |kind| matches!(kind, EventKind::Collections(_)),
            Duration::from_secs(10)
        )
        .is_some()
    );
    let data = block_on(engine.collections()).expect("collections").data;
    let restored = data
        .playlists
        .iter()
        .find(|playlist| playlist.id == 9)
        .expect("the restored playlist");
    assert_eq!(restored.name, "Streams and drives");
    assert_eq!(
        restored.track_ids,
        ["ytm:abcdefghijk", "/media/unplugged/track.flac"]
    );
    assert!(cover.exists());
    shutdown(&engine);
}

/// Purging an album whose tracks are not in the undo snapshot keeps the slot.
#[test]
fn an_unrelated_album_purge_keeps_the_undo() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("undo-unrelated-purge");
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    let json = serde_json::json!({
        "Album A": {
            "name": "Album A",
            "artist": "A",
            "year": 2020,
            "addedAt": 1,
            "tracks": [{
                "id": "a",
                "title": "a",
                "artist": "A",
                "album": "Album A",
                "filePath": "/music/a.flac",
                "duration": 180.0
            }]
        },
        "Album B": {
            "name": "Album B",
            "artist": "B",
            "year": 2021,
            "addedAt": 2,
            "tracks": [{
                "id": "c",
                "title": "c",
                "artist": "B",
                "album": "Album B",
                "filePath": "/music/c.flac",
                "duration": 180.0
            }]
        }
    });
    std::fs::write(
        dir.path().join("library.json"),
        serde_json::to_vec(&json).expect("json"),
    )
    .expect("write library");
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    drain_startup_scan(&engine);
    wait_snapshot(&engine, "two library tracks", |snapshot| {
        snapshot.library.track_count == 2
    });
    play(&engine, vec![scanner_track(Path::new("a"))]);
    assert!(
        wait_for_call(
            &handle,
            |call| matches!(call, mock::Call::Load { .. }),
            Duration::from_secs(10)
        )
        .is_some()
    );
    wait_queue_changed(&engine);
    engine.send(Command::Transport(transport::Command::ClearQueue(
        QueueScope::All,
    )));
    let (token, _) = wait_undo_available(&engine);
    assert!(
        engine.send(Command::Library(library::Command::DeleteAlbums(vec![(
            "Album B".to_owned(),
            "B".to_owned()
        )])))
    );
    assert!(
        wait_for_event(
            &engine,
            |kind| matches!(
                kind,
                EventKind::Library(
                    azurose_engine::protocol::event::library::Event::AlbumsDeleteFinished
                )
            ),
            Duration::from_secs(10)
        )
        .is_some(),
        "the unrelated purge did not finish"
    );
    assert!(
        engine.send(Command::Engine(engine_command::Command::Undo { token })),
        "an unrelated purge must keep the undo slot"
    );
    wait_snapshot(&engine, "the restored queue", |snapshot| {
        snapshot.queue.source.len == 1
    });
    assert_eq!(queue_ids(&engine, QueueSection::Source), ["a".to_owned()]);
    shutdown(&engine);
}

/// WP5.6 review r1 (finding 3): a library reload's `CurrentChanged` carries the validated
/// album/artist keys, exactly like the initial `CurrentChanged`.
#[test]
fn a_library_reload_reannounces_the_current_track_with_route_keys() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("wp56-reload-keys");
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    let json = serde_json::json!({
        "Album": {
            "name": "Album",
            "artist": "Artist",
            "year": 2020,
            "addedAt": 1,
            "tracks": [{
                "id": "a",
                "title": "a",
                "artist": "Artist",
                "album": "Album",
                "filePath": "/music/a.flac",
                "duration": 180.0
            }]
        },
        "Other": {
            "name": "Other",
            "artist": "Artist",
            "year": 2021,
            "addedAt": 2,
            "tracks": [{
                "id": "b",
                "title": "b",
                "artist": "Artist",
                "album": "Other",
                "filePath": "/music/b.flac",
                "duration": 181.0
            }]
        }
    });
    std::fs::write(
        dir.path().join("library.json"),
        serde_json::to_vec(&json).expect("json"),
    )
    .expect("write library");
    let (engine, handle) = start_with_undo_window(&dir, base_settings(), Duration::from_secs(60));
    drain_startup_scan(&engine);
    wait_snapshot(&engine, "two library tracks", |snapshot| {
        snapshot.library.track_count == 2
    });
    play(&engine, vec![scanner_track(Path::new("a"))]);
    assert!(
        wait_for_call(
            &handle,
            |call| matches!(call, mock::Call::Load { .. }),
            Duration::from_secs(10),
        )
        .is_some()
    );

    let first = wait_for_event(
        &engine,
        |kind| {
            matches!(
                kind,
                EventKind::Transport(
                    azurose_engine::protocol::event::transport::Event::CurrentChanged { .. }
                )
            )
        },
        Duration::from_secs(10),
    )
    .expect("the initial CurrentChanged");
    assert_current_keys(first, "Album");

    // An additive scan reloads the library with queue reconciliation and re-announces the
    // current track (the `reload_library` emitter under review).
    let audio_dir = dir.path().join("audio");
    std::fs::create_dir_all(&audio_dir).expect("audio dir");
    let c = audio_dir.join("c.wav");
    write_silence_wav(&c);
    assert!(engine.send(Command::Library(library::Command::ScanFiles(vec![c]))));
    wait_snapshot(&engine, "the scanned track", |snapshot| {
        snapshot.library.track_count == 2
    });
    let reloaded = wait_for_event(
        &engine,
        |kind| {
            matches!(
                kind,
                EventKind::Transport(
                    azurose_engine::protocol::event::transport::Event::CurrentChanged { .. }
                )
            )
        },
        Duration::from_secs(10),
    )
    .expect("the reload CurrentChanged");
    assert_current_keys(reloaded, "Album");
    shutdown(&engine);
}

#[cfg(test)]
fn assert_current_keys(kind: EventKind, album: &str) {
    let EventKind::Transport(
        azurose_engine::protocol::event::transport::Event::CurrentChanged { track },
    ) = kind
    else {
        panic!("not a CurrentChanged event");
    };
    let track = track.expect("the current track");
    assert_eq!(
        track.album_key.as_deref(),
        Some(format!("{album}\u{1f}Artist").as_str())
    );
    assert_eq!(track.artist_key.as_deref(), Some("artist"));
}
