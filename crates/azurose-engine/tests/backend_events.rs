//! Engine ↔ backend contract tests: the engine decides, the backend executes.
//!
//! The `MockBackend` records calls and lets a test push scripted backend events, so gapless
//! handoff, crossfade, the seek guard, failed-track skipping and Direct status are testable
//! without libmpv or audio hardware.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use azurose_core::{AppSettings, PlayableTrack, Track};
use azurose_engine::Engine;
use azurose_engine::backend::BitPerfectKind as BackendBitPerfectKind;
use azurose_engine::engine_start_in_dir;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::audio;
use azurose_engine::protocol::command::transport;
use azurose_engine::protocol::event::EventKind;
use azurose_engine::protocol::types::{BitPerfectKind, SourceDescriptor};
use azurose_engine::testing::{Call, MockBackend, MockHandle, direct_status};

static APP_DIR_LOCK: Mutex<()> = Mutex::new(());
static SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "azurose-engine-backend-{label}-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create backend test temp dir");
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

fn lock_app_dir() -> MutexGuard<'static, ()> {
    APP_DIR_LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

fn track(id: &str, album: &str, duration: f64) -> PlayableTrack {
    PlayableTrack::Local(Track {
        id: id.to_owned(),
        title: id.to_owned(),
        artist: "Artist".to_owned(),
        album: album.to_owned(),
        duration,
        file_path: format!("/music/{id}.flac"),
        track_number: 1,
        disc_number: 1,
        codec: "FLAC".to_owned(),
        sample_rate: 44_100,
        bits_per_sample: 24,
        channels: 2,
        bitrate_kbps: 0,
        cover_thumb_path: None,
        cover_full_path: None,
        ..Track::default()
    })
}

/// Starts an engine with the mock backend and returns its handle.
fn start(dir: &TempDir, settings: AppSettings) -> (std::sync::Arc<Engine>, MockHandle) {
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    settings.save();
    let (backend, handle) = MockBackend::new();
    let engine = engine_start_in_dir(dir.path().to_path_buf(), Box::new(backend));
    (engine, handle)
}

fn base_settings() -> AppSettings {
    AppSettings {
        enable_tray: false,
        enable_discord_rpc: false,
        watch_folders: false,
        scan_on_startup: false,
        ..AppSettings::default()
    }
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime")
        .block_on(future)
}

