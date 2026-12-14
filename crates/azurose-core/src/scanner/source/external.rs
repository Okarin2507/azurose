//! The Android platform feed: MediaStore files, volume roots and SAF documents.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::paths::CoverPaths;
use crate::settings::{AppSettings, KEY_KNOWN_VOLUME_ROOTS};

use super::super::{Scanner, file_stamp};
use super::dirs::folder_image_files;
use super::{Gone, RootEvidence, RootStatus, TrackSource, Walk, WalkEntry};

/// Prefix of the path-shaped identity given to tracks that come from the Storage Access Framework.
/// The real `content://` URI is kept in [`SafFile::uri`] (and in the track's `src`).
pub const SAF_PREFIX: &str = "/saf/";

/// Logical, path-shaped identity for a SAF document:
/// `primary:Music/Album/01.flac` -> `/saf/primary:Music/Album/01.flac`. Folder grouping, IDs and
/// missing detection all work on it (ADR 0002 keeps the form frozen).
pub fn saf_logical_path(document_id: &str) -> String {
    format!("{SAF_PREFIX}{}", document_id.trim_start_matches('/'))
}

pub fn is_saf_path(id: &str) -> bool {
    id.starts_with(SAF_PREFIX)
}

/// iOS bookmark IDs (`root:<rootId>/<relPath>`). The future iOS source resolves them; the feed
/// treats them as opaque and never probes them as paths.
pub fn is_root_id(id: &str) -> bool {
    id.starts_with("root:")
}

/// Opens a SAF document (`content://` URI) as an owned read-only file. On Android this is backed by
/// `ContentResolver.openFileDescriptor(..).detachFd()`; Rust takes ownership and closes it.
pub trait UriOpener: Send + Sync {
    fn open(&self, uri: &str) -> Option<fs::File>;

    /// Opens the same document read-write for the tag/ReplayGain fd backend (Android
    /// `openFileDescriptor(uri, "rw")`). `uri` is a SAF `content://` URI, or a MediaStore
    /// file path the platform side resolves itself. The default (no platform opener) is
    /// `None`, so writes fall back to the path backend.
    fn open_rw(&self, _uri: &str) -> Option<fs::File> {
        None
    }
}

/// A document found by walking a SAF tree on the Kotlin side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafFile {
    pub document_id: String,
    pub uri: String,
    /// `COLUMN_LAST_MODIFIED` (milliseconds since epoch).
    pub mtime_ms: i64,
    pub size: i64,
}

/// A volume root (a real path) or a SAF tree root (a document ID) with the status the platform
/// layer observed. A revoked SAF grant is [`RootStatus::Unreadable`], not absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedRoot {
    pub root: String,
    pub status: RootStatus,
}

impl FeedRoot {
    pub fn new(root: impl Into<String>, status: RootStatus) -> Self {
        Self {
            root: root.into(),
            status,
        }
    }
}

/// Everything one platform feed exposes in one scan.
///
/// - `files`: explicit files, e.g. enumerated from `MediaStore`.
/// - `roots`: their volume roots; a root the platform did not query is simply absent from the list
///   (its tracks are then kept, never pruned).
/// - `saf_files` / `saf_roots`: SAF documents and their tree roots.
///
/// IDs are compared case-insensitively (Android shared storage), and a SAF volume root
/// (`primary:`) contains its children even though the logical child path glues onto it
/// (`/saf/primary:Music/...`), the `LoweredDirs` rule from the 1.x Android scanner.
#[derive(Default, Clone)]
pub struct ExternalFeed {
    files: Vec<PathBuf>,
    roots: Vec<FeedRoot>,
    saf_files: Vec<SafFile>,
    saf_roots: Vec<FeedRoot>,
    opener: Option<Arc<dyn UriOpener>>,
    /// Lowercased logical ID -> index in `saf_files`.
    saf_index: HashMap<String, usize>,
}

