use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use tokio::sync::{Notify, mpsc};

use crate::error_log;
use crate::paths::{
    canonicalize_clean, os_fs_path, path_starts_with, paths_equal, strip_windows_verbatim,
};
use crate::scanner::Scanner;

const DEBOUNCE_DELAY: Duration = Duration::from_secs(4);
const MAX_OPEN_RETRIES: u8 = 5;

#[derive(Default)]
struct PendingQueue {
    paths: HashSet<PathBuf>,
    retries: HashMap<PathBuf, u8>,
    deadline: Option<Instant>,
}

/// Watches the library root folders recursively and emits batches of changed/new/removed audio
/// paths (or nearest surviving watched ancestors on deletion/rename) after a 4-second quiet window.
pub struct FolderWatcher {
    watcher: RecommendedWatcher,
    roots: Arc<Mutex<Vec<PathBuf>>>,
    shutdown: Arc<AtomicBool>,
    wake: Arc<Notify>,
}

impl Drop for FolderWatcher {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        self.wake.notify_one();
    }
}

impl FolderWatcher {
    pub fn start(
        roots: &[PathBuf],
    ) -> Result<(Self, mpsc::UnboundedReceiver<Vec<PathBuf>>), notify::Error> {
        Self::start_with_debounce(roots, DEBOUNCE_DELAY)
    }

    pub(crate) fn start_with_debounce(
        roots: &[PathBuf],
        debounce: Duration,
    ) -> Result<(Self, mpsc::UnboundedReceiver<Vec<PathBuf>>), notify::Error> {
        let top_roots = top_level_roots(roots);
        let pending = Arc::new(Mutex::new(PendingQueue::default()));
        let shutdown = Arc::new(AtomicBool::new(false));
        let wake = Arc::new(Notify::new());
        let (tx, rx) = mpsc::unbounded_channel();

        // Watch first, storing only roots that actually started watching.
        let mut active_roots = Vec::new();
        let pending_cb = Arc::clone(&pending);
        let shared_roots = Arc::new(Mutex::new(Vec::new()));
        let cb_roots = Arc::clone(&shared_roots);
        let cb_wake = Arc::clone(&wake);

        let mut watcher = notify::recommended_watcher(move |res: Result<notify::Event, _>| {
            let Ok(ev) = res else {
                return;
            };
            if !matches!(
                ev.kind,
                EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_) | EventKind::Any
            ) {
                return;
            }
            let mut to_queue: Vec<PathBuf> = Vec::new();
            let mut needs_ancestor: Vec<PathBuf> = Vec::new();
            for raw_path in ev.paths {
                let path = strip_windows_verbatim(&raw_path);
                if is_hidden_name(&path) {
                    continue;
                }
                let fs_p = os_fs_path(&path);
                if fs_p.is_dir() || (Scanner::is_audio_file(&path) && fs_p.exists()) {
                    to_queue.push(path);
                } else if !fs_p.exists() {
                    let should_rescan_parent = match ev.kind {
                        EventKind::Remove(notify::event::RemoveKind::File) => {
                            Scanner::is_audio_file(&path)
                        }
                        EventKind::Remove(_)
                        | EventKind::Modify(notify::event::ModifyKind::Name(_))
                        | EventKind::Any => true,
                        _ => false,
                    };
                    if should_rescan_parent {
                        needs_ancestor.push(path);
                    }
                }
            }
            if !needs_ancestor.is_empty()
                && let Ok(roots_guard) = cb_roots.lock()
            {
                for path in needs_ancestor {
                    if let Some(anc) = nearest_watched_ancestor(&path, &roots_guard) {
                        to_queue.push(anc);
                    }
                }
            }
            if !to_queue.is_empty()
                && let Ok(mut guard) = pending_cb.lock()
            {
                for path in to_queue {
                    guard.retries.remove(&path);
                    guard.paths.insert(path);
                }
                guard.deadline = Some(Instant::now() + debounce);
                drop(guard);
                cb_wake.notify_one();
            }
        })?;

        for root in top_roots {
            match watcher.watch(os_fs_path(&root).as_ref(), RecursiveMode::Recursive) {
                Ok(()) => active_roots.push(root),
                Err(err) => error_log::write("watch", &format!("{}: {err}", root.display())),
            }
        }
        if let Ok(mut guard) = shared_roots.lock() {
            *guard = active_roots;
        }

