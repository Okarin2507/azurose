use std::path::{Path, PathBuf};
use std::sync::RwLock;

/// App dir set by the host at startup (Android `Context.filesDir`, iOS Application Support).
static APP_DIR_OVERRIDE: RwLock<Option<PathBuf>> = RwLock::new(None);

/// Cover cache naming and app directory resolution
/// (`~/.azurose/covers/{hash}_thumb.jpg`).
pub struct CoverPaths;

#[cfg(test)]
std::thread_local! {
    static TEST_APP_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) fn with_test_app_dir<R>(dir: &Path, f: impl FnOnce() -> R) -> R {
    struct Reset(Option<PathBuf>);
    impl Drop for Reset {
        fn drop(&mut self) {
            TEST_APP_DIR.with(|cell| {
                *cell.borrow_mut() = self.0.take();
            });
        }
    }
    let prev = TEST_APP_DIR.with(|cell| cell.borrow_mut().replace(dir.to_path_buf()));
    let _guard = Reset(prev);
    f()
}

/// Points `CoverPaths::app_dir()` at `dir` on this thread until the guard drops (RAII form of
/// [`with_test_app_dir`], used by `test_util::TestEnv`).
#[cfg(test)]
pub(crate) struct TestAppDirGuard(Option<PathBuf>);

#[cfg(test)]
impl Drop for TestAppDirGuard {
    fn drop(&mut self) {
        let prev = self.0.take();
        TEST_APP_DIR.with(|cell| *cell.borrow_mut() = prev);
    }
}

#[cfg(test)]
pub(crate) fn set_test_app_dir(dir: &Path) -> TestAppDirGuard {
    TestAppDirGuard(TEST_APP_DIR.with(|cell| cell.borrow_mut().replace(dir.to_path_buf())))
}

/// Where iOS keeps the data of every app: `<APP_CONTAINERS>/<UUID>/…`.
const APP_CONTAINERS: &str = "Containers/Data/Application";

/// `path` without the parts iOS changes on its own: the UUID of an app container, which is new after
/// every install, and the `/private` alias of `/var`. Only for comparing two paths.
pub(crate) fn without_container(path: &Path) -> PathBuf {
    let (mut out, rest) = match path.strip_prefix("/private/var") {
        Ok(rest) => (PathBuf::from("/var"), rest),
        Err(_) => (PathBuf::new(), path),
    };
    let mut parts = rest.components();
    while let Some(part) = parts.next() {
        out.push(part);
        if out.ends_with(APP_CONTAINERS) {
            parts.next();
        }
    }
    out
}

/// App-dir precedence: the host's [`CoverPaths::set_app_dir`], then `AZUROSE_APPDIR` (when
/// non-empty), then the platform default.
fn resolve_app_dir(
    set: Option<PathBuf>,
    env: Option<PathBuf>,
    default: impl FnOnce() -> PathBuf,
) -> PathBuf {
    set.or_else(|| env.filter(|p| !p.as_os_str().is_empty()))
        .unwrap_or_else(default)
}

/// `%APPDATA%\Azurose` on Windows (O-04), `~/.azurose` elsewhere. Resolved once per process,
/// so the directory cannot switch while the app runs.
fn platform_default_app_dir() -> PathBuf {
    static DEFAULT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DEFAULT
        .get_or_init(|| {
            if cfg!(windows) {
                windows_app_dir(
                    std::env::var_os("APPDATA").map(PathBuf::from),
                    std::env::var_os("USERPROFILE").map(PathBuf::from),
                    has_app_data,
                )
            } else {
                std::env::var_os("HOME")
                    .or_else(|| std::env::var_os("USERPROFILE"))
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("."))
                    .join(".azurose")
            }
        })
        .clone()
}

/// Whether `dir` holds a library or settings (an empty dir does not count).
fn has_app_data(dir: &Path) -> bool {
    dir.join("library.json").is_file() || dir.join("native-settings.json").is_file()
}

/// Returns `path` (if it is a directory inside one of `roots`) or its nearest existing ancestor
/// directory inside `roots`. Pure path walk, independent of the `fs-watch` feature.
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

