//! One end-to-end run of the bridge against the process-wide engine.

use std::path::PathBuf;

use azurose_core::AppSettings;
use azurose_engine::protocol::event::EventKind as EngineEventKind;

use super::{
    APP_DIR_LOCK, TempDir, block_on, running_snapshot, seed_library, seed_settings, wait_for,
    wait_for_event,
};
use crate::api::engine::{self, BridgeBackend, BridgeErrorCode};
use crate::api::event::{BridgeEvent, BridgeEventKind};
use crate::api::library::{
    self, AlbumFilter, ArtistFilter, TrackFilter, TrackScopeDto, TrackScopeKind,
};
use crate::api::player::{self, EngineCommand, QueueSectionDto};
use crate::api::{peq, playlists, settings, stats, theme};

use azurose_engine::protocol::query::LibrarySort;

#[test]
fn bridge_end_to_end() {
    let _guard = APP_DIR_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let dir = TempDir::new("e2e");
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    seed_library(dir.path());
    seed_settings(dir.path());

    // init: the test switch keeps libmpv and the desktop platform out of the test.
    let info = engine::init(
        Some(dir.path().to_string_lossy().into_owned()),
        true,
        Vec::new(),
    )
    .expect("init");
    assert_eq!(info.backend, BridgeBackend::Silent);
    assert!(!info.reused, "the first init creates the engine");
    assert_eq!(PathBuf::from(&info.app_dir), dir.path());

    let again = engine::init(None, true, Vec::new()).expect("second init");
    assert!(again.reused, "a second init returns the running engine");

    let running = engine::engine().expect("engine handle");
    let mut stream = running.subscribe();

    // The coordinator loads library.json on startup and announces it.
    wait_for(&mut stream, |kind| {
        matches!(kind, EngineEventKind::Library(_))
    });
    let snapshot = block_on(engine::snapshot()).expect("snapshot");
    assert_eq!(snapshot.library_meta.album_count, 3);
    assert_eq!(snapshot.library_meta.track_count, 603);
    assert!(snapshot.library_meta.generation > 0);
    assert!(!snapshot.playback.playing);
    assert_eq!(snapshot.audio.volume, 0.6, "the seeded volume is live");
    // The platform/audio slice a late attach needs; `NullPlatform`/`SilentBackend` report none.
    assert!(snapshot.devices.is_empty());
    assert_eq!(snapshot.direct_status.audio_device, "auto");
    assert_eq!(snapshot.stream_info, None);
    assert_eq!(snapshot.system_dark, None);
    assert_eq!(snapshot.tray_available, None);
    assert_eq!(snapshot.accent, None);

    // The stream items are self-describing: `kind` decides, never a `seq == 0` sentinel. A resync
    // marker carries the fresh snapshot and the skipped count.
    let raw = running_snapshot(&running);
    let resync = BridgeEvent::resync(7, &raw);
    assert_eq!(resync.kind, BridgeEventKind::Resync);
    assert_eq!(resync.seq, raw.seq);
    assert!(resync.snapshot.is_some());
    assert_eq!(resync.resync_skipped, Some(7));

    // A paged query: the grid page and the album's track list.
    let albums =
        block_on(library::albums_page(LibrarySort::AddedDesc, AlbumFilter::all(), 0, 10)).expect("albums page");
    assert_eq!(albums.total, 3);
    assert_eq!(albums.items.len(), 3);
    let album = albums
        .items
        .iter()
        .find(|album| album.name == "Album One")
        .expect("Album One")
        .clone();
    assert!(album.key.contains('\u{1f}'), "key is opaque, not the name");
    assert_eq!(album.track_count, 2);

    let tracks = block_on(library::tracks_page(
        TrackScopeDto {
            kind: TrackScopeKind::Album,
            key: Some(album.key.clone()),
            ..TrackScopeDto::default()
        },
        LibrarySort::NameAsc,
        TrackFilter::all(),
        0,
        10,
    ))
    .expect("tracks page");
    assert_eq!(tracks.total, 2);
    assert_eq!(tracks.items[0].title, "Alpha");

    // The bridge caps a page even when a caller asks for the whole library.
    let capped = block_on(library::tracks_page(
        TrackScopeDto {
            kind: TrackScopeKind::All,
            ..TrackScopeDto::default()
        },
        LibrarySort::NameAsc,
        TrackFilter::all(),
        0,
        10_000,
    ))
    .expect("capped track page");
    assert_eq!(capped.total, 603);
    assert_eq!(
        capped.items.len(),
        usize::try_from(engine::MAX_PAGE_ROWS).expect("cap fits usize")
    );

    // GAP-Q1: text and chip filters reach the engine through the bridge.
    let filtered_albums = block_on(library::albums_page(
        LibrarySort::NameAsc,
        AlbumFilter {
            text: Some("album one".to_owned()),
            ..AlbumFilter::all()
        },
        0,
        10,
    ))
    .expect("filtered albums page");
    assert_eq!(filtered_albums.total, 1);
    assert_eq!(filtered_albums.items[0].name, "Album One");
    let filtered_artists = block_on(library::artists_page(
        LibrarySort::NameAsc,
        ArtistFilter {
            text: Some("mil".to_owned()),
        },
        0,
        10,
    ))
    .expect("filtered artists page");
    assert_eq!(filtered_artists.total, 1);
    assert_eq!(filtered_artists.items[0].name, "Miles");
    let filtered_tracks = block_on(library::tracks_page(
        TrackScopeDto {
            kind: TrackScopeKind::All,
            ..TrackScopeDto::default()
        },
        LibrarySort::NameAsc,
        TrackFilter {
            text: Some("so what".to_owned()),
            ..TrackFilter::all()
        },
        0,
        10,
    ))
    .expect("filtered tracks page");
    assert_eq!(filtered_tracks.total, 1);
    assert_eq!(filtered_tracks.items[0].title, "So What");
    assert_eq!(filtered_tracks.items[0].year, 1959);
    assert_eq!(filtered_tracks.items[0].added_at, 2);

    let hits = block_on(library::search("Zebra".to_owned())).expect("search");
    assert_eq!(hits.tracks.len(), 1);
    assert_eq!(hits.tracks[0].key, "/m/one/01.flac");

    // A send/event round-trip: playing the album moves the current track.
    block_on(player::play_album(album.key.clone(), None, None)).expect("play_album");
    let current = wait_for(&mut stream, |kind| {
        matches!(
            kind,
            EngineEventKind::Transport(
                azurose_engine::protocol::event::transport::Event::CurrentChanged { .. }
            )
        )
    });
    let EngineEventKind::Transport(
        azurose_engine::protocol::event::transport::Event::CurrentChanged { track },
    ) = current
    else {
        unreachable!()
    };
    assert_eq!(track.expect("a current track").key, "/m/one/01.flac");

    // An album start is a stored-order index, not an id lookup: index 1 is the second track.
    block_on(player::play_album(album.key.clone(), Some(1), None)).expect("play_album start");
    wait_for(&mut stream, |kind| {
        matches!(
            kind,
            EngineEventKind::Transport(
                azurose_engine::protocol::event::transport::Event::CurrentChanged { .. }
            )
        )
    });
    let album_start = block_on(engine::snapshot()).expect("snapshot");
    assert_eq!(
        album_start.queue.current,
        Some(player::QueueRefDto {
            section: QueueSectionDto::Source,
            index: 1,
        })
    );
    assert_eq!(
        album_start.playback.current.map(|track| track.key),
        Some("/m/one/02.flac".to_owned())
    );

    player::send(EngineCommand::TogglePlayPause).expect("toggle");
    wait_for(&mut stream, |kind| {
        matches!(
            kind,
            EngineEventKind::Transport(
                azurose_engine::protocol::event::transport::Event::PlaybackState {
                    playing: true,
                    ..
                }
            )
        )
    });

    // `start` is an index into the sent ids and is remapped after missing ids are skipped:
    // index 2 is `/m/one/02.flac`, which survives at position 1.
    block_on(player::play_source(
        azurose_engine::protocol::types::SourceDescriptor::default(),
        vec![
            "/m/one/01.flac".to_owned(),
            "/missing.flac".to_owned(),
            "/m/one/02.flac".to_owned(),
        ],
        Some(2),
        None,
    ))
    .expect("play_source with a remapped start");
    let queue = block_on(library::queue_page(QueueSectionDto::Source, 0, 10)).expect("queue page");
    assert_eq!(queue.total, 2);
    assert_eq!(queue.items[0].track.key, "/m/one/01.flac");
    assert_eq!(
        block_on(engine::snapshot())
            .expect("snapshot")
            .playback
            .current
            .map(|track| track.key),
        Some("/m/one/02.flac".to_owned()),
        "the start id was remapped to the surviving track"
    );

    // A repeated id starts at the occurrence the caller named, not at its first match: index 2
    // is the second copy of track one, so the queue cursor is 2 (the old first-match remap
    // started at 0).
    block_on(player::play_source(
        azurose_engine::protocol::types::SourceDescriptor::default(),
        vec![
            "/m/one/01.flac".to_owned(),
            "/m/one/02.flac".to_owned(),
            "/m/one/01.flac".to_owned(),
            "/m/one/02.flac".to_owned(),
        ],
        Some(2),
        None,
    ))
    .expect("play_source with a repeated id");
    // A previous play leaves its CurrentChanged unread; poll the snapshot for the state this
    // play must reach instead of matching the next event (the pre-existing end-to-end flake).
    let snapshot = super::end_to_end_scopes::wait_for_snapshot(&running, |snapshot| {
        snapshot.queue.current
            == Some(azurose_engine::protocol::types::QueueRef::Source(2))
            && snapshot.playback.current.as_ref().is_some_and(|track| {
                track.key == "/m/one/01.flac"
            })
    });
    assert_eq!(snapshot.queue.source.len, 4);
    assert_eq!(
        snapshot.queue.current,
        Some(azurose_engine::protocol::types::QueueRef::Source(2)),
        "a repeated id starts at the requested occurrence"
    );
    assert_eq!(
        snapshot.playback.current.map(|track| track.key),
        Some("/m/one/01.flac".to_owned())
    );

    // A missing id before the requested occurrence shifts the resolved position instead of
    // hiding the occurrence: index 2 is still the second copy of track one.
    block_on(player::play_source(
        azurose_engine::protocol::types::SourceDescriptor::default(),
        vec![
            "/m/one/01.flac".to_owned(),
            "/missing.flac".to_owned(),
            "/m/one/01.flac".to_owned(),
            "/m/one/02.flac".to_owned(),
        ],
        Some(2),
        None,
    ))
    .expect("play_source with a repeated id after a missing id");
    let snapshot = super::end_to_end_scopes::wait_for_snapshot(&running, |snapshot| {
        snapshot.queue.source.len == 3
            && snapshot.queue.current
                == Some(azurose_engine::protocol::types::QueueRef::Source(1))
            && snapshot.playback.current.as_ref().is_some_and(|track| {
                track.key == "/m/one/01.flac"
            })
    });
    assert_eq!(snapshot.queue.source.len, 3);
    assert_eq!(
        snapshot.queue.current,
        Some(azurose_engine::protocol::types::QueueRef::Source(1)),
        "the missing id consumed no resolved slot; the second occurrence is at 1"
    );
    assert_eq!(
        snapshot.playback.current.map(|track| track.key),
        Some("/m/one/01.flac".to_owned())
    );

    // A start id that is gone is an error, never a silent jump to a neighbour.
    let gone = block_on(player::play_source(
        azurose_engine::protocol::types::SourceDescriptor::default(),
        vec!["/m/one/01.flac".to_owned(), "/missing.flac".to_owned()],
        Some(1),
        None,
    ));
    assert_eq!(
        gone.expect_err("the start id is missing").code,
        BridgeErrorCode::NothingToPlay
    );
    let past = block_on(player::play_source(
        azurose_engine::protocol::types::SourceDescriptor::default(),
        vec!["/m/one/01.flac".to_owned()],
        Some(3),
        None,
    ));
    assert_eq!(
        past.expect_err("the start index is past the end").code,
        BridgeErrorCode::InvalidArgument
    );

    // Volume is engine-owned and lives in the snapshot/event, not in the settings cache.
    player::set_volume(0.25).expect("set volume");
    wait_for(&mut stream, |kind| {
        matches!(
            kind,
            EngineEventKind::Audio(azurose_engine::protocol::event::audio::Event::VolumeChanged {
                volume,
                ..
            }) if (*volume - 0.25).abs() < 1e-9
        )
    });
    assert_eq!(
        block_on(engine::snapshot()).expect("snapshot").audio.volume,
        0.25
    );

    // Collections/stats reads are small, typed payloads; stats are paged.
    let collections = block_on(playlists::collections()).expect("collections");
    assert!(collections.data.playlists.is_empty());
    let stats_page = block_on(stats::stats(0, 10)).expect("stats");
    assert!(stats_page.items.is_empty());
    assert_eq!(stats_page.total, 0);
    assert_eq!(
        block_on(stats::recap(9999)).expect("recap"),
        None,
        "a recap that was never computed is None, not an error"
    );

    // Settings: read, save one field, and the saved event carries the merged values. The read
    // goes through the coordinator, so this process does not need to have seen an event first.
    let current = block_on(settings::settings()).expect("settings");
    let mut changed = current.clone();
    changed.accent_from_cover = false;
    changed.sidebar_visible = false;
    // Engine-owned fields stay authoritative over a stale UI copy; volume goes through
    // `set_volume`, not a settings save.
    changed.volume = 0.9;
    settings::save_settings(changed).expect("save settings");
    let event = wait_for_event(&mut stream, |kind| {
        matches!(kind, EngineEventKind::Settings(_))
    });
    // The event path is what the Dart projection store folds: it must carry the saved values.
    let bridge_event = BridgeEvent::from(event);
    let from_event = bridge_event
        .settings
        .expect("a settings event")
        .settings
        .expect("the saved values");
    assert!(!from_event.accent_from_cover);
    assert!(!from_event.sidebar_visible);
    assert_eq!(from_event.volume, 0.25, "volume is engine-owned");
    let saved = block_on(settings::settings()).expect("reloaded settings");
    assert!(!saved.accent_from_cover);
    assert!(!saved.sidebar_visible);
    assert_eq!(saved.volume, 0.25, "volume is engine-owned");
    // The DTO carries no PEQ profiles; the engine keeps them across a save.
    assert_eq!(
        block_on(peq::peq_profiles()).expect("profiles").len(),
        1
    );
    assert_eq!(
        block_on(peq::peq_profile_names()).expect("names"),
        ["My room"]
    );

    assert_eq!(
        block_on(theme::color_preferences()).expect("preferences"),
        theme::ColorPreferences {
            accent_from_cover: false,
            color_scheme: azurose_core::ColorSchemePref::System,
        }
    );

    // Unknown track ids are an error, not a silent no-op.
    let missing = block_on(player::play_source(
        azurose_engine::protocol::types::SourceDescriptor::default(),
        vec!["/missing.flac".to_owned()],
        None,
        None,
    ));
    assert_eq!(
        missing.expect_err("nothing to play").code,
        BridgeErrorCode::NothingToPlay
    );
    let empty = block_on(player::play_source(
        azurose_engine::protocol::types::SourceDescriptor::default(),
        Vec::new(),
        None,
        None,
    ));
    assert_eq!(
        empty.expect_err("nothing to play").code,
        BridgeErrorCode::NothingToPlay
    );

    // WP5.16a: an album key is resolved to PlayableTracks in Rust; only the opaque key crosses.
    block_on(player::insert_play_next_album(album.key.clone())).expect("play next album");
    wait_for(&mut stream, |kind| {
        matches!(
            kind,
            EngineEventKind::Transport(
                azurose_engine::protocol::event::transport::Event::QueueChanged { .. }
            )
        )
    });
    let page = block_on(library::queue_page(QueueSectionDto::PlayNext, 0, 10))
        .expect("play next page");
    assert_eq!(page.total, 2);
    assert_eq!(page.items[0].track.key, "/m/one/01.flac");
    assert_eq!(page.items[1].track.key, "/m/one/02.flac");
    block_on(player::add_album_to_queue(album.key.clone())).expect("add album to queue");
    wait_for(&mut stream, |kind| {
        matches!(
            kind,
            EngineEventKind::Transport(
                azurose_engine::protocol::event::transport::Event::QueueChanged { .. }
            )
        )
    });
    let page =
        block_on(library::queue_page(QueueSectionDto::PlayNext, 0, 10)).expect("append page");
    assert_eq!(page.total, 4);
    assert_eq!(page.items[2].track.key, "/m/one/01.flac");
    // "Clear queue" leaves the current source track playing and opens an undo slot.
    player::clear_queue(azurose_engine::protocol::types::QueueScope::Upcoming)
        .expect("clear upcoming");
    let undo = wait_for_event(&mut stream, |kind| {
        matches!(
            kind,
            EngineEventKind::Engine(
                azurose_engine::protocol::event::engine::Event::UndoAvailable { .. }
            )
        )
    });
    let EngineEventKind::Engine(azurose_engine::protocol::event::engine::Event::UndoAvailable {
        kind,
        token,
        ..
    }) = undo.kind
    else {
        unreachable!()
    };
    assert_eq!(
        kind,
        azurose_engine::protocol::types::UndoKind::ClearQueue
    );
    let cleared =
        block_on(library::queue_page(QueueSectionDto::PlayNext, 0, 10)).expect("cleared page");
    assert_eq!(cleared.total, 0);
    engine::undo(token).expect("undo the clear");
    wait_for(&mut stream, |kind| {
        matches!(
            kind,
            EngineEventKind::Transport(
                azurose_engine::protocol::event::transport::Event::QueueChanged { .. }
            )
        )
    });
    let restored =
        block_on(library::queue_page(QueueSectionDto::PlayNext, 0, 10)).expect("restored page");
    assert_eq!(restored.total, 4);

    // GAP-B1: key-based artist playback resolves the source and tracks in Rust.
    super::end_to_end_scopes::play_artist_scope(&running, &mut stream);

    // GAP-E7: the album ReplayGain command reaches the engine; an unknown key is a notice.
    library::scan_replay_gain_album("Nope\u{1f}Nobody".to_owned()).expect("scan album");
    wait_for(&mut stream, |kind| {
        matches!(
            kind,
            EngineEventKind::Engine(
                azurose_engine::protocol::event::engine::Event::Notice { text, .. }
            ) if text.contains("album not found")
        )
    });

    // GAP-U1: UI state round-trips through the bridge/engine and rejects bad patches.
    settings::set_ui_state(vec![
        settings::UiStatePatchDto {
            key: "ui.locale".to_owned(),
            value_json: Some("\"vi\"".to_owned()),
        },
        settings::UiStatePatchDto {
            key: "ui.recentSearches".to_owned(),
            value_json: Some("[\"a\"]".to_owned()),
        },
    ])
    .expect("set ui state");
    // The command and the query race in the actor's select!, so poll until the patch lands.
    let ui_deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let entries = block_on(settings::ui_state()).expect("ui state");
        if entries.iter().any(|e| e.key == "ui.locale") {
            assert!(
                entries
                    .iter()
                    .any(|e| e.key == "ui.recentSearches" && e.value_json == "[\"a\"]"),
                "{entries:?}"
            );
            break;
        }
        assert!(
            std::time::Instant::now() < ui_deadline,
            "ui state never landed: {entries:?}"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(
        settings::set_ui_state(vec![settings::UiStatePatchDto {
            key: "Volume".to_owned(),
            value_json: Some("0.9".to_owned()),
        }])
        .unwrap_err()
        .code,
        BridgeErrorCode::InvalidArgument
    );

    super::end_to_end_ytm::exercise(&mut stream);

    engine::shutdown().expect("shutdown");
    wait_for(&mut stream, |kind| {
        matches!(
            kind,
            EngineEventKind::Engine(
                azurose_engine::protocol::event::engine::Event::ShutdownComplete
            )
        )
    });

    // A stopped engine cannot be re-initialised, and every call reports EngineClosed.
    assert_eq!(
        engine::init(None, true, Vec::new())
            .expect_err("init after shutdown")
            .code,
        BridgeErrorCode::EngineClosed
    );
    assert_eq!(
        block_on(engine::snapshot())
            .expect_err("snapshot after shutdown")
            .code,
        BridgeErrorCode::EngineClosed
    );
    assert_eq!(
        player::send(EngineCommand::TogglePlayPause)
            .expect_err("send after shutdown")
            .code,
        BridgeErrorCode::EngineClosed
    );

    // The save was flushed by shutdown; unknown keys and the PEQ profile survive on disk.
    let persisted = AppSettings::load();
    assert!(!persisted.sidebar_visible);
    assert_eq!(persisted.volume, 0.25, "volume is engine-owned");
    assert_eq!(persisted.peq_profiles.len(), 1);
    assert_eq!(persisted.peq_profiles[0].name, "My room");
    assert_eq!(
        persisted.extra.get("FutureKey"),
        Some(&serde_json::json!({"nested": [1, 2, 3]}))
    );
    assert_eq!(
        persisted.extra.get("FutureFlag"),
        Some(&serde_json::json!(true))
    );

}
