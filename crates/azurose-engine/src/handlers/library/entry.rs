//! Library scan entry points: folder/file scans, path import and the rescan/resync commands.
//!
//! Split from [`super`] (WP5.16d file-size) around the coordinator's scan-start commands; the
//! scan pipeline itself stays in [`super::scan`].

use std::path::{Path, PathBuf};

use azurose_core::Scanner;
use azurose_core::scanner::PrunePolicy;

use super::ScanKind;
use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{NoticeCode, NoticeKind, NoticeParam};

impl Coordinator {
    pub(crate) async fn scan_folders(&mut self, folders: Vec<PathBuf>) {
        if folders.is_empty() {
            return;
        }
        // Persist the folders first, whatever runs next: a pick made while a
        // scan or ReplayGain pass is running must never be dropped (WP5.13
        // review). The scan itself then either starts now or queues behind
        // the running work as a full rescan over the updated folder list.
        self.adopt_library_folders();
        for f in &folders {
            let clean = azurose_core::paths::strip_windows_verbatim(f);
            let s = clean.to_string_lossy().into_owned();
            if !self
                .settings
                .library_folders
                .iter()
                .any(|existing| azurose_core::paths::paths_equal(Path::new(existing), &clean))
            {
                self.settings.library_folders.push(s);
            }
        }
        self.save_settings_async();
        self.emit(EventKind::Settings(event::settings::Event::Saved(
            Box::new(self.settings.clone()),
        )));
        self.sync_folder_watcher().await;

        if self.library.scan_cancel.is_some() {
            self.library.pending_full_rescan = true;
            self.notice_coded(
                NoticeKind::Info,
                "Scan in progress · rescan queued",
                Some(NoticeCode::ScanInProgress),
                Vec::new(),
            );
            return;
        }

        if self.replaygain.cancel.is_some() || self.library.rg_apply_pending {
            // WP6.4 review nit: a platform ReplayGain apply in flight must defer the
            // scan (pending flag), not drop it — the drain runs it after the apply.
            self.library.pending_full_rescan = true;
            self.notice_coded(
                NoticeKind::Info,
                "ReplayGain in progress · scan queued",
                Some(NoticeCode::ScanInProgress),
                vec![NoticeParam::new("operation", "replay_gain")],
            );
            return;
        }

        let all_folders: Vec<PathBuf> = self
            .settings
            .library_folders
            .iter()
            .map(PathBuf::from)
            .collect();
        self.start_scan_paths(all_folders, ScanKind::Manual, PrunePolicy::Safe);
    }

    pub(crate) fn scan_files(&mut self, paths: Vec<PathBuf>) {
        let to_scan: Vec<PathBuf> = paths
            .into_iter()
            .filter(|p| azurose_core::paths::os_fs_path(p).is_file() && Scanner::is_audio_file(p))
            .map(|p| azurose_core::paths::strip_windows_verbatim(&p))
            .collect();
        if to_scan.is_empty() {
            return;
        }
        if self.is_scan_or_rg_busy() {
            for p in to_scan {
                if !self
                    .library
                    .pending_manual_paths
                    .iter()
                    .any(|q| azurose_core::paths::paths_equal(q, &p))
                {
                    self.library.pending_manual_paths.push(p);
                }
            }
            self.notice_coded(
                NoticeKind::Info,
                "Scan in progress · files queued",
                Some(NoticeCode::ScanInProgress),
                Vec::new(),
            );
        } else {
            self.start_scan_paths(to_scan, ScanKind::Manual, PrunePolicy::Safe);
        }
    }

    pub(crate) async fn import_paths(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let mut dirs_added = false;
        let mut to_scan = Vec::new();
        for p in paths {
            let fs_p = azurose_core::paths::os_fs_path(&p);
            if fs_p.is_dir() {
                let p = azurose_core::paths::canonicalize_clean(&p)
                    .unwrap_or_else(|_| azurose_core::paths::strip_windows_verbatim(&p));
                let already_covered = self.settings.library_folders.iter().any(|f| {
                    let root = Path::new(f);
                    let root_canon = azurose_core::paths::canonicalize_clean(root).ok();
                    azurose_core::paths::path_starts_with(&p, root)
                        || root_canon
                            .is_some_and(|rc| azurose_core::paths::path_starts_with(&p, &rc))
                });
                if !already_covered {
                    self.settings
                        .library_folders
                        .push(p.to_string_lossy().into_owned());
                    dirs_added = true;
                }
                to_scan.push(p);
            } else if fs_p.is_file() && Scanner::is_audio_file(&p) {
                to_scan.push(azurose_core::paths::strip_windows_verbatim(&p));
            }
        }
        if dirs_added {
            self.save_settings_async();
            self.emit(EventKind::Settings(event::settings::Event::Saved(
                Box::new(self.settings.clone()),
            )));
            self.sync_folder_watcher().await;
        }
        if !to_scan.is_empty() {
            if self.is_scan_or_rg_busy() {
                for p in to_scan {
                    if !self
                        .library
                        .pending_manual_paths
                        .iter()
                        .any(|q| azurose_core::paths::paths_equal(q, &p))
                    {
                        self.library.pending_manual_paths.push(p);
                    }
                }
            } else {
                self.start_scan_paths(to_scan, ScanKind::Manual, PrunePolicy::Safe);
            }
        }
    }

    pub(crate) fn start_startup_sync(&mut self) {
        // Scanning every configured folder on launch is opt-in: large libraries pay seconds of
        // disk walk just to find nothing new. Cover dedup/sweep still runs (with no roots) so
        // legacy/oversized covers are migrated, and manual RESCAN / the folder watcher are intact.
        let roots = if self.settings.scan_on_startup {
            self.scan_roots()
        } else {
            Vec::new()
        };
        if self.is_scan_or_rg_busy() {
            self.library.pending_startup_sync = true;
            return;
        }
        self.start_scan_paths(roots, ScanKind::Startup, PrunePolicy::Safe);
    }

    pub(crate) fn rescan_library(&mut self) {
        let roots = self.scan_roots();
        if roots.is_empty() && !self.external_feed_expected() {
            self.notice(NoticeKind::Info, "Rescan · library is empty");
            return;
        }
        if self.is_scan_or_rg_busy() {
            self.library.pending_full_rescan = true;
            self.notice_coded(
                NoticeKind::Info,
                "Scan in progress · rescan queued",
                Some(NoticeCode::ScanInProgress),
                Vec::new(),
            );
        } else {
            self.start_scan_paths(roots, ScanKind::Manual, PrunePolicy::Safe);
        }
    }

    pub(crate) fn resync_covers(&mut self) {
        let roots = self.scan_roots();
        if roots.is_empty() && !self.external_feed_expected() {
            self.notice(NoticeKind::Info, "Resync covers · library is empty");
            return;
        }
        if self.is_scan_or_rg_busy() {
            self.library.pending_cover_resync = true;
            self.notice_coded(
                NoticeKind::Info,
                "Scan in progress · cover resync queued",
                Some(NoticeCode::ScanInProgress),
                vec![NoticeParam::new("operation", "cover_resync")],
            );
            return;
        }
        self.start_scan_paths(roots, ScanKind::CoverResync, PrunePolicy::Never);
    }

}
