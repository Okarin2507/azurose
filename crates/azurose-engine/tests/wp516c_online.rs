//! WP5.16c: engine online commands end to end (GAP-B2 lyrics apply + cover guards, GAP-B3 artist
//! pictures, GAP-B4 create-from-preview) — no network: the searches and downloads are covered by
//! fixture unit tests, here only the local command/event/persistence paths run.

use std::path::{Path, PathBuf};
use std::time::Duration;

use azurose_core::artist_images::custom_artist_image_path;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::library as library_command;
use azurose_engine::protocol::command::lyrics as lyrics_command;
use azurose_engine::protocol::command::playlists as playlists_command;
use azurose_engine::protocol::event::EventKind;
use azurose_engine::protocol::types::LyricsSaveTarget;

#[path = "support/mock.rs"]
mod mock;

#[path = "support/harness.rs"]
mod harness;

/// A valid 1x1 red PNG (the smallest decodable image the artist/cover stores accept).
const PNG_1X1: [u8; 69] = [
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0,
    0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 0, 0, 3, 1,
    1, 0, 201, 254, 146, 239, 0, 0, 0, 0, 73, 73, 78, 68, 174, 66, 96, 130,
];

fn seed(dir: &Path) -> (PathBuf, String, String) {
    let music = dir.join("music");
    std::fs::create_dir_all(&music).expect("music dir");
    let track = music.join("song.flac");
    std::fs::write(&track, b"fake audio").expect("audio placeholder");
    let other = music.join("other.flac");
    std::fs::write(&other, b"fake audio").expect("audio placeholder");
    let track_id = track.to_string_lossy().into_owned();
    let other_id = other.to_string_lossy().into_owned();
    let json = serde_json::json!({
        "Album A": {
            "name": "Album A",
            "artist": "Artist A",
            "year": 2001,
            "addedAt": 1,
            "tracks": [
                {
                    "id": track_id,
                    "title": "Song One",
                    "artist": "Artist A",
                    "album": "Album A",
                    "filePath": track_id,
                    "duration": 60.0
                },
                {
                    "id": other_id,
                    "title": "Song Two",
                    "artist": "Artist A",
                    "album": "Album A",
                    "filePath": other_id,
                    "duration": 60.0
                }
            ]
        }
    });
    std::fs::write(
        dir.join("library.json"),
        serde_json::to_vec(&json).expect("library json"),
    )
    .expect("write library.json");
    (track, track_id, other_id)
}

/// Waits on an already-subscribed stream for the first event matching `pred`.
fn next_matching(
    stream: &mut azurose_engine::EventStream,
    pred: impl Fn(&EventKind) -> bool,
) -> EventKind {
    harness::block_on(async {
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let event = stream.recv().await.expect("event stream");
                if pred(&event.kind) {
                    return event.kind;
                }
            }
        })
        .await
        .expect("event within 10 s")
    })
}

fn notice_text(stream: &mut azurose_engine::EventStream, needle: &str) -> String {
    let found = next_matching(stream, |kind| {
        matches!(kind, EventKind::Engine(azurose_engine::protocol::event::engine::Event::Notice { text, .. }) if text.contains(needle))
    });
    let EventKind::Engine(azurose_engine::protocol::event::engine::Event::Notice { text, .. }) =
        found
    else {
        unreachable!()
    };
    text
}

#[test]
fn apply_lyrics_sidecar_and_cache_write_the_chosen_text() {
    let _guard = harness::lock_app_dir();
    let dir = harness::TempDir::new("wp516c-lyrics");
    let (track_path, track_id, _other_id) = seed(dir.path());
    let (engine, _handle) = harness::start(&dir, harness::base_settings());
    assert_eq!(
        harness::block_on(engine.snapshot())
            .expect("snapshot")
            .library
            .album_count,
        1
    );

    let mut stream = engine.subscribe();

    // Sidecar: beside the audio file, like the desktop picker.
    assert!(engine.send(Command::Lyrics(lyrics_command::Command::ApplyLyrics {
        track_id: track_id.clone(),
        text: "[00:01.00]hello".to_owned(),
        target: LyricsSaveTarget::Sidecar,
    })));
    let text = notice_text(&mut stream, "Lyrics saved");
    assert!(text.contains("LRC"), "{text}");
    let lrc = track_path.with_extension("lrc");
    assert_eq!(
        std::fs::read_to_string(&lrc).expect("sidecar written"),
        "[00:01.00]hello"
    );

    // Cache: the app-private lyrics_cache entry, keyed by track id (the mobile target).
    assert!(engine.send(Command::Lyrics(lyrics_command::Command::ApplyLyrics {
        track_id: track_id.clone(),
        text: "plain words".to_owned(),
        target: LyricsSaveTarget::Cache,
    })));
    let text = notice_text(&mut stream, "Lyrics saved");
    assert!(text.contains("CACHE"), "{text}");
    assert_eq!(
        azurose_core::LyricsLoader::load_raw_cached(&track_id).expect("cache written"),
        "plain words"
    );

    // Unknown track + sidecar: an error notice, nothing written.
    assert!(engine.send(Command::Lyrics(lyrics_command::Command::ApplyLyrics {
        track_id: "/music/gone.flac".to_owned(),
        text: "words".to_owned(),
        target: LyricsSaveTarget::Sidecar,
    })));
    let text = notice_text(&mut stream, "Lyrics not saved");
    assert!(text.contains("not found"), "{text}");

    harness::shutdown(&engine);
}

