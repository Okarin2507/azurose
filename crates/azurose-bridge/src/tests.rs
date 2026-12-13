//! Bridge tests: DTO conversions, the event projection, the attach stream and one end-to-end
//! engine run.
//!
//! `azurose-core` resolves the app dir process-globally and `engine_init_with` keeps a process
//! `OnceLock`, so tests that start the global engine are serialised by [`APP_DIR_LOCK`] and never
//! touch `~/.azurose`. Tests that need a second engine use `engine_start_in_dir` and the lock too.
//! They are unit tests so the internal `engine()` handle, the `pub(crate)` helpers and the stream
//! forwarder are reachable; an integration binary only sees the Dart-facing API.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use azurose_engine::protocol::event::EventKind as EngineEventKind;
use azurose_engine::Engine;

use crate::api::stream::{StartedAttach, start_attach};

mod end_to_end;
mod projection;
mod stream;

static SEQ: AtomicU64 = AtomicU64::new(0);
static APP_DIR_LOCK: Mutex<()> = Mutex::new(());

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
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

/// Writes a two-album `library.json` (three tracks) plus a 600-track album into the app dir.
///
/// The big album makes the bridge's 500-row page cap observable without a synthetic query.
fn seed_library(dir: &Path) {
    let big_tracks: Vec<serde_json::Value> = (0..600)
        .map(|i| {
            serde_json::json!({
                "id": format!("/m/big/{i:03}.flac"),
                "title": format!("Big {i:03}"),
                "artist": "Various",
                "filePath": format!("/m/big/{i:03}.flac"),
                "duration": 60.0,
                "codec": "FLAC",
                "sampleRate": 44100,
                "bitsPerSample": 16,
                "channels": 2
            })
        })
        .collect();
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
        },
        "Big Album": {
            "name": "Big Album",
            "artist": "Various",
            "year": 2020,
            "addedAt": 3,
            "tracks": big_tracks
        }
    });
    std::fs::write(
        dir.join("library.json"),
        serde_json::to_vec(&json).expect("library json"),
    )
    .expect("write library.json");
}

/// Settings written before `init`: a newer build's unknown keys and a custom PEQ profile must
/// survive a save from this build.
fn seed_settings(dir: &Path) {
    let json = serde_json::json!({
        "Volume": 0.6,
        "FutureKey": {"nested": [1, 2, 3]},
        "FutureFlag": true,
        "PeqProfiles": [{
            "Name": "My room",
            "Preamp": -2.0,
            "AutoPreamp": false,
            "Bands": [{
                "Enabled": true,
                "FilterType": "PK",
                "Freq": 100.0,
                "Gain": 3.0,
                "Q": 1.0
            }]
        }]
    });
    std::fs::write(
        dir.join("native-settings.json"),
        serde_json::to_vec(&json).expect("settings json"),
    )
    .expect("write native-settings.json");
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
    pred: impl Fn(&EngineEventKind) -> bool,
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
    pred: impl Fn(&EngineEventKind) -> bool,
) -> EngineEventKind {
    wait_for_event(stream, pred).kind
}

/// An attach whose subscription is taken synchronously, driven to completion here.
fn attach_now(engine: &Arc<Engine>) -> azurose_engine::Attached {
    match start_attach(Arc::clone(engine)) {
        StartedAttach::Ready(attached) => *attached,
        StartedAttach::Pending(future) => block_on(future).expect("attach"),
        StartedAttach::Failed(err) => panic!("attach failed: {err}"),
    }
}

/// The engine's current snapshot, for tests that only need the raw protocol type.
fn running_snapshot(engine: &Arc<Engine>) -> azurose_engine::protocol::Snapshot {
    block_on(engine.snapshot()).expect("snapshot")
}
