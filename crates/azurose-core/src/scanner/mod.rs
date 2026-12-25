//! The library scanner.
//!
//! [`Scanner::scan_sources`] consumes one or more [`TrackSource`]s (desktop folders, Android
//! MediaStore/SAF trees), parses new or changed files in parallel, merges them into the library and
//! extracts missing album covers. [`Scanner::scan`] is the desktop 1.x entry point: a
//! [`DirectoryWalker`] over the input folders, plus a [`RootWalker`] for iOS `root:` folders.
//!
//! Each module owns one stage: renaming IDs an earlier build stored in another form (`adopt`),
//! source discovery (`source/`), tag parsing (`metadata`), album
//! grouping (`grouping`), applying a parse batch (`apply`), album metadata refresh
//! (`album_refresh`), prune classification (`prune`), cover extraction (`cover_extract`), and the
//! orchestration itself (`scan`).

mod adopt;
mod album_refresh;
mod apply;
mod cover_extract;
mod grouping;
mod metadata;
mod paths;
mod prune;
mod scan;
mod source;
mod types;

#[cfg(test)]
mod equivalence_tests;
#[cfg(test)]
mod tests;

pub use paths::AUDIO_EXTENSIONS;
pub use scan::Scanner;
pub use source::{
    DirectoryWalker, ExternalFeed, FeedRoot, Gone, KeyCase, ROOT_PREFIX, RootEvidence, RootStatus,
    RootWalker, SAF_PREFIX, SafFile, Sources, TrackLocator, TrackSource, UriOpener, Walk, WalkEntry,
    is_root_id, is_saf_path, known_volume_roots, remember_volume_roots, root_of, saf_logical_path,
};
pub use types::{PrunePolicy, ScanOptions, ScanPhase, ScanProgress, ScanResult};

pub(crate) use paths::{collect_album_cover_candidates, file_stamp, path_key, path_key_ref};
