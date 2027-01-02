//! Path identity, cover candidates and file stamps shared with the library store.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::library::AlbumDto;
use crate::paths::CoverPaths;

#[cfg(feature = "dsd")]
pub const AUDIO_EXTENSIONS: &[&str] = &[
    "flac", "mp3", "wav", "aac", "ogg", "m4a", "wma", "aiff", "alac", "opus", "dsf", "dff",
];
#[cfg(not(feature = "dsd"))]
pub const AUDIO_EXTENSIONS: &[&str] = &[
    "flac", "mp3", "wav", "aac", "ogg", "m4a", "wma", "aiff", "alac", "opus",
];

/// On case-sensitive POSIX systems paths are keyed verbatim so distinct files differing only in
/// case do not collide and Unicode/ASCII folding never drifts.
#[inline]
pub(crate) fn path_key(s: &str) -> String {
    path_key_ref(s).into_owned()
}

/// Borrowed form of [`path_key`] for comparisons; no allocation on POSIX.
#[inline]
pub(crate) fn path_key_ref(s: &str) -> std::borrow::Cow<'_, str> {
    #[cfg(unix)]
    {
        std::borrow::Cow::Borrowed(s)
    }
    #[cfg(not(unix))]
    {
        std::borrow::Cow::Owned(s.to_lowercase())
    }
}

pub(crate) fn collect_album_cover_candidates(key: &str, album: &AlbumDto, out: &mut Vec<PathBuf>) {
    if let Some(p) = CoverPaths::to_local_path(album.cover_art.as_deref()) {
        out.push(p);
    }
    if let Some(p) = CoverPaths::to_local_path(album.cover_art_full.as_deref()) {
        out.push(p);
    }
    out.push(CoverPaths::thumb_path(key));
    out.push(CoverPaths::full_path(key));
}

pub(crate) fn file_stamp(path: &Path) -> Option<(i64, i64)> {
    let meta = fs::metadata(crate::paths::os_fs_path(path).as_ref()).ok()?;
    let modified = meta.modified().ok()?;
    let ms = modified
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    Some((ms, meta.len() as i64))
}
