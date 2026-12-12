//! Attach-protocol tests: the snapshot/stream race, snapshot contents after commands, bounded
//! lag resync, and `seq` agreement across several subscribers.
//!
//! Every engine test starts a real coordinator in a scratch app dir. `azurose-core` resolves the
//! app dir process-globally, so tests serialise on a mutex and never touch `~/.azurose`. No libmpv
//! is required: playback commands update queue state and report `playing: false`, which is exactly
//! the headless state asserted below.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use azurose_core::{AppSettings, PlayableTrack, Track};
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::{audio, settings, transport};
use azurose_engine::protocol::event::EventKind;
use azurose_engine::protocol::snapshot::Snapshot;
use azurose_engine::protocol::types::{
    PlaybackTickMode, QueueRef, RepeatMode, SourceDescriptor, SourceKind,
};
#[path = "support/mock.rs"]
mod mock;
use mock::MockBackend;
use azurose_engine::{AttachError, Engine, EventStreamError, engine_start_in_dir, emit::EVENT_BUFFER};

static APP_DIR_LOCK: Mutex<()> = Mutex::new(());
static SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "azurose-engine-attach-{label}-{}-{n}",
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

fn lock_app_dir() -> MutexGuard<'static, ()> {
    APP_DIR_LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

fn start_engine(dir: &TempDir) -> std::sync::Arc<Engine> {
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    let settings = AppSettings {
        enable_tray: false,
        enable_discord_rpc: false,
        watch_folders: false,
        scan_on_startup: false,
        ..AppSettings::default()
    };
    settings.save();
    let (backend, _handle) = MockBackend::new();
    engine_start_in_dir(dir.path().to_path_buf(), Box::new(backend))
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime")
        .block_on(future)
}

/// Drains the private engine stream through the startup library load / cover pass.
fn wait_for_startup_scan(engine: &Engine) {
    block_on(async {
        tokio::time::timeout(Duration::from_secs(15), async {
            while let Some(event) = engine.next_event().await {
                if matches!(
                    event.kind,
                    EventKind::Library(
                        azurose_engine::protocol::event::library::Event::ScanFinished { .. }
                    )
                ) {
                    return;
                }
            }
            panic!("event stream ended before the startup scan finished");
        })
        .await
        .expect("timed out waiting for the startup scan");
    });
}

fn track(id: &str, title: &str, path: &Path, duration: f64) -> PlayableTrack {
    PlayableTrack::Local(Track {
        id: id.to_owned(),
        title: title.to_owned(),
        artist: "Test Artist".to_owned(),
        album: "Test Album".to_owned(),
        duration,
        file_path: path.to_string_lossy().into_owned(),
        track_number: 1,
        disc_number: 1,
        codec: "WAV".to_owned(),
        sample_rate: 8_000,
        bits_per_sample: 16,
        channels: 1,
        bitrate_kbps: 128,
        ..Track::default()
    })
}

/// A playable 16-bit PCM WAV of silence. With libmpv present the engine loads it instead of
/// skipping a missing file, so the snapshot's current track stays the one that was started.
fn write_silence_wav(path: &Path, seconds: u32) {
    let rate: u32 = 8_000;
    let data_len = rate * seconds * 2;
    let mut bytes = Vec::with_capacity(44 + data_len as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes()); // block align
    bytes.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    bytes.resize(44 + data_len as usize, 0);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create wav dir");
    }
    std::fs::write(path, bytes).expect("write wav");
}

fn volume_of(event: &azurose_engine::protocol::Event) -> Option<f64> {
    match &event.kind {
        EventKind::Audio(azurose_engine::protocol::event::audio::Event::VolumeChanged {
            volume,
            ..
        }) => Some(*volume),
        _ => None,
    }
}

fn muted_of(event: &azurose_engine::protocol::Event) -> Option<bool> {
    match &event.kind {
        EventKind::Audio(azurose_engine::protocol::event::audio::Event::VolumeChanged {
            muted,
            ..
        }) => Some(*muted),
        _ => None,
    }
}

fn shutdown(engine: &Engine) {
    assert!(engine.shutdown());
    let done = block_on(async {
        tokio::time::timeout(Duration::from_secs(20), async {
            while let Some(event) = engine.next_event().await {
                if matches!(
                    event.kind,
                    EventKind::Engine(
                        azurose_engine::protocol::event::engine::Event::ShutdownComplete
                    )
                ) {
                    return true;
                }
            }
            false
        })
        .await
        .unwrap_or(false)
    });
    assert!(done, "ShutdownComplete was not received");
}

