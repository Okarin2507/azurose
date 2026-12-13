//! Library scans, path import, the folder watcher and album maintenance.
//!
//! Port of `legacy/desktop-iced/src/controller/library.rs`. Off-thread scans report progress and
//! their result through [`ScanMsg`]; the coordinator is the only emitter.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use azurose_core::scanner::PrunePolicy;
use azurose_core::{
    Album, CoverPaths, FolderWatcher, LibraryStore, PlayableTrack, ScanResult, Scanner, Track,
    build_track_map, nearest_watched_ancestor,
};
use tokio::sync::mpsc;
use tracing::{info, warn};

mod maintenance;
pub(crate) mod online;
mod scan;

pub(crate) use online::OnlineMsg;

use crate::coordinator::Coordinator;
use crate::protocol::command::library::Command as LibraryCommand;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{NoticeKind, SourceDescriptor};

pub(crate) struct ScanOutcome {
    pub(crate) result: ScanResult,
    pub(crate) covers_migrated: bool,
    pub(crate) changed_paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScanKind {
    Startup,
    Manual,
    Watch,
    CoverResync,
}

#[derive(Debug, Clone)]
pub(crate) struct ScanJob {
    pub(crate) kind: ScanKind,
    pub(crate) roots: Vec<PathBuf>,
    pub(crate) prune: PrunePolicy,
}

/// Messages an off-thread scan sends back to the coordinator.
pub(crate) enum ScanMsg {
    Progress { phase: &'static str, scanned: usize, total: usize },
    Done(Option<Result<ScanOutcome, String>>),
}

/// Library-owned coordinator state (scan job, watcher and pending work).
pub(crate) struct LibraryState {
    pub(crate) watcher: Option<FolderWatcher>,
    pub(crate) watch_rx: Option<mpsc::UnboundedReceiver<Vec<PathBuf>>>,
    pub(crate) suppress_watch_paths: HashMap<PathBuf, Instant>,
    pub(crate) pending_watch_paths: Vec<PathBuf>,
    pub(crate) pending_manual_paths: Vec<PathBuf>,
    pub(crate) pending_startup_sync: bool,
    pub(crate) pending_full_rescan: bool,
    pub(crate) pending_cover_resync: bool,
    pub(crate) pending_prune: Option<Vec<PathBuf>>,
    pub(crate) scan_job: Option<ScanJob>,
    pub(crate) scan_cancel: Option<Arc<AtomicBool>>,
    /// `CancelScan` reached the coordinator: the cancelled scan keeps queued full rescans for later.
    pub(crate) cancel_requested_by_user: bool,
    pub(crate) scan_rx: Option<mpsc::UnboundedReceiver<ScanMsg>>,
    /// GAP-B2/GAP-B3 online operations (album cover set, artist pictures) report here.
    pub(crate) online_tx: mpsc::UnboundedSender<OnlineMsg>,
    pub(crate) online_rx: Option<mpsc::UnboundedReceiver<OnlineMsg>>,
    pub(crate) pending_open_play: Vec<PathBuf>,
}

impl LibraryState {
    pub(crate) fn new() -> Self {
        let (online_tx, online_rx) = mpsc::unbounded_channel();
        Self {
            watcher: None,
            watch_rx: None,
            suppress_watch_paths: HashMap::new(),
            pending_watch_paths: Vec::new(),
            pending_manual_paths: Vec::new(),
            pending_startup_sync: false,
            pending_full_rescan: false,
            pending_cover_resync: false,
            pending_prune: None,
            scan_job: None,
            scan_cancel: None,
            cancel_requested_by_user: false,
            scan_rx: None,
            online_tx,
            online_rx: Some(online_rx),
            pending_open_play: Vec::new(),
        }
    }
}

pub(crate) fn resolve_open_uri(raw: &str) -> Option<PathBuf> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let path = if raw.len() >= 7 && raw[..7].eq_ignore_ascii_case("file://") {
        CoverPaths::to_local_path(Some(raw))?
    } else {
        PathBuf::from(raw)
    };
    path.exists()
        .then(|| std::fs::canonicalize(&path).unwrap_or(path))
}

pub(crate) fn library_roots(folders: &[String], albums: &[Album]) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = folders
        .iter()
        .filter(|f| !f.trim().is_empty())
        .map(PathBuf::from)
        .chain(
            albums
                .iter()
                .flat_map(|a| a.tracks.iter())
                .filter_map(|t| Path::new(&t.file_path).parent())
                .filter(|d| !d.as_os_str().is_empty())
                .map(Path::to_path_buf),
        )
        .collect();
    dirs.sort_by(|a, b| {
        a.as_os_str()
            .len()
            .cmp(&b.as_os_str().len())
            .then_with(|| a.cmp(b))
    });
    dirs.dedup();
    let mut roots: Vec<PathBuf> = Vec::new();
    for d in dirs {
        if !roots.iter().any(|r| d.starts_with(r)) {
            roots.push(d);
        }
    }
    roots
}

