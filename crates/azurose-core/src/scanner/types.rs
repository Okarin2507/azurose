//! Scan options, progress and result types.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanPhase {
    Discovering,
    Scanning,
    Covers,
}

impl ScanPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Discovering => "discovering",
            Self::Scanning => "scanning",
            Self::Covers => "covers",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ScanProgress {
    pub phase: ScanPhase,
    pub scanned: usize,
    pub total: usize,
    pub current_file: String,
}

#[derive(Debug, Clone, Default)]
pub struct ScanResult {
    pub added_tracks: usize,
    pub new_albums: usize,
    pub covers: usize,
    pub updated_tracks: usize,
    pub removed_tracks: usize,
    pub removed_albums: usize,
    /// Tracks found missing this scan whose root was walked completely, so removing them was safe
    /// (ADR 0001 C2.4). They are removed when `PrunePolicy` is `Safe` or `ForceAll`.
    pub missing_tracks: usize,
    /// Tracks found missing this scan whose root is absent or looks unmounted: kept unless the user
    /// asks for an explicit `PrunePolicy::ForceAll` (owner decision 9: an ejected SD card never
    /// empties the library).
    pub suspect_tracks: usize,
    pub merged_albums: usize,
    /// Stored tracks that only got a new ID, because their source names them differently today (iOS
    /// paths that became `root:` IDs, ADR 0002).
    pub renamed_tracks: usize,
    /// IDs of the tracks this scan added. IDs are opaque (ADR 0002): a path, a `/saf/<id>` logical
    /// ID or a `root:<rootId>/<relPath>` ID.
    pub added_ids: Vec<String>,
    /// IDs of the re-parsed tracks that were already in the library. Opaque, like [`added_ids`].
    pub updated_ids: Vec<String>,
    /// The scan was cancelled. Cancelled before the tracks were applied nothing is saved; cancelled
    /// while fetching covers, the tracks already parsed are kept and the missing covers retry on
    /// the next scan.
    pub cancelled: bool,
}

impl ScanResult {
    pub fn changed(&self) -> bool {
        self.added_tracks > 0
            || self.covers > 0
            || self.updated_tracks > 0
            || self.removed_tracks > 0
            || self.removed_albums > 0
            || self.merged_albums > 0
            || self.renamed_tracks > 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrunePolicy {
    #[default]
    Never,
    /// Removes safe-missing tracks only: their root was walked completely and the source confirms
    /// they are gone (ADR 0001 C2.5).
    Safe,
    /// Also removes suspect-missing tracks (an absent or unmounted root): the one-off "remove
    /// missing tracks anyway" action.
    ForceAll,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ScanOptions {
    pub prune: PrunePolicy,
    pub max_threads: Option<usize>,
    pub force: bool,
    /// Re-extracts album covers during the scan without disturbing covers when extraction fails.
    pub resync_covers: bool,
}
