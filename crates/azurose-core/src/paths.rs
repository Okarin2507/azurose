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

/// Strips Windows extended-length verbatim prefixes (`\\?\C:\...` -> `C:\...`,
/// `\\?\UNC\server\share` -> `\\server\share`) from a string slice when present.
pub(crate) fn strip_windows_verbatim_str(raw: &str) -> std::borrow::Cow<'_, str> {
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        return std::borrow::Cow::Owned(format!(r"\\{rest}"));
    }
    if let Some(rest) = raw.strip_prefix(r"\\?\") {
        let b = rest.as_bytes();
        if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
            return std::borrow::Cow::Borrowed(rest);
        }
    }
    std::borrow::Cow::Borrowed(raw)
}

/// Strips a Windows `\\?\` verbatim disk/UNC prefix from a [`Path`], preserving it unchanged on
/// non-Windows paths (or non-drive extended paths).
pub(crate) fn strip_windows_verbatim(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    match strip_windows_verbatim_str(&raw) {
        std::borrow::Cow::Borrowed(s) if s.len() == raw.len() => path.to_path_buf(),
        stripped => PathBuf::from(stripped.into_owned()),
    }
}

/// Canonicalizes `path` and strips Windows `\\?\` verbatim disk prefixes so stored track/folder
/// IDs stay canonical `C:\…` paths (ADR 0002) instead of `\\?\C:\…`.
pub(crate) fn canonicalize_clean(path: &Path) -> std::io::Result<PathBuf> {
    std::fs::canonicalize(path).map(|canon| strip_windows_verbatim(&canon))
}

