//! iOS library roots in the engine (ADR 0002): library folders stored as `root:<rootId>`.
//!
//! The platform adapter opens the roots in [`TrackLocator`]. This module keeps the settings and the
//! library in step with them. Other platforms have no `root:` folders, so nothing here changes them.

use std::fs::File;

use azurose_core::scanner::{Gone, RootEvidence, RootStatus, TrackSource, Walk};
use azurose_core::{Album, ROOT_PREFIX, TrackLocator, root_of};

use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};

/// The folders the user removed while the library still holds their tracks. iOS cannot open such a
/// folder any more, so its tracks leave the library with it (on the desktop they stay playable and
/// stay listed). Scanned first, as decisive evidence.
pub(super) struct RemovedRoots(Vec<String>);

impl RemovedRoots {
    /// The roots of stored tracks that are neither a library folder nor open. A library folder whose
    /// bookmark does not open right now is not removed: its tracks stay.
    pub(super) fn find(albums: &[Album], folders: &[String]) -> Self {
        let mut removed: Vec<String> = Vec::new();
        for track in albums.iter().flat_map(|album| &album.tracks) {
            let Some(root) = root_of(&track.file_path) else {
                continue;
            };
            if !removed.iter().any(|known| known == root)
                && !folders.iter().any(|folder| root_of(folder) == Some(root))
                && TrackLocator::locate(root).is_none()
            {
                removed.push(root.to_owned());
            }
        }
        Self(removed)
    }
}

impl TrackSource for RemovedRoots {
    fn walk(&self, _cancel: &dyn Fn() -> bool) -> Walk {
        Walk {
            roots: self
                .0
                .iter()
                .map(|root| RootEvidence {
                    root: root.clone(),
                    status: RootStatus::Complete,
                })
                .collect(),
            ..Walk::default()
        }
    }

    fn key(&self, id: &str) -> String {
        id.to_owned()
    }

    fn play_uri(&self, _id: &str) -> Option<String> {
        None
    }

    fn open(&self, _id: &str) -> Option<File> {
        None
    }

    fn confirm_gone(&self, _id: &str) -> Gone {
        Gone::Gone
    }

    fn owns(&self, _id: &str) -> bool {
        false
    }

    fn is_under(&self, id: &str, root: &str) -> bool {
        root_of(id) == Some(root)
    }
}

impl Coordinator {
    /// Renames library folders that an earlier iOS build stored as absolute paths to the `root:` ID
    /// they have today. The scan does the same for the tracks.
    pub(super) fn adopt_library_folders(&mut self) {
        let folders = &self.settings.library_folders;
        let renamed: Vec<Option<String>> = folders.iter().map(|f| TrackLocator::id_for(f)).collect();
        if renamed.iter().all(Option::is_none) {
            return;
        }
        let mut next: Vec<String> = Vec::with_capacity(folders.len());
        for (folder, id) in folders.iter().zip(renamed) {
            let folder = id.unwrap_or_else(|| folder.clone());
            if !next.contains(&folder) {
                next.push(folder);
            }
        }
        self.settings.library_folders = next;
        self.save_settings_async();
        self.emit(EventKind::Settings(event::settings::Event::Saved(
            Box::new(self.settings.clone()),
        )));
    }

    /// After `folder` left the settings: closes its root and rescans, which drops its tracks (see
    /// [`RemovedRoots`]). Does nothing for a real path, or while another library folder lies in the
    /// same root.
    pub(super) fn drop_removed_root(&mut self, folder: &str) {
        let Some(root) = root_of(folder) else {
            return;
        };
        let still_used = self
            .settings
            .library_folders
            .iter()
            .any(|other| root_of(other) == Some(root));
        if still_used {
            return;
        }
        TrackLocator::close_root(&root[ROOT_PREFIX.len()..]);
        self.rescan_library();
    }
}