fn album_cover_paths(albums: &[Album]) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    albums
        .iter()
        .flat_map(|a| [a.cover_thumb_path.clone(), a.cover_full_path.clone()])
        .flatten()
        .filter(|p| seen.insert(p.clone()))
        .collect()
}

pub(crate) fn reconcile_queue_with_library(
    queue: &mut crate::queue::PlaybackQueue,
    track_map: &HashMap<&str, &Track>,
) -> (bool, bool) {
    if queue.is_empty() {
        return (false, false);
    }
    let missing_ids: HashSet<String> = queue
        .all_track_ids()
        .into_iter()
        .filter(|id| !track_map.contains_key(id.as_str()))
        .collect();
    let (q_changed, cur_removed) = if missing_ids.is_empty() {
        (false, false)
    } else {
        queue.remove_tracks_by_id(&missing_ids)
    };
    if !queue.is_empty() {
        queue.refresh_from_library(track_map);
    }
    (q_changed, cur_removed)
}

/// The rescan root for a missing track: its album folder, else the covering library root.
pub(crate) fn failed_track_rescan_target(
    file_path: &Path,
    library_folders: &[String],
) -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::with_capacity(library_folders.len() * 2);
    for folder in library_folders {
        let p = PathBuf::from(folder);
        if let Ok(canon) = std::fs::canonicalize(&p)
            && !roots.contains(&canon)
        {
            roots.push(canon);
        }
        if !roots.contains(&p) {
            roots.push(p);
        }
    }
    nearest_watched_ancestor(file_path, &roots)
}


const WATCH_SUPPRESS_TTL: Duration = Duration::from_secs(5);

impl Coordinator {
    pub(crate) async fn handle_library_command(&mut self, cmd: LibraryCommand) {
        match cmd {
            LibraryCommand::DeleteAlbums(targets) => self.delete_albums(targets).await,
            LibraryCommand::ScanFolders(folders) => self.scan_folders(folders).await,
            LibraryCommand::ScanFiles(files) => self.scan_files(files),
            LibraryCommand::ImportPaths(paths) => self.import_paths(paths).await,
            LibraryCommand::RemoveFolder(folder) => {
                self.settings.library_folders.retain(|f| f != &folder);
                self.save_settings_async();
                self.emit(EventKind::Settings(event::settings::Event::Saved(
                    Box::new(self.settings.clone()),
                )));
                self.sync_folder_watcher().await;
            }
            LibraryCommand::Rescan => self.rescan_library(),
            LibraryCommand::ResyncCovers => self.resync_covers(),
            LibraryCommand::ScanReplayGain => self.scan_replay_gain_library(),
            LibraryCommand::ScanReplayGainAlbum(key) => self.scan_replay_gain_album(&key),
            LibraryCommand::CancelReplayGain => self.cancel_replay_gain(),
            LibraryCommand::PruneMissing { roots } => {
                if !roots.is_empty() {
                    if self.is_scan_or_rg_busy() {
                        self.library.pending_prune = Some(roots);
                    } else {
                        self.start_scan_paths(roots, ScanKind::Manual, PrunePolicy::ForceAll);
                    }
                }
            }
            LibraryCommand::CancelScan => self.cancel_scan(),
            LibraryCommand::SetAlbumCoverFromUrls { album_key, urls } => self.start_set_album_cover(album_key, urls),
            LibraryCommand::ChangeArtistPicture { artist_key, image_path } => self.start_change_artist_picture(artist_key, image_path),
            LibraryCommand::ResetArtistPicture { artist_key } => self.start_reset_artist_picture(artist_key),
            LibraryCommand::RefreshArtistPicture { artist_key, artist_name } => self.start_refresh_artist_picture(artist_key, artist_name),
            LibraryCommand::RefreshAllArtistPictures => self.start_refresh_all_artist_pictures(),
        }
    }

    /// Cancels the running scan the same way shutdown does; the worker still reports
    /// `ScanFinished` (with `ScanResult::cancelled`).
    pub(crate) fn cancel_scan(&mut self) {
        if let Some(cancel) = &self.library.scan_cancel {
            cancel.store(true, Ordering::Release);
            self.library.cancel_requested_by_user = true;
        }
    }

