//! The desktop/iOS folder walker.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::covers::PlaylistCovers;
use crate::paths::CoverPaths;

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
    /// The platform default: verbatim everywhere except Windows and Android, where shared
    /// storage is case-insensitive.
    pub fn platform_default() -> Self {
        if cfg!(any(windows, target_os = "android")) {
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
        let mut id = self
            .key_case
            .apply(crate::paths::strip_windows_verbatim_str(id).as_ref());
        let mut root = self.key_case.apply(
            crate::paths::strip_windows_verbatim_str(root)
                .trim_end_matches(['/', '\\']),
        );
        if cfg!(windows) {
            id = id.replace('\\', "/");
            root = root.replace('\\', "/");
        }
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
            let root_fs = crate::paths::os_fs_path(root);
            if root_fs.is_dir() {
                let dir = crate::paths::canonicalize_clean(root).unwrap_or_else(|_| {
                    crate::paths::strip_windows_verbatim(root)
                });
                let clean_root = crate::paths::strip_windows_verbatim(root);
                if clean_root != dir {
                    state.aliases.push((dir.clone(), clean_root.clone()));
                }
                // A cancelled walk still reports the root, so it can never prune: the coarse
                // status below turns it into `Partial`.
                dir_inputs.push((clean_root, dir.clone()));
                if !state.interrupted {
                    state.visit(&dir, true);
                }
            } else if state.interrupted {
                continue;
            } else if root_fs.is_file() {
                if Scanner::is_audio_file(root) {
                    let path = crate::paths::canonicalize_clean(root)
                        .unwrap_or_else(|_| crate::paths::strip_windows_verbatim(root));
                    state.push_file(&path);
                }
            } else if root.is_absolute() {
                // An absent root (a moved folder, an unmounted drive) makes its tracks suspect.
                let clean_root = crate::paths::strip_windows_verbatim(root);
                state.push_root(&clean_root, RootStatus::Absent);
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
        if self.key_case == KeyCase::Insensitive {
            self.key_case
                .apply(crate::paths::strip_windows_verbatim_str(id).as_ref())
        } else {
            self.key_case.apply(id)
        }
    }

    fn play_uri(&self, id: &str) -> Option<String> {
        Some(CoverPaths::to_file_url(Path::new(id)))
    }

    fn open(&self, id: &str) -> Option<fs::File> {
        fs::File::open(crate::paths::os_fs_path(Path::new(id)).as_ref()).ok()
    }

    fn stamp(&self, id: &str) -> Option<(i64, i64)> {
        file_stamp(Path::new(id))
    }

    fn confirm_gone(&self, id: &str) -> Gone {
        if is_saf_path(id) || is_root_id(id) || !Path::new(id).is_absolute() {
            return Gone::Unknown;
        }
        if crate::paths::os_fs_path(Path::new(id)).exists() {
            Gone::Present
        } else {
            Gone::Gone
        }
    }

    fn folder_images(&self, folder: &str) -> Option<Vec<PathBuf>> {
        if is_saf_path(folder) || is_root_id(folder) || !Path::new(folder).is_absolute() {
            return None;
        }
        Some(folder_image_files(folder))
    }

    fn owns(&self, id: &str) -> bool {
        Path::new(id).is_absolute() && !is_saf_path(id) && !is_root_id(id)
    }

    fn is_under(&self, id: &str, root: &str) -> bool {
        self.under_str(id, root)
    }
}

/// Cover image files directly inside `folder`, most preferred first. The caller supplies the
/// track folder and the album folder (the parent of a `CD1`/`Disc 2` directory), like the 1.x
/// scanner.
pub(super) fn folder_image_files(folder: &str) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(crate::paths::os_fs_path(Path::new(folder)).as_ref()) else {
        return Vec::new();
    };
    let mut images: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| crate::paths::strip_windows_verbatim(&e.path()))
        .filter(|p| PlaylistCovers::is_supported_ext(p))
        .filter_map(|p| {
            let stem = p.file_stem()?.to_str()?.to_ascii_lowercase();
            Some((stem, p))
        })
        .collect();
    images.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let mut out: Vec<PathBuf> = Vec::new();
    for name in FOLDER_COVER_NAMES {
        if let Some((_, path)) = images.iter().find(|(stem, _)| stem == name)
            && !out.iter().any(|p| p == path)
        {
            out.push(path.clone());
        }
    }
    out
}

fn is_evicted_cloud_file(path: &Path) -> bool {
    if path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with('.') && n.ends_with(".icloud"))
    {
        return true;
    }
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        // APFS / FileProvider flag `SF_DATALESS` (0x40000000): file exists only in the cloud and
        // opening it would block the scan thread waiting for a network download.
        const SF_DATALESS: u32 = 0x4000_0000;
        if let Ok(c_path) = CString::new(path.as_os_str().as_bytes()) {
            let mut st = std::mem::MaybeUninit::<libc::stat>::zeroed();
            // SAFETY: `c_path` is NUL-terminated and `st` points to writable `libc::stat` storage.
            if unsafe { libc::lstat(c_path.as_ptr(), st.as_mut_ptr()) } == 0 {
                let st = unsafe { st.assume_init() };
                if (st.st_flags & SF_DATALESS) != 0 {
                    return true;
                }
            }
        }
    }
    false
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
        if is_evicted_cloud_file(path) {
            return;
        }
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
        match fs::read_dir(crate::paths::os_fs_path(dir).as_ref()) {
            Ok(entries) => {
                let first_visit =
                    !is_root || dir_identity(dir).is_none_or(|id| self.visited_dirs.insert(id));
                let mut had_any_entry = false;
                for entry in entries.flatten() {
                    had_any_entry = true;
                    if !first_visit {
                        break;
                    }
                    let path = crate::paths::strip_windows_verbatim(&entry.path());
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

#[cfg(test)]
mod cloud_tests {
    use super::is_evicted_cloud_file;
    use std::path::Path;

    #[test]
    fn skips_icloud_placeholder_names() {
        assert!(is_evicted_cloud_file(Path::new("/music/.song.flac.icloud")));
        assert!(!is_evicted_cloud_file(Path::new("/music/song.flac")));
        assert!(!is_evicted_cloud_file(Path::new("/music/track.icloud")));
    }
}
