//! Shared scratch-dir, seed and runtime helpers for the engine query tests (`queries*.rs`).
//!
//! Every test crate that includes this file also declares `mod mock` (support/mock.rs).
#![allow(dead_code)]

use azurose_core::listens::{Listen, ListenSource, ListenStore};
use azurose_core::{AppSettings, PlayableTrack, Track};
use azurose_engine::protocol::event::EventKind;
use azurose_engine::{Engine, engine_start_in_dir};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use crate::mock::MockBackend;

pub(crate) static APP_DIR_LOCK: Mutex<()> = Mutex::new(());
pub(crate) static SEQ: AtomicU64 = AtomicU64::new(0);

pub(crate) struct TempDir(pub(crate) PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "azurose-engine-queries-{label}-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create engine test temp dir");
        let path = azurose_core::paths::canonicalize_clean(&path).unwrap_or(path);
        Self(path)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn app_dir(label: &str) -> (MutexGuard<'static, ()>, TempDir) {
    let guard = APP_DIR_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let dir = TempDir::new(label);
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    (guard, dir)
}

/// Writes a two-album `library.json` (three tracks) into the app dir.
pub(crate) fn seed_library(dir: &TempDir) {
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

pub(crate) fn write_listens(dir: &TempDir) {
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

pub(crate) fn start(dir: &TempDir) -> Arc<Engine> {
    AppSettings::default().save();
    let (backend, _handle) = MockBackend::new();
    engine_start_in_dir(dir.path().to_path_buf(), Box::new(backend))
}

pub(crate) fn track(id: &str, title: &str) -> PlayableTrack {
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
pub(crate) fn wait_after(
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

pub(crate) fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime")
        .block_on(future)
}

/// Drives a future on a plain thread with no Tokio runtime installed. Wakes the thread when the
/// waker fires instead of spinning, but the point is the missing runtime context.
pub(crate) fn outside_runtime_block_on<F: std::future::Future>(future: F) -> F::Output {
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