    pub(crate) fn emit_library_changed(&mut self) {
        self.library_generation += 1;
        let track_count: usize = self.albums.iter().map(|a| a.tracks.len()).sum();
        self.emit(EventKind::Library(event::library::Event::Changed {
            generation: self.library_generation,
            album_count: self.albums.len() as u32,
            track_count: track_count as u32,
            restored_from_backup: LibraryStore::restored_from_backup(),
        }));
    }
    pub(crate) async fn reload_library(&mut self, reconcile_queue: bool) {
        let old_ids = self.capture_undo_library_ids();
        let albums = match tokio::task::spawn_blocking(LibraryStore::load).await {
            Ok(Ok(albums)) => Arc::<[Album]>::from(albums),
            Ok(Err(err)) => {
                warn!(error = %err, "Failed loading library");
                self.notice(NoticeKind::Error, format!("Library error · {err}"));
                return;
            }
            Err(err) => {
                warn!(error = %err, "Library load task panicked");
                self.notice(NoticeKind::Error, format!("Library error · {err}"));
                return;
            }
        };
        info!(albums = albums.len(), "Loaded library");
        self.albums = Arc::clone(&albums);
        self.emit_library_changed();
        self.drop_undo_for_library_reload(old_ids);
        if reconcile_queue && !self.queue.is_empty() {
            let track_map = build_track_map(&self.albums);
            let (q_changed, cur_removed) =
                reconcile_queue_with_library(&mut self.queue, &track_map);
            if cur_removed {
                self.crossfade
                    .cancel(&mut *self.backend, self.shared_vol, self.shared_muted);
                self.emit_queue();
                self.save_queue_async();
                self.stop_to_idle().await;
            } else if q_changed {
                self.cancel_crossfade_if_target_missing();
                self.save_queue_async();
                self.sync_mpv_next();
                self.sync_mpris();
            }
            if !cur_removed {
                if let Some(cur) = self.queue.current().cloned() {
                    self.emit(EventKind::Transport(
                        event::transport::Event::CurrentChanged {
                            track: Some((&cur).into()),
                        },
                    ));
                    self.load_accent_async(Some(&cur));
                    self.sync_discord_rpc();
                }
                self.emit_queue();
            }
        }
    }

    pub(crate) async fn open_uris(&mut self, uris: Vec<String>) {
        let paths: Vec<PathBuf> = uris.iter().filter_map(|u| resolve_open_uri(u)).collect();
        if paths.is_empty() {
            return;
        }
        let audio: Vec<PathBuf> = paths
            .iter()
            .filter(|p| p.is_file() && Scanner::is_audio_file(p))
            .cloned()
            .collect();
        if !audio.is_empty() {
            let found = self.tracks_for_paths(&audio);
            if found.len() == audio.len() {
                self.library.pending_open_play.clear();
                self.play_track_list(
                    SourceDescriptor::default(),
                    found.into_iter().map(PlayableTrack::Local).collect(),
                    Some(0),
                    None,
                )
                .await;
            } else {
                self.library.pending_open_play = audio;
            }
        }
        self.import_paths(paths).await;
    }

    async fn play_pending_open(&mut self) {
        if self.library.pending_open_play.is_empty() {
            return;
        }
        let found = self.tracks_for_paths(&self.library.pending_open_play);
        if found.len() < self.library.pending_open_play.len() && self.library.scan_cancel.is_some()
        {
            return;
        }
        self.library.pending_open_play.clear();
        if !found.is_empty() {
            self.play_track_list(
                SourceDescriptor::default(),
                found.into_iter().map(PlayableTrack::Local).collect(),
                Some(0),
                None,
            )
            .await;
        }
    }

    fn tracks_for_paths(&self, paths: &[PathBuf]) -> Vec<Track> {
        paths
            .iter()
            .filter_map(|p| {
                let canon = std::fs::canonicalize(p).ok();
                let file_name = p.file_name();
                self.albums
                    .iter()
                    .flat_map(|a| a.tracks.iter())
                    .find(|t| {
                        let tp = Path::new(&t.file_path);
                        if tp == p.as_path() {
                            return true;
                        }
                        tp.file_name() == file_name
                            && canon.is_some()
                            && std::fs::canonicalize(tp).ok() == canon
                    })
                    .cloned()
            })
            .collect()
    }