#[test]
fn artist_picture_change_query_and_reset_use_the_1_0_key() {
    let _guard = harness::lock_app_dir();
    let dir = harness::TempDir::new("wp516c-artist");
    let _paths = seed(dir.path());
    let image = dir.path().join("pic.png");
    std::fs::write(&image, PNG_1X1).expect("image fixture");
    let (engine, _handle) = harness::start(&dir, harness::base_settings());

    // No picture yet, by display name or by key.
    assert_eq!(
        harness::block_on(engine.artist_picture("Beyoncé".to_owned())).expect("query"),
        None
    );

    let mut stream = engine.subscribe();
    assert!(engine.send(Command::Library(
        library_command::Command::ChangeArtistPicture {
            artist_key: "Beyoncé".to_owned(),
            image_path: image.clone(),
        }
    )));
    let changed = next_matching(&mut stream, |kind| {
        matches!(
            kind,
            EventKind::Library(
                azurose_engine::protocol::event::library::Event::ArtistPictureChanged { .. }
            )
        )
    });
    let EventKind::Library(azurose_engine::protocol::event::library::Event::ArtistPictureChanged {
        artist_key,
        path,
        custom,
    }) = changed
    else {
        unreachable!()
    };
    assert_eq!(artist_key, "beyoncé", "the event carries the canonical 1.0 key");
    assert!(custom);
    let custom_path = custom_artist_image_path("beyoncé");
    assert_eq!(path, Some(custom_path.clone()));
    assert!(custom_path.is_file());

    // The path query resolves the same file for the display name and for the key.
    for input in ["Beyoncé", "beyoncé"] {
        let info = harness::block_on(engine.artist_picture(input.to_owned()))
            .expect("query")
            .expect("custom picture resolves");
        assert_eq!(info.artist_key, "beyoncé");
        assert!(info.custom);
    }

    // Reset removes the custom file and reports the (absent) automatic fallback.
    assert!(engine.send(Command::Library(
        library_command::Command::ResetArtistPicture {
            artist_key: "beyoncé".to_owned(),
        }
    )));
    let reset = next_matching(&mut stream, |kind| {
        matches!(
            kind,
            EventKind::Library(
                azurose_engine::protocol::event::library::Event::ArtistPictureChanged { .. }
            )
        )
    });
    let EventKind::Library(azurose_engine::protocol::event::library::Event::ArtistPictureChanged {
        path,
        custom,
        ..
    }) = reset
    else {
        unreachable!()
    };
    assert_eq!(path, None);
    assert!(!custom);
    assert!(!custom_path.exists());

    harness::shutdown(&engine);
}

#[test]
fn create_from_link_import_creates_the_playlist_and_rejects_empty_matches() {
    let _guard = harness::lock_app_dir();
    let dir = harness::TempDir::new("wp516c-link-import");
    let (_track, track_id, other_id) = seed(dir.path());
    let (engine, _handle) = harness::start(&dir, harness::base_settings());

    let mut stream = engine.subscribe();
    // Empty matches create nothing.
    assert!(engine.send(Command::Playlists(
        playlists_command::Command::CreatePlaylistFromLinkImport {
            name: "Road Trip".to_owned(),
            track_ids: Vec::new(),
        }
    )));
    let text = notice_text(&mut stream, "Import empty");
    assert!(text.contains("no tracks matched"), "{text}");
    let before = harness::block_on(engine.collections()).expect("collections");
    assert!(before.data.playlists.is_empty());

    // Matched ids (with a duplicate and an unknown id mixed in) create the playlist once, in
    // order, and announce Collections::Updated.
    assert!(engine.send(Command::Playlists(
        playlists_command::Command::CreatePlaylistFromLinkImport {
            name: "Road Trip".to_owned(),
            track_ids: vec![
                track_id.clone(),
                "/music/gone.flac".to_owned(),
                other_id.clone(),
                track_id.clone(),
            ],
        }
    )));
    let _ = next_matching(&mut stream, |kind| {
        matches!(
            kind,
            EventKind::Collections(azurose_engine::protocol::event::collections::Event::Updated)
        )
    });
    let after = harness::block_on(engine.collections()).expect("collections");
    assert_eq!(after.data.playlists.len(), 1);
    assert_eq!(after.data.playlists[0].name, "Road Trip");
    assert_eq!(
        after.data.playlists[0].track_ids,
        vec![track_id, other_id],
        "unknown ids dropped, duplicates removed, order kept"
    );

    harness::shutdown(&engine);
}