/// A command burst runs while attach is in flight: the attached stream must replay nothing the
/// snapshot already contains and miss nothing after it.
#[test]
fn attach_during_a_command_burst_replays_nothing_and_loses_nothing() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("race");
    let engine = start_engine(&dir);
    wait_for_startup_scan(&engine);

    let (snapshot, attached_seqs, mut full_seqs) = block_on(async {
        // The reference stream starts before the burst, so it sees every event of the test.
        let mut full = engine.subscribe();

        let producer = {
            let engine = std::sync::Arc::clone(&engine);
            tokio::spawn(async move {
                for i in 0..120 {
                    assert!(engine.send(Command::Audio(audio::Command::SetVolume(
                        f64::from(i) / 1000.0
                    ))));
                    // Paced so the attach hand-off lands in the middle of the burst.
                    tokio::time::sleep(Duration::from_millis(2)).await;
                }
                assert!(engine.send(Command::Audio(audio::Command::SetVolume(0.999))));
            })
        };

        let mut attached = engine.attach().await.expect("attach mid-burst");
        let snapshot = attached.snapshot().clone();

        let mut attached_seqs = Vec::new();
        tokio::time::timeout(Duration::from_secs(30), async {
            loop {
                let event = attached.recv().await.expect("attached stream");
                let sentinel = volume_of(&event).is_some_and(|v| (v - 0.999).abs() < 1e-9);
                attached_seqs.push(event.seq);
                if sentinel {
                    break;
                }
            }
        })
        .await
        .expect("attached stream did not reach the sentinel");

        // The reference stream was not drained during the burst; the broadcast buffer must still
        // hold it (the burst is far below `EVENT_BUFFER`).
        let mut full_seqs = Vec::new();
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let event = full.recv().await.expect("reference stream");
                let sentinel = volume_of(&event).is_some_and(|v| (v - 0.999).abs() < 1e-9);
                full_seqs.push(event.seq);
                if sentinel {
                    break;
                }
            }
        })
        .await
        .expect("reference stream did not reach the sentinel");

        producer.await.expect("producer task");
        (snapshot, attached_seqs, full_seqs)
    });

    assert!(
        full_seqs.len() > 1,
        "the burst produced no events; the attach race was not exercised"
    );
    assert!(
        attached_seqs.iter().all(|&seq| seq > snapshot.seq),
        "attached stream replayed seq <= snapshot.seq ({})",
        snapshot.seq
    );
    assert!(
        attached_seqs.windows(2).all(|pair| pair[0] < pair[1]),
        "attached seqs are not strictly increasing"
    );
    for pair in attached_seqs.windows(2) {
        assert_eq!(
            pair[1],
            pair[0] + 1,
            "attached stream skipped a seq between {} and {}",
            pair[0],
            pair[1]
        );
    }

    let expected: Vec<u64> = full_seqs
        .drain(..)
        .filter(|&seq| seq > snapshot.seq)
        .collect();
    assert!(
        !expected.is_empty(),
        "attach happened after the burst; increase the pacing"
    );
    assert_eq!(
        attached_seqs, expected,
        "attached stream differs from the reference stream above snapshot.seq"
    );
    assert_eq!(
        attached_seqs.first().copied(),
        Some(snapshot.seq + 1),
        "the first event after the snapshot must be snapshot.seq + 1"
    );

    shutdown(&engine);
}