    pub(crate) async fn scan_folders(&mut self, folders: Vec<PathBuf>) {
        if folders.is_empty() {
            return;
        }
        if self.library.scan_cancel.is_some() {
            self.notice(
                NoticeKind::Info,
                "Scan in progress · try again when it is done",
            );
            return;
        }
        for f in &folders {
            let s = f.to_string_lossy().into_owned();
            if !self.settings.library_folders.contains(&s) {
                self.settings.library_folders.push(s);
            }
        }
        self.save_settings_async();
        self.emit(EventKind::Settings(event::settings::Event::Saved(
            Box::new(self.settings.clone()),
        )));
        self.sync_folder_watcher().await;

        if self.replaygain.cancel.is_some() {
            self.library.pending_full_rescan = true;
            self.notice(NoticeKind::Info, "ReplayGain in progress · scan queued");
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
            .filter(|p| p.is_file() && Scanner::is_audio_file(p))
            .collect();
        if to_scan.is_empty() {
            return;
        }
        if self.is_scan_or_rg_busy() {
            for p in to_scan {
                if !self.library.pending_manual_paths.contains(&p) {
                    self.library.pending_manual_paths.push(p);
                }
            }
            self.notice(NoticeKind::Info, "Scan in progress · files queued");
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
            if p.is_dir() {
                let p = std::fs::canonicalize(&p).unwrap_or(p);
                let already_covered = self.settings.library_folders.iter().any(|f| {
                    let root = Path::new(f);
                    let root_canon = std::fs::canonicalize(root).ok();
                    p.starts_with(root) || root_canon.is_some_and(|rc| p.starts_with(rc))
                });
                if !already_covered {
                    self.settings
                        .library_folders
                        .push(p.to_string_lossy().into_owned());
                    dirs_added = true;
                }
                to_scan.push(p);
            } else if p.is_file() && Scanner::is_audio_file(&p) {
                to_scan.push(p);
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
                    if !self.library.pending_manual_paths.contains(&p) {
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
            library_roots(&self.settings.library_folders, &self.albums)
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
        let roots = library_roots(&self.settings.library_folders, &self.albums);
        if roots.is_empty() {
            self.notice(NoticeKind::Info, "Rescan · library is empty");
            return;
        }
        if self.is_scan_or_rg_busy() {
            self.library.pending_full_rescan = true;
            self.notice(NoticeKind::Info, "Scan in progress · rescan queued");
        } else {
            self.start_scan_paths(roots, ScanKind::Manual, PrunePolicy::Safe);
        }
    }

    pub(crate) fn resync_covers(&mut self) {
        let roots = library_roots(&self.settings.library_folders, &self.albums);
        if roots.is_empty() {
            self.notice(NoticeKind::Info, "Resync covers · library is empty");
            return;
        }
        if self.is_scan_or_rg_busy() {
            self.library.pending_cover_resync = true;
            self.notice(NoticeKind::Info, "Scan in progress · cover resync queued");
            return;
        }
        self.start_scan_paths(roots, ScanKind::CoverResync, PrunePolicy::Never);
    }

    pub(crate) async fn sync_folder_watcher(&mut self) {
        if !self.settings.watch_folders || self.settings.library_folders.is_empty() {
            self.library.watcher = None;
            self.library.watch_rx = None;
            return;
        }
        let roots: Vec<PathBuf> = self
            .settings
            .library_folders
            .iter()
            .map(PathBuf::from)
            .collect();
        if let Some(mut watcher) = self.library.watcher.take() {
            match tokio::task::spawn_blocking(move || {
                watcher.update_roots(&roots);
                watcher
            })
            .await
            {
                Ok(w) => self.library.watcher = Some(w),
                Err(err) => warn!(error = %err, "Failed updating folder watcher roots"),
            }
        } else {
            match tokio::task::spawn_blocking(move || FolderWatcher::start(&roots)).await {
                Ok(Ok((watcher, rx))) => {
                    self.library.watcher = Some(watcher);
                    self.library.watch_rx = Some(rx);
                }
                Ok(Err(err)) => warn!(error = %err, "Failed starting folder watcher"),
                Err(err) => warn!(error = %err, "Folder watcher init task failed"),
            }
        }
    }

    pub(crate) fn handle_watched_paths(&mut self, paths: Vec<PathBuf>) {
        let now = Instant::now();
        self.library
            .suppress_watch_paths
            .retain(|_, at| now.saturating_duration_since(*at) < WATCH_SUPPRESS_TTL);
        let paths: Vec<PathBuf> = paths
            .into_iter()
            .filter(|p| {
                !self.library.suppress_watch_paths.contains_key(p)
                    && !self.replaygain.active_paths.contains(p)
            })
            .collect();
        if paths.is_empty() {
            return;
        }
        if self.is_scan_or_rg_busy() {
            for p in paths {
                if !self.library.pending_watch_paths.contains(&p)
                    && !self.library.pending_manual_paths.contains(&p)
                {
                    self.library.pending_watch_paths.push(p);
                }
            }
        } else {
            self.start_scan_paths(paths, ScanKind::Watch, PrunePolicy::Safe);
        }
    }
}

#[cfg(test)]
mod tests;