impl ExternalFeed {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_opener(opener: Arc<dyn UriOpener>) -> Self {
        Self {
            opener: Some(opener),
            ..Self::default()
        }
    }

    pub fn set_opener(&mut self, opener: Arc<dyn UriOpener>) -> &mut Self {
        self.opener = Some(opener);
        self
    }

    /// Adds one explicit file (a `MediaStore.DATA` path).
    pub fn add_file(&mut self, path: impl Into<PathBuf>) -> &mut Self {
        self.files.push(path.into());
        self
    }

    pub fn add_files(&mut self, paths: impl IntoIterator<Item = PathBuf>) -> &mut Self {
        self.files.extend(paths);
        self
    }

    /// Adds one volume root with the status the platform observed.
    pub fn add_volume_root(&mut self, root: impl Into<String>, status: RootStatus) -> &mut Self {
        self.roots.push(FeedRoot::new(root, status));
        self
    }

    /// Adds one SAF tree root (its document ID) with the status the platform observed.
    pub fn add_saf_root(
        &mut self,
        document_id: impl Into<String>,
        status: RootStatus,
    ) -> &mut Self {
        self.saf_roots.push(FeedRoot::new(document_id, status));
        self
    }

    /// Adds one SAF document. The last document with a given ID wins.
    pub fn add_saf_file(&mut self, doc: SafFile) -> &mut Self {
        let key = self.key(&saf_logical_path(&doc.document_id));
        match self.saf_index.get(&key) {
            Some(&idx) => self.saf_files[idx] = doc,
            None => {
                self.saf_index.insert(key, self.saf_files.len());
                self.saf_files.push(doc);
            }
        }
        self
    }

    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    pub fn volume_roots(&self) -> &[FeedRoot] {
        &self.roots
    }

    pub fn saf_files(&self) -> &[SafFile] {
        &self.saf_files
    }

    pub fn saf_roots(&self) -> &[FeedRoot] {
        &self.saf_roots
    }

    fn saf_document(&self, id: &str) -> Option<&SafFile> {
        self.saf_index
            .get(&self.key(id))
            .and_then(|&idx| self.saf_files.get(idx))
    }

    /// The `content://` URI backing a SAF logical id (`/saf/<document id>`), if the feed
    /// listed it. The engine's tag/ReplayGain fd writes route through this.
    pub fn saf_uri(&self, id: &str) -> Option<String> {
        self.saf_document(id).map(|doc| doc.uri.clone())
    }

    /// Whether an opener is attached (SAF documents can be opened for metadata/tags).
    pub fn has_opener(&self) -> bool {
        self.opener.is_some()
    }

    /// A narrowed copy holding only `ids` (SAF logical ids and/or real paths), with the
    /// same opener and **no roots** — for scoped rescans (the Android tag editor re-scans
    /// just the edited files, WP6.4 review fix: a full-feed rescan re-reads the library).
    pub fn subset(&self, ids: &[&str]) -> ExternalFeed {
        let wanted: HashSet<String> = ids.iter().map(|id| self.key(id)).collect();
        let mut out = ExternalFeed {
            opener: self.opener.clone(),
            ..ExternalFeed::default()
        };
        for doc in &self.saf_files {
            if wanted.contains(&self.key(&saf_logical_path(&doc.document_id))) {
                out.add_saf_file(doc.clone());
            }
        }
        for file in &self.files {
            if wanted.contains(&self.key(&file.to_string_lossy())) {
                out.files.push(file.clone());
            }
        }
        out
    }

    /// Refreshes one SAF document's `(mtime_ms, size)` stamp (after a tag write through
    /// the fd backend the stored stamp is stale until the next platform gather).
    /// Returns whether the document was in the feed.
    pub fn update_saf_stamp(&mut self, logical_id: &str, mtime_ms: i64, size: i64) -> bool {
        let Some(&idx) = self.saf_index.get(&self.key(logical_id)) else {
            return false;
        };
        let Some(doc) = self.saf_files.get_mut(idx) else {
            return false;
        };
        doc.mtime_ms = mtime_ms;
        doc.size = size;
        true
    }

