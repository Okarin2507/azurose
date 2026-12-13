//! Engine query tests for the host lookups added in WP4.1: `tracks_by_keys`, `album_tracks` and
//! the live `settings()` read. Same scratch-dir rules as `queries.rs`.

use azurose_core::AppSettings;
use azurose_engine::engine_start_in_dir;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::settings;
use azurose_engine::protocol::event::EventKind;

use mock::MockBackend;

#[path = "support/query_fixture.rs"]
mod fixture;
#[path = "support/mock.rs"]
mod mock;
use fixture::*;

#[test]
fn track_and_album_lookups_are_ordered_and_skip_unknown_keys() {
    let (_guard, dir) = app_dir("lookup");
    seed_library(&dir);
    let engine = start(&dir);
    assert_eq!(
        block_on(engine.snapshot())
            .expect("snapshot")
            .library
            .track_count,
        3
    );

    // Order follows the requested keys, unknown ids are skipped, and no `library.json` read is
    // involved (the feed the snapshot above proves is loaded answers this).
    let keys = vec![
        "/m/two/01.flac".to_owned(),
        "/m/missing.flac".to_owned(),
        "/m/one/02.flac".to_owned(),
    ];
    let tracks = block_on(engine.tracks_by_keys(&keys)).expect("tracks by keys");
    assert_eq!(
        tracks
            .iter()
            .map(|track| track.title().to_owned())
            .collect::<Vec<_>>(),
        ["So What", "Alpha"]
    );
    assert!(
        block_on(engine.tracks_by_keys(&[]))
            .expect("empty lookup")
            .is_empty()
    );

    // An album lookup keeps the stored track order and an unknown key is empty, not an error.
    let album = block_on(engine.album_tracks("Album One\u{1f}Ado")).expect("album tracks");
    assert_eq!(
        album
            .iter()
            .map(|track| track.title().to_owned())
            .collect::<Vec<_>>(),
        ["Zebra", "Alpha"]
    );
    assert!(
        block_on(engine.album_tracks("Nope\u{1f}Nobody"))
            .expect("unknown album")
            .is_empty()
    );
}

#[test]
fn the_settings_query_returns_the_live_values_and_unknown_keys() {
    let (_guard, dir) = app_dir("settings-query");
    let mut seeded = AppSettings {
        sidebar_visible: false,
        accent_from_cover: true,
        ..AppSettings::default()
    };
    seeded.extra.insert(
        "FutureKey".to_owned(),
        serde_json::json!({"nested": [1, 2, 3]}),
    );
    seeded.save();

    let (backend, _handle) = MockBackend::new();
    let engine = engine_start_in_dir(dir.path().to_path_buf(), Box::new(backend));

    // The query reads the coordinator's authoritative copy, not `native-settings.json`.
    let live = block_on(engine.settings()).expect("settings query");
    assert!(!live.sidebar_visible);
    assert!(live.accent_from_cover);
    assert_eq!(
        live.extra.get("FutureKey"),
        Some(&serde_json::json!({"nested": [1, 2, 3]})),
        "unknown keys from a newer build survive the query"
    );

    // A save is visible to the query as soon as the actor applied it, before the asynchronous
    // file write lands. The save carries no `extra`; the coordinator keeps the stored key.
    let saved_event = wait_after(
        &engine,
        || {
            assert!(
                engine.send(Command::Settings(settings::Command::Update(Box::new(
                    AppSettings {
                        sidebar_visible: true,
                        accent_from_cover: false,
                        ..AppSettings::default()
                    }
                ))))
            );
        },
        |kind| matches!(kind, EventKind::Settings(_)),
    );
    assert!(matches!(
        saved_event,
        EventKind::Settings(azurose_engine::protocol::event::settings::Event::Saved(_))
    ));

    let saved = block_on(engine.settings()).expect("settings query after save");
    assert!(saved.sidebar_visible);
    assert!(!saved.accent_from_cover);
    assert_eq!(
        saved.extra.get("FutureKey"),
        Some(&serde_json::json!({"nested": [1, 2, 3]})),
        "a save from this build keeps a newer build's unknown key"
    );
}
