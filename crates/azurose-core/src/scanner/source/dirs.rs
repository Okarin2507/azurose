//! The desktop/iOS folder walker.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::covers::PlaylistCovers;
use crate::paths::CoverPaths;

use super::super::grouping::album_folder;
use super::super::{Scanner, file_stamp};
use super::{
    Gone, RootEvidence, RootStatus, TrackSource, Walk, WalkEntry, is_root_id, is_saf_path,
};

/// Folder cover files, in preference order (from the 1.x desktop scanner).
pub(super) const FOLDER_COVER_NAMES: &[&str] = &["cover", "folder", "front", "album", "albumart"];

/// How a source compares two IDs (ADR 0001 C2.3): case-sensitive on Linux and iOS,
/// lowercase-insensitive on Windows and Android shared storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyCase {
    Sensitive,
    Insensitive,
}

impl KeyCase {
    /// The platform default: verbatim everywhere except Windows.
    pub fn platform_default() -> Self {
        if cfg!(windows) {
            Self::Insensitive
        } else {
            Self::Sensitive
        }
    }

    fn apply(self, s: &str) -> String {
        match self {
            Self::Sensitive => s.to_owned(),
            Self::Insensitive => s.to_lowercase(),
        }
    }
}

/// Walks real folders with the desktop 1.x rules: symlinked roots keep their IDs, hidden files are
/// included, symlink loops are skipped, an unreadable sub-folder makes the root partial, and an
/// empty folder that looks like an unmounted mount point is suspect.
#[derive(Debug, Clone)]
pub struct DirectoryWalker {
    roots: Vec<PathBuf>,
    key_case: KeyCase,
}

impl DirectoryWalker {
    /// A walker for `roots` with the platform key rule.
    pub fn new(roots: Vec<PathBuf>) -> Self {
        Self::with_key_case(roots, KeyCase::platform_default())
    }

    /// A walker with an explicit key rule; the Android adapter uses
    /// [`KeyCase::Insensitive`] for shared storage on a Unix build.
    pub fn with_key_case(roots: Vec<PathBuf>, key_case: KeyCase) -> Self {
        Self { roots, key_case }
    }

    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    fn under_str(&self, id: &str, root: &str) -> bool {
        let id = self.key_case.apply(id);
        let root = self.key_case.apply(root.trim_end_matches(['/', '\\']));
        id.len() > root.len()
            && id.starts_with(&root)
            && matches!(id.as_bytes().get(root.len()), Some(b'/') | Some(b'\\'))
    }
}

impl TrackSource for DirectoryWalker {
    fn walk(&self, cancel: &dyn Fn() -> bool) -> Walk {
        let mut state = WalkState::new();
        // `(raw input root, canonical root)` for every input that was a readable directory.
        let mut dir_inputs: Vec<(PathBuf, PathBuf)> = Vec::new();

        for root in &self.roots {
            if cancel() {
                state.interrupted = true;
            }
            if root.is_dir() {
                let dir = fs::canonicalize(root).unwrap_or_else(|_| root.clone());
                if root != &dir {
                    state.aliases.push((dir.clone(), root.clone()));
                }
                // A cancelled walk still reports the root, so it can never prune: the coarse
                // status below turns it into `Partial`.
                dir_inputs.push((root.clone(), dir.clone()));
                if !state.interrupted {
                    state.visit(&dir, true);
                }
            } else if state.interrupted {
                continue;
            } else if root.is_file() {
                if Scanner::is_audio_file(root) {
                    let path = fs::canonicalize(root).unwrap_or_else(|_| root.clone());
                    state.push_file(&path);
                }
            } else if root.is_absolute() {
                // An absent root (a moved folder, an unmounted drive) makes its tracks suspect.
                state.push_root(root, RootStatus::Absent);
            }
        }

        while let Some(dir) = state.stack.pop() {
            if cancel() {
                state.interrupted = true;
                state.stack.clear();
                break;
            }
            state.visit(&dir, false);
        }

        // One coarse status per input root. Nested unreadable/empty-suspect folders keep their own
        // (deeper) evidence; readable sub-folders do not get a `Complete` entry, so a partial root
        // keeps every track under it (ADR 0001 C2.4).
        for (raw, canon) in dir_inputs {
            let raw_str = raw.to_string_lossy();
            let canon_str = canon.to_string_lossy();
            let was_unreadable = state
                .unreadable
                .iter()
                .any(|u| self.key(u) == self.key(&raw_str) || self.key(u) == self.key(&canon_str));
            if was_unreadable {
                // `visit` already reported the root (and its alias) as unreadable.
                continue;
            }
            let partial = state.interrupted
                || state
                    .unreadable
                    .iter()
                    .any(|u| self.under_str(u, &raw_str) || self.under_str(u, &canon_str));
            let status = if partial {
                RootStatus::Partial
            } else if state
                .suspect_empty
                .iter()
                .any(|d| self.key(d) == self.key(&raw_str))
            {
                // `visit` already reported the root itself as empty-suspect.
                continue;
            } else {
                RootStatus::Complete
            };
            state.push_root(&raw, status);
            if canon != raw {
                state.push_root(&canon, status);
            }
        }

        state.finish()
    }

