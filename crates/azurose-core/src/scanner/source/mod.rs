//! The `TrackSource` abstraction (ADR 0001 C2).
//!
//! One scan orchestrator (`Scanner::scan_sources`) consumes one or more [`TrackSource`]s instead
//! of knowing how a platform stores music. A source owns every platform detail of the IDs it
//! produces:
//!
//! - the identity [`TrackSource::key`] used for dedupe and missing detection (case-sensitive on
//!   Linux and iOS, case-insensitive on Windows and Android shared storage);
//! - opening a track ([`TrackSource::open`]), its playback URI and its folder cover images;
//! - its `(mtime, size)` stamp ([`TrackSource::stamp`], optional; the walk also reports one);
//! - whether an ID is really gone ([`TrackSource::confirm_gone`]).
//!
//! Core never calls `Path::exists`, `read_dir` or `fs::metadata` on a track ID itself. Per root,
//! the source reports what it could see ([`RootEvidence`] / [`RootStatus`]); the scan classifies a
//! track that was not listed this time as **safe-missing** (root walked completely and the source
//! confirms it is gone), **suspect-missing** (root absent or empty-suspect) or **kept**
//! (unreadable or partial root), and `PrunePolicy` decides what is removed.
//!
//! Three sources ship today:
//!
//! - [`DirectoryWalker`]: real folders (Linux, Windows). It owns the desktop discovery rules:
//!   symlinked roots, mount/fstab empty-suspect detection, hidden files and unreadable directories.
//! - [`RootWalker`]: iOS library roots. It walks the folders behind `root:<rootId>` with a
//!   [`DirectoryWalker`] and reports `root:<rootId>/<relPath>` IDs, which [`TrackLocator`] turns
//!   back into real paths.
//! - [`ExternalFeed`]: a platform feed (Android MediaStore + SAF), with logical `/saf/<id>` IDs,
//!   `content://` URIs and a [`UriOpener`] for reading documents.
//!
//! [`Sources`] combines several sources in one scan, which is what Android does (direct folders,
//! the MediaStore listing and SAF trees all at once).

mod composite;
mod dirs;
mod external;
mod roots;
mod track_source;

#[cfg(test)]
mod tests;

pub use composite::Sources;
pub use dirs::{DirectoryWalker, KeyCase};
pub use external::{
    ExternalFeed, FeedRoot, SAF_PREFIX, SafFile, UriOpener, is_saf_path, known_volume_roots,
    remember_volume_roots, saf_logical_path,
};
pub use roots::{ROOT_PREFIX, RootWalker, TrackLocator, is_root_id, root_of};
pub use track_source::{Gone, RootEvidence, RootStatus, TrackSource, Walk, WalkEntry};

/// The source responsible for a stored ID, in scan order.
///
/// Sources are listed most specific first: a feed that produces `/saf/` IDs never claims real
/// paths that a directory walker owns, and the walker that walked a path answers its I/O.
pub(super) fn source_for<'a>(
    sources: &'a [&'a dyn TrackSource],
    id: &str,
) -> Option<&'a dyn TrackSource> {
    sources.iter().copied().find(|source| source.owns(id))
}

/// The identity key of a stored ID: the first source that owns it owns its key rule.
pub(super) fn key_of(sources: &[&dyn TrackSource], id: &str) -> String {
    source_for(sources, id).map_or_else(|| super::path_key(id), |source| source.key(id))
}
