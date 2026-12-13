//! Bridge tests: the DTO conversions and one end-to-end engine run.
//!
//! `azurose-core` resolves the app dir process-globally and `engine_init_with` keeps a process
//! `OnceLock`, so the engine-starting test is a single function under [`APP_DIR_LOCK`] and never
//! touches `~/.azurose`. They are unit tests so the internal `engine()` handle and the
//! `pub(crate)` helpers are reachable; an integration binary only sees the Dart-facing API.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use azurose_core::AppSettings;
use azurose_engine::protocol::event::EventKind;
use azurose_engine::protocol::query::{LibrarySort, QueryError};

use crate::api::engine::{self, BridgeBackend, BridgeErrorCode, EngineCommand, QueueSectionDto};
use crate::api::library::{self, TrackScopeDto, TrackScopeKind};
use crate::api::{peq, settings, theme};

static SEQ: AtomicU64 = AtomicU64::new(0);
static APP_DIR_LOCK: Mutex<()> = Mutex::new(());

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("azurose-bridge-{label}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create bridge test dir");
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

/// Writes a two-album `library.json` (three tracks) into the app dir.
fn seed_library(dir: &Path) {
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
        dir.join("library.json"),
        serde_json::to_vec(&json).expect("library json"),
    )
    .expect("write library.json");
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime")
        .block_on(future)
}

/// Waits for the next event matching `pred`, with a 5 s bound.
fn wait_for_event(
    stream: &mut azurose_engine::EventStream,
    pred: impl Fn(&EventKind) -> bool,
) -> azurose_engine::protocol::Event {
    block_on(async {
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let event = stream.recv().await.expect("event stream open");
                if pred(&event.kind) {
                    return event;
                }
            }
        })
        .await
        .expect("event within 5 s")
    })
}

fn wait_for(
    stream: &mut azurose_engine::EventStream,
    pred: impl Fn(&EventKind) -> bool,
) -> EventKind {
    wait_for_event(stream, pred).kind
}

#[test]
fn bridge_dto_conversions() {
    // `QueryError::Cancelled` must be distinguishable from a real failure: a superseded page is
    // not an error the UI shows.
    let cancelled = engine::BridgeError::from(QueryError::Cancelled);
    assert_eq!(cancelled.code, BridgeErrorCode::QueryCancelled);
    assert_eq!(
        engine::BridgeError::from(QueryError::Closed).code,
        BridgeErrorCode::EngineClosed
    );
    assert_eq!(
        engine::BridgeError::from(QueryError::Failed).code,
        BridgeErrorCode::QueryFailed
    );

    // The default palette and the scheme seed are always valid, whatever the cover path.
    let seed = theme::cover_seed(None, true);
    assert_eq!(seed.accent, 0xFF6B35);
    assert_eq!(seed.seed, 0xFF6B35);
    assert!(seed.vivid);
    let muted = theme::cover_seed(Some("/nonexistent/cover.jpg".to_owned()), false);
    assert_eq!(muted.seed, 0xFF6B35);

    // A flat profile is 0 dB across the whole band, and the graph gets the requested points.
    let curve = peq::response_curve(peq::flat_profile(), 64, 20.0, 20_000.0).expect("curve");
    assert_eq!(curve.len(), 64);
    assert!(curve.iter().all(|point| point.db.abs() < 0.001));
    assert!(curve[0].freq_hz < curve[63].freq_hz);
    let clamped = peq::response_curve(peq::flat_profile(), 0, -1.0, f64::NAN).expect("curve");
    assert_eq!(clamped.len(), 2);
}