    /// Opens `id` read-write through the opener: SAF documents by their `content://` URI,
    /// real paths by passing the path to the opener (the Android side resolves a MediaStore
    /// path to its row URI). `None` when no opener is attached or it refuses.
    pub fn open_rw(&self, id: &str) -> Option<fs::File> {
        let opener = self.opener.as_ref()?;
        if let Some(doc) = self.saf_document(id) {
            return opener.open_rw(&doc.uri);
        }
        if is_saf_path(id) || is_root_id(id) {
            return None;
        }
        opener.open_rw(id)
    }
}

impl TrackSource for ExternalFeed {
    fn walk(&self, cancel: &dyn Fn() -> bool) -> Walk {
        let mut entries: Vec<WalkEntry> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut interrupted = false;

        for doc in &self.saf_files {
            if cancel() {
                interrupted = true;
                break;
            }
            let id = saf_logical_path(&doc.document_id);
            if !Scanner::is_audio_file(Path::new(&id)) || !seen.insert(self.key(&id)) {
                continue;
            }
            entries.push(WalkEntry {
                id,
                stamp: Some((doc.mtime_ms, doc.size)),
            });
        }

        if !interrupted {
            for file in &self.files {
                if cancel() {
                    interrupted = true;
                    break;
                }
                if !Scanner::is_audio_file(file) {
                    continue;
                }
                // A file that cannot be statted is skipped; the root evidence still decides
                // whether a stored track under it is missing.
                let Some(stamp) = file_stamp(file) else {
                    continue;
                };
                entries.push(WalkEntry {
                    id: file.to_string_lossy().into_owned(),
                    stamp: Some(stamp),
                });
            }
        }

        let mut roots: Vec<RootEvidence> = Vec::new();
        for root in &self.roots {
            roots.push(RootEvidence {
                root: root.root.clone(),
                status: volume_root_evidence(root, interrupted),
            });
        }
        for root in &self.saf_roots {
            roots.push(RootEvidence {
                root: saf_logical_path(&root.root),
                status: downgrade(root.status, interrupted),
            });
        }

        Walk {
            entries,
            roots,
            aliases: Vec::new(),
        }
    }

    fn key(&self, id: &str) -> String {
        id.to_lowercase()
    }

    fn play_uri(&self, id: &str) -> Option<String> {
        if let Some(doc) = self.saf_document(id) {
            return Some(doc.uri.clone());
        }
        if is_saf_path(id) || is_root_id(id) {
            return None;
        }
        Some(CoverPaths::to_file_url(Path::new(id)))
    }

    fn open(&self, id: &str) -> Option<fs::File> {
        if let Some(doc) = self.saf_document(id) {
            return self.opener.as_ref()?.open(&doc.uri);
        }
        if is_saf_path(id) || is_root_id(id) {
            return None;
        }
        fs::File::open(id).ok()
    }

    fn stamp(&self, id: &str) -> Option<(i64, i64)> {
        if let Some(doc) = self.saf_document(id) {
            return Some((doc.mtime_ms, doc.size));
        }
        if is_saf_path(id) || is_root_id(id) {
            return None;
        }
        file_stamp(Path::new(id))
    }

    fn confirm_gone(&self, id: &str) -> Gone {
        if is_saf_path(id) {
            if self.saf_document(id).is_some() {
                return Gone::Present;
            }
            // Not listed by the provider: gone only when it walked a tree that contains the ID
            // completely. A revoked grant is Unreadable, so this stays Unknown.
            let key = self.key(id);
            let complete = self.saf_roots.iter().any(|root| {
                root.status == RootStatus::Complete
                    && self.is_under(&key, &saf_logical_path(&root.root))
            });
            return if complete { Gone::Gone } else { Gone::Unknown };
        }
        if is_root_id(id) {
            return Gone::Unknown;
        }
        if Path::new(id).exists() {
            Gone::Present
        } else {
            Gone::Gone
        }
    }