fn is_windows_drive_str(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

/// Decodes `file://` / `file://localhost/` URIs (stripping `?query` and `#fragment` and
/// legacy `/C:/` drive prefixes). Returns `None` if `raw` does not start with `file://`.
pub(crate) fn decode_file_uri(raw: &str) -> Option<String> {
    if !raw
        .as_bytes()
        .get(..7)
        .is_some_and(|b| b.eq_ignore_ascii_case(b"file://"))
    {
        return None;
    }
    let mut body = &raw[7..];
    if body
        .as_bytes()
        .get(..10)
        .is_some_and(|b| b.eq_ignore_ascii_case(b"localhost/"))
    {
        body = &body[9..];
    }
    let before_qf = match (body.find('?'), body.find('#')) {
        (Some(q), Some(h)) => &body[..q.min(h)],
        (Some(q), None) => &body[..q],
        (None, Some(h)) => &body[..h],
        (None, None) => body,
    };
    let decoded = urlencoding::decode(before_qf)
        .map(|c| c.into_owned())
        .unwrap_or_else(|_| before_qf.to_owned());
    let bytes = decoded.as_bytes();
    if bytes.len() > 2 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        Some(decoded[1..].to_owned())
    } else {
        Some(decoded)
    }
}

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
    /// verbatim prefixes and `/` vs `\` separators.
    pub fn is_in_cover_dir(path: &Path) -> bool {
        let Some(parent) = path.parent() else {
            return false;
        };
        let parent = strip_windows_verbatim(parent);
        let cover_dir = strip_windows_verbatim(&Self::cover_dir());
        parent == cover_dir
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
mod tests {
    use super::*;

    #[test]
    fn hash_name_matches_real_library_and_utf16_surrogates() {
        assert_eq!(
            CoverPaths::hash_name("Ado 1st Live Kigeki (Live At Zepp DiverCity, 2022)"),
            "oy1a16"
        );
        assert_eq!(CoverPaths::hash_name(""), "0");
        assert_eq!(CoverPaths::hash_name("🎵"), "120ah");
        assert_eq!(CoverPaths::hash_name("残夢"), "is53");
    }

    #[test]
    fn to_local_path_handles_file_urls_and_queries() {
        let p =
            CoverPaths::to_local_path(Some("file:///home/okarin/.azurose/covers/a%20b.jpg?t=123"))
                .unwrap();
        assert_eq!(p, PathBuf::from("/home/okarin/.azurose/covers/a b.jpg"));
        assert_eq!(
            CoverPaths::to_local_path(Some("/music/What?/01.flac")),
            Some(PathBuf::from("/music/What?/01.flac"))
        );
        let url = CoverPaths::to_file_url(Path::new("/home/okarin/My Covers/a #1?.jpg"));
        assert_eq!(url, "file:///home/okarin/My%20Covers/a%20%231%3F.jpg");
        assert_eq!(
            CoverPaths::to_local_path(Some(&url)),
            Some(PathBuf::from("/home/okarin/My Covers/a #1?.jpg"))
        );
        assert_eq!(CoverPaths::to_local_path(Some("   ")), None);
        assert_eq!(CoverPaths::to_local_path(None), None);
    }

    #[test]
    fn to_local_path_never_panics_on_non_ascii_input() {
        // Byte 7 falls inside a multi-byte character in each of these.
        for raw in [
            "音楽/カバー.jpg",
            "あいう",
            "é音楽音楽",
            "日本語のパス/トラック.flac",
            "ファイル",
        ] {
            assert_eq!(
                CoverPaths::to_local_path(Some(raw)),
                Some(PathBuf::from(raw))
            );
        }
        assert_eq!(
            CoverPaths::to_local_path(Some("FILE:///music/%E9%9F%B3%E6%A5%BD.flac")),
            Some(PathBuf::from("/music/音楽.flac"))
        );
        assert_eq!(
            CoverPaths::to_local_path(Some("file:///音楽/カバー.jpg?t=1")),
            Some(PathBuf::from("/音楽/カバー.jpg"))
        );
    }

    #[test]
    fn to_local_path_follows_the_app_dir_into_a_new_ios_container() {
        let old = "/var/mobile/Containers/Data/Application/AAAA/Library/Application Support/azurose";
        let new = "/var/mobile/Containers/Data/Application/BBBB/Library/Application Support/azurose";
        let cover = |dir: &str| Path::new(dir).join("covers/c_1.jpg");
        with_test_app_dir(Path::new(new), || {
            let stored = CoverPaths::to_file_url(&cover(old));
            assert_eq!(CoverPaths::to_local_path(Some(&stored)), Some(cover(new)));
            let aliased = format!("/private{}", cover(old).display());
            assert_eq!(CoverPaths::to_local_path(Some(&aliased)), Some(cover(new)));
            // Only the app dir moved along: a path to somewhere else in a container stays.
            let music = "/var/mobile/Containers/Data/Application/AAAA/Documents/a.flac";
            assert_eq!(CoverPaths::to_local_path(Some(music)), Some(PathBuf::from(music)));
        });
        with_test_app_dir(Path::new("/home/u/.azurose"), || {
            assert_eq!(
                CoverPaths::to_local_path(Some(&cover(old).to_string_lossy())),
                Some(cover(old))
            );
        });
    }

    #[test]
    fn windows_app_dir_prefers_appdata_and_keeps_an_existing_legacy_dir() {
        let appdata = PathBuf::from("/appdata");
        let profile = PathBuf::from("/home/u");
        let preferred = appdata.join("Azurose");
        let legacy = profile.join(".azurose");

        // New install: APPDATA\Azurose wins.
        assert_eq!(
            windows_app_dir(Some(appdata.clone()), Some(profile.clone()), |_| false),
            preferred
        );
        // A library made by an earlier Windows build is still found, not orphaned.
        assert_eq!(
            windows_app_dir(Some(appdata.clone()), Some(profile.clone()), |p| p
                == legacy.as_path()),
            legacy
        );
        // Once both exist, the new dir is used.
        assert_eq!(
            windows_app_dir(Some(appdata.clone()), Some(profile.clone()), |p| p
                == preferred.as_path()
                || p == legacy.as_path()),
            preferred
        );
    }

    #[test]
    fn windows_app_dir_falls_back_to_the_profile_without_appdata() {
        let profile = PathBuf::from("/home/u");
        let legacy = profile.join(".azurose");
        assert_eq!(
            windows_app_dir(None, Some(profile.clone()), |_| true),
            legacy
        );
        // An empty APPDATA counts as unset.
        assert_eq!(
            windows_app_dir(Some(PathBuf::new()), Some(profile), |_| true),
            legacy
        );
        assert_eq!(
            windows_app_dir(None, None, |_| true),
            PathBuf::from(".azurose")
        );
    }

    #[test]
    fn app_dir_in_unit_tests_stays_in_the_temp_dir() {
        let dir = CoverPaths::app_dir();
        assert!(
            dir.starts_with(std::env::temp_dir()),
            "{dir:?} is outside the temp dir"
        );
        if let Some(home) = std::env::var_os("HOME") {
            assert_ne!(dir, PathBuf::from(home).join(".azurose"));
        }
    }

    /// Port of Android `set_app_dir_overrides_resolution`, on the pure precedence function (the
    /// real override is process-global and would redirect parallel tests).
    #[test]
    fn app_dir_precedence_is_host_then_env_then_default() {
        let set = PathBuf::from("/host/files");
        let env = PathBuf::from("/env/dir");
        let default = || PathBuf::from("/home/u/.azurose");
        assert_eq!(resolve_app_dir(Some(set.clone()), Some(env.clone()), default), set);
        assert_eq!(resolve_app_dir(None, Some(env.clone()), default), env);
        assert_eq!(resolve_app_dir(None, Some(PathBuf::new()), default), default());
        assert_eq!(resolve_app_dir(None, None, default), default());
    }
}
