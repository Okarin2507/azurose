//! WP6.4 round-2 findings 5–7: the narrowed post-tag-edit rescan (only the edited SAF
//! file is reopened, its stored stamp is updated), the ReplayGain apply queue behind a
//! tag write (busy batches apply afterwards, never dropped), and ScanFolders /
//! ScanReplayGain deferring behind a pending platform ReplayGain apply.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, UNIX_EPOCH};

use azurose_core::scanner::{ExternalFeed, SafFile, ScanOptions, UriOpener};
use azurose_core::{AppSettings, CoverPaths, LibraryStore, RgAlbumJob, RgTrackMeasure, Scanner, TagEdit};
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::library;
use azurose_engine::protocol::command::tags;
use azurose_engine::protocol::event::EventKind;
use azurose_engine::{Engine, EngineOptions, engine_start_in_dir_with};

#[path = "support/mock.rs"]
mod mock;
use mock::MockBackend;

static APP_DIR_LOCK: Mutex<()> = Mutex::new(());
static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "azurose-engine-external-writes-{label}-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create engine test temp dir");
        let path = azurose_core::paths::canonicalize_clean(&path).unwrap_or(path);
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

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime")
        .block_on(future)
}

/// Counting opener over real backing files, with an optional one-URI gate that blocks
/// `open_rw` until released (simulates a slow provider write so busy windows are real).
struct GateState {
    uri: Mutex<Option<String>>,
    entered: AtomicBool,
    release: AtomicBool,
}

struct CountingOpener {
    map: HashMap<String, PathBuf>,
    reads: Arc<Mutex<HashMap<String, usize>>>,
    rws: Arc<Mutex<HashMap<String, usize>>>,
    gate: Arc<GateState>,
}

impl CountingOpener {
    fn count(table: &Arc<Mutex<HashMap<String, usize>>>, uri: &str) -> usize {
        table.lock().unwrap().get(uri).copied().unwrap_or(0)
    }
    fn clear(&self) {
        self.reads.lock().unwrap().clear();
        self.rws.lock().unwrap().clear();
    }
}

