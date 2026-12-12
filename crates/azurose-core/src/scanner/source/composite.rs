//! One scan over several sources.

use std::sync::atomic::AtomicBool;

use crate::library::LibraryError;

use super::super::{ScanOptions, ScanProgress, ScanResult, Scanner};
use super::TrackSource;

/// Owns several [`TrackSource`]s for one scan (Android combines direct folders, a MediaStore feed
/// and SAF trees). Sources are consulted in insertion order: the first source that owns an ID
/// answers its key, playback URI and I/O.
#[derive(Default)]
pub struct Sources {
    items: Vec<Box<dyn TrackSource>>,
}

impl Sources {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, source: impl TrackSource + 'static) -> &mut Self {
        self.items.push(Box::new(source));
        self
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Borrowed views for [`Scanner::scan_sources`].
    pub fn as_refs(&self) -> Vec<&dyn TrackSource> {
        self.items.iter().map(|source| source.as_ref()).collect()
    }

    /// Scans every source into the library.
    pub fn scan(
        &self,
        options: ScanOptions,
        cancel: Option<&AtomicBool>,
        progress: Option<&mut (dyn FnMut(ScanProgress) + Send)>,
    ) -> Result<ScanResult, LibraryError> {
        Scanner::scan_sources(&self.as_refs(), options, cancel, progress)
    }
}