/// O-04: `%APPDATA%\Azurose`; an earlier Windows build's `%USERPROFILE%\.azurose` stays in use
/// while it holds data and the new dir holds none (it is found, not orphaned). Without `APPDATA`
/// the profile dir is used.
fn windows_app_dir(
    appdata: Option<PathBuf>,
    userprofile: Option<PathBuf>,
    has_data: impl Fn(&Path) -> bool,
) -> PathBuf {
    let legacy = userprofile.map(|p| p.join(".azurose"));
    match appdata.filter(|p| !p.as_os_str().is_empty()) {
        Some(appdata) => {
            let preferred = appdata.join("Azurose");
            match legacy {
                Some(legacy) if !has_data(&preferred) && has_data(&legacy) => legacy,
                _ => preferred,
            }
        }
        None => legacy.unwrap_or_else(|| PathBuf::from(".azurose")),
    }
}

fn is_temp_cover_name(name: &str) -> bool {
    name.contains(".tmp") || name.ends_with(".resync-old") || name.ends_with(".shrink-tmp")
}

#[path = "paths_windows.rs"]
mod windows;

pub use windows::{
    canonicalize_clean, decode_file_uri, os_fs_path, path_starts_with, paths_equal,
    strip_windows_verbatim, to_windows_long_path_str, windows_path_starts_with,
    windows_paths_equal,
};
pub(crate) use windows::strip_windows_verbatim_str;
use windows::is_windows_drive_str;

impl CoverPaths {
    /// Sets the app data directory for this process (Android passes `Context.filesDir`, iOS its
    /// Application Support dir, at startup). Wins over `AZUROSE_APPDIR` and the platform default.
    pub fn set_app_dir(path: PathBuf) {
        *APP_DIR_OVERRIDE
            .write()
            .unwrap_or_else(|p| p.into_inner()) = Some(path);
    }

    /// The app data directory, in this order: the dir set by [`Self::set_app_dir`];
    /// `AZUROSE_APPDIR` when set and non-empty (tests run against a scratch copy); else the
    /// platform default: `%APPDATA%\Azurose` on Windows (O-04, with `%USERPROFILE%\.azurose`
    /// still used when only that one exists), `~/.azurose` elsewhere.
    pub fn app_dir() -> PathBuf {
        #[cfg(test)]
        if let Some(dir) = TEST_APP_DIR.with(|cell| cell.borrow().clone()) {
            return dir;
        }
        let set = APP_DIR_OVERRIDE
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        // Unit tests never touch a real app dir (house rule 5), not even one exported in
        // `AZUROSE_APPDIR`: without an override they get a per-process scratch dir.
        let env = if cfg!(test) {
            Some(std::env::temp_dir().join(format!("azurose-unit-tests-{}", std::process::id())))
        } else {
            std::env::var_os("AZUROSE_APPDIR").map(PathBuf::from)
        };
        resolve_app_dir(set, env, platform_default_app_dir)
    }

    pub fn cover_dir() -> PathBuf {
        Self::app_dir().join("covers")
    }

    pub fn ytm_art_dir() -> PathBuf {
        Self::app_dir().join("ytm-art")
    }

    pub fn ytm_auth_path() -> PathBuf {
        Self::app_dir().join("ytm-auth.json")
    }

    pub fn ytm_cookies_path() -> PathBuf {
        Self::app_dir().join("ytm-cookies.txt")
    }

    /// Deterministic thumbnail cache path for a YouTube Music track.
    /// Non-videoId inputs are safely sanitized to a hex hash so path traversal is impossible.
    pub fn ytm_art_path(video_id: &str) -> PathBuf {
        if crate::ytm_contract::is_valid_video_id(video_id) {
            Self::ytm_art_dir().join(format!("{video_id}.jpg"))
        } else {
            Self::ytm_art_dir().join(format!("{}.jpg", Self::hash_name(video_id)))
        }
    }

    /// Deterministic cover filename hash:
    /// iterates UTF-16 code units (`encode_utf16`), updating
    /// `hash = ((hash << 5) - hash + unit)` in wrapping 32-bit signed arithmetic,
    /// then formats `abs(hash as i64)` in lowercase base-36.
    pub fn hash_name(s: &str) -> String {
        let mut hash: i32 = 0;
        for unit in s.encode_utf16() {
            hash = hash
                .wrapping_shl(5)
                .wrapping_sub(hash)
                .wrapping_add(unit as i32);
        }
        to_base36((hash as i64).abs())
    }

    pub fn thumb_path(album_name: &str) -> PathBuf {
        Self::cover_dir().join(format!("{}_thumb.jpg", Self::hash_name(album_name)))
    }

    pub fn full_path(album_name: &str) -> PathBuf {
        Self::cover_dir().join(format!("{}_full.jpg", Self::hash_name(album_name)))
    }