impl UriOpener for CountingOpener {
    fn open(&self, uri: &str) -> Option<File> {
        *self.reads.lock().unwrap().entry(uri.to_owned()).or_default() += 1;
        self.map.get(uri).and_then(|p| File::open(p).ok())
    }
    fn open_rw(&self, uri: &str) -> Option<File> {
        *self.rws.lock().unwrap().entry(uri.to_owned()).or_default() += 1;
        let gated = self.gate.uri.lock().unwrap().as_deref() == Some(uri)
            && !self.gate.release.load(Ordering::Relaxed);
        if gated {
            self.gate.entered.store(true, Ordering::Relaxed);
            let start = Instant::now();
            while !self.gate.release.load(Ordering::Relaxed) && start.elapsed() < Duration::from_secs(15) {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        self.map.get(uri).and_then(|p| {
            std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(p)
                .ok()
        })
    }
}

fn write_wav(path: &Path) {
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&36u32.to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&44_100u32.to_le_bytes());
    wav.extend_from_slice(&176_400u32.to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    let data = vec![0u8; 44_100];
    wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
    wav.extend_from_slice(&data);
    let riff_len = (wav.len() - 8) as u32;
    wav[4..8].copy_from_slice(&riff_len.to_le_bytes());
    std::fs::write(path, wav).unwrap();
}

fn stamp_of(path: &Path) -> (i64, i64) {
    let meta = std::fs::metadata(path).unwrap();
    let ms = meta
        .modified()
        .unwrap()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    (ms, meta.len() as i64)
}

struct Seeded {
    engine: Arc<Engine>,
    opener: Arc<CountingOpener>,
    gate: Arc<GateState>,
    /// (logical id, uri) per SAF track, in seed order.
    tracks: Vec<(String, String)>,
}

/// Seeds `names` as SAF wav tracks behind a counting opener, starts a feed-expected
/// engine, pushes the feed and drains the startup scan.
fn seed_saf_engine(dir: &TempDir, names: &[&str]) -> Seeded {
    let mut map: HashMap<String, PathBuf> = HashMap::new();
    let mut feed = ExternalFeed::new();
    let mut tracks = Vec::new();
    let gate = Arc::new(GateState {
        uri: Mutex::new(None),
        entered: AtomicBool::new(false),
        release: AtomicBool::new(false),
    });
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).unwrap();
    for name in names {
        let backing = music.join(format!("{name}.wav"));
        write_wav(&backing);
        let uri = format!("content://tree/{name}.wav");
        let doc = format!("primary:Music/{name}.wav");
        let (mtime, size) = stamp_of(&backing);
        map.insert(uri.clone(), backing);
        tracks.push((format!("/saf/{doc}"), uri.clone()));
        feed.add_saf_file(SafFile {
            document_id: doc,
            uri,
            mtime_ms: mtime,
            size,
        });
    }
    let opener = Arc::new(CountingOpener {
        map,
        reads: Arc::new(Mutex::new(HashMap::new())),
        rws: Arc::new(Mutex::new(HashMap::new())),
        gate: Arc::clone(&gate),
    });
    let dyn_opener: Arc<dyn UriOpener> = opener.clone();
    feed.set_opener(dyn_opener);

    CoverPaths::set_app_dir(dir.path().to_path_buf());
    Scanner::scan_sources(
        &[&feed],
        ScanOptions {
            prune: azurose_core::scanner::PrunePolicy::Never,
            max_threads: Some(1),
            force: false,
            resync_covers: false,
        },
        None,
        None,
    )
    .unwrap();
    assert_eq!(LibraryStore::load().unwrap().iter().map(|a| a.tracks.len()).sum::<usize>(), names.len());

    let settings = AppSettings {
        enable_tray: false,
        enable_discord_rpc: false,
        watch_folders: false,
        scan_on_startup: false,
        ..AppSettings::default()
    };
    let (backend, _handle) = MockBackend::new();
    let engine = engine_start_in_dir_with(
        dir.path().to_path_buf(),
        EngineOptions::new(Box::new(backend))
            .with_settings(settings)
            .with_external_feed_expected(true),
    );
    wait_scan_finished(&engine);
    assert!(engine.send(Command::Library(library::Command::SetExternalFeed(
        library::ExternalFeedUpdate(feed),
    ))));
    Seeded {
        engine,
        opener,
        gate,
        tracks,
    }
}

fn wait_scan_finished(engine: &Engine) {
    block_on(async {
        tokio::time::timeout(Duration::from_secs(20), async {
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
            panic!("event stream ended before ScanFinished");
        })
        .await
        .expect("timed out waiting for ScanFinished")
    })
}

fn wait_tags_saved(engine: &Engine) -> usize {
    block_on(async {
        tokio::time::timeout(Duration::from_secs(20), async {
            while let Some(event) = engine.next_event().await {
                if let EventKind::Tags(azurose_engine::protocol::event::tags::Event::Saved { written, .. }) =
                    event.kind
                {
                    return written;
                }
            }
            panic!("event stream ended before Tags Saved");
        })
        .await
        .expect("timed out waiting for Tags Saved")
    })
}

fn wait_for_notices<F: FnMut(&str) -> bool>(engine: &Engine, mut done: F) {
    block_on(async {
        tokio::time::timeout(Duration::from_secs(30), async {
            while let Some(event) = engine.next_event().await {
                if let EventKind::Engine(azurose_engine::protocol::event::engine::Event::Notice { text, .. }) =
                    event.kind
                    && done(&text)
                {
                    return;
                }
            }
            panic!("event stream ended");
        })
        .await
        .expect("timed out waiting for notice")
    })
}

fn wait_entered(gate: &GateState) {
    let start = Instant::now();
    while !gate.entered.load(Ordering::Relaxed) {
        assert!(start.elapsed() < Duration::from_secs(10), "gated open_rw never entered");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn shutdown(engine: &Engine) {
    assert!(engine.shutdown());
    block_on(async {
        tokio::time::timeout(Duration::from_secs(20), async {
            while let Some(event) = engine.next_event().await {
                if matches!(
                    event.kind,
                    EventKind::Engine(
                        azurose_engine::protocol::event::engine::Event::ShutdownComplete
                    )
                ) {
                    return;
                }
            }
        })
        .await
        .expect("engine did not shut down");
    });
}

fn rg_job(track_id: &str, gain_db: f32) -> RgAlbumJob {
    RgAlbumJob {
        album_mode: true,
        tracks: vec![RgTrackMeasure::measured(
            track_id,
            azurose_core::r128::R128TrackResult {
                gain_db,
                peak: 0.5,
                integrated_lufs: -20.0,
                block_energies: vec![0.01; 8],
            },
        )],
    }
}

fn track_of(logical_id: &str) -> azurose_core::Track {
    LibraryStore::load()
        .unwrap()
        .iter()
        .flat_map(|a| a.tracks.iter())
        .find(|t| t.file_path == logical_id)
        .cloned()
        .unwrap_or_else(|| panic!("track {logical_id} in library"))
}

/// Finding 5: editing one SAF file reopens only that file, and the stored feed stamp
/// is refreshed (a following Rescan does not reparse it).
#[test]
fn tag_edit_rescans_only_the_edited_saf_file_and_updates_its_stamp() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("narrowed-rescan");
    let seeded = seed_saf_engine(&dir, &["one", "two"]);
    let (logical_a, uri_a) = seeded.tracks[0].clone();
    let (_logical_b, uri_b) = seeded.tracks[1].clone();

    seeded.opener.clear();
    assert!(seeded.engine.send(Command::Tags(tags::Command::Save {
        paths: vec![PathBuf::from(&logical_a)],
        album_key: None,
        edit: TagEdit {
            title: Some("Edited".to_owned()),
            ..TagEdit::default()
        },
    })));
    assert_eq!(wait_tags_saved(&seeded.engine), 1, "one file written");

    assert_eq!(
        CountingOpener::count(&seeded.opener.reads, &uri_b),
        0,
        "the unedited SAF file must not be reopened"
    );
    assert!(
        CountingOpener::count(&seeded.opener.reads, &uri_a) >= 1,
        "the edited SAF file is rescanned"
    );
    assert_eq!(track_of(&logical_a).title, "Edited");

    // Stamp proof: rewrite the backing file externally (title + size change). A bare
    // Rescan trusts the stored feed stamp: with the stamp patched after the edit, the
    // walk stamp matches the library and nothing reparses (title stays "Edited");
    // with a stale pre-edit stamp it would mismatch and reparse (title would flip).
    azurose_core::TagWriter::write(
        &dir.path().join("music/one.wav"),
        &TagEdit {
            title: Some("External Rewrite".to_owned()),
            ..TagEdit::default()
        },
    )
    .unwrap();
    assert!(seeded.engine.send(Command::Library(library::Command::Rescan)));
    wait_scan_finished(&seeded.engine);
    assert_eq!(
        track_of(&logical_a).title,
        "Edited",
        "stored feed stamp must be refreshed after the edit (no reparse on Rescan)"
    );
    shutdown(&seeded.engine);
}

/// Finding 6: two ReplayGain batches submitted during a tag write both apply after it.
#[test]
fn replay_gain_batches_queue_behind_a_tag_write_and_both_apply() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("rg-queue");
    let seeded = seed_saf_engine(&dir, &["one", "two"]);
    let (logical_a, uri_a) = seeded.tracks[0].clone();
    let (logical_b, _uri_b) = seeded.tracks[1].clone();

    *seeded.gate.uri.lock().unwrap() = Some(uri_a.clone());
    seeded.opener.clear();
    assert!(seeded.engine.send(Command::Tags(tags::Command::Save {
        paths: vec![PathBuf::from(&logical_a)],
        album_key: None,
        edit: TagEdit {
            title: Some("Blocked".to_owned()),
            ..TagEdit::default()
        },
    })));
    wait_entered(&seeded.gate);

    for job in [rg_job(&logical_a, -3.0), rg_job(&logical_b, -5.0)] {
        assert!(seeded.engine.send(Command::Library(library::Command::ApplyReplayGain(vec![
            job
        ]))));
    }
    seeded.gate.release.store(true, Ordering::Relaxed);

    let mut applied = 0usize;
    wait_for_notices(&seeded.engine, |text| {
        if text.starts_with("ReplayGain applied") {
            applied += 1;
        }
        applied >= 2 && text.starts_with("ReplayGain applied")
    });
    // The tag write also completes; drain its Saved event if still queued.
    let _ = track_of(&logical_a);
    assert!(
        track_of(&logical_a).replay_gain.track_gain_db.is_some(),
        "first queued batch applied"
    );
    assert!(
        track_of(&logical_b).replay_gain.track_gain_db.is_some(),
        "second queued batch applied"
    );
    shutdown(&seeded.engine);
}

/// Finding 7: ScanFolders and ScanReplayGain arriving during a platform ReplayGain
/// apply are deferred (pending flags), not dropped.
#[test]
fn scan_folders_and_replay_gain_scan_defer_behind_rg_apply() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("rg-defer");
    let seeded = seed_saf_engine(&dir, &["one"]);
    let (logical_a, uri_a) = seeded.tracks[0].clone();

