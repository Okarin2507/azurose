//! Artist pictures fetched online for the Artists list, kept in `{app_dir}/artists` (the desktop
//! build's `~/.rustygrade/artists`, same names and format).
//!
//! - One `a_<sha256 prefix of the artist key>.jpg` per artist, cropped square (the artist rows and
//!   the artist page header are square) and re-encoded to at most [`ARTIST_IMAGE_EDGE`] px. The
//!   artist key is the folded name an artist page is opened with, so an artist keeps its picture
//!   across rescans and renames of its albums.
//! - `misses.json` (camelCase) remembers artists no service had a picture for, so the list does
//!   not ask again every time it opens; they are retried after [`MISS_RETRY_SECS`].
//!
//! The folder is separate from `covers/`, whose sweep deletes every file no album or playlist
//! references. Nothing here touches the network: the app downloads and hands the bytes over.

use std::collections::BTreeMap;
use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageReader};
use serde::{Deserialize, Serialize};

use crate::covers::{CoverError, ImageLimits, sha256_hex_prefix};
use crate::fsutil::write_atomic;
use crate::paths::CoverPaths;

/// Longest edge of a stored artist picture: the artist page header at 2× scale.
pub const ARTIST_IMAGE_EDGE: u32 = 600;
/// How long an artist without a picture is left alone before it is looked up again.
pub const MISS_RETRY_SECS: u64 = 30 * 24 * 60 * 60;

/// Serialises read-modify-write of `misses.json` between the fetch workers.
static MISSES_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

pub fn artist_image_dir() -> PathBuf {
    CoverPaths::app_dir().join("artists")
}

/// Where the picture of the artist with this key lives (whether or not it exists).
pub fn artist_image_path(key: &str) -> PathBuf {
    artist_image_dir().join(format!("a_{}.jpg", sha256_hex_prefix(key.as_bytes())))
}

/// The largest square of an image: centred across, and a quarter of the way down a portrait
/// photo rather than halfway, where the face usually is.
fn square(img: DynamicImage) -> DynamicImage {
    let (w, h) = (img.width(), img.height());
    let side = w.min(h);
    if w == h || side == 0 {
        return img;
    }
    let x = (w - side) / 2;
    let y = (h - side) / 4;
    img.crop_imm(x, y, side, side)
}

/// Decodes `bytes`, crops them square, fits them within [`ARTIST_IMAGE_EDGE`], and atomically
/// writes the JPEG to [`artist_image_path`]. Blocking.
pub fn save_artist_image(key: &str, bytes: &[u8]) -> Result<PathBuf, CoverError> {
    if !ImageLimits::is_sane_bytes(bytes) {
        return Err(CoverError::InsaneImage);
    }
    let img = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()?
        .decode()
        .map_err(|e| CoverError::Image(e.to_string()))?;
    let mut img = square(img);
    if img.width() > ARTIST_IMAGE_EDGE {
        img = img.resize_exact(ARTIST_IMAGE_EDGE, ARTIST_IMAGE_EDGE, FilterType::Lanczos3);
    }
    let rgb = img.to_rgb8();
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 90)
        .encode_image(&DynamicImage::ImageRgb8(rgb))
        .map_err(|e| CoverError::Image(e.to_string()))?;
    let dest = artist_image_path(key);
    fs::create_dir_all(artist_image_dir())?;
    write_atomic(&dest, &jpeg)?;
    Ok(dest)
}

/// Artists no service had a picture for, by key, with the Unix time of the lookup.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistImageMisses {
    #[serde(default)]
    pub misses: BTreeMap<String, u64>,
}

impl ArtistImageMisses {
    fn path() -> PathBuf {
        artist_image_dir().join("misses.json")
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
        fs::create_dir_all(artist_image_dir())?;
        write_atomic(&Self::path(), &bytes)
    }