#[test]
fn bridge_end_to_end() {
    let _guard = APP_DIR_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let dir = TempDir::new("e2e");
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    AppSettings::default().save();
    seed_library(dir.path());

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
    wait_for(&mut stream, |kind| matches!(kind, EventKind::Library(_)));
    let snapshot = block_on(engine::snapshot()).expect("snapshot");
    assert_eq!(snapshot.library_meta.album_count, 2);
    assert_eq!(snapshot.library_meta.track_count, 3);
    assert!(snapshot.library_meta.generation > 0);
    assert!(!snapshot.playback.playing);

    // A paged query: the grid page and the album's track list.
    let albums =
        block_on(library::albums_page(LibrarySort::AddedDesc, None, 0, 10)).expect("albums page");
    assert_eq!(albums.total, 2);
    assert_eq!(albums.items.len(), 2);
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
            id: None,
        },
        LibrarySort::NameAsc,
        0,
        10,
    ))
    .expect("tracks page");
    assert_eq!(tracks.total, 2);
    assert_eq!(tracks.items[0].title, "Alpha");

    let hits = block_on(library::search("Zebra".to_owned())).expect("search");
    assert_eq!(hits.tracks.len(), 1);
    assert_eq!(hits.tracks[0].key, "/m/one/01.flac");

    // A send/event round-trip: playing the album moves the current track.
    engine::play_album(album.key.clone(), None, None).expect("play_album");
    let current = wait_for(&mut stream, |kind| {
        matches!(
            kind,
            EventKind::Transport(
                azurose_engine::protocol::event::transport::Event::CurrentChanged { .. }
            )
        )
    });
    let EventKind::Transport(azurose_engine::protocol::event::transport::Event::CurrentChanged {
        track,
    }) = current
    else {
        unreachable!()
    };
    assert_eq!(track.expect("a current track").key, "/m/one/01.flac");

    engine::send(EngineCommand::TogglePlayPause).expect("toggle");
    wait_for(&mut stream, |kind| {
        matches!(
            kind,
            EventKind::Transport(
                azurose_engine::protocol::event::transport::Event::PlaybackState {
                    playing: true,
                    ..
                }
            )
        )
    });

    // Queue page: the source section now holds the album.
    let queue = block_on(library::queue_page(QueueSectionDto::Source, 0, 10)).expect("queue page");
    assert_eq!(queue.total, 2);
    assert_eq!(queue.items[0].track.key, "/m/one/01.flac");

    // Collections/stats reads are small, typed payloads.
    let collections = block_on(library::collections()).expect("collections");
    assert!(collections.data.playlists.is_empty());
    let stats = block_on(library::stats()).expect("stats");
    assert!(stats.rows.is_empty());
    assert_eq!(
        block_on(library::recap(9999)).expect("recap"),
        None,
        "a recap that was never computed is None, not an error"
    );

    // Settings: read, save one field, and the saved event carries the merged values.
    let current = settings::settings().expect("settings");
    assert_eq!(current.volume, 0.5);
    let mut changed = current.clone();
    changed.accent_from_cover = false;
    changed.sidebar_visible = false;
    // Engine-owned fields stay authoritative over a stale UI copy; volume goes through
    // `set_volume`, not a settings save.
    changed.volume = 0.25;
    settings::save_settings(changed).expect("save settings");
    let event = wait_for_event(&mut stream, |kind| matches!(kind, EventKind::Settings(_)));
    // The event path is what the Dart projection store folds: it must carry the saved values and
    // prime the bridge's authoritative settings cache.
    let bridge_event = crate::api::event::BridgeEvent::from(event);
    let from_event = bridge_event
        .settings
        .expect("a settings event")
        .settings
        .expect("the saved values");
    assert!(!from_event.accent_from_cover);
    assert!(!from_event.sidebar_visible);
    let saved = settings::settings().expect("reloaded settings");
    assert!(!saved.accent_from_cover);
    assert!(!saved.sidebar_visible);
    assert_eq!(saved.volume, 0.5, "volume is engine-owned");

    assert_eq!(
        theme::color_preferences().expect("preferences"),
        theme::ColorPreferences {
            accent_from_cover: false,
            color_scheme: azurose_core::ColorSchemePref::System,
        }
    );

    // Unknown track ids are an error, not a silent no-op.
    let missing = engine::play_source(
        azurose_engine::protocol::types::SourceDescriptor::default(),
        vec!["/missing.flac".to_owned()],
        None,
        None,
    );
    assert_eq!(
        missing.expect_err("nothing to play").code,
        BridgeErrorCode::NothingToPlay
    );

    engine::shutdown().expect("shutdown");
    wait_for(&mut stream, |kind| matches!(kind, EventKind::Engine(_)));
}

/// WP4.3: the pre-GTK startup pieces that can be tested without a display or a real app dir.
///
/// `run()` and the C ABI are never called from tests: they resolve `CoverPaths::app_dir()` and
/// mutate the process environment. The helpers are exercised against a scratch directory.
#[cfg(target_os = "linux")]
mod preinit_tests {
    use std::ffi::CString;
    use std::os::raw::c_char;
    use std::thread;
    use std::time::Duration;

    use super::TempDir;
    use crate::preinit::{Claim, collect_launch_args, dark_from};

    #[test]
    fn launch_args_skip_the_binary_empties_and_nulls() {
        let binary = CString::new("/usr/bin/azurose").expect("binary name");
        let first = CString::new("/music/one.flac").expect("path");
        let empty = CString::new("").expect("empty");
        let pointers: Vec<*const c_char> = vec![
            binary.as_ptr(),
            first.as_ptr(),
            std::ptr::null(),
            empty.as_ptr(),
        ];

        let args = collect_launch_args(pointers.len() as i32, pointers.as_ptr());
        assert_eq!(args, vec!["/music/one.flac".to_owned()]);
        assert!(collect_launch_args(0, std::ptr::null()).is_empty());
        assert!(collect_launch_args(1, std::ptr::null()).is_empty());
    }

    #[test]
    fn a_secondary_launch_forwards_its_paths_to_the_primary() {
        let dir = TempDir::new("preinit");
        let Claim::Primary { guard, forwarded } = crate::preinit::claim(dir.path(), &[]) else {
            panic!("first launch must own the instance");
        };

        let second = crate::preinit::claim(dir.path(), &["/music/two.flac".to_owned()]);
        assert!(matches!(second, Claim::Secondary));

        let mut forwarded_args = Vec::new();
        for _ in 0..200 {
            forwarded_args = forwarded.drain();
            if !forwarded_args.is_empty() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(forwarded_args, vec!["/music/two.flac".to_owned()]);
        drop(guard);
    }

    #[test]
    fn no_portal_answer_means_a_light_first_frame() {
        assert!(!dark_from(None));
        assert!(!dark_from(Some(false)));
        assert!(dark_from(Some(true)));
    }
}