fn wait_for_call(
    handle: &MockHandle,
    pred: impl Fn(&Call) -> bool,
    timeout: Duration,
) -> Option<Call> {
    let deadline = std::time::Instant::now() + timeout;
    while std::time::Instant::now() < deadline {
        if let Some(call) = handle.calls().into_iter().find(|c| pred(c)) {
            return Some(call);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    None
}

fn wait_for_event(
    engine: &Engine,
    pred: impl Fn(&EventKind) -> bool,
    timeout: Duration,
) -> Option<EventKind> {
    block_on(async {
        tokio::time::timeout(timeout, async {
            while let Some(event) = engine.next_event().await {
                if pred(&event.kind) {
                    return Some(event.kind);
                }
            }
            None
        })
        .await
        .ok()
        .flatten()
    })
}

fn play(engine: &Engine, tracks: Vec<PlayableTrack>) {
    assert!(
        engine.send(Command::Transport(transport::Command::PlaySource {
            source: SourceDescriptor::default(),
            tracks,
            start: Some(0),
            shuffle: Some(false),
        }))
    );
}

fn shutdown(engine: &Engine) {
    assert!(engine.shutdown());
    let _ = wait_for_event(
        engine,
        |kind| {
            matches!(
                kind,
                EventKind::Engine(azurose_engine::protocol::event::engine::Event::ShutdownComplete)
            )
        },
        Duration::from_secs(15),
    );
}

#[test]
fn gapless_next_slot_is_handed_to_the_backend_and_advanced_events_follow_it() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("gapless");
    let mut settings = base_settings();
    settings.crossfade_seconds = 0;
    let (engine, handle) = start(&dir, settings);

    play(
        &engine,
        vec![track("a", "Album A", 180.0), track("b", "Album B", 180.0)],
    );
    let loaded = wait_for_call(
        &handle,
        |c| matches!(c, Call::Load { .. }),
        Duration::from_secs(10),
    );
    let Some(Call::Load { item, autoplay, .. }) = loaded else {
        panic!("the engine did not load the first track");
    };
    assert_eq!(item.key, "a");
    assert!(autoplay);
    assert_eq!(item.bits_per_sample, 24);

    let next = wait_for_call(
        &handle,
        |c| matches!(c, Call::SetNext(Some(_))),
        Duration::from_secs(10),
    );
    let Some(Call::SetNext(Some(item))) = next else {
        panic!("the gapless slot was not filled");
    };
    assert_eq!(item.key, "b");

    // The backend advanced into the handed item: the queue follows it without a reload.
    handle.emit(azurose_engine::backend::BackendEvent::Advanced {
        key: "b".to_owned(),
    });
    let current = wait_for_event(
        &engine,
        |kind| {
            matches!(
                kind,
                EventKind::Transport(
                    azurose_engine::protocol::event::transport::Event::CurrentChanged {
                        track: Some(track)
                    }
                ) if track.key == "b"
            )
        },
        Duration::from_secs(10),
    );
    assert!(current.is_some(), "the queue did not follow the advance");
    // No second Load: the backend already played it.
    let loads: Vec<_> = handle
        .calls()
        .into_iter()
        .filter(|c| matches!(c, Call::Load { .. }))
        .collect();
    assert_eq!(loads.len(), 1);

    shutdown(&engine);
}

#[test]
fn an_advance_into_an_unexpected_item_reloads_the_intended_next_track() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("reload");
    let mut settings = base_settings();
    settings.crossfade_seconds = 0;
    let (engine, handle) = start(&dir, settings);

    play(
        &engine,
        vec![track("a", "Album A", 180.0), track("b", "Album B", 180.0)],
    );
    let _ = wait_for_call(
        &handle,
        |c| matches!(c, Call::SetNext(Some(item)) if item.key == "b"),
        Duration::from_secs(10),
    );

    handle.emit(azurose_engine::backend::BackendEvent::Advanced {
        key: "not-in-the-queue".to_owned(),
    });
    let reload = wait_for_call(
        &handle,
        |c| matches!(c, Call::Load { item, .. } if item.key == "b"),
        Duration::from_secs(10),
    );
    assert!(
        reload.is_some(),
        "the intended next track was not loaded after a mismatched advance"
    );

    shutdown(&engine);
}

#[test]
fn a_crossfade_starts_in_the_backend_when_the_track_nears_its_end() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("crossfade");
    let mut settings = base_settings();
    settings.crossfade_seconds = 2;
    let (engine, handle) = start(&dir, settings);

    play(
        &engine,
        vec![track("a", "Album A", 180.0), track("b", "Album B", 180.0)],
    );
    let _ = wait_for_call(
        &handle,
        |c| matches!(c, Call::Load { item, .. } if item.key == "a"),
        Duration::from_secs(10),
    );
    // The backend reports a position inside the crossfade window.
    handle.emit(azurose_engine::backend::BackendEvent::Position(178.5));
    let fade = wait_for_call(
        &handle,
        |c| matches!(c, Call::BeginCrossfade { .. }),
        Duration::from_secs(10),
    );
    let Some(Call::BeginCrossfade { item, .. }) = fade else {
        panic!("the engine did not ask the backend for a crossfade");
    };
    assert_eq!(item.key, "b");
    assert!(handle.is_crossfading());

    shutdown(&engine);
}