    pub fn content_cover_path(hash_hex: &str, ext: &str) -> PathBuf {
        Self::cover_dir().join(format!("c_{hash_hex}.{ext}"))
    }

    /// Whether `path`'s parent directory is [`Self::cover_dir`], tolerating Windows `\\?\`
    /// verbatim prefixes, `/` vs `\` separators, and case-insensitive Windows paths.
    pub fn is_in_cover_dir(path: &Path) -> bool {
        let Some(parent) = path.parent() else {
            return false;
        };
        paths_equal(parent, &Self::cover_dir())
    }

    pub fn is_content_cover_file(path: &Path) -> bool {
        if !Self::is_in_cover_dir(path) {
            return false;
        }
        path.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|name| {
                name.starts_with("c_")
                    && !is_temp_cover_name(name)
                    && !name.to_ascii_lowercase().ends_with("_blur.jpg")
            })
    }

    /// A blurred-backdrop cache file (`<stem>_blur.jpg` or `blur_<hash>.jpg`) directly in the cover
    /// cache. These are derived from covers and are never covers themselves.
    pub fn is_blur_cache_file(path: &Path) -> bool {
        if !Self::is_in_cover_dir(path) {
            return false;
        }
        path.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|name| {
                if is_temp_cover_name(name) {
                    return false;
                }
                let lower = name.to_ascii_lowercase();
                lower.ends_with("_blur.jpg") || (lower.starts_with("blur_") && lower.ends_with(".jpg"))
            })
    }

    pub fn is_managed_cover_file(path: &Path) -> bool {
        if !Self::is_in_cover_dir(path) {
            return false;
        }
        if Self::is_blur_cache_file(path) {
            return false;
        }
        path.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|name| {
                if is_temp_cover_name(name) {
                    return false;
                }
                let lower = name.to_ascii_lowercase();
                name.starts_with("c_")
                    || name.starts_with("native_pl_")
                    || lower.ends_with("_thumb.jpg")
                    || lower.ends_with("_full.jpg")
            })
    }

    /// Turns `"file:///path/to/x.jpg?t=..."` or a plain path into a local `PathBuf`. A path into
    /// the app dir of a previous iOS install is pointed at today's app dir.
    pub fn to_local_path(url_or_path: Option<&str>) -> Option<PathBuf> {
        let raw = url_or_path?.trim();
        if raw.is_empty() {
            return None;
        }
        let path = decode_file_uri(raw).map_or_else(|| PathBuf::from(raw), PathBuf::from);
        Some(in_current_app_dir(path))
    }

    pub fn to_file_url(path: &Path) -> String {
        let stripped = strip_windows_verbatim(path);
        let normalized = stripped.to_string_lossy().replace('\\', "/");
        if is_windows_drive_str(&normalized) {
            let mut parts = normalized.split('/');
            let drive = parts.next().unwrap_or_default();
            let encoded_rest = parts
                .map(|seg| urlencoding::encode(seg).into_owned())
                .collect::<Vec<_>>()
                .join("/");
            return if encoded_rest.is_empty() {
                format!("file:///{drive}")
            } else {
                format!("file:///{drive}/{encoded_rest}")
            };
        }
        let encoded = normalized
            .split('/')
            .map(|seg| urlencoding::encode(seg).into_owned())
            .collect::<Vec<_>>()
            .join("/");
        format!("file://{encoded}")
    }
}

/// iOS gives the app a new container with every install, so a cover URL stored by the last build names
/// a folder that is gone. The files moved along: the same place under today's app dir is right.
fn in_current_app_dir(path: PathBuf) -> PathBuf {
    if !path.to_str().is_some_and(|text| text.contains(APP_CONTAINERS)) {
        return path;
    }
    let app_dir = CoverPaths::app_dir();
    match without_container(&path).strip_prefix(without_container(&app_dir)) {
        Ok(rel) => app_dir.join(rel),
        Err(_) => path,
    }
}

fn to_base36(mut value: i64) -> String {
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if value == 0 {
        return "0".to_owned();
    }
    let mut buf = [0u8; 16];
    let mut i = buf.len();
    while value > 0 {
        i -= 1;
        buf[i] = DIGITS[(value % 36) as usize];
        value /= 36;
    }
    String::from_utf8(buf[i..].to_vec()).expect("base36 digits are ASCII")
}

#[cfg(test)]
#[path = "paths_tests.rs"]
mod tests;