    *seeded.gate.uri.lock().unwrap() = Some(uri_a.clone());
    assert!(seeded.engine.send(Command::Library(library::Command::ApplyReplayGain(vec![
        rg_job(&logical_a, -3.0)
    ]))));
    wait_entered(&seeded.gate);

    let folder = dir.path().join("folder");
    std::fs::create_dir_all(&folder).unwrap();
    let mut flac = Vec::new();
    flac.extend_from_slice(b"fLaC");
    flac.extend_from_slice(&[0x80, 0x00, 0x00, 0x22]);
    flac.extend_from_slice(&[0x10, 0x00, 0x10, 0x00]);
    flac.extend_from_slice(&[0x00; 6]);
    flac.extend_from_slice(&[0x0A, 0xC4, 0x42, 0xF0, 0x00, 0x00, 0xAC, 0x44]);
    flac.extend_from_slice(&[0x00; 16]);
    flac.extend_from_slice(&[0xFF, 0xF8, 0x00, 0x00]);
    std::fs::write(folder.join("new.flac"), &flac).unwrap();

    assert!(seeded.engine.send(Command::Library(library::Command::ScanFolders(vec![
        folder.clone()
    ]))));
    assert!(seeded.engine.send(Command::Library(
        library::Command::ScanReplayGain
    )));
    seeded.gate.release.store(true, Ordering::Relaxed);