    fn key(&self, id: &str) -> String {
        self.key_case.apply(id)
    }

    fn play_uri(&self, id: &str) -> Option<String> {
        Some(CoverPaths::to_file_url(Path::new(id)))
    }

    fn open(&self, id: &str) -> Option<fs::File> {
        fs::File::open(id).ok()
    }

    fn stamp(&self, id: &str) -> Option<(i64, i64)> {
        file_stamp(Path::new(id))
    }

    fn confirm_gone(&self, id: &str) -> Gone {
        if is_saf_path(id) || is_root_id(id) || !Path::new(id).is_absolute() {
            return Gone::Unknown;
        }
        if Path::new(id).exists() {
            Gone::Present
        } else {
            Gone::Gone
        }
    }

    fn folder_images(&self, id: &str) -> Option<Vec<PathBuf>> {
        if is_saf_path(id) || is_root_id(id) || !Path::new(id).is_absolute() {
            return None;
        }
        Some(folder_image_files(id))
    }

    fn owns(&self, id: &str) -> bool {
        Path::new(id).is_absolute() && !is_saf_path(id) && !is_root_id(id)
    }

    fn is_under(&self, id: &str, root: &str) -> bool {
        self.under_str(id, root)
    }
}

/// Cover image files reachable from `id`'s folders, most preferred first. The track folder and the
/// album folder (the parent of a `CD1`/`Disc 2` directory) are searched, like the 1.x scanner.
pub(super) fn folder_image_files(id: &str) -> Vec<PathBuf> {
    let Some(parent) = Path::new(id).parent() else {
        return Vec::new();
    };
    let mut folders: Vec<PathBuf> = Vec::new();
    add_folder(&mut folders, parent);
    let album = album_folder(id);
    if !album.is_empty() {
        add_folder(&mut folders, Path::new(&album));
    }
    folders.truncate(8);

    let mut out: Vec<PathBuf> = Vec::new();
    for folder in folders {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        let mut images: Vec<(String, PathBuf)> = entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .map(|e| e.path())
            .filter(|p| PlaylistCovers::is_supported_ext(p))
            .filter_map(|p| {
                let stem = p.file_stem()?.to_str()?.to_ascii_lowercase();
                Some((stem, p))
            })
            .collect();
        images.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        for name in FOLDER_COVER_NAMES {
            if let Some((_, path)) = images.iter().find(|(stem, _)| stem == name)
                && !out.iter().any(|p| p == path)
            {
                out.push(path.clone());
            }
        }
    }
    out
}

fn add_folder(folders: &mut Vec<PathBuf>, folder: &Path) {
    if folder.as_os_str().is_empty() {
        return;
    }
    let s = folder.to_string_lossy();
    if !folders
        .iter()
        .any(|f| f.to_string_lossy().eq_ignore_ascii_case(&s))
    {
        folders.push(folder.to_path_buf());
    }
}

fn dir_identity(path: &Path) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        fs::metadata(path).ok().map(|m| (m.dev(), m.ino()))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}

#[cfg(unix)]
fn unescape_mount_octal(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\'
            && i + 3 < bytes.len()
            && (b'0'..=b'3').contains(&bytes[i + 1])
            && (b'0'..=b'7').contains(&bytes[i + 2])
            && (b'0'..=b'7').contains(&bytes[i + 3])
        {
            let v =
                ((bytes[i + 1] - b'0') << 6) | ((bytes[i + 2] - b'0') << 3) | (bytes[i + 3] - b'0');
            out.push(v);
            i += 4;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(unix)]
pub(super) fn parse_mountinfo(content: &str) -> Vec<PathBuf> {
    content
        .lines()
        .filter_map(|line| {
            let mp = line.split(' ').nth(4)?;
            (!mp.is_empty()).then(|| PathBuf::from(unescape_mount_octal(mp)))
        })
        .collect()
}

#[cfg(unix)]
pub(super) fn parse_fstab(content: &str) -> Vec<PathBuf> {
    content
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                return None;
            }
            let mp = trimmed.split_whitespace().nth(1)?;
            (mp != "none" && mp != "swap").then(|| PathBuf::from(unescape_mount_octal(mp)))
        })
        .collect()
}

#[cfg(unix)]
pub(super) fn is_unmounted_mountpoint_from(
    dir: &Path,
    active_mounts: &[PathBuf],
    fstab_mounts: &[PathBuf],
) -> bool {
    if active_mounts.iter().any(|m| m == dir) {
        return false;
    }
    if fstab_mounts.iter().any(|m| {
        m != Path::new("/")
            && (dir == m || dir.starts_with(m))
            && !active_mounts.iter().any(|a| a == m)
    }) {
        return true;
    }
    for prefix in ["/mnt", "/media", "/run/media"] {
        let p = Path::new(prefix);
        if dir.starts_with(p) {
            let has_active = active_mounts.iter().any(|m| {
                m.starts_with(p) && m != p && (dir == m || dir.starts_with(m) || m.starts_with(dir))
            });
            if !has_active {
                return true;
            }
        }
    }
    false
}