    fn folder_images(&self, folder: &str) -> Option<Vec<PathBuf>> {
        if is_saf_path(folder) || is_root_id(folder) || !Path::new(folder).is_absolute() {
            return None;
        }
        Some(folder_image_files(folder))
    }

    fn owns(&self, id: &str) -> bool {
        is_saf_path(id) || is_root_id(id) || Path::new(id).is_absolute()
    }

    fn is_under(&self, id: &str, root: &str) -> bool {
        let id = self.key(id);
        let root = self.key(root.trim_end_matches(['/', '\\']));
        if id.len() <= root.len() || !id.starts_with(&root) {
            return false;
        }
        matches!(id.as_bytes().get(root.len()), Some(b'/') | Some(b'\\'))
            // A SAF volume root ("/saf/primary:") has its children glued on ("/saf/primary:Music").
            || (root.starts_with(SAF_PREFIX) && root.ends_with(':'))
    }
}

fn downgrade(status: RootStatus, interrupted: bool) -> RootStatus {
    if interrupted && status == RootStatus::Complete {
        RootStatus::Partial
    } else {
        status
    }
}

/// Evidence for one volume root at walk time (WP6.4 review blocker): the feed is a
/// snapshot the platform gathered earlier, and a volume can vanish (SD card ejected)
/// while the process lives. A `Complete` root whose directory no longer exists or is
/// not a readable directory must never be decisive — report it `Absent` (suspect) so
/// `Safe` prune keeps its tracks until a fresh gather says otherwise.
fn volume_root_evidence(root: &FeedRoot, interrupted: bool) -> RootStatus {
    let status = downgrade(root.status, interrupted);
    if status == RootStatus::Complete {
        let path = Path::new(&root.root);
        // Only real filesystem volume roots can vanish; `root:` bookmark ids and other
        // non-path roots are the platform's to report.
        if path.is_absolute() && !(path.is_dir() && fs::read_dir(path).is_ok()) {
            return RootStatus::Absent;
        }
    }
    status
}

/// The volume roots remembered from the last successful MediaStore query.
pub fn known_volume_roots(settings: &AppSettings) -> Vec<String> {
    settings
        .extra
        .get(KEY_KNOWN_VOLUME_ROOTS)
        .and_then(|value| value.as_array())
        .map(|roots| {
            roots
                .iter()
                .filter_map(|root| root.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// Records the volume roots a successful MediaStore query can currently see and returns
/// [`RootStatus::Absent`] roots for the remembered volumes that vanished from it (owner decision 9,
/// ADR 0001 C2.6). Pass them to [`ExternalFeed::add_volume_root`] so an ejected SD card turns its
/// tracks suspect instead of emptying the library.
///
/// Call it only after a successful query: a failed or permission-less query means "unreadable",
/// not "ejected". A vanished root stays remembered, so it keeps reporting its tracks as suspect
/// until it comes back or the user removes them (`PrunePolicy::ForceAll`). The caller saves
/// `settings`.
pub fn remember_volume_roots(settings: &mut AppSettings, seen: &[String]) -> Vec<FeedRoot> {
    let previous = known_volume_roots(settings);
    let mut remembered = previous.clone();
    for root in seen {
        if !remembered.iter().any(|known| known == root) {
            remembered.push(root.clone());
        }
    }
    remembered.sort();
    remembered.dedup();

    let absent: Vec<FeedRoot> = previous
        .iter()
        .filter(|root| !seen.iter().any(|seen| seen == *root))
        .map(|root| FeedRoot::new(root.clone(), RootStatus::Absent))
        .collect();
    settings.extra.insert(
        KEY_KNOWN_VOLUME_ROOTS.to_owned(),
        serde_json::Value::from(remembered),
    );
    absent
}
