//! Engine-level query tests: the published library feed against real events, queue pages, the
//! recap read, and the collections/stats generation + query pair.
//!
//! Every test starts a real coordinator in a scratch app dir. `azurose-core` resolves the app dir
//! process-globally, so tests serialise on a mutex and never touch `~/.azurose`. No audio is
//! needed: `MockBackend` records calls and never advances playback by itself.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use azurose_core::listens::recap::{self, RecapPeriod};
use azurose_core::listens::{Listen, ListenSource, ListenStore};
use azurose_core::{AppSettings, PlayableTrack, Track};
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::{collections, history, settings, transport};
use azurose_engine::protocol::event::EventKind;
use azurose_engine::protocol::query::{AlbumFilter, LibrarySort, QueueSection, TrackScope};
use azurose_engine::protocol::types::QueueRef;
use azurose_engine::{Engine, engine_start_in_dir};

#[path = "support/mock.rs"]
mod mock;
use mock::MockBackend;

static APP_DIR_LOCK: Mutex<()> = Mutex::new(());
static SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "azurose-engine-queries-{label}-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create engine test temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn app_dir(label: &str) -> (MutexGuard<'static, ()>, TempDir) {
    let guard = APP_DIR_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let dir = TempDir::new(label);
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    (guard, dir)
}

/// Writes a two-album `library.json` (three tracks) into the app dir.
fn seed_library(dir: &TempDir) {
    let json = serde_json::json!({
        "Album One": {
            "name": "Album One",
            "artist": "Ado",
            "year": 2001,
            "addedAt": 1,
            "tracks": [
                {
                    "id": "/m/one/01.flac",
                    "title": "Zebra",
                    "artist": "Ado",
                    "filePath": "/m/one/01.flac",
                    "duration": 180.0,
                    "codec": "FLAC",
                    "sampleRate": 44100,
                    "bitsPerSample": 16,
                    "channels": 2
                },
                {
                    "id": "/m/one/02.flac",
                    "title": "Alpha",
                    "artist": "Ado",
                    "filePath": "/m/one/02.flac",
                    "duration": 200.0,
                    "codec": "FLAC",
                    "sampleRate": 44100,
                    "bitsPerSample": 16,
                    "channels": 2
                }
            ]
        },
        "Album Two": {
            "name": "Album Two",
            "artist": "Miles",
            "year": 1959,
            "addedAt": 2,
            "tracks": [
                {
                    "id": "/m/two/01.flac",
                    "title": "So What",
                    "artist": "Miles",
                    "filePath": "/m/two/01.flac",
                    "duration": 540.0,
                    "codec": "FLAC",
                    "sampleRate": 44100,
                    "bitsPerSample": 16,
                    "channels": 2
                }
            ]
        }
    });
    std::fs::write(
        dir.path().join("library.json"),
        serde_json::to_vec(&json).expect("library json"),
    )
    .expect("write library.json");
}

fn write_listens(dir: &TempDir) {
    let listens = dir.path().join("listens");
    std::fs::create_dir_all(&listens).expect("listens dir");
    for (i, ts) in [1_709_294_400_000i64, 1_709_380_800_000, 1_709_467_200_000]
        .into_iter()
        .enumerate()
    {
        let listen = Listen {
            ts,
            ms: 180_000,
            title: format!("Track {i}"),
            artist: "Ado".to_owned(),
            album: "Album One".to_owned(),
            dur: 200_000,
            src: ListenSource::Local,
            ..Listen::default()
        };
        ListenStore::append_to_disk(&listens, &listen).expect("append listen");
    }
}

fn start(dir: &TempDir) -> Arc<Engine> {
    AppSettings::default().save();
    let (backend, _handle) = MockBackend::new();
    engine_start_in_dir(dir.path().to_path_buf(), Box::new(backend))
}

fn track(id: &str, title: &str) -> PlayableTrack {
    PlayableTrack::Local(Track {
        id: id.to_owned(),
        title: title.to_owned(),
        artist: "Ado".to_owned(),
        album: "Album One".to_owned(),
        duration: 100.0,
        file_path: format!("/m/{id}.flac"),
        codec: "FLAC".to_owned(),
        sample_rate: 44_100,
        bits_per_sample: 16,
        channels: 2,
        ..Track::default()
    })
}

