//! The Android library source across uniffi (WP6.4): the Kotlin MediaStore/SAF feed and
//! the `UriOpener` foreign trait from the WP6.1 classification (plan §8).
//!
//! Shape (legacy push model, kept): Kotlin gathers one snapshot — MediaStore files/roots
//! plus SAF walks (`data/library/` in the plugin) — and pushes it here; the engine stores
//! it as core's `ExternalFeed` and folds it into every scan as a `TrackSource`, opening
//! SAF documents through the opener for metadata, covers, tags, ReplayGain and lyrics.
//! A Rust→Kotlin *pull* trait (`LibraryFeed`) was considered and dropped: the walk is
//! slow and cancellable on the Kotlin side, and the scan worker must not block inside a
//! foreign call between directories (see `docs/Architect.md`, WP6.4).
//!
//! Registration mirrors the backend (WP6.2): `engine_register_uri_opener` before the
//! engine starts parks the opener for the winning `init` to adopt into `EngineOptions`;
//! after start it replaces the engine's opener directly. `engine_set_library_feed` before
//! start parks the snapshot and `init_bridge` applies it to the fresh engine; after start
//! it sends the engine command. Foreign calls run under
//! [`guard_panic`](super::backend::guard_panic): a throwing Kotlin `openFd` becomes
//! `None`, never an unwind into the coordinator (WP6.2 review blocker).

use std::fs::File;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use azurose_core::scanner::{ExternalFeed, FeedRoot, RootStatus, SafFile};
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::library;
use azurose_engine::protocol::command::library::{ExternalFeedUpdate, UriOpenerUpdate};

use super::backend::guard_panic;
use super::replaygain::RgAlbumJobU;
use super::types::EngineErrorU;

/// Hands Rust an fd for a `content://` URI (the WP6.1 classified `UriOpener`).
///
/// `open_fd` must transfer ownership (`ParcelFileDescriptor.detachFd()`): Rust wraps the
/// fd in a `File` and closes it. `open_rw_fd` is the same door in `"rw"` mode for the
/// tag/ReplayGain fd backend ( SAF documents and MediaStore rows the app may rewrite).
/// Both arrive on engine/scan worker threads: implement them as quick resolver calls,
/// never call back into the engine synchronously.
#[uniffi::export(with_foreign)]
pub trait UriOpener: Send + Sync {
    fn open_fd(&self, uri: String) -> Option<i32>;
    fn open_rw_fd(&self, uri: String) -> Option<i32>;
}

/// Core's opener over the foreign one, under the panic guard (module docs).
pub struct ForeignUriOpener {
    inner: Arc<dyn UriOpener>,
}

impl ForeignUriOpener {
    pub fn new(inner: Arc<dyn UriOpener>) -> Self {
        Self { inner }
    }

    fn open_with(&self, uri: &str, rw: bool) -> Option<File> {
        let uri = uri.to_owned();
        let fd = guard_panic("uri opener", || {
            if rw {
                self.inner.open_rw_fd(uri)
            } else {
                self.inner.open_fd(uri)
            }
        })??;
        fd_to_file(fd)
    }
}

impl azurose_core::scanner::UriOpener for ForeignUriOpener {
    fn open(&self, uri: &str) -> Option<File> {
        self.open_with(uri, false)
    }

    fn open_rw(&self, uri: &str) -> Option<File> {
        self.open_with(uri, true)
    }
}

/// Ownership transfer for a detached fd. Negative fds are refused outright: wrapping one
/// in a `File` would be undefined behaviour, and Kotlin signals failure with `null`
/// anyway (a `-1` here means a misbehaving foreign side).
#[cfg(unix)]
fn fd_to_file(fd: i32) -> Option<File> {
    use std::os::unix::io::FromRawFd;
    (fd >= 0).then(|| unsafe { File::from_raw_fd(fd) })
}

#[cfg(not(unix))]
fn fd_to_file(_fd: i32) -> Option<File> {
    // Detached fds are a Unix/Android concept; other hosts have no SAF documents.
    None
}

/// One SAF document from a Kotlin tree walk (core `SafFile`).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SafDocumentU {
    pub document_id: String,
    pub uri: String,
    pub mtime_ms: i64,
    pub size: i64,
}