        let pending_flush = Arc::clone(&pending);
        let flush_roots = Arc::clone(&shared_roots);
        let flush_shutdown = Arc::clone(&shutdown);
        let flush_wake = Arc::clone(&wake);
        tokio::spawn(async move {
            loop {
                if flush_shutdown.load(Ordering::Acquire) || tx.is_closed() {
                    break;
                }
                let next_action = {
                    let Ok(mut guard) = pending_flush.lock() else {
                        break;
                    };
                    if guard.paths.is_empty() {
                        guard.deadline = None;
                        Err(None)
                    } else {
                        let deadline = guard.deadline.unwrap_or_else(Instant::now);
                        if Instant::now() < deadline {
                            Err(Some(deadline))
                        } else {
                            let PendingQueue {
                                paths,
                                retries,
                                deadline: guard_deadline,
                            } = &mut *guard;
                            let all: Vec<(PathBuf, u8)> = paths
                                .drain()
                                .map(|p| {
                                    let tries = retries.get(&p).copied().unwrap_or(0);
                                    (p, tries)
                                })
                                .collect();
                            *guard_deadline = None;
                            Ok(all)
                        }
                    }
                };

                let all = match next_action {
                    Err(None) => {
                        tokio::select! {
                            _ = flush_wake.notified() => continue,
                            _ = tx.closed() => break,
                        }
                    }
                    Err(Some(deadline)) => {
                        tokio::select! {
                            _ = tokio::time::sleep_until(tokio::time::Instant::from_std(deadline)) => continue,
                            _ = flush_wake.notified() => continue,
                            _ = tx.closed() => break,
                        }
                    }
                    Ok(batch) => batch,
                };

                let roots_snapshot = flush_roots.lock().map(|g| g.clone()).unwrap_or_default();
                let Ok((ready, retry_later)) = tokio::task::spawn_blocking(move || {
                    let mut ready = Vec::new();
                    let mut retry_later = Vec::new();
                    let mut vanished = Vec::new();
                    for (p, tries) in all {
                        let fs_p = os_fs_path(&p);
                        if fs_p.is_dir() {
                            if !is_hidden_name(&p) {
                                ready.push(p);
                            }
                        } else if fs_p.exists() {
                            match File::open(fs_p.as_ref()) {
                                Ok(_) => ready.push(p),
                                Err(e) if e.kind() == ErrorKind::PermissionDenied => {}
                                Err(_) if tries < MAX_OPEN_RETRIES => {
                                    retry_later.push((p, tries + 1));
                                }
                                Err(_) => {}
                            }
                        } else if !is_hidden_name(&p) {
                            vanished.push(p);
                        }
                    }
                    for p in vanished {
                        if let Some(anc) = nearest_watched_ancestor(&p, &roots_snapshot) {
                            ready.push(anc);
                        }
                    }
                    (collapse_watched_paths(ready), retry_later)
                })
                .await
                else {
                    continue;
                };

                if !retry_later.is_empty()
                    && let Ok(mut guard) = pending_flush.lock()
                {
                    for (p, next_tries) in retry_later {
                        guard.retries.insert(p.clone(), next_tries);
                        guard.paths.insert(p);
                    }
                    guard
                        .deadline
                        .get_or_insert_with(|| Instant::now() + debounce);
                }

                if !ready.is_empty() && tx.send(ready).is_err() {
                    break;
                }
            }
        });

        Ok((
            Self {
                watcher,
                roots: shared_roots,
                shutdown,
                wake,
            },
            rx,
        ))
    }

    pub fn update_roots(&mut self, next_roots: &[PathBuf]) {
        let next = top_level_roots(next_roots);
        let prev = self.roots.lock().map(|g| g.clone()).unwrap_or_default();
        for old in &prev {
            if !next.iter().any(|n| paths_equal(n, old)) {
                let _ = self.watcher.unwatch(os_fs_path(old).as_ref());
            }
        }
        let mut active = Vec::with_capacity(next.len());
        for r in next {
            if prev.iter().any(|old| paths_equal(old, &r)) {
                active.push(r);
            } else if let Err(err) = self
                .watcher
                .watch(os_fs_path(&r).as_ref(), RecursiveMode::Recursive)
            {
                error_log::write("watch", &format!("{}: {err}", r.display()));
            } else {
                active.push(r);
            }
        }
        if let Ok(mut guard) = self.roots.lock() {
            *guard = active;
        }
    }
}

pub fn nearest_watched_ancestor(path: &Path, roots: &[PathBuf]) -> Option<PathBuf> {
    let clean = strip_windows_verbatim(path);
    if os_fs_path(&clean).is_dir() && roots.iter().any(|r| path_starts_with(&clean, r)) {
        return Some(clean);
    }
    let mut cur = clean.parent();
    while let Some(dir) = cur {
        if os_fs_path(dir).is_dir() && roots.iter().any(|r| path_starts_with(dir, r)) {
            return Some(dir.to_path_buf());
        }
        cur = dir.parent();
    }
    None
}

pub(crate) fn is_hidden_name(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with('.'))
}

pub(crate) fn collapse_watched_paths(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = paths
        .into_iter()
        .map(|raw| strip_windows_verbatim(&raw))
        .collect();
    paths.sort_by(|a, b| {
        a.as_os_str()
            .len()
            .cmp(&b.as_os_str().len())
            .then_with(|| a.cmp(b))
    });
    let mut kept_dirs: Vec<PathBuf> = Vec::new();
    let mut kept: Vec<PathBuf> = Vec::new();
    for p in paths {
        if kept.iter().any(|k| paths_equal(&p, k))
            || kept_dirs.iter().any(|d| path_starts_with(&p, d))
        {
            continue;
        }
        if os_fs_path(&p).is_dir() {
            kept_dirs.push(p.clone());
        }
        kept.push(p);
    }
    kept
}

