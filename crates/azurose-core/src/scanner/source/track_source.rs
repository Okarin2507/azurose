//! The source trait and the evidence it reports.

use std::fs::File;
use std::path::PathBuf;

/// One file a source found in this walk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalkEntry {
    /// The source-owned track ID: an absolute path, a `/saf/<id>` logical ID or a `root:` ID.
    pub id: String,
    /// `(mtime_ms, size)` when it could be read. The scan skips an entry without a stamp, exactly
    /// as it always skipped a file whose `stat` failed.
    pub stamp: Option<(i64, i64)>,
}

/// What a source can say about one root after a walk (ADR 0001 C2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootStatus {
    /// Walked to the end: an ID under it that the source no longer lists is really gone.
    Complete,
    /// Walked only partly (the scan was cancelled, or a sub-folder could not be read): nothing
    /// under it prunes.
    Partial,
    /// The provider could not read the root at all (a revoked SAF grant): nothing under it prunes
    /// and its tracks are not suspect either.
    Unreadable,
    /// The root is gone (an ejected volume, an unmounted drive): its tracks are suspect, never
    /// removed by `PrunePolicy::Safe` (owner decision 9).
    Absent,
    /// The root exists but is empty and looks like an unmounted mount point: its tracks are
    /// suspect.
    EmptySuspect,
}

impl RootStatus {
    /// Evidence about the same path: the more conservative status wins.
    pub(crate) fn severity(self) -> u8 {
        match self {
            Self::Complete => 0,
            Self::Partial => 1,
            Self::EmptySuspect => 2,
            Self::Absent => 3,
            Self::Unreadable => 4,
        }
    }
}

/// The evidence for one root: a folder the walker entered, a volume or tree the platform reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootEvidence {
    pub root: String,
    pub status: RootStatus,
}

/// What one source saw in one walk.
#[derive(Debug, Clone, Default)]
pub struct Walk {
    pub entries: Vec<WalkEntry>,
    pub roots: Vec<RootEvidence>,
    /// `(canonical root, root as the caller gave it)` for every input root that is a symlink. The
    /// scan keeps the IDs already stored through the alias (a library folder added as a link) and
    /// stores new files through it too.
    pub aliases: Vec<(String, String)>,
}

/// Whether an ID the source did not list is really gone, in the source's own way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gone {
    /// The ID does not exist any more: safe to remove under a completely walked root.
    Gone,
    /// It still exists but was not listed (for example a MediaStore entry the provider skipped).
    Present,
    /// The source cannot tell (no complete walk of the containing root, an unresolved bookmark):
    /// keep the track.
    Unknown,
}

/// One way a platform stores tracks.
///
/// The trait is `Send + Sync`: every source may be used from the parallel parse stage.
pub trait TrackSource: Send + Sync {
    /// Lists every track this source can see right now and reports per-root evidence.
    ///
    /// `cancel` is polled between directories; a walk cut short marks the affected roots
    /// [`RootStatus::Partial`], so a cancelled scan can never prune anything.
    fn walk(&self, cancel: &dyn Fn() -> bool) -> Walk;

    /// The identity of `id` for dedupe and missing detection. Case-sensitive on Linux and iOS,
    /// lowercased on Windows and Android shared storage (ADR 0001 C2.3).
    fn key(&self, id: &str) -> String;

    /// The play URI stored as `TrackDto.src`: a `content://` URI for a SAF document, a `file://`
    /// URL for a real file, `None` when the platform resolves it another way (iOS `root:` IDs).
    fn play_uri(&self, id: &str) -> Option<String>;

    /// Opens `id` for tag and embedded-cover reading. `None` is a temporary failure and the file
    /// is retried on the next scan.
    fn open(&self, id: &str) -> Option<File>;

    /// `(mtime_ms, size)` of `id`, when the platform can provide it. Optional: the scan takes its
    /// stamps from [`WalkEntry::stamp`].
    fn stamp(&self, _id: &str) -> Option<(i64, i64)> {
        None
    }

    /// Whether `id` is gone. Only consulted for a root that was walked completely
    /// (ADR 0001 C2.4); core never probes an ID itself.
    fn confirm_gone(&self, id: &str) -> Gone;

    /// Folder cover image files in the directory `folder`, most preferred first (`cover.*` before
    /// `folder.*`), or `None` when `folder` is not a readable filesystem folder (SAF documents, an
    /// iOS root that is not open).
    fn folder_images(&self, _folder: &str) -> Option<Vec<PathBuf>> {
        None
    }

    /// The ID this source gives today to a file that an earlier build stored as `stored`, when the
    /// two differ. The scan then renames the stored track instead of adding the file again.
    fn adopt(&self, _stored: &str) -> Option<String> {
        None
    }

    /// Whether this source produced `id` in an earlier scan. Used to route a stored ID back to
    /// the source that owns its key rule, playback URI and I/O.
    fn owns(&self, id: &str) -> bool;

    /// Whether `id` lies strictly under `root`, in this source's identity rule. Used for prune
    /// classification only; the deepest matching root wins.
    fn is_under(&self, id: &str, root: &str) -> bool;
}