impl From<SafDocumentU> for SafFile {
    fn from(doc: SafDocumentU) -> Self {
        Self {
            document_id: doc.document_id,
            uri: doc.uri,
            mtime_ms: doc.mtime_ms,
            size: doc.size,
        }
    }
}

/// A feed root's observed status (core `RootStatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum RootStatusU {
    Complete,
    Partial,
    Unreadable,
    Absent,
    EmptySuspect,
}

impl From<RootStatusU> for RootStatus {
    fn from(status: RootStatusU) -> Self {
        match status {
            RootStatusU::Complete => RootStatus::Complete,
            RootStatusU::Partial => RootStatus::Partial,
            RootStatusU::Unreadable => RootStatus::Unreadable,
            RootStatusU::Absent => RootStatus::Absent,
            RootStatusU::EmptySuspect => RootStatus::EmptySuspect,
        }
    }
}

/// A volume root or SAF tree root with its observed status (core `FeedRoot`).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FeedRootU {
    pub root: String,
    pub status: RootStatusU,
}

impl From<FeedRootU> for FeedRoot {
    fn from(root: FeedRootU) -> Self {
        Self {
            root: root.root,
            status: root.status.into(),
        }
    }
}

/// One gathered platform snapshot: MediaStore files + volume roots, SAF documents + tree
/// roots. Empty MediaStore roots mean "not queried" (permission missing/failed): the
/// engine keeps those tracks (core `ExternalFeed` root-evidence rules).
#[derive(Debug, Clone, Default, PartialEq, Eq, uniffi::Record)]
pub struct LibraryFeedU {
    pub files: Vec<String>,
    pub roots: Vec<FeedRootU>,
    pub saf_files: Vec<SafDocumentU>,
    pub saf_roots: Vec<FeedRootU>,
}

impl LibraryFeedU {
    pub fn into_external_feed(
        self,
        opener: Option<Arc<dyn azurose_core::scanner::UriOpener>>,
    ) -> ExternalFeed {
        let mut feed = ExternalFeed::new();
        if let Some(opener) = opener {
            feed.set_opener(opener);
        }
        feed.add_files(self.files.into_iter().map(PathBuf::from));
        for root in self.roots {
            feed.add_volume_root(root.root, root.status.into());
        }
        for doc in self.saf_files {
            feed.add_saf_file(doc.into());
        }
        for root in self.saf_roots {
            feed.add_saf_root(root.root, root.status.into());
        }
        feed
    }
}

/// Opener registered before the engine started, waiting for the winning init (module docs).
static REGISTERED_OPENER: Mutex<Option<Arc<dyn azurose_core::scanner::UriOpener>>> =
    Mutex::new(None);
/// The opener the next `engine_set_library_feed` attaches (kept in sync by registration).
static CURRENT_OPENER: Mutex<Option<Arc<dyn azurose_core::scanner::UriOpener>>> = Mutex::new(None);
/// Feed snapshot pushed before the engine started; applied by `init_bridge` after start.
static REGISTERED_FEED: Mutex<Option<ExternalFeed>> = Mutex::new(None);

fn lock<T>(slot: &Mutex<Option<T>>) -> std::sync::MutexGuard<'_, Option<T>> {
    slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Serializes park-vs-send against adopt-at-init for feeds (review nit): without the
/// gate, a feed parked in the window between `ENGINE.set` and the adopt take could be
/// stored after the take and lost. `engine_set_library_feed` holds it across the
/// running-check + send/park; `take_registered_feed` holds it across the take. The
/// command send inside is an unbounded-channel push, so holding the gate cannot block.
static FEED_GATE: Mutex<()> = Mutex::new(());
/// Same gate for the opener park/adopt pair.
static OPENER_GATE: Mutex<()> = Mutex::new(());

