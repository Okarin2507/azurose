use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};

static SEQ: AtomicU64 = AtomicU64::new(0);

/// RAII scratch directory removed automatically when dropped, even on test panic.
pub(crate) struct TempDir(PathBuf);

impl TempDir {
    pub(crate) fn new(label: &str) -> Self {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("retro-test-{label}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create test temp dir");
        let path = crate::paths::canonicalize_clean(&path).unwrap_or(path);
        Self(path)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl std::ops::Deref for TempDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn minimal_flac_bytes() -> Vec<u8> {
    let mut v = Vec::with_capacity(46);
    v.extend_from_slice(b"fLaC");
    v.extend_from_slice(&[0x80, 0x00, 0x00, 0x22]); // last block = STREAMINFO (34 bytes)
    v.extend_from_slice(&[0x10, 0x00, 0x10, 0x00]); // min/max block 4096
    v.extend_from_slice(&[0x00; 6]); // min/max frame size unknown
    // 44100 Hz, 2 ch, 16 bps, 44100 samples
    v.extend_from_slice(&[0x0A, 0xC4, 0x42, 0xF0, 0x00, 0x00, 0xAC, 0x44]);
    v.extend_from_slice(&[0x00; 16]); // MD5
    // Keep `metadata_range.end < file_len` so shrinking edits via lofty 0.25.5 do not hit its EOF-truncation bug.
    v.extend_from_slice(&[0xFF, 0xF8, 0x00, 0x00]);
    v
}

pub(crate) fn solid_png(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
    let img = RgbImage::from_pixel(w, h, Rgb(rgb));
    let mut cur = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(img)
        .write_to(&mut cur, ImageFormat::Png)
        .unwrap();
    cur.into_inner()
}

pub(crate) fn solid_rgba_png(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
    let img = RgbaImage::from_pixel(w, h, Rgba(rgba));
    let mut cur = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(img)
        .write_to(&mut cur, ImageFormat::Png)
        .unwrap();
    cur.into_inner()
}

/// Writes a small but real PNG (32×32, solid `rgb`) to `path` (from the Android core's `testing.rs`).
pub(crate) fn write_png(path: &Path, rgb: [u8; 3]) {
    fs::write(path, solid_png(32, 32, rgb)).expect("write png");
}

/// A [`UriOpener`](crate::scanner::UriOpener) for tests: `test://<name>` opens `<dir>/<name>`
/// (from the Android core's `testing.rs`).
pub(crate) struct DirOpener(pub(crate) PathBuf);

impl crate::scanner::UriOpener for DirOpener {
    fn open(&self, uri: &str) -> Option<fs::File> {
        let name = uri.strip_prefix("test://")?;
        fs::File::open(self.0.join(name)).ok()
    }
}

/// A sandboxed app dir for one test (from the Android core's `testing.rs`): `root/app` becomes
/// `CoverPaths::app_dir()` on this thread, `root/music` is a scratch music folder, and everything
/// is removed on drop. The override is per thread, so code under test that reads the app dir from
/// another thread does not see it.
pub(crate) struct TestEnv {
    _app_dir: crate::paths::TestAppDirGuard,
    pub(crate) root: PathBuf,
    pub(crate) app_dir: PathBuf,
    pub(crate) music: PathBuf,
}

impl TestEnv {
    pub(crate) fn new(name: &str) -> Self {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("azurose-env-{name}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("app")).expect("mkdir app");
        fs::create_dir_all(root.join("music")).expect("mkdir music");
        let root = crate::paths::canonicalize_clean(&root).expect("canonicalize");
        let app_dir = root.join("app");
        let music = root.join("music");
        Self {
            _app_dir: crate::paths::set_test_app_dir(&app_dir),
            root,
            app_dir,
            music,
        }
    }
}

impl Drop for TestEnv {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// The minimal FLAC, but its STREAMINFO claims `secs` seconds (44.1 kHz): only the header matters to
/// the tag reader, so tests get long tracks without audio data (from the Android core's `testing.rs`).
pub(crate) fn minimal_flac_bytes_secs(secs: u32) -> Vec<u8> {
    let samples = 44_100u64 * u64::from(secs.max(1));
    let mut v = minimal_flac_bytes();
    // Bytes 18..26 of the file hold rate (20 bits), channels-1 (3), bps-1 (5) and samples (36).
    v[21] = 0xF0 | ((samples >> 32) & 0xF) as u8;
    v[22..26].copy_from_slice(&(samples as u32).to_be_bytes());
    v
}

/// Tags for [`write_flac`].
#[derive(Clone, Debug)]
pub(crate) struct Fixture<'a> {
    pub(crate) title: &'a str,
    pub(crate) artist: &'a str,
    pub(crate) album: &'a str,
    pub(crate) album_artist: Option<&'a str>,
    pub(crate) track: u32,
    pub(crate) year: u32,
    pub(crate) cover: bool,
    pub(crate) seconds: u32,
}

#[allow(dead_code)]
impl<'a> Fixture<'a> {
    pub(crate) fn new(title: &'a str, artist: &'a str, album: &'a str, track: u32) -> Self {
        Self {
            title,
            artist,
            album,
            album_artist: None,
            track,
            year: 2021,
            cover: false,
            seconds: 1,
        }
    }

    pub(crate) fn with_cover(mut self) -> Self {
        self.cover = true;
        self
    }

    pub(crate) fn with_seconds(mut self, seconds: u32) -> Self {
        self.seconds = seconds;
        self
    }
}

/// Writes a tagged FLAC at `path` (parent dirs are created).
pub(crate) fn write_flac(path: &Path, fx: &Fixture<'_>) {
    use crate::tag_writer::{TagEdit, TagWriter};
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    fs::write(path, minimal_flac_bytes_secs(fx.seconds)).expect("write flac");
    let cover_png = path.with_extension("cover.png");
    if fx.cover {
        write_png(&cover_png, [200, 80, 40]);
    }
    let edit = TagEdit {
        title: Some(fx.title.to_owned()),
        artist: Some(fx.artist.to_owned()),
        album: Some(fx.album.to_owned()),
        album_artist: fx.album_artist.map(str::to_owned),
        year: Some(fx.year),
        track: Some(fx.track),
        cover_image: fx.cover.then(|| cover_png.clone()),
        ..TagEdit::default()
    };
    TagWriter::write(path, &edit).expect("tag flac");
    let _ = fs::remove_file(cover_png);
}

/// Writes embedded lyrics (ID3/Vorbis `LYRICS`) into an already tagged file.
pub(crate) fn set_lyrics(path: &Path, text: &str) {
    use lofty::config::WriteOptions;
    use lofty::file::TaggedFileExt;
    use lofty::probe::Probe;
    use lofty::tag::{ItemKey, TagExt};

    let mut tagged = Probe::open(path).expect("open").read().expect("read");
    let tag = tagged.primary_tag_mut().expect("tag");
    tag.insert_text(ItemKey::Lyrics, text.to_owned());
    tag.save_to_path(path, WriteOptions::default())
        .expect("save");
}

/// Adds ReplayGain tags to an already tagged file (values as written by common taggers).
pub(crate) fn set_replaygain(path: &Path, track: (&str, &str), album: Option<(&str, &str)>) {
    use lofty::config::WriteOptions;
    use lofty::file::TaggedFileExt;
    use lofty::probe::Probe;
    use lofty::tag::{ItemKey, TagExt};

    let mut tagged = Probe::open(path).expect("open").read().expect("read");
    let tag = tagged.primary_tag_mut().expect("tag");
    tag.insert_text(ItemKey::ReplayGainTrackGain, track.0.to_owned());
    tag.insert_text(ItemKey::ReplayGainTrackPeak, track.1.to_owned());
    if let Some((gain, peak)) = album {
        tag.insert_text(ItemKey::ReplayGainAlbumGain, gain.to_owned());
        tag.insert_text(ItemKey::ReplayGainAlbumPeak, peak.to_owned());
    }
    tag.save_to_path(path, WriteOptions::default())
        .expect("save");
}
