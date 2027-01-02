//! Cross-platform Windows path helpers: verbatim `\\?\` stripping/promotion, case-insensitive
//! path comparison, and `file://` URI decoding.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

/// Threshold (UTF-16 code units) above which a Windows absolute path is promoted to
/// extended-length verbatim syntax (`\\?\C:\…` or `\\?\UNC\…`) for Win32 file I/O.
/// 248 is `MAX_PATH` (260) minus the 12-character 8.3 directory reserve.
const WINDOWS_LONG_PATH_THRESHOLD: usize = 248;

/// Strips Windows extended-length verbatim prefixes (`\\?\C:\...` -> `C:\...`,
/// `\\?\UNC\server\share` -> `\\server\share`) from a string slice when present.
/// Lowercase ASCII drive letters inside a `\\?\` prefix are uppercased so stored IDs use a
/// single canonical spelling (ADR 0002).
pub(crate) fn strip_windows_verbatim_str(raw: &str) -> Cow<'_, str> {
    if raw
        .as_bytes()
        .get(..8)
        .is_some_and(|p| p.eq_ignore_ascii_case(br"\\?\UNC\"))
    {
        return Cow::Owned(format!(r"\\{}", &raw[8..]));
    }
    if let Some(rest) = raw.strip_prefix(r"\\?\") {
        let b = rest.as_bytes();
        if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
            if b[0].is_ascii_lowercase() {
                let mut out = String::with_capacity(rest.len());
                out.push((b[0] as char).to_ascii_uppercase());
                out.push_str(&rest[1..]);
                return Cow::Owned(out);
            }
            return Cow::Borrowed(rest);
        }
    }
    Cow::Borrowed(raw)
}

/// Strips a Windows `\\?\` verbatim disk/UNC prefix from a [`Path`], preserving it unchanged on
/// non-Windows paths (or non-drive extended paths).
pub fn strip_windows_verbatim(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    match strip_windows_verbatim_str(&raw) {
        Cow::Borrowed(s) if s.len() == raw.len() => path.to_path_buf(),
        stripped => PathBuf::from(stripped.into_owned()),
    }
}

/// Formats an absolute Windows path with a `\\?\` (or `\\?\UNC\`) extended-length prefix when it
/// reaches [`WINDOWS_LONG_PATH_THRESHOLD`] UTF-16 code units, resolving `.` / `..` segments and
/// normalizing `/` to `\` (Win32 disables automatic lexical normalization for `\\?\` paths).
/// Short paths, relative paths, already-verbatim paths, and non-Windows paths are returned
/// unchanged.
pub fn to_windows_long_path_str(raw: &str) -> Cow<'_, str> {
    if raw.starts_with(r"\\?\") || raw.starts_with(r"\\.\") {
        return Cow::Borrowed(raw);
    }
    if raw.encode_utf16().count() < WINDOWS_LONG_PATH_THRESHOLD {
        return Cow::Borrowed(raw);
    }
    if let Some(unc_body) = raw.strip_prefix(r"\\").or_else(|| raw.strip_prefix("//")) {
        let mut parts = unc_body.split(['\\', '/']).filter(|s| !s.is_empty());
        let (Some(server), Some(share)) = (parts.next(), parts.next()) else {
            return Cow::Borrowed(raw);
        };
        let mut rel: Vec<&str> = Vec::new();
        for seg in parts {
            match seg {
                "." => {}
                ".." => {
                    rel.pop();
                }
                other => rel.push(other),
            }
        }
        let mut out = format!(r"\\?\UNC\{server}\{share}");
        for seg in rel {
            out.push('\\');
            out.push_str(seg);
        }
        return Cow::Owned(out);
    }
    let b = raw.as_bytes();
    if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/') {
        let drive = (b[0] as char).to_ascii_uppercase();
        let mut rel: Vec<&str> = Vec::new();
        for seg in raw[3..].split(['\\', '/']) {
            match seg {
                "" | "." => {}
                ".." => {
                    rel.pop();
                }
                other => rel.push(other),
            }
        }
        let mut out = format!(r"\\?\{drive}:\");
        out.push_str(&rel.join(r"\"));
        return Cow::Owned(out);
    }
    Cow::Borrowed(raw)
}

/// Returns a path safe for OS filesystem calls (`std::fs::*`), promoting long Windows absolute
/// paths (>= 248 UTF-16 units) to `\\?\` verbatim syntax on Windows so I/O succeeds even when
/// `LongPathsEnabled` is unset in the registry. Zero-allocation borrow on Unix and short paths.
pub fn os_fs_path(path: &Path) -> Cow<'_, Path> {
    #[cfg(windows)]
    {
        if let Some(raw) = path.to_str()
            && let Cow::Owned(extended) = to_windows_long_path_str(raw)
        {
            return Cow::Owned(PathBuf::from(extended));
        }
        Cow::Borrowed(path)
    }
    #[cfg(not(windows))]
    {
        Cow::Borrowed(path)
    }
}

