//! iOS library roots: `root:<rootId>/<relPath>` IDs (ADR 0002).
//!
//! iOS gives an app no lasting absolute path. Its container moves when a new build is installed,
//! and a folder the user picked is only reachable through a security-scoped bookmark. The library
//! therefore stores `root:` IDs, and the platform adapter tells [`TrackLocator`] where every root
//! is in this run. No other code turns such an ID into a path.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use super::super::{Scanner, file_stamp};
use super::dirs::folder_image_files;
use super::{
    DirectoryWalker, Gone, KeyCase, RootEvidence, RootStatus, TrackSource, Walk, WalkEntry,
};
use crate::paths::without_container;

/// Prefix of the iOS IDs. `root:<rootId>` names a library folder, `root:<rootId>/<relPath>` a
/// file or folder inside it.
pub const ROOT_PREFIX: &str = "root:";

/// The open roots: root ID -> canonical folder. Empty on every platform but iOS.
static OPEN_ROOTS: RwLock<BTreeMap<String, PathBuf>> = RwLock::new(BTreeMap::new());

fn open_roots() -> RwLockReadGuard<'static, BTreeMap<String, PathBuf>> {
    OPEN_ROOTS.read().unwrap_or_else(PoisonError::into_inner)
}

fn open_roots_mut() -> RwLockWriteGuard<'static, BTreeMap<String, PathBuf>> {
    OPEN_ROOTS.write().unwrap_or_else(PoisonError::into_inner)
}

/// Whether `id` is an iOS library ID (`root:<rootId>/<relPath>`).
pub fn is_root_id(id: &str) -> bool {
    id.starts_with(ROOT_PREFIX)
}

/// The library folder an iOS ID belongs to: `root:<rootId>/<relPath>` -> `root:<rootId>`.
pub fn root_of(id: &str) -> Option<&str> {
    let rest = id.strip_prefix(ROOT_PREFIX)?;
    let root_id = rest.split('/').next().filter(|part| !part.is_empty())?;
    Some(&id[..ROOT_PREFIX.len() + root_id.len()])
}

/// `base` (a `root:` ID) with the relative path `rel` appended, always with `/` separators.
fn join_id(base: &str, rel: &Path) -> String {
    let mut id = base.trim_end_matches('/').to_owned();
    for part in rel.components() {
        id.push('/');
        id.push_str(&part.as_os_str().to_string_lossy());
    }
    id
}

/// Turns a stored track or folder ID into the real path it names in this run (ADR 0002).
///
/// Desktop and Android IDs already are what the platform opens and pass through unchanged. A
/// `root:` ID resolves only while its root is open.
pub struct TrackLocator;

impl TrackLocator {
    /// Records where the root `root_id` is in this run, replacing an earlier folder. Returns
    /// `false` when `root_id` cannot be part of an ID (empty, or it holds a separator).
    pub fn open_root(root_id: &str, folder: &Path) -> bool {
        if root_id.is_empty() || root_id.contains(['/', '\\']) {
            return false;
        }
        let folder = crate::paths::canonicalize_clean(folder)
            .unwrap_or_else(|_| folder.to_path_buf());
        open_roots_mut().insert(root_id.to_owned(), folder);
        true
    }

    /// Forgets the root `root_id`: its IDs resolve to nothing until it is opened again.
    pub fn close_root(root_id: &str) {
        open_roots_mut().remove(root_id);
    }

    /// The real path behind `id`, or `None` when its root is not open or the relative part tries to
    /// leave the root.
    pub fn locate(id: &str) -> Option<PathBuf> {
        let Some(rest) = id.strip_prefix(ROOT_PREFIX) else {
            return Some(PathBuf::from(id));
        };
        let (root_id, rel) = rest.split_once('/').unwrap_or((rest, ""));
        let rel = Path::new(rel);
        if !rel.components().all(|part| matches!(part, Component::Normal(_))) {
            return None;
        }
        let roots = open_roots();
        let folder = roots.get(root_id)?;
        Some(if rel.as_os_str().is_empty() {
            folder.clone()
        } else {
            folder.join(rel)
        })
    }

    /// Like [`Self::locate`], for callers that open the result: an ID that resolves to nothing comes
    /// back as itself, which is a path that does not exist, so the usual "file not found" handling
    /// applies.
    pub fn path(id: &str) -> PathBuf {
        Self::locate(id).unwrap_or_else(|| PathBuf::from(id))
    }

    /// The `root:` ID of an absolute path that lies in an open root. Used for what earlier iOS
    /// builds stored: such a path may still name a previous app container.
    pub fn id_for(stored: &str) -> Option<String> {
        let roots = open_roots();
        if roots.is_empty() || !Path::new(stored).is_absolute() {
            return None;
        }
        let stored = without_container(Path::new(stored));
        roots
            .iter()
            .filter_map(|(root_id, folder)| {
                let rel = stored.strip_prefix(without_container(folder)).ok()?;
                // The deepest root owns the file. Two app containers look the same without their
                // UUID; the one that really holds the file wins.
                let rank = (folder.components().count(), folder.join(rel).exists());
                Some((rank, join_id(&format!("{ROOT_PREFIX}{root_id}"), rel)))
            })
            .max_by_key(|(rank, _)| *rank)
            .map(|(_, id)| id)
    }
}