/// The snapshot is a full state fold: playback, both queue sections, audio, library meta,
/// settings generation and the tick mode.
#[test]
fn snapshot_reflects_state_after_commands() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("state");
    let engine = start_engine(&dir);
    wait_for_startup_scan(&engine);

    let audio_dir = dir.path().join("audio");
    let paths: Vec<PathBuf> = ["t1", "t2", "t3"]
        .iter()
        .map(|name| {
            let path = audio_dir.join(format!("{name}.wav"));
            write_silence_wav(&path, 10);
            path
        })
        .collect();
    let t1_key = paths[0].to_string_lossy().into_owned();

    let source = SourceDescriptor {
        kind: SourceKind::Album,
        title: Some("Test Album".to_owned()),
        key: Some("album-1".to_owned()),
    };
    let tracks = vec![
        track(&t1_key, "One", &paths[0], 10.0),
        track(
            &paths[1].to_string_lossy(),
            "Two",
            &paths[1],
            10.0,
        ),
        track(
            &paths[2].to_string_lossy(),
            "Three",
            &paths[2],
            10.0,
        ),
    ];
    assert!(engine.send(Command::Transport(transport::Command::PlaySource {
        source,
        tracks,
        start: Some(0),
        shuffle: Some(false),
    })));
    assert!(engine.send(Command::Transport(
        transport::Command::InsertPlayNext(vec![track(
            "u1",
            "User One",
            &audio_dir.join("u1.wav"),
            10.0,
        )])
    )));
    assert!(engine.send(Command::Transport(
        transport::Command::SetTickMode(PlaybackTickMode::Unfocused)
    )));
    assert!(engine.send(Command::Audio(audio::Command::SetVolume(0.42))));
    // One `Settings::Saved`, so the snapshot's generation must move.
    assert!(engine.send(Command::Settings(settings::Command::Update(Box::new(
        AppSettings {
            enable_tray: false,
            enable_discord_rpc: false,
            watch_folders: false,
            scan_on_startup: false,
            ..AppSettings::default()
        }
    )))));
    // Marker: the mute echo is emitted after every command queued above has been handled.
    assert!(engine.send(Command::Audio(audio::Command::ToggleMute)));

    let marker_seq = block_on(async {
        tokio::time::timeout(Duration::from_secs(10), async {
            while let Some(event) = engine.next_event().await {
                if muted_of(&event) == Some(true) {
                    return event.seq;
                }
            }
            panic!("event stream ended before the mute marker");
        })
        .await
        .expect("timed out waiting for the mute marker")
    });

    let snapshot: Snapshot = block_on(engine.snapshot()).expect("snapshot");

    assert!(snapshot.seq >= marker_seq);
    assert_eq!(
        snapshot.playback.current.as_ref().map(|t| t.key.as_str()),
        Some(t1_key.as_str()),
        "the valid WAV must stay current; a missing file would be skipped"
    );
    assert_eq!(snapshot.playback.origin, Some(QueueRef::Source(0)));
    assert!(snapshot.playback.position_s < 5.0);
    assert!(!snapshot.playback.buffering);

    let queue = &snapshot.queue;
    assert!(queue.revision >= 2, "PlaySource + InsertPlayNext changed it");
    assert_eq!(queue.play_next_len, 1);
    assert_eq!(queue.play_next_pos, 0);
    assert_eq!(queue.current, Some(QueueRef::Source(0)));
    assert_eq!(queue.source.len, 3);
    assert_eq!(queue.source.cursor, 0);
    assert_eq!(queue.source.descriptor.kind, SourceKind::Album);
    assert_eq!(
        queue.source.descriptor.title.as_deref(),
        Some("Test Album")
    );
    assert_eq!(queue.source.descriptor.key.as_deref(), Some("album-1"));
    assert!(!queue.shuffle);
    assert_eq!(queue.repeat, RepeatMode::Off);
    assert!(queue.can_next);
    assert!(!queue.can_previous, "the source starts at its first track");

    assert!((snapshot.audio.volume - 0.42).abs() < 1e-9);
    assert!(snapshot.audio.muted);
    assert_eq!(snapshot.audio.output_id.as_deref(), Some("auto"));
    assert!(!snapshot.audio.is_direct);
    assert_eq!(snapshot.tick_mode, PlaybackTickMode::Unfocused);
    assert_eq!(snapshot.settings_generation, 1);
    assert!(snapshot.library.generation >= 1);
    assert_eq!(snapshot.library.album_count, 0);
    assert_eq!(snapshot.library.track_count, 0);
    assert!(!snapshot.library.restored_from_backup);

    shutdown(&engine);
}

/// `seq` is one global counter: two independent subscribers see the same strictly increasing
/// numbers.
#[test]
fn seq_is_identical_and_monotonic_across_subscribers() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("multi");
    let engine = start_engine(&dir);
    wait_for_startup_scan(&engine);

    let first = engine.subscribe();
    let second = engine.subscribe();
    for value in [0.11, 0.22, 0.33] {
        assert!(engine.send(Command::Audio(audio::Command::SetVolume(value))));
    }

    let collect = |mut stream: azurose_engine::EventStream| async move {
        tokio::time::timeout(Duration::from_secs(10), async {
            let mut seqs = Vec::new();
            while seqs.len() < 3 {
                seqs.push(stream.recv().await.expect("subscriber").seq);
            }
            seqs
        })
        .await
        .expect("timed out collecting events")
    };
    let (a, b) = block_on(async { tokio::join!(collect(first), collect(second)) });

    assert_eq!(a, b);
    assert!(a.windows(2).all(|pair| pair[0] < pair[1]), "seqs: {a:?}");

    shutdown(&engine);
}