    /// Whether `key` missed recently enough that it should not be looked up yet.
    pub fn is_fresh(&self, key: &str, now: u64) -> bool {
        self.misses
            .get(key)
            .is_some_and(|&at| now.saturating_sub(at) < MISS_RETRY_SECS)
    }

    /// Drops misses old enough to be retried, so the file doesn't grow forever.
    pub fn prune(&mut self, now: u64) {
        self.misses
            .retain(|_, at| now.saturating_sub(*at) < MISS_RETRY_SECS);
    }

    /// Records `key` as having no picture at `now`, and drops expired entries. Safe to call from
    /// several threads at once.
    pub fn record(key: &str, now: u64) -> std::io::Result<()> {
        let _guard = MISSES_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let mut misses = Self::load();
        misses.prune(now);
        misses.misses.insert(key.to_owned(), now);
        misses.save()
    }

    /// Forgets every cached miss (called when artist picture sources widen in Settings).
    pub fn clear() -> std::io::Result<()> {
        let _guard = MISSES_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let path = Self::path();
        if path.exists() {
            Self::default().save()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TestEnv;

    fn png(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
        let img = image::RgbImage::from_pixel(w, h, image::Rgb(rgb));
        let mut out = Vec::new();
        DynamicImage::ImageRgb8(img)
            .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn pictures_are_saved_square_and_capped_under_a_stable_name() {
        let env = TestEnv::new("artist-images");
        let path = save_artist_image("daft punk", &png(1000, 800, [10, 20, 30])).unwrap();
        assert_eq!(path, artist_image_path("daft punk"));
        assert!(path.starts_with(env.app_dir.join("artists")));
        assert_ne!(path, artist_image_path("daft punk "));
        let img = image::open(&path).unwrap();
        assert_eq!((img.width(), img.height()), (600, 600));
        // No temp file is left behind.
        let names: Vec<_> = fs::read_dir(artist_image_dir()).unwrap().collect();
        assert_eq!(names.len(), 1);
        // Small pictures are not enlarged.
        let small = save_artist_image("justice", &png(120, 90, [1, 2, 3])).unwrap();
        let img = image::open(&small).unwrap();
        assert_eq!((img.width(), img.height()), (90, 90));
        assert!(save_artist_image("x", b"not an image").is_err());
    }

    #[test]
    fn portraits_keep_their_upper_part() {
        let mut img = image::RgbImage::from_pixel(100, 300, image::Rgb([0, 0, 0]));
        // A white band where the face is (rows 75..175 of a 100×300 portrait).
        for y in 75..175 {
            for x in 0..100 {
                img.put_pixel(x, y, image::Rgb([255, 255, 255]));
            }
        }
        let sq = square(DynamicImage::ImageRgb8(img));
        assert_eq!((sq.width(), sq.height()), (100, 100));
        assert_eq!(sq.to_rgb8().get_pixel(50, 50).0, [255, 255, 255]);
        let wide = square(DynamicImage::new_rgb8(300, 100));
        assert_eq!((wide.width(), wide.height()), (100, 100));
    }

    #[test]
    fn misses_round_trip_and_expire() {
        let _env = TestEnv::new("artist-misses");
        assert_eq!(ArtistImageMisses::load(), ArtistImageMisses::default());
        ArtistImageMisses::record("old", 1_000).unwrap();
        ArtistImageMisses::record("new", 1_000 + MISS_RETRY_SECS).unwrap();
        let m = ArtistImageMisses::load();
        // Recording "new" pruned "old", whose retry time had come.
        assert!(!m.misses.contains_key("old"));
        assert!(m.is_fresh("new", 1_000 + MISS_RETRY_SECS + 5));
        assert!(!m.is_fresh("new", 1_000 + 2 * MISS_RETRY_SECS));
        assert!(!m.is_fresh("other", 0));
        assert!(fs::read_to_string(artist_image_dir().join("misses.json")).unwrap().contains("\"misses\""));
        ArtistImageMisses::clear().unwrap();
        assert!(ArtistImageMisses::load().misses.is_empty());
    }
}