#[test]
fn stale_position_events_after_a_seek_are_dropped() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("seek-guard");
    let (engine, handle) = start(&dir, base_settings());

    play(&engine, vec![track("a", "Album A", 180.0)]);
    let _ = wait_for_call(
        &handle,
        |c| matches!(c, Call::Load { item, .. } if item.key == "a"),
        Duration::from_secs(10),
    );

    assert!(engine.send(Command::Transport(transport::Command::SeekSeconds(30.0))));
    let seek = wait_for_call(
        &handle,
        |c| matches!(c, Call::Seek(_)),
        Duration::from_secs(10),
    );
    assert_eq!(seek, Some(Call::Seek(Duration::from_secs_f64(30.0))));

    // A `time-pos` reply that was already in flight still carries the old position.
    handle.emit(azurose_engine::backend::BackendEvent::Position(5.0));
    std::thread::sleep(Duration::from_millis(150));
    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert!(
        (snapshot.playback.position_s - 30.0).abs() < 1e-9,
        "the stale position moved the seek bar: {}",
        snapshot.playback.position_s
    );

    // The next position near the target ends the guard and is applied.
    handle.emit(azurose_engine::backend::BackendEvent::Position(30.4));
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let mut position = 0.0;
    while std::time::Instant::now() < deadline {
        position = block_on(engine.snapshot())
            .expect("snapshot")
            .playback
            .position_s;
        if (position - 30.4).abs() < 1e-9 {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!((position - 30.4).abs() < 1e-9);

    shutdown(&engine);
}

#[test]
fn a_backend_playback_error_skips_to_the_next_track() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("failed-skip");
    let (engine, handle) = start(&dir, base_settings());

    play(
        &engine,
        vec![track("a", "Album A", 180.0), track("b", "Album B", 180.0)],
    );
    let _ = wait_for_call(
        &handle,
        |c| matches!(c, Call::Load { item, .. } if item.key == "a"),
        Duration::from_secs(10),
    );

    handle.emit(azurose_engine::testing::playback_error(
        "a",
        "decoder failed",
    ));
    let loaded = wait_for_call(
        &handle,
        |c| matches!(c, Call::Load { item, .. } if item.key == "b"),
        Duration::from_secs(10),
    );
    assert!(
        loaded.is_some(),
        "the failed track was not skipped to the next one"
    );

    shutdown(&engine);
}

#[test]
fn direct_status_from_the_backend_reaches_the_audio_events_and_the_snapshot() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("direct");
    let (engine, handle) = start(&dir, base_settings());

    handle.set_output_status(direct_status());
    handle.set_next_output(Ok(azurose_engine::backend::OutputChange {
        status: direct_status(),
        volume: None,
        muted: None,
    }));
    assert!(engine.send(Command::Audio(audio::Command::SelectOutput(
        "alsa/hw:CARD=Pro,DEV=0".to_owned()
    ))));
    let status = wait_for_event(
        &engine,
        |kind| {
            matches!(
                kind,
                EventKind::Audio(azurose_engine::protocol::event::audio::Event::DirectStatus(
                    _
                ))
            )
        },
        Duration::from_secs(10),
    );
    let Some(EventKind::Audio(azurose_engine::protocol::event::audio::Event::DirectStatus(status))) =
        status
    else {
        panic!("no DirectStatus event");
    };
    assert!(status.direct_active);
    assert_eq!(status.bit_perfect_kind, BitPerfectKind::Perfect);
    assert_eq!(status.direct_mixer_control.as_deref(), Some("PCM"));

    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert!(snapshot.audio.is_direct);
    assert_eq!(snapshot.audio.bit_perfect_kind, BitPerfectKind::Perfect);

    shutdown(&engine);
}

#[test]
fn backend_status_events_update_the_cached_output_status() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("status-event");
    let (engine, handle) = start(&dir, base_settings());

    let mut status = direct_status();
    status.bit_perfect.kind = BackendBitPerfectKind::NotPerfect;
    status.bit_perfect.text = "Not bit-perfect · resampled".to_owned();
    handle.emit(azurose_engine::backend::BackendEvent::Status(status));

    let event = wait_for_event(
        &engine,
        |kind| {
            matches!(
                kind,
                EventKind::Audio(azurose_engine::protocol::event::audio::Event::DirectStatus(status))
                    if status.bit_perfect_kind == BitPerfectKind::NotPerfect
            )
        },
        Duration::from_secs(10),
    );
    assert!(event.is_some());

    shutdown(&engine);
}
