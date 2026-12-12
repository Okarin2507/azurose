use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use azurose_core::covers::{CoverError, ImageLimits, encode_capped_jpeg, sha256_hex_prefix};
use azurose_core::is_valid_video_id;
use azurose_core::paths::CoverPaths;

pub const YTM_ART_EDGE: u32 = 512;
pub const YTM_ART_MAX_CACHE_BYTES: u64 = 28 * 1024 * 1024;
static YTM_ART_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

// The playback boundary types and the browser cookie contract are plain data used by the engine
// protocol too, so they live in `azurose-core` and stay available without this crate's `ytm`
// feature. Re-exported here so the YTM modules keep one import path.
pub use azurose_core::{
    BrowserDetection, BrowserInstall, PlayableTrack, YtmBrowser, YtmBrowserSource, YtmTrack,
};

pub fn ytm_card_art_path(card_key: &str) -> PathBuf {
    CoverPaths::ytm_art_dir().join(format!("card_{}.jpg", sha256_hex_prefix(card_key.as_bytes())))
}

pub fn ytm_art_dest_path(key: &str, is_video_id: bool) -> Option<PathBuf> {
    if is_video_id {
        is_valid_video_id(key).then(|| CoverPaths::ytm_art_path(key))
    } else if !key.trim().is_empty() {
        Some(ytm_card_art_path(key))
    } else {
        None
    }
}

pub fn resolve_ytm_art_path(key: &str, is_video_id: bool) -> Option<PathBuf> {
    let path = ytm_art_dest_path(key, is_video_id)?;
    if path.is_file() {
        // Touch mtime on hit so `prune_ytm_art_lru` evicts least-recently-used thumbnails.
        let _ = fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .and_then(|f| f.set_modified(SystemTime::now()));
        Some(path)
    } else {
        None
    }
}

fn square_center(img: image::DynamicImage) -> image::DynamicImage {
    let (w, h) = (img.width(), img.height());
    let side = w.min(h);
    if w == h || side == 0 {
        return img;
    }
    let x = (w - side) / 2;
    let y = (h - side) / 2;
    img.crop_imm(x, y, side, side)
}

/// Evicts oldest `.jpg` files in `dir` when total size exceeds `max_bytes`, keeping `keep`.
pub fn prune_ytm_art_lru(dir: &Path, max_bytes: u64, keep: Option<&Path>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
    let mut total: u64 = 0;
    for entry in rd.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("jpg") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let size = meta.len();
        total = total.saturating_add(size);
        let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        entries.push((path, size, mtime));
    }
    if total <= max_bytes {
        return;
    }
    entries.sort_by_key(|(_, _, mtime)| *mtime);
    for (path, size, _) in entries {
        if total <= max_bytes {
            break;
        }
        if keep.is_some_and(|k| k == path) {
            continue;
        }
        if fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(size);
        }
    }
}

/// Decodes `bytes`, center-crops square <= 512 px JPEG atomically into `ytm-art/`, and runs LRU eviction.
pub fn save_ytm_art(key: &str, is_video_id: bool, bytes: &[u8]) -> Result<PathBuf, CoverError> {
    let dest = ytm_art_dest_path(key, is_video_id).ok_or(CoverError::UnsupportedFormat)?;
    if !ImageLimits::is_sane_bytes(bytes) {
        return Err(CoverError::InsaneImage);
    }
    let img = image::load_from_memory(bytes).map_err(|e| CoverError::Image(e.to_string()))?;
    let jpeg = encode_capped_jpeg(&square_center(img), YTM_ART_EDGE, 88)?;
    let dir = CoverPaths::ytm_art_dir();
    fs::create_dir_all(&dir)?;
    let tmp = dir.join(format!(
        ".ytm_tmp.{}.{}",
        std::process::id(),
        YTM_ART_TMP_SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    if let Err(e) = fs::write(&tmp, &jpeg).and_then(|()| fs::rename(&tmp, &dest)) {
        let _ = fs::remove_file(&tmp);
        return Err(e.into());
    }
    prune_ytm_art_lru(&dir, YTM_ART_MAX_CACHE_BYTES, Some(&dest));
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prune_ytm_art_lru_removes_oldest_and_keeps_active_file() {
        let dir = std::env::temp_dir().join(format!("az-ytm-lru-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let old = dir.join("old12345678.jpg");
        let newer = dir.join("new12345678.jpg");
        fs::write(&old, vec![1u8; 60]).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(15));
        fs::write(&newer, vec![2u8; 60]).unwrap();

        prune_ytm_art_lru(&dir, 70, Some(&old));
        // `old` was explicitly kept, so `newer` is evicted instead to drop under cap.
        assert!(old.exists());
        assert!(!newer.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