    let mut applied = false;
    let mut scanned = false;
    let mut engine_rg = false;
    block_on(async {
        tokio::time::timeout(Duration::from_secs(30), async {
            while let Some(event) = engine_next(&seeded.engine).await {
                match &event.kind {
                    EventKind::Engine(
                        azurose_engine::protocol::event::engine::Event::Notice { text, .. },
                    ) => {
                        if text.starts_with("ReplayGain applied") {
                            applied = true;
                        } else if text.starts_with("ReplayGain complete")
                            || text.starts_with("ReplayGain failed")
                        {
                            engine_rg = true;
                        }
                    }
                    // Round-3 nit 4: any ScanFinished is not enough (the deferred RG
                    // scan or another scan could finish first) — the deferred
                    // ScanFolders scan must actually have imported the new file.
                    EventKind::Library(
                        azurose_engine::protocol::event::library::Event::ScanFinished { .. },
                    ) => {
                        scanned = scanned || LibraryStore::load().unwrap().iter().any(|album| {
                            album
                                .tracks
                                .iter()
                                .any(|t| Path::new(&t.file_path).ends_with("folder/new.flac"))
                        });
                    }
                    _ => {}
                }
                if applied && scanned && engine_rg {
                    return;
                }
            }
            panic!("event stream ended: applied={applied} scanned={scanned} engine_rg={engine_rg}");
        })
        .await
        .expect("timed out waiting for deferred work");
    });
    assert!(applied && scanned && engine_rg);
    shutdown(&seeded.engine);
}

async fn engine_next(engine: &Engine) -> Option<azurose_engine::protocol::Event> {
    engine.next_event().await
}