/// Falling behind the broadcast buffer yields `ResyncRequired`, and a fresh attach recovers.
#[test]
fn a_lagging_subscriber_gets_a_resync_signal_and_attach_recovers() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("lag");
    let engine = start_engine(&dir);
    wait_for_startup_scan(&engine);

    let mut stream = engine.subscribe();
    for i in 0..(EVENT_BUFFER + 100) {
        assert!(engine.send(Command::Audio(audio::Command::SetVolume(
            f64::from(i as u32 % 1000) / 1000.0
        ))));
    }

    let error = block_on(async {
        // Let the coordinator drain the command backlog without anyone reading the subscriber:
        // this is the "slow client" the broadcast buffer must notice.
        tokio::time::sleep(Duration::from_secs(2)).await;
        tokio::time::timeout(Duration::from_secs(30), async {
            loop {
                match stream.recv().await {
                    Ok(_) => continue,
                    Err(error) => return error,
                }
            }
        })
        .await
        .expect("timed out waiting for the lag signal")
    });
    match error {
        EventStreamError::ResyncRequired { skipped } => {
            assert!(skipped > 0, "lag must report the dropped count");
        }
        EventStreamError::Closed => panic!("engine closed unexpectedly"),
    }

    // A fresh attach bypasses the hole and starts from a new snapshot.
    let mut attached = block_on(engine.attach()).expect("attach after resync");
    let snapshot_seq = attached.snapshot().seq;
    assert!(engine.send(Command::Audio(audio::Command::SetVolume(0.777))));
    let sentinel = block_on(async {
        tokio::time::timeout(Duration::from_secs(15), async {
            loop {
                let event = attached.recv().await.expect("attached stream");
                if volume_of(&event).is_some_and(|v| (v - 0.777).abs() < 1e-9) {
                    return event.seq;
                }
            }
        })
        .await
        .expect("attached stream did not recover")
    });
    assert!(sentinel > snapshot_seq);

    shutdown(&engine);
}

/// A snapshot stays usable when nothing has happened yet: empty queue, idle playback.
#[test]
fn an_idle_snapshot_is_complete_and_empty() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("idle");
    let engine = start_engine(&dir);
    wait_for_startup_scan(&engine);

    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert!(snapshot.playback.current.is_none());
    assert!(snapshot.playback.origin.is_none());
    assert!(snapshot.queue.source.len == 0);
    assert!(snapshot.queue.current.is_none());
    assert!(!snapshot.queue.can_next);
    assert!(!snapshot.queue.can_previous);
    assert_eq!(snapshot.tick_mode, PlaybackTickMode::Active);
    assert!(snapshot.seq > 0, "startup events preceded the snapshot");

    shutdown(&engine);
}

/// `attach` reports a stopped engine instead of hanging.
#[test]
fn attach_on_a_stopped_engine_reports_closed() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("closed");
    let engine = start_engine(&dir);
    wait_for_startup_scan(&engine);
    let mut stream = engine.subscribe();
    shutdown(&engine);

    // The coordinator has exited; the reply channel is dropped.
    let result = block_on(async {
        tokio::time::timeout(Duration::from_secs(10), engine.attach())
            .await
            .expect("attach hung on a stopped engine")
    });
    assert_eq!(result.err(), Some(AttachError::Closed));

    // A subscriber and the convenience stream end instead of waiting forever on a channel that
    // the `Engine` keeps open for future subscribers.
    let ended = block_on(async {
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                match stream.recv().await {
                    Ok(_) => continue,
                    Err(error) => return error,
                }
            }
        })
        .await
        .expect("subscriber hung after shutdown")
    });
    assert_eq!(ended, EventStreamError::Closed);
    assert!(
        block_on(async {
            tokio::time::timeout(Duration::from_secs(10), engine.next_event())
                .await
                .expect("next_event hung after shutdown")
                .is_none()
        }),
        "next_event must end after the coordinator exits"
    );
}