/// Walks the `root:` folders of a scan and reports what it finds as `root:` IDs.
///
/// - A root that is not open (a revoked or not yet resolved bookmark) is
///   [`RootStatus::Unreadable`]: its tracks stay.
/// - When two folders of one scan contain each other, the deeper one owns the shared files, so a
///   file never gets two IDs.
/// - IDs are compared verbatim, like everywhere on iOS.
#[derive(Debug, Clone, Default)]
pub struct RootWalker {
    inputs: Vec<String>,
}

impl RootWalker {
    /// A walker for the `root:` IDs in `paths`. Real paths are ignored: they belong to a
    /// [`DirectoryWalker`].
    pub fn new(paths: &[PathBuf]) -> Self {
        Self {
            inputs: paths
                .iter()
                .map(|path| path.to_string_lossy().into_owned())
                .filter(|path| is_root_id(path))
                .collect(),
        }
    }
}

/// `(ID inside a walked folder, ID of the same place in another open root)` for every open root
/// that shares files with a walked folder. The scan keeps tracks stored through the other root, so
/// scanning a folder never adds its files a second time.
fn shared_places(folders: &[(PathBuf, String)]) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for (folder, id) in folders {
        for (root_id, root) in open_roots().iter() {
            let other = format!("{ROOT_PREFIX}{root_id}");
            let pair = if let Ok(rel) = root.strip_prefix(folder) {
                (join_id(id, rel), other)
            } else if let Ok(rel) = folder.strip_prefix(root) {
                (id.clone(), join_id(&other, rel))
            } else {
                continue;
            };
            if pair.0 != pair.1 {
                pairs.push(pair);
            }
        }
    }
    pairs
}

impl TrackSource for RootWalker {
    fn walk(&self, cancel: &dyn Fn() -> bool) -> Walk {
        let mut out = Walk::default();
        // The real folder of every input, with the ID that names it.
        let mut folders: Vec<(PathBuf, String)> = Vec::new();
        for input in &self.inputs {
            match TrackLocator::locate(input) {
                Some(path) if path.is_file() => {
                    if Scanner::is_audio_file(&path) {
                        out.entries.push(WalkEntry {
                            id: input.clone(),
                            stamp: file_stamp(&path),
                        });
                    }
                }
                Some(path) => {
                    let path = crate::paths::canonicalize_clean(&path).unwrap_or(path);
                    if folders.iter().all(|(known, _)| *known != path) {
                        folders.push((path, input.clone()));
                    }
                }
                None => out.roots.push(RootEvidence {
                    root: input.clone(),
                    status: RootStatus::Unreadable,
                }),
            }
        }
        folders.sort_by_key(|(folder, _)| Reverse(folder.components().count()));

        let real: Vec<PathBuf> = folders.iter().map(|(folder, _)| folder.clone()).collect();
        let walk = DirectoryWalker::with_key_case(real, KeyCase::Sensitive).walk(cancel);
        let id_of = |path: &str| {
            folders.iter().find_map(|(folder, id)| {
                let rel = Path::new(path).strip_prefix(folder).ok()?;
                Some(join_id(id, rel))
            })
        };
        out.entries
            .extend(walk.entries.into_iter().filter_map(|entry| {
                Some(WalkEntry {
                    id: id_of(&entry.id)?,
                    stamp: entry.stamp,
                })
            }));
        out.roots
            .extend(walk.roots.into_iter().filter_map(|evidence| {
                Some(RootEvidence {
                    root: id_of(&evidence.root)?,
                    status: evidence.status,
                })
            }));
        out.aliases = shared_places(&folders);
        out
    }

    fn key(&self, id: &str) -> String {
        id.to_owned()
    }

    fn play_uri(&self, _id: &str) -> Option<String> {
        // The folder may be somewhere else next time: `Track::play_uri` resolves the ID.
        None
    }

    fn open(&self, id: &str) -> Option<fs::File> {
        fs::File::open(TrackLocator::locate(id)?).ok()
    }

    fn stamp(&self, id: &str) -> Option<(i64, i64)> {
        file_stamp(&TrackLocator::locate(id)?)
    }

    fn confirm_gone(&self, id: &str) -> Gone {
        match TrackLocator::locate(id) {
            Some(path) if path.exists() => Gone::Present,
            Some(_) => Gone::Gone,
            None => Gone::Unknown,
        }
    }

    fn folder_images(&self, folder: &str) -> Option<Vec<PathBuf>> {
        let folder = TrackLocator::locate(folder)?;
        Some(folder_image_files(&folder.to_string_lossy()))
    }

    fn adopt(&self, stored: &str) -> Option<String> {
        TrackLocator::id_for(stored)
    }

    fn owns(&self, id: &str) -> bool {
        is_root_id(id)
    }

    fn is_under(&self, id: &str, root: &str) -> bool {
        id.strip_prefix(root.trim_end_matches('/'))
            .is_some_and(|rest| rest.len() > 1 && rest.starts_with('/'))
    }
}