/// Canonicalizes `path` and strips Windows `\\?\` verbatim disk prefixes so stored track/folder
/// IDs stay canonical `C:\…` paths (ADR 0002) instead of `\\?\C:\…`.
pub fn canonicalize_clean(path: &Path) -> std::io::Result<PathBuf> {
    std::fs::canonicalize(os_fs_path(path).as_ref()).map(|canon| strip_windows_verbatim(&canon))
}

fn normalize_windows_compare_key(raw: &str) -> String {
    let stripped = strip_windows_verbatim_str(raw);
    let unc = stripped.starts_with(r"\\") || stripped.starts_with("//");
    let body = if unc {
        stripped.trim_start_matches(['\\', '/'])
    } else {
        stripped.as_ref()
    };
    let mut segs: Vec<String> = Vec::new();
    for seg in body.split(['\\', '/']) {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            // Never pop the UNC `server`/`share` pair or a drive letter (`c:`).
            let min_keep = if unc {
                2
            } else if segs.first().is_some_and(|s| {
                let b = s.as_bytes();
                b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
            }) {
                1
            } else {
                0
            };
            if segs.len() > min_keep {
                segs.pop();
            }
            continue;
        }
        segs.push(seg.to_lowercase());
    }
    if unc {
        format!("//{}", segs.join("/"))
    } else if stripped.starts_with(['\\', '/']) {
        format!("/{}", segs.join("/"))
    } else {
        segs.join("/")
    }
}

/// Windows path equality: strips `\\?\` verbatim prefixes, treats `/` and `\` identically, and
/// compares case-insensitively.
pub fn windows_paths_equal(a: &str, b: &str) -> bool {
    normalize_windows_compare_key(a) == normalize_windows_compare_key(b)
}

/// Windows path prefix check (`path` equals or lies under `prefix`): strips `\\?\` verbatim
/// prefixes, treats `/` and `\` identically, and compares case-insensitively on component
/// boundaries.
pub fn windows_path_starts_with(path: &str, prefix: &str) -> bool {
    let p = normalize_windows_compare_key(path);
    let pre = normalize_windows_compare_key(prefix);
    if pre.is_empty() {
        return false;
    }
    if p == pre {
        return true;
    }
    if pre == "/" {
        return p.starts_with('/');
    }
    p.len() > pre.len() && p.starts_with(&pre) && p.as_bytes()[pre.len()] == b'/'
}

/// Platform-aware path equality: case-insensitive and `\\?\`/separator-normalized on Windows;
/// exact [`Path`] equality on Unix.
pub fn paths_equal(a: &Path, b: &Path) -> bool {
    #[cfg(windows)]
    {
        windows_paths_equal(&a.to_string_lossy(), &b.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        a == b
    }
}

/// Platform-aware path prefix check: case-insensitive and `\\?\`/separator-normalized on Windows;
/// standard [`Path::starts_with`] on Unix.
pub fn path_starts_with(path: &Path, prefix: &Path) -> bool {
    #[cfg(windows)]
    {
        windows_path_starts_with(&path.to_string_lossy(), &prefix.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        path.starts_with(prefix)
    }
}

pub(super) fn is_windows_drive_str(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

/// Decodes `file://` / `file://localhost/` URIs (stripping `?query` and `#fragment` and
/// legacy `/C:/` drive prefixes). Returns `None` if `raw` does not start with `file://`.
pub fn decode_file_uri(raw: &str) -> Option<String> {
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
