//! Covers for listening-history items that are not in the library, kept in
//! `~/.azurose/listen-art`.
//!
//! - One file per album (or per track when the listen has no album): `<sha256 prefix of the
//!   normalized id>.jpg`, at most [`LISTEN_ART_EDGE`] px on the longest edge. The id is
//!   `artist + '\u{1f}' + (album, else title)`, lowercased with whitespace collapsed, so every
//!   track of an album shares one picture and spelling/case differences do not duplicate it.
//! - `misses.json` (camelCase) remembers items no service had a cover for; retried after
//!   [`MISS_RETRY_SECS`].
//!
//! Separate from `covers/` (whose sweep deletes unreferenced files) and `artists/`. Nothing
//! here touches the network.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::covers::{CoverError, ImageLimits, encode_capped_jpeg, sha256_hex_prefix};
use crate::json_store::save_atomic_bytes;
use crate::paths::CoverPaths;

/// Longest edge of a stored cover (Stats rows and recap cards).
pub const LISTEN_ART_EDGE: u32 = 400;
/// How long an item without a cover is left alone before it is looked up again.
pub const MISS_RETRY_SECS: u64 = 30 * 24 * 60 * 60;

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

pub fn listen_art_dir() -> PathBuf {
    CoverPaths::app_dir().join("listen-art")
}

fn normalize(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// The stable id (hex hash) of a history item's cover: album-level when `album` is not empty,
/// else track-level. `None` without an artist or without an album/title to look up.
pub fn listen_art_id(artist: &str, album: &str, title: &str) -> Option<String> {
    let artist = normalize(artist);
    let album = normalize(album);
    let what = if album.is_empty() {
        normalize(title)
    } else {
        album
    };
    if artist.is_empty() || what.is_empty() {
        return None;
    }
    let key = format!("{artist}\u{1f}{what}");
    Some(sha256_hex_prefix(key.as_bytes()))
}

/// Where the cover with this id lives (whether or not it exists).
pub fn listen_art_path(id: &str) -> PathBuf {
    listen_art_dir().join(format!("{id}.jpg"))
}

/// The saved cover for `id`, if any.
pub fn resolve_listen_art_path(id: &str) -> Option<PathBuf> {
    let p = listen_art_path(id);
    p.is_file().then_some(p)
}

/// Decodes `bytes`, fits them within [`LISTEN_ART_EDGE`], and atomically writes the JPEG.
/// Blocking.
pub fn save_listen_art(id: &str, bytes: &[u8]) -> Result<PathBuf, CoverError> {
    if !ImageLimits::is_sane_bytes(bytes) {
        return Err(CoverError::InsaneImage);
    }
    let img = image::load_from_memory(bytes).map_err(|e| CoverError::Image(e.to_string()))?;
    let jpeg = encode_capped_jpeg(&img, LISTEN_ART_EDGE, 88)?;
    let dir = listen_art_dir();
    fs::create_dir_all(&dir)?;
    let dest = listen_art_path(id);
    let tmp = dir.join(format!(
        ".tmp.{}.{}",
        std::process::id(),
        TMP_SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    if let Err(e) = fs::write(&tmp, &jpeg).and_then(|()| fs::rename(&tmp, &dest)) {
        let _ = fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(dest)
}

/// Items no service had a cover for, by id, with the Unix time of the lookup.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListenArtMisses {
    #[serde(default)]
    pub misses: BTreeMap<String, u64>,
}

impl ListenArtMisses {
    fn path() -> PathBuf {
        listen_art_dir().join("misses.json")
    }

    /// Reads `misses.json`; a missing or unreadable file is an empty list (it is only a cache).
    pub fn load() -> Self {
        fs::read(Self::path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        save_atomic_bytes(&Self::path(), None, &bytes)
    }

    /// Whether `id` missed recently enough that it should not be looked up yet.
    pub fn is_fresh(&self, id: &str, now: u64) -> bool {
        self.misses
            .get(id)
            .is_some_and(|&at| now.saturating_sub(at) < MISS_RETRY_SECS)
    }

    /// Drops misses old enough to be retried.
    pub fn prune(&mut self, now: u64) {
        self.misses
            .retain(|_, at| now.saturating_sub(*at) < MISS_RETRY_SECS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::with_test_app_dir;
    use crate::test_util::{TempDir, solid_png};

    #[test]
    fn ids_are_normalized_and_album_level() {
        let a = listen_art_id("Daft  Punk", "Discovery", "One More Time").unwrap();
        assert_eq!(
            a,
            listen_art_id(" daft punk ", "DISCOVERY", "Aerodynamic").unwrap()
        );
        // No album: track-level.
        let t = listen_art_id("Daft Punk", "", "One More Time").unwrap();
        assert_ne!(t, a);
        assert_eq!(
            t,
            listen_art_id("daft punk", "  ", "one more  time").unwrap()
        );
        assert_eq!(listen_art_id("", "Discovery", "x"), None);
        assert_eq!(listen_art_id("Daft Punk", "", " "), None);
    }

    #[test]
    fn covers_are_saved_capped_and_resolved() {
        let dir = TempDir::new("listen-art");
        with_test_app_dir(dir.path(), || {
            let id = listen_art_id("A", "B", "").unwrap();
            assert_eq!(resolve_listen_art_path(&id), None);
            let path = save_listen_art(&id, &solid_png(1000, 800, [10, 20, 30])).unwrap();
            assert_eq!(resolve_listen_art_path(&id), Some(path.clone()));
            assert!(path.starts_with(dir.path().join("listen-art")));
            let img = image::open(&path).unwrap();
            assert_eq!(img.width().max(img.height()), LISTEN_ART_EDGE);
            assert_eq!(fs::read_dir(listen_art_dir()).unwrap().count(), 1);
            assert!(save_listen_art("x", b"not an image").is_err());
        });
    }

    #[test]
    fn misses_round_trip_and_expire() {
        let dir = TempDir::new("listen-art-misses");
        with_test_app_dir(dir.path(), || {
            assert_eq!(ListenArtMisses::load(), ListenArtMisses::default());
            let mut m = ListenArtMisses::default();
            m.misses.insert("nobody".to_owned(), 1_000);
            m.misses.insert("old".to_owned(), 1);
            m.save().unwrap();
            let mut back = ListenArtMisses::load();
            assert_eq!(back, m);
            let now = 1 + MISS_RETRY_SECS;
            assert!(back.is_fresh("nobody", now));
            assert!(!back.is_fresh("old", now));
            back.prune(now);
            assert_eq!(back.misses.keys().collect::<Vec<_>>(), ["nobody"]);
        });
    }
}