fn top_level_roots(roots: &[PathBuf]) -> Vec<PathBuf> {
    // Canonicalize when possible (stripping `\\?\` on Windows) so `ReadDirectoryChangesW` /
    // `inotify` events match the stored roots; fall back to component normalization.
    let mut cleaned: Vec<PathBuf> = roots
        .iter()
        .filter(|p| os_fs_path(p).is_dir())
        .map(|p| {
            canonicalize_clean(p)
                .unwrap_or_else(|_| strip_windows_verbatim(p).components().collect())
        })
        .collect();
    cleaned.sort_by_key(|p| p.as_os_str().len());

    let mut kept: Vec<PathBuf> = Vec::new();
    for r in cleaned {
        if !kept.iter().any(|k| path_starts_with(&r, k)) {
            kept.push(r);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempDir;
    use std::fs;

    #[test]
    fn nearest_watched_ancestor_walks_up_to_existing_watched_dir() {
        let base = TempDir::new("watch");
        let root = base.join("Music");
        let artist = root.join("Artist");
        fs::create_dir_all(&artist).unwrap();
        let roots = vec![root.clone()];

        assert_eq!(
            nearest_watched_ancestor(&artist.join("RemovedAlbum/01.flac"), &roots),
            Some(artist)
        );
        assert_eq!(
            nearest_watched_ancestor(&root.join("GoneArtist/GoneAlbum/02.mp3"), &roots),
            Some(root)
        );
        assert_eq!(
            nearest_watched_ancestor(&base.join("Other/03.flac"), &roots),
            None
        );
    }

    #[test]
    fn hidden_names_and_path_collapsing() {
        assert!(is_hidden_name(Path::new("/music/.goutputstream-XYZ")));
        assert!(is_hidden_name(Path::new("/music/.tmp.flac")));
        assert!(!is_hidden_name(Path::new("/music/track.flac")));

        let base = TempDir::new("collapse");
        let a = base.join("AlbumA");
        let b = base.join("AlbumB");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        let collapsed = collapse_watched_paths(vec![
            a.join("01.flac"),
            a,
            b.join("02.flac"),
            base.to_path_buf(),
        ]);
        assert_eq!(collapsed, vec![base.to_path_buf()]);
    }

    #[tokio::test]
    async fn watcher_emits_created_and_removed_audio_without_verbatim_prefix() {
        let base = TempDir::new("watch-live");
        let raw_root = base.join("Music");
        fs::create_dir_all(raw_root.join("Album")).unwrap();
        // Canonicalize first so 8.3 short paths on Windows CI (`RUNNER~1`) and symlinked temp dirs
        // match the paths emitted by `FolderWatcher`.
        let root = canonicalize_clean(&raw_root).unwrap_or(raw_root);
        let album = root.join("Album");

        let (_watcher, mut rx) = FolderWatcher::start_with_debounce(
            std::slice::from_ref(&root),
            Duration::from_millis(120),
        )
        .expect("start folder watcher");

        async fn wait_for_match(
            rx: &mut mpsc::UnboundedReceiver<Vec<PathBuf>>,
            pred: impl Fn(&[PathBuf]) -> bool,
        ) -> Vec<PathBuf> {
            let deadline = tokio::time::Instant::now() + Duration::from_secs(6);
            let mut seen = Vec::new();
            loop {
                let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
                assert!(
                    !remaining.is_zero(),
                    "watcher timed out waiting for matching batch; seen batches: {seen:?}"
                );
                let batch = tokio::time::timeout(remaining, rx.recv())
                    .await
                    .unwrap_or_else(|_| {
                        panic!("watcher timed out waiting for matching batch; seen: {seen:?}")
                    })
                    .expect("watcher channel closed");
                assert!(
                    batch
                        .iter()
                        .all(|p| !p.to_string_lossy().starts_with(r"\\?\")),
                    "emitted paths must never carry \\\\?\\ prefix: {batch:?}"
                );
                if pred(&batch) {
                    return batch;
                }
                seen.push(batch);
            }
        }

        // Create an audio file under the watched root (exercises ReadDirectoryChangesW on Windows
        // and inotify on Linux).
        let track = album.join("01.flac");
        fs::write(&track, b"fLaC").unwrap();
        wait_for_match(&mut rx, |batch| {
            batch
                .iter()
                .any(|p| paths_equal(p, &track) || path_starts_with(&track, p))
        })
        .await;

        // Delete the file and verify the surviving ancestor folder is queued for rescan.
        fs::remove_file(&track).unwrap();
        wait_for_match(&mut rx, |batch| {
            batch
                .iter()
                .any(|p| paths_equal(p, &album) || paths_equal(p, &root))
        })
        .await;
    }
}