struct MountSnapshot {
    #[cfg(unix)]
    active_mounts: Vec<PathBuf>,
    #[cfg(unix)]
    fstab_mounts: Vec<PathBuf>,
    #[cfg(unix)]
    loaded: bool,
}

impl MountSnapshot {
    fn new() -> Self {
        Self {
            #[cfg(unix)]
            active_mounts: Vec::new(),
            #[cfg(unix)]
            fstab_mounts: Vec::new(),
            #[cfg(unix)]
            loaded: false,
        }
    }

    fn looks_like_unmounted(&mut self, dir: &Path, root_aliases: &[(PathBuf, PathBuf)]) -> bool {
        #[cfg(unix)]
        {
            if !self.loaded {
                self.loaded = true;
                if let Ok(text) = fs::read_to_string("/proc/self/mountinfo") {
                    self.active_mounts = parse_mountinfo(&text);
                }
                if let Ok(text) = fs::read_to_string("/etc/fstab") {
                    self.fstab_mounts = parse_fstab(&text);
                }
            }
            if is_unmounted_mountpoint_from(dir, &self.active_mounts, &self.fstab_mounts) {
                return true;
            }
            for (canon_root, raw_root) in root_aliases {
                if let Ok(rel) = dir.strip_prefix(canon_root) {
                    let aliased = if rel.as_os_str().is_empty() {
                        raw_root.clone()
                    } else {
                        raw_root.join(rel)
                    };
                    if aliased != dir
                        && is_unmounted_mountpoint_from(
                            &aliased,
                            &self.active_mounts,
                            &self.fstab_mounts,
                        )
                    {
                        return true;
                    }
                }
            }
            false
        }
        #[cfg(not(unix))]
        {
            let _ = (dir, root_aliases);
            false
        }
    }
}

struct WalkState {
    out: Walk,
    aliases: Vec<(PathBuf, PathBuf)>,
    stack: Vec<PathBuf>,
    visited_dirs: HashSet<(u64, u64)>,
    mounts: MountSnapshot,
    unreadable: Vec<String>,
    suspect_empty: Vec<String>,
    interrupted: bool,
}

impl WalkState {
    fn new() -> Self {
        Self {
            out: Walk::default(),
            aliases: Vec::new(),
            stack: Vec::new(),
            visited_dirs: HashSet::new(),
            mounts: MountSnapshot::new(),
            unreadable: Vec::new(),
            suspect_empty: Vec::new(),
            interrupted: false,
        }
    }

    fn push_file(&mut self, path: &Path) {
        self.out.entries.push(WalkEntry {
            id: path.to_string_lossy().into_owned(),
            stamp: file_stamp(path),
        });
    }

    fn aliased_paths(&self, dir: &Path) -> Vec<PathBuf> {
        let mut paths = vec![dir.to_path_buf()];
        for (canon_root, raw_root) in &self.aliases {
            if let Ok(rel) = dir.strip_prefix(canon_root) {
                let aliased = if rel.as_os_str().is_empty() {
                    raw_root.clone()
                } else {
                    raw_root.join(rel)
                };
                if !paths.contains(&aliased) {
                    paths.push(aliased);
                }
            }
        }
        paths
    }

    fn push_root(&mut self, dir: &Path, status: RootStatus) {
        for path in self.aliased_paths(dir) {
            if path.as_os_str().is_empty() {
                continue;
            }
            self.out.roots.push(RootEvidence {
                root: path.to_string_lossy().into_owned(),
                status,
            });
        }
    }

    fn visit(&mut self, dir: &Path, is_root: bool) {
        match fs::read_dir(dir) {
            Ok(entries) => {
                let first_visit =
                    !is_root || dir_identity(dir).is_none_or(|id| self.visited_dirs.insert(id));
                let mut had_any_entry = false;
                for entry in entries.flatten() {
                    had_any_entry = true;
                    if !first_visit {
                        break;
                    }
                    let path = entry.path();
                    let Ok(ft) = entry.file_type() else {
                        continue;
                    };
                    if ft.is_symlink() {
                        continue;
                    }
                    if ft.is_dir() {
                        if dir_identity(&path).is_none_or(|id| self.visited_dirs.insert(id)) {
                            self.stack.push(path);
                        }
                    } else if ft.is_file() && Scanner::is_audio_file(&path) {
                        self.push_file(&path);
                    }
                }
                if !had_any_entry && self.mounts.looks_like_unmounted(dir, &self.aliases) {
                    self.suspect_empty.push(dir.to_string_lossy().into_owned());
                    self.push_root(dir, RootStatus::EmptySuspect);
                }
            }
            Err(_) => {
                self.unreadable.push(dir.to_string_lossy().into_owned());
                self.push_root(dir, RootStatus::Unreadable);
            }
        }
    }

    fn finish(mut self) -> Walk {
        self.out.aliases = self
            .aliases
            .iter()
            .map(|(canon, raw)| {
                (
                    canon.to_string_lossy().into_owned(),
                    raw.to_string_lossy().into_owned(),
                )
            })
            .collect();
        self.out
    }
}