#[test]
fn cached_lyrics_survive_reload_current_without_a_sidecar() {
    let _guard = harness::lock_app_dir();
    let dir = harness::TempDir::new("wp516c-cached-reload");
    let (track_path, track_id, _other_id) = seed(dir.path());
    assert!(
        !track_path.with_extension("lrc").exists(),
        "no sidecar: only the cache can serve these lyrics"
    );
    let (engine, _handle) = harness::start(&dir, harness::base_settings());

    let playable = azurose_core::PlayableTrack::Local(azurose_core::Track {
        id: track_id.clone(),
        title: "Song One".to_owned(),
        artist: "Artist A".to_owned(),
        album: "Album A".to_owned(),
        duration: 60.0,
        file_path: track_path.to_string_lossy().into_owned(),
        ..azurose_core::Track::default()
    });

    let mut stream = engine.subscribe();
    harness::play(&engine, vec![playable]);
    assert!(engine.send(Command::Lyrics(lyrics_command::Command::ApplyLyrics {
        track_id: track_id.clone(),
        text: "[00:01.00]cached line".to_owned(),
        target: LyricsSaveTarget::Cache,
    })));

    // Drain until the save notice (the Applied handler emits Updated just before it).
    harness::block_on(async {
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let event = stream.recv().await.expect("event stream");
                if let EventKind::Engine(
                    azurose_engine::protocol::event::engine::Event::Notice { text, .. },
                ) = &event.kind
                    && text.contains("Lyrics saved")
                {
                    break;
                }
            }
        })
        .await
        .expect("save notice within 10 s")
    });

    // ReloadCurrent must re-read the cache, not fall back to sidecar/tag (which finds nothing).
    assert!(engine.send(Command::Lyrics(lyrics_command::Command::ReloadCurrent)));
    let reloaded = harness::block_on(async {
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let event = stream.recv().await.expect("event stream");
                if let EventKind::Lyrics(azurose_engine::protocol::event::lyrics::Event::Updated {
                    lyrics: Some(doc),
                    ..
                }) = &event.kind
                {
                    return doc.clone();
                }
            }
        })
        .await
        .expect("reloaded lyrics within 10 s")
    });
    assert_eq!(reloaded.source, "CACHE");
    assert_eq!(reloaded.lines.len(), 1);
    assert_eq!(reloaded.lines[0].text, "cached line");
    assert!(
        !track_path.with_extension("lrc").exists(),
        "still no sidecar: the cache served the reload"
    );

    harness::shutdown(&engine);
}

#[test]
fn set_album_cover_guards_reject_unknown_album_and_empty_urls_without_network() {
    let _guard = harness::lock_app_dir();
    let dir = harness::TempDir::new("wp516c-cover-guards");
    let _paths = seed(dir.path());
    let (engine, _handle) = harness::start(&dir, harness::base_settings());

    let mut stream = engine.subscribe();
    assert!(engine.send(Command::Library(
        library_command::Command::SetAlbumCoverFromUrls {
            album_key: "Nope\u{1f}Nobody".to_owned(),
            urls: vec!["https://example.invalid/cover.jpg".to_owned()],
        }
    )));
    let text = notice_text(&mut stream, "Cover not set");
    assert!(text.contains("album not found"), "{text}");

    assert!(engine.send(Command::Library(
        library_command::Command::SetAlbumCoverFromUrls {
            album_key: "Album A\u{1f}Artist A".to_owned(),
            urls: Vec::new(),
        }
    )));
    let text = notice_text(&mut stream, "Cover not set");
    assert!(text.contains("no image"), "{text}");

    harness::shutdown(&engine);
}