fn gate(slot: &'static Mutex<()>) -> std::sync::MutexGuard<'static, ()> {
    slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Registers `opener` (see module docs): parked for the next engine start, or sent to the
/// running engine. Returns `false` only when another opener is already parked pre-start
/// (first registration wins, like the backend).
#[uniffi::export]
pub fn engine_register_uri_opener(opener: Arc<dyn UriOpener>) -> bool {
    let wrapped: Arc<dyn azurose_core::scanner::UriOpener> =
        Arc::new(ForeignUriOpener::new(opener));
    let _gate = gate(&OPENER_GATE);
    *lock(&CURRENT_OPENER) = Some(Arc::clone(&wrapped));
    if let Some(engine) = crate::api::engine::engine_opt() {
        return engine.send(Command::Library(library::Command::SetUriOpener(
            UriOpenerUpdate(wrapped),
        )));
    }
    let mut slot = lock(&REGISTERED_OPENER);
    if slot.is_some() {
        return false;
    }
    *slot = Some(wrapped);
    true
}

/// Takes the parked opener, if any. Called by the init winner paths only (and by
/// `init_bridge`'s adopt step for openers parked during the start itself).
pub(crate) fn take_registered_uri_opener() -> Option<Arc<dyn azurose_core::scanner::UriOpener>> {
    let _gate = gate(&OPENER_GATE);
    lock(&REGISTERED_OPENER).take()
}

/// Takes the parked feed snapshot, if any. Called by `init_bridge` after a fresh start.
pub(crate) fn take_registered_feed() -> Option<ExternalFeed> {
    let _gate = gate(&FEED_GATE);
    lock(&REGISTERED_FEED).take()
}

/// Pushes one gathered snapshot (module docs). The currently registered opener rides
/// along; register the opener first (the plugin/service do, at attach/init).
#[uniffi::export]
pub fn engine_set_library_feed(feed: LibraryFeedU) -> Result<(), EngineErrorU> {
    // Held across running-check + send/park so the adopt take in `init_bridge` cannot
    // slip between them and lose this snapshot (review nit; see FEED_GATE).
    let _gate = gate(&FEED_GATE);
    let opener = lock(&CURRENT_OPENER).clone();
    let feed = feed.into_external_feed(opener);
    match crate::api::engine::engine_opt() {
        Some(engine) => {
            let sent = engine.send(Command::Library(library::Command::SetExternalFeed(
                ExternalFeedUpdate(feed),
            )));
            if sent {
                Ok(())
            } else {
                Err(EngineErrorU::query_failed())
            }
        }
        None => {
            *lock(&REGISTERED_FEED) = Some(feed);
            Ok(())
        }
    }
}

/// Applies loudness measured by the platform decoder (MediaCodec → `R128BatchScanner`):
/// the engine writes the tags and caches them (legacy `apply_replay_gain_results` deleted
/// per classification; ADR 0003 R4). Fire-and-forget like other commands: the outcome
/// arrives as an engine notice/library change, not this call's return beyond acceptance.
#[uniffi::export]
pub fn engine_apply_replay_gain(jobs: Vec<RgAlbumJobU>) -> Result<(), EngineErrorU> {
    let engine = crate::api::engine::engine().map_err(EngineErrorU::from)?;
    let jobs = jobs.into_iter().map(Into::into).collect();
    let sent = engine.send(Command::Library(library::Command::ApplyReplayGain(jobs)));
    if sent {
        Ok(())
    } else {
        Err(EngineErrorU::query_failed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::uniffi_api::replaygain::RgTrackMeasureU;
    use azurose_core::scanner::TrackSource;
    #[cfg(unix)]
    use azurose_core::scanner::UriOpener as CoreUriOpener;

    #[cfg(unix)]
    struct FakeOpener {
        fd: Option<i32>,
        panic: bool,
        seen_rw: Arc<Mutex<Vec<(String, bool)>>>,
    }

    #[cfg(unix)]
    impl UriOpener for FakeOpener {
        fn open_fd(&self, uri: String) -> Option<i32> {
            self.record(uri, false)
        }
        fn open_rw_fd(&self, uri: String) -> Option<i32> {
            self.record(uri, true)
        }
    }

    #[cfg(unix)]
    impl FakeOpener {
        fn record(&self, uri: String, rw: bool) -> Option<i32> {
            if self.panic {
                panic!("kotlin boom");
            }
            self.seen_rw.lock().unwrap().push((uri, rw));
            self.fd
        }
    }

    #[test]
    fn feed_conversion_keeps_files_roots_and_saf_documents() {
        let feed = LibraryFeedU {
            files: vec!["/storage/emulated/0/Music/a.flac".to_owned()],
            roots: vec![FeedRootU {
                root: "/storage/emulated/0".to_owned(),
                status: RootStatusU::Complete,
            }],
            saf_files: vec![SafDocumentU {
                document_id: "primary:Music/b.flac".to_owned(),
                uri: "content://tree/b".to_owned(),
                mtime_ms: 42,
                size: 7,
            }],
            saf_roots: vec![FeedRootU {
                root: "primary:Music".to_owned(),
                status: RootStatusU::Complete,
            }],
        }
        .into_external_feed(None);
        assert_eq!(feed.files().len(), 1);
        assert_eq!(feed.volume_roots().len(), 1);
        assert_eq!(feed.volume_roots()[0].status, RootStatus::Complete);
        assert_eq!(feed.saf_files().len(), 1);
        assert_eq!(feed.saf_files()[0].uri, "content://tree/b");
        assert_eq!(feed.saf_roots()[0].root, "primary:Music");
        assert_eq!(
            feed.saf_uri("/saf/primary:Music/b.flac").as_deref(),
            Some("content://tree/b")
        );
        // The walk reports the SAF logical id with its stamp, case-insensitive key.
        let walk = feed.walk(&|| false);
        assert!(
            walk.entries
                .iter()
                .any(|e| e.id == "/saf/primary:Music/b.flac" && e.stamp == Some((42, 7)))
        );
    }

    #[cfg(unix)]
    #[test]
    fn foreign_opener_transfers_a_real_fd_and_guards_panics() {
        use std::os::unix::io::IntoRawFd;
        let seen = Arc::new(Mutex::new(Vec::new()));
        let tmp = std::env::temp_dir().join(format!("azurose-wp64-opener-{}", std::process::id()));
        std::fs::write(&tmp, b"audio-bytes").unwrap();
        let fd = File::open(&tmp).unwrap().into_raw_fd();
        let opener = ForeignUriOpener::new(Arc::new(FakeOpener {
            fd: Some(fd),
            panic: false,
            seen_rw: Arc::clone(&seen),
        }));
        let mut file = opener.open("content://tree/a").expect("fd becomes a File");
        use std::io::Read;
        let mut buf = Vec::new();
        file.read_to_end(&mut buf).unwrap();
        assert_eq!(buf, b"audio-bytes");
        assert_eq!(
            seen.lock().unwrap().as_slice(),
            [("content://tree/a".to_owned(), false)]
        );
        let _ = std::fs::remove_file(&tmp);

        let panicking = ForeignUriOpener::new(Arc::new(FakeOpener {
            fd: None,
            panic: true,
            seen_rw: Arc::new(Mutex::new(Vec::new())),
        }));
        assert!(panicking.open("content://tree/a").is_none());
        assert!(panicking.open_rw("content://tree/a").is_none());

        let negative = ForeignUriOpener::new(Arc::new(FakeOpener {
            fd: Some(-1),
            panic: false,
            seen_rw: Arc::new(Mutex::new(Vec::new())),
        }));
        assert!(negative.open("content://tree/a").is_none());
    }

    #[test]
    fn measure_conversion_carries_block_energies_and_failures() {
        let job: azurose_core::RgAlbumJob = RgAlbumJobU {
            album_mode: true,
            tracks: vec![
                RgTrackMeasureU {
                    id: "t1".to_owned(),
                    ok: true,
                    error: None,
                    gain_db: -3.0,
                    peak: 0.5,
                    integrated_lufs: -20.0,
                    block_energies: vec![1.0, 2.0],
                },
                RgTrackMeasureU {
                    id: "t2".to_owned(),
                    ok: false,
                    error: Some("no decoder".to_owned()),
                    gain_db: 0.0,
                    peak: 0.0,
                    integrated_lufs: 0.0,
                    block_energies: vec![],
                },
            ],
        }
        .into();
        assert!(job.album_mode);
        let ok = job.tracks[0].result.as_ref().unwrap();
        assert_eq!(ok.block_energies, vec![1.0, 2.0]);
        assert_eq!(job.tracks[1].result.as_ref().unwrap_err(), "no decoder");
    }
}