/// Subscribes, runs `action`, then waits for the next event matching `pred`. Subscribing first is
/// what makes the assertion race-free: the event the action causes cannot be missed.
fn wait_after(
    engine: &Engine,
    action: impl FnOnce(),
    pred: impl Fn(&EventKind) -> bool,
) -> EventKind {
    block_on(async {
        let mut stream = engine.subscribe();
        action();
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                match stream.recv().await {
                    Ok(event) if pred(&event.kind) => return event.kind,
                    Ok(_) => {}
                    Err(err) => panic!("event stream failed: {err}"),
                }
            }
        })
        .await
        .expect("event within 5 s")
    })
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime")
        .block_on(future)
}

/// Drives a future on a plain thread with no Tokio runtime installed. Wakes the thread when the
/// waker fires instead of spinning, but the point is the missing runtime context.
fn outside_runtime_block_on<F: std::future::Future>(future: F) -> F::Output {
    use std::task::{Context, Poll, Wake, Waker};

    struct ThreadWaker(std::thread::Thread);
    impl Wake for ThreadWaker {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
        fn wake_by_ref(self: &Arc<Self>) {
            self.0.unpark();
        }
    }

    let waker = Waker::from(Arc::new(ThreadWaker(std::thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::park(),
        }
    }
}

#[test]
fn a_library_page_after_an_event_is_at_least_as_new_as_that_event() {
    let (_guard, dir) = app_dir("consistency");
    seed_library(&dir);
    let engine = start(&dir);
    // The snapshot request is answered by the actor only after the startup load, so it also
    // proves the library is in place.
    let loaded = block_on(engine.snapshot()).expect("snapshot");
    assert_eq!(loaded.library.album_count, 2);
    let generation = loaded.library.generation;

    let page = block_on(engine.albums_page(LibrarySort::NameAsc, AlbumFilter::all(), 0, 10))
        .expect("albums page");
    assert!(page.generation >= generation, "{page:?}");
    assert_eq!(page.total, 2);
    assert_eq!(
        page.items
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>(),
        ["Album One", "Album Two"]
    );
    assert_eq!(page.items[0].track_count, 2);
    assert_eq!(page.items[0].key, "Album One\u{1f}Ado");
    assert_eq!(
        page.items[0].quality.as_deref(),
        Some("FLAC / 16BIT / 44.1KHZ")
    );

    // An artist page filter reads the grouped artist.
    let ado = block_on(engine.albums_page(LibrarySort::NameAsc, AlbumFilter::artist("ado"), 0, 10))
        .expect("artist filter");
    assert_eq!(ado.total, 1);
    assert_eq!(ado.items[0].name, "Album One");

    // A command that changes the library generation (a no-op reorder still reloads) must be
    // visible to the next page.
    let changed = wait_after(
        &engine,
        || {
            assert!(
                engine.send(Command::Collections(collections::Command::SetAlbumOrder {
                    name: "Missing".to_owned(),
                    artist: String::new(),
                    track_ids: Vec::new(),
                }))
            );
        },
        |kind| {
            matches!(
                kind,
                EventKind::Library(azurose_engine::protocol::event::library::Event::Changed {
                    generation: g,
                    ..
                }) if *g > generation
            )
        },
    );
    let EventKind::Library(azurose_engine::protocol::event::library::Event::Changed {
        generation: newer,
        ..
    }) = changed
    else {
        unreachable!()
    };
    let page = block_on(engine.albums_page(LibrarySort::AddedDesc, AlbumFilter::all(), 0, 10))
        .expect("albums page after reload");
    assert!(
        page.generation >= newer,
        "page generation {} is older than event {newer}",
        page.generation
    );
    assert_eq!(page.total, 2);
}

#[test]
fn track_and_search_queries_cover_the_scopes() {
    let (_guard, dir) = app_dir("scopes");
    seed_library(&dir);
    let engine = start(&dir);
    assert_eq!(
        block_on(engine.snapshot())
            .expect("snapshot")
            .library
            .track_count,
        3
    );

    let all = block_on(engine.tracks_page(TrackScope::All, LibrarySort::NameAsc, 0, 10))
        .expect("all tracks");
    assert_eq!(all.total, 3);
    assert_eq!(
        all.items
            .iter()
            .map(|t| t.title.as_str())
            .collect::<Vec<_>>(),
        ["Alpha", "So What", "Zebra"]
    );
    assert_eq!(all.items[0].key, "/m/one/02.flac");

    let album = block_on(engine.tracks_page(
        TrackScope::Album("Album One\u{1f}Ado".to_owned()),
        LibrarySort::NameDesc,
        0,
        10,
    ))
    .expect("album tracks");
    assert_eq!(album.total, 2);
    assert_eq!(album.items[0].title, "Zebra");

    let artist = block_on(engine.tracks_page(
        TrackScope::Artist("miles".to_owned()),
        LibrarySort::NameAsc,
        0,
        10,
    ))
    .expect("artist tracks");
    assert_eq!(artist.total, 1);

    let search = block_on(engine.search("ado")).expect("search");
    assert_eq!(search.albums.len(), 1);
    assert_eq!(search.tracks.len(), 2);
    assert_eq!(search.artists.len(), 1);
    assert!(!search.truncated.tracks);
    // The default smart playlists are searchable too.
    let smart = block_on(engine.search("hi-res")).expect("smart search");
    assert_eq!(smart.playlists.len(), 1);
    assert!(smart.playlists[0].smart);
    assert_eq!(smart.playlists[0].track_count, None);
}

#[test]
fn queue_page_reads_both_sections() {
    let (_guard, dir) = app_dir("queue");
    seed_library(&dir);
    let engine = start(&dir);
    assert_eq!(
        block_on(engine.snapshot())
            .expect("snapshot")
            .library
            .album_count,
        2
    );

    let source: Vec<PlayableTrack> = [
        track("s1", "Source 1"),
        track("s2", "Source 2"),
        track("s3", "Source 3"),
    ]
    .into();
    // Both commands land in order before the queue event below, so the query sees the final queue.
    let changed = wait_after(
        &engine,
        || {
            assert!(
                engine.send(Command::Transport(transport::Command::PlaySource {
                    source: azurose_engine::protocol::types::SourceDescriptor::default(),
                    tracks: source,
                    start: Some(0),
                    shuffle: Some(false),
                }))
            );
            assert!(
                engine.send(Command::Transport(transport::Command::InsertPlayNext(
                    vec![track("u1", "User 1"), track("u2", "User 2")]
                )))
            );
        },
        |kind| {
            matches!(
                kind,
                EventKind::Transport(
                    azurose_engine::protocol::event::transport::Event::QueueChanged {
                        play_next_len: 2,
                        source_len: 3,
                        ..
                    }
                )
            )
        },
    );
    let EventKind::Transport(azurose_engine::protocol::event::transport::Event::QueueChanged {
        revision,
        ..
    }) = changed
    else {
        unreachable!()
    };

    let play_next = block_on(engine.queue_page(QueueSection::PlayNext, 0, 10)).expect("page");
    assert_eq!(play_next.generation, revision);
    assert_eq!(play_next.total, 2);
    assert_eq!(
        play_next
            .items
            .iter()
            .map(|i| i.position)
            .collect::<Vec<_>>(),
        [QueueRef::PlayNext(0), QueueRef::PlayNext(1)]
    );
    assert_eq!(play_next.items[0].track.title, "User 1");

    let source_page = block_on(engine.queue_page(QueueSection::Source, 1, 1)).expect("page");
    assert_eq!(source_page.total, 3);
    assert_eq!(source_page.offset, 1);
    assert_eq!(source_page.items.len(), 1);
    assert_eq!(source_page.items[0].position, QueueRef::Source(1));
    assert_eq!(source_page.items[0].track.title, "Source 2");

    // Boundaries.
    let empty = block_on(engine.queue_page(QueueSection::Source, 99, 5)).expect("page");
    assert!(empty.items.is_empty());
    assert_eq!(empty.offset, 99);
    assert_eq!(empty.total, 3);
    let none = block_on(engine.queue_page(QueueSection::PlayNext, 0, 0)).expect("page");
    assert!(none.items.is_empty());
    assert_eq!(none.total, 2);
}

#[test]
fn recap_query_returns_the_summary_the_event_announced() {
    let (_guard, dir) = app_dir("recap");
    seed_library(&dir);
    write_listens(&dir);
    let engine = start(&dir);
    let period = RecapPeriod::Year(2024);
    // The recap command is parked until the history has loaded, so this also waits for the load.
    wait_after(
        &engine,
        || {
            assert!(
                engine.send(Command::History(history::Command::ComputeRecap {
                    request: 42,
                    period,
                }))
            );
        },
        |kind| {
            matches!(
                kind,
                EventKind::History(
                    azurose_engine::protocol::event::history::Event::RecapReady { request: 42, .. }
                )
            )
        },
    );

    let summary = block_on(engine.recap(42))
        .expect("recap query")
        .expect("summary cached");
    assert_eq!(summary.period, Some(period));
    assert_eq!(summary.listens, 3);

    // The same summary the off-thread job computed, compared with a direct aggregation.
    let mut store = ListenStore::new();
    for (i, ts) in [1_709_294_400_000i64, 1_709_380_800_000, 1_709_467_200_000]
        .into_iter()
        .enumerate()
    {
        store.push_local(Listen {
            ts,
            ms: 180_000,
            title: format!("Track {i}"),
            artist: "Ado".to_owned(),
            album: "Album One".to_owned(),
            dur: 200_000,
            src: ListenSource::Local,
            ..Listen::default()
        });
    }
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let expected = recap::summarize(&store, period, now_ms);
    assert_eq!(summary, expected);

    // An unknown request id is `None`, not an error.
    assert!(block_on(engine.recap(999)).expect("recap query").is_none());
}

#[test]
fn collections_and_stats_queries_match_their_generations() {
    let (_guard, dir) = app_dir("collections");
    seed_library(&dir);
    let engine = start(&dir);

    let attached = block_on(engine.attach()).expect("attach");
    let snapshot = attached.snapshot().clone();
    let collections_before = block_on(engine.collections()).expect("collections");
    assert!(collections_before.generation >= snapshot.collections_generation);
    assert!(collections_before.data.smart.is_some(), "defaults restored");

    let stats_before = block_on(engine.stats()).expect("stats");
    assert!(stats_before.generation >= snapshot.stats_generation);
    assert!(stats_before.rows.is_empty());

    // A like bumps the collections generation; the next query sees it and the new list.
    wait_after(
        &engine,
        || {
            assert!(
                engine.send(Command::Collections(collections::Command::ToggleLike(
                    "/m/one/01.flac".to_owned()
                )))
            );
        },
        |kind| {
            matches!(
                kind,
                EventKind::Collections(
                    azurose_engine::protocol::event::collections::Event::Updated
                )
            )
        },
    );
    let collections_after = block_on(engine.collections()).expect("collections");
    assert!(
        collections_after.generation > collections_before.generation,
        "{} vs {}",
        collections_after.generation,
        collections_before.generation
    );
    assert_eq!(
        collections_after.data.liked,
        vec!["/m/one/01.flac".to_owned()]
    );

    // The virtual liked playlist is queryable through the track page.
    let liked = block_on(engine.tracks_page(TrackScope::Liked, LibrarySort::NameAsc, 0, 10))
        .expect("liked tracks");
    assert_eq!(liked.total, 1);
    assert_eq!(liked.items[0].title, "Zebra");

    // Stats rows are plain data, sorted by track id, and carry their generation.
    let stats_snapshot = block_on(engine.stats()).expect("stats");
    let mut sorted = stats_snapshot.rows.clone();
    sorted.sort_by(|a, b| a.track_id.cmp(&b.track_id));
    assert_eq!(sorted, stats_snapshot.rows);
    assert!(stats_snapshot.rows.iter().all(|row| row.plays == 0));
}

#[test]
fn a_query_runs_from_a_thread_without_a_tokio_runtime() {
    let (_guard, dir) = app_dir("no-runtime");
    seed_library(&dir);
    let engine = start(&dir);
    // Let the startup load land before asking for a page.
    assert_eq!(
        block_on(engine.snapshot())
            .expect("snapshot")
            .library
            .album_count,
        2
    );

    // The engine owns the only runtime; this thread has no Tokio context. `spawn_blocking` on
    // the caller's context would panic here.
    let thread_engine = Arc::clone(&engine);
    let titles = std::thread::spawn(move || {
        outside_runtime_block_on(thread_engine.tracks_page(
            TrackScope::All,
            LibrarySort::NameAsc,
            0,
            10,
        ))
        .expect("tracks page")
        .items
        .into_iter()
        .map(|track| track.title)
        .collect::<Vec<_>>()
    })
    .join()
    .expect("query thread");

    assert_eq!(titles, ["Alpha", "So What", "Zebra"]);
}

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
    assert!(block_on(engine.tracks_by_keys(&[]))
        .expect("empty lookup")
        .is_empty());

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
            assert!(engine.send(Command::Settings(settings::Command::Update(Box::new(
                AppSettings {
                    sidebar_visible: true,
                    accent_from_cover: false,
                    ..AppSettings::default()
                }
            )))));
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
