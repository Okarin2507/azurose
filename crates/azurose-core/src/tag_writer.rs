//! Writes tags into audio files, crash-safely, through two backends:
//!
//! - **path** ([`TagWriter::write`], [`TagWriter::write_batch`]): the edit is made on a temp copy
//!   beside the file, which is then renamed over the original (desktop, iOS, Android file paths);
//! - **fd** ([`TagWriter::write_fd`]): for a file only reachable through an open descriptor (Android
//!   SAF). A descriptor cannot be renamed, so the original bytes are backed up in a scratch dir, the
//!   edit is made on a work copy, the result is written back in place and the backup is restored if
//!   that write fails (Android 1.0.1 `SafeRewrite.kt`, moved into Rust). A failed restore is its own
//!   error and renames the kept original to `.tag-keep.*` in the scratch dir, where the sweep never
//!   removes it.
//!
//! ReplayGain is written per ADR 0003 R3: `REPLAYGAIN_*` for every format except Opus, which gets
//! `R128_TRACK_GAIN` / `R128_ALBUM_GAIN` only (Q7.8, relative to -23 LUFS).

use std::fs::{self, File};
#[cfg(feature = "fd-io")]
use std::io;
use std::io::{Cursor, Read};
#[cfg(feature = "fd-io")]
use std::io::{Seek, SeekFrom, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
#[cfg(feature = "fd-io")]
use std::time::{Duration, SystemTime};

use lofty::config::WriteOptions;
use lofty::file::{AudioFile, FileType, TaggedFileExt};
use lofty::picture::{Picture, PictureType};
use lofty::probe::Probe;
use lofty::tag::items::Timestamp;
use lofty::tag::{Accessor, ItemKey, Tag};
use thiserror::Error;

use crate::json_store::unique_sibling;
use crate::replaygain::ReplayGainTags;

#[derive(Debug, Error)]
pub enum TagWriteError {
    #[error("Failed to open or save audio file: {0}")]
    Lofty(String),
    #[error("File read or write failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("Unsupported audio file (no tag container available)")]
    NoTag,
    #[error("Cover image rejected: {0}")]
    BadCover(String),
    #[error("DSD tags are read-only")]
    ReadOnly,
    /// The fd backend failed to write the edited file back and then failed to restore the
    /// original. The original bytes are kept at `backup` (a `.tag-keep.*` file in the scratch
    /// dir, which [`sweep_scratch`] never removes).
    #[error("Writing the file failed ({write}) and restoring it failed ({restore}); the original is kept at {}", backup.display())]
    RestoreFailed {
        write: String,
        restore: String,
        backup: PathBuf,
    },
}

/// Largest cover image embedded into a tag: bigger ones bloat every file and every scan of it.
pub const MAX_TAG_COVER_BYTES: u64 = 20 * 1024 * 1024;

#[derive(Debug, Clone, Default)]
pub struct TagEdit {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub year: Option<u32>,
    pub track: Option<u32>,
    pub disc: Option<u32>,
    pub cover_image: Option<PathBuf>,
    pub remove_cover: bool,
    pub lyrics: Option<String>,
    /// ReplayGain values to write (ADR 0003 R3). Absent fields leave the existing tag alone.
    pub replay_gain: Option<ReplayGainTags>,
}

impl TagEdit {
    pub fn changes_cover(&self) -> bool {
        self.cover_image.is_some() || self.remove_cover
    }

    pub fn is_empty(&self) -> bool {
        self.title.is_none()
            && self.artist.is_none()
            && self.album.is_none()
            && self.album_artist.is_none()
            && self.year.is_none()
            && self.track.is_none()
            && self.disc.is_none()
            && !self.changes_cover()
            && self.lyrics.is_none()
            && self.replay_gain.is_none()
    }
}

/// What the fd backend writes back into: an open file (Android SAF descriptor), or a test double.
#[cfg(feature = "fd-io")]
pub trait RewriteTarget: Read + Write + Seek {
    fn set_len(&mut self, len: u64) -> io::Result<()>;
    fn sync(&mut self) -> io::Result<()>;
}

#[cfg(feature = "fd-io")]
impl RewriteTarget for File {
    fn set_len(&mut self, len: u64) -> io::Result<()> {
        File::set_len(self, len)
    }

    fn sync(&mut self) -> io::Result<()> {
        self.sync_all()
    }
}

pub struct TagWriter;

impl TagWriter {
    /// Writes `edit` to every path in `paths`, returning `(written_count, failures)`
    /// without stopping on individual file errors. The cover is read and checked once.
    pub fn write_batch(paths: &[PathBuf], edit: &TagEdit) -> (usize, Vec<(PathBuf, String)>) {
        let preloaded = match edit.cover_image.as_deref().map(load_cover).transpose() {
            Ok(pic) => pic,
            Err(e) => {
                let msg = e.to_string();
                return (0, paths.iter().map(|t| (t.clone(), msg.clone())).collect());
            }
        };
        let mut ok = 0usize;
        let mut errs = Vec::new();
        for p in paths {
            match Self::write_path(p, edit, preloaded.as_ref()) {
                Ok(()) => ok += 1,
                Err(e) => errs.push((p.clone(), e.to_string())),
            }
        }
        (ok, errs)
    }

    /// Writes `edit` into the file at `path`, crash-safely: the change is made on a copy beside the
    /// file and renamed over it, so a failure (or a panic inside lofty, which is caught when the
    /// build unwinds) leaves the original untouched. Symlinks are followed to the real file.
    pub fn write(path: &Path, edit: &TagEdit) -> Result<(), TagWriteError> {
        if is_dsd_path(path) {
            return Err(TagWriteError::ReadOnly);
        }
        // Validate and read the cover first: nothing is copied if it is going to be refused.
        let cover = edit.cover_image.as_deref().map(load_cover).transpose()?;
        Self::write_path(path, edit, cover.as_ref())
    }

    /// Writes `edit` into the file behind `target` (opened read-write, not truncated), whose
    /// format is named by `ext` (`"flac"`, `"opus"`, …). `scratch_dir` (an app-private cache dir)
    /// holds the backup and work copies, which are removed afterwards unless a restore failed.
    ///
    /// **Memory on phones:** the audio file is never held in RAM. `target` is copied into the
    /// backup on disk with [`io::copy`], then into the work copy; lofty edits the work copy on
    /// disk. Peak heap is the tag data plus, when a cover is embedded, the cover bytes (capped at
    /// [`MAX_TAG_COVER_BYTES`], 20 MiB) and its decoded picture. Peak *disk* use in `scratch_dir`
    /// is 2× the file size (backup + work copy), then the file itself is rewritten in place.
    ///
    /// Call [`sweep_scratch`] at start-up to remove work copies and killed-process backups left
    /// by an interrupted write; a `RestoreFailed` backup is renamed to `.tag-keep.*` and
    /// deliberately kept for the user.
    #[cfg(feature = "fd-io")]
    pub fn write_fd<T: RewriteTarget>(
        target: &mut T,
        ext: &str,
        scratch_dir: &Path,
        edit: &TagEdit,
    ) -> Result<(), TagWriteError> {
        let ext = sanitize_ext(ext);
        if is_dsd_extension(&ext) {
            return Err(TagWriteError::ReadOnly);
        }
        let cover = edit.cover_image.as_deref().map(load_cover).transpose()?;
        fs::create_dir_all(scratch_dir)?;
        let backup = unique_sibling(&scratch_dir.join(format!("tag-backup.{ext}")));
        let work = unique_sibling(&scratch_dir.join(format!("tag-work.{ext}")));
        let cleanup = || {
            let _ = fs::remove_file(&backup);
            let _ = fs::remove_file(&work);
        };

        let prepared = (|| -> Result<(), TagWriteError> {
            target.seek(SeekFrom::Start(0))?;
            let mut out = File::create(&backup)?;
            io::copy(target, &mut out)?;
            out.sync_all()?;
            drop(out);
            fs::copy(&backup, &work)?;
            edit_guarded(&work, edit, cover.as_ref())
        })();
        if let Err(e) = prepared {
            cleanup();
            return Err(e);
        }

        if let Err(write_err) = copy_over(&work, target) {
            fault::hit(fault::Point::BeforeRestore);
            return match copy_over(&backup, target) {
                Ok(()) => {
                    cleanup();
                    Err(TagWriteError::Io(write_err))
                }
                Err(restore_err) => {
                    let _ = fs::remove_file(&work);
                    // A backup that must survive for the user gets its own prefix, so
                    // `sweep_scratch` can tell it apart from a backup left by a killed process.
                    let keep = unique_sibling(&scratch_dir.join(format!("tag-keep.{ext}")));
                    let backup = match fs::rename(&backup, &keep) {
                        Ok(()) => keep,
                        Err(_) => backup,
                    };
                    Err(TagWriteError::RestoreFailed {
                        write: write_err.to_string(),
                        restore: restore_err.to_string(),
                        backup,
                    })
                }
            };
        }
        cleanup();
        Ok(())
    }

    fn write_path(
        path: &Path,
        edit: &TagEdit,
        cover: Option<&Picture>,
    ) -> Result<(), TagWriteError> {
        if is_dsd_path(path) {
            return Err(TagWriteError::ReadOnly);
        }
        let dest = fs::canonicalize(path).map_err(|e| TagWriteError::Lofty(e.to_string()))?;
        // Same directory (so the rename never crosses a filesystem) and same extension (lofty
        // recognises the format by it).
        let tmp = unique_sibling(&dest);
        let outcome = fs::copy(&dest, &tmp)
            .map_err(|e| TagWriteError::Lofty(e.to_string()))
            .and_then(|_| edit_guarded(&tmp, edit, cover))
            // Flush the new bytes before the rename, so a power loss cannot leave an empty file.
            .and_then(|()| {
                File::open(&tmp)
                    .and_then(|f| f.sync_all())
                    .map_err(|e| TagWriteError::Lofty(e.to_string()))
            })
            .and_then(|()| fault::check(fault::Point::BeforeRename))
            .and_then(|()| fs::rename(&tmp, &dest).map_err(|e| TagWriteError::Lofty(e.to_string())));
        if outcome.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        outcome
    }
}

/// Replaces the whole content of `target` with the file at `src`.
#[cfg(feature = "fd-io")]
fn copy_over<T: RewriteTarget>(src: &Path, target: &mut T) -> io::Result<()> {
    let mut input = File::open(src)?;
    let len = input.metadata()?.len();
    target.seek(SeekFrom::Start(0))?;
    io::copy(&mut input, target)?;
    target.flush()?;
    target.set_len(len)?;
    target.sync()
}

/// Removes work copies and killed-process backups left in an fd-backend scratch dir by an
/// interrupted write, older than one hour, and returns how many files were removed.
///
/// The fd backend writes `.tag-work.<ext>.<pid>-<seq>.tmp.<ext>` and
/// `.tag-backup.<ext>.<pid>-<seq>.tmp.<ext>` (`json_store::unique_sibling`). A backup from a
/// failed restore is renamed to `.tag-keep.<ext>.<pid>-<seq>.tmp.<ext>` before it is reported in
/// [`TagWriteError::RestoreFailed`], so it is kept for the user and is **never** swept; only
/// `tag-work.*` and `tag-backup.*` files older than [`MAX_AGE`] are removed. The platform
/// (Android, iOS) calls this at start-up, before the first write. A missing directory is not an
/// error.
#[cfg(feature = "fd-io")]
pub fn sweep_scratch(dir: &Path) -> io::Result<usize> {
    const MAX_AGE: Duration = Duration::from_secs(60 * 60);
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error),
    };
    let now = SystemTime::now();
    let mut removed = 0;
    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !name.starts_with(".tag-work.") && !name.starts_with(".tag-backup.") {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        let old = metadata
            .modified()
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age >= MAX_AGE);
        if old && fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

/// Edits the file at `path` in place, turning a panic inside lofty into an error.
fn edit_guarded(path: &Path, edit: &TagEdit, cover: Option<&Picture>) -> Result<(), TagWriteError> {
    catch_unwind(AssertUnwindSafe(|| edit_in_place(path, edit, cover))).unwrap_or_else(|_| {
        Err(TagWriteError::Lofty(
            "the tag library failed on this file".to_owned(),
        ))
    })
}

fn edit_in_place(path: &Path, edit: &TagEdit, cover: Option<&Picture>) -> Result<(), TagWriteError> {
    let mut tagged = Probe::open(path)
        .map_err(|e| TagWriteError::Lofty(e.to_string()))?
        .read()
        .map_err(|e| TagWriteError::Lofty(e.to_string()))?;
    let is_opus = tagged.file_type() == FileType::Opus;
    let tag_type = tagged.primary_tag_type();
    if tagged.primary_tag().is_none() {
        tagged.insert_tag(Tag::new(tag_type));
    }
    let tag = tagged.primary_tag_mut().ok_or(TagWriteError::NoTag)?;

    if let Some(title) = &edit.title {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            tag.remove_title();
        } else {
            tag.set_title(trimmed.to_owned());
        }
    }
    if let Some(artist) = &edit.artist {
        let trimmed = artist.trim();
        if trimmed.is_empty() {
            tag.remove_artist();
        } else {
            tag.set_artist(trimmed.to_owned());
        }
    }
    if let Some(album) = &edit.album {
        let trimmed = album.trim();
        if trimmed.is_empty() {
            tag.remove_album();
        } else {
            tag.set_album(trimmed.to_owned());
        }
    }
    if let Some(album_artist) = &edit.album_artist {
        let trimmed = album_artist.trim();
        if trimmed.is_empty() {
            tag.remove_key(ItemKey::AlbumArtist);
        } else {
            tag.insert_text(ItemKey::AlbumArtist, trimmed.to_owned());
        }
    }
    if let Some(year) = edit.year {
        if year == 0 {
            tag.remove_date();
        } else {
            tag.set_date(Timestamp {
                year: year.min(u16::MAX as u32) as u16,
                ..Timestamp::default()
            });
        }
    }
    if let Some(track) = edit.track {
        if track == 0 {
            tag.remove_track();
        } else {
            tag.set_track(track);
        }
    }
    if let Some(disc) = edit.disc {
        if disc == 0 {
            tag.remove_disk();
        } else {
            tag.set_disk(disc);
        }
    }
    if let Some(lyrics) = &edit.lyrics {
        let trimmed = lyrics.trim();
        if trimmed.is_empty() {
            tag.remove_key(ItemKey::Lyrics);
        } else {
            tag.insert_text(ItemKey::Lyrics, trimmed.replace('\0', ""));
        }
    }
    if let Some(picture) = cover {
        while !tag.pictures().is_empty() {
            tag.remove_picture(0);
        }
        tag.push_picture(picture.clone());
    } else if edit.remove_cover {
        while !tag.pictures().is_empty() {
            tag.remove_picture(0);
        }
    }
    if let Some(rg) = &edit.replay_gain {
        apply_replay_gain(tag, rg, is_opus);
    }

    fault::check(fault::Point::BeforeSave)?;
    tagged
        .save_to_path(path, WriteOptions::default())
        .map_err(|e| TagWriteError::Lofty(e.to_string()))?;
    Ok(())
}

/// ADR 0003 R3: `REPLAYGAIN_*` (Android number formats) everywhere except Opus, which gets
/// `R128_*` only. Old `REPLAYGAIN_*` keys are removed from Opus files, because the reader prefers
/// them over `R128_*` and they would hide the new value. A side (track / album) the edit does not
/// set keeps its old value: an old `REPLAYGAIN_*` gain is carried over as `R128_*` before the
/// removal, so a partial edit never loses gain data. (Peaks have no R128 form and are dropped.)
fn apply_replay_gain(tag: &mut Tag, rg: &ReplayGainTags, is_opus: bool) {
    if is_opus {
        let sides = [
            (rg.track_gain_db, ItemKey::ReplayGainTrackGain, ItemKey::R128TrackGain),
            (rg.album_gain_db, ItemKey::ReplayGainAlbumGain, ItemKey::R128AlbumGain),
        ];
        for (new_db, rg_key, r128_key) in sides {
            let db = new_db.filter(|v| v.is_finite()).or_else(|| {
                tag.get_string(rg_key)
                    .and_then(crate::replaygain::parse_gain_db)
            });
            if let Some(q) = db.and_then(r128_q78) {
                tag.insert_text(r128_key, q.to_string());
            }
        }
        for key in [
            ItemKey::ReplayGainTrackGain,
            ItemKey::ReplayGainTrackPeak,
            ItemKey::ReplayGainAlbumGain,
            ItemKey::ReplayGainAlbumPeak,
        ] {
            tag.remove_key(key);
        }
        return;
    }
    if let Some(g) = rg.track_gain_db.filter(|v| v.is_finite()) {
        tag.insert_text(ItemKey::ReplayGainTrackGain, format!("{g:+.2} dB"));
    }
    if let Some(p) = rg.track_peak.filter(|v| v.is_finite() && *v >= 0.0) {
        tag.insert_text(ItemKey::ReplayGainTrackPeak, format!("{p:.6}"));
    }
    if let Some(g) = rg.album_gain_db.filter(|v| v.is_finite()) {
        tag.insert_text(ItemKey::ReplayGainAlbumGain, format!("{g:+.2} dB"));
    }
    if let Some(p) = rg.album_peak.filter(|v| v.is_finite() && *v >= 0.0) {
        tag.insert_text(ItemKey::ReplayGainAlbumPeak, format!("{p:.6}"));
    }
}

/// ReplayGain dB (-18 LUFS reference) as an R128 Q7.8 gain (relative to -23 LUFS): the exact
/// inverse of the reader's `q / 256 + 5`, rounded and clamped to `i16`.
pub(crate) fn r128_q78(gain_db: f64) -> Option<i16> {
    if !gain_db.is_finite() {
        return None;
    }
    let q = ((gain_db - 5.0) * 256.0).round();
    Some(q.clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16)
}

/// DSF / DFF: lofty cannot write these containers (and must not guess them as something else).
/// The DSD modules arrive with the `dsd` feature; this guard only needs the extension.
fn is_dsd_extension(ext: &str) -> bool {
    ext.eq_ignore_ascii_case("dsf") || ext.eq_ignore_ascii_case("dff")
}

fn is_dsd_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(is_dsd_extension)
}

/// Keeps a caller-given extension safe to use in a scratch file name.
#[cfg(feature = "fd-io")]
fn sanitize_ext(ext: &str) -> String {
    let clean: String = ext
        .trim_start_matches('.')
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(8)
        .collect::<String>()
        .to_ascii_lowercase();
    if clean.is_empty() {
        "bin".to_owned()
    } else {
        clean
    }
}

/// Reads a cover image for embedding, refusing anything that is not a sane, reasonably small
/// image (owner decision: the same limits on every platform).
fn load_cover(image_path: &Path) -> Result<Picture, TagWriteError> {
    let meta = fs::metadata(image_path)?;
    if !meta.is_file() {
        return Err(TagWriteError::BadCover("not a file".to_owned()));
    }
    if meta.len() > MAX_TAG_COVER_BYTES {
        return Err(TagWriteError::BadCover(format!(
            "larger than {} MiB",
            MAX_TAG_COVER_BYTES / (1024 * 1024)
        )));
    }
    if !crate::covers::ImageLimits::is_sane_path(image_path) {
        return Err(TagWriteError::BadCover(
            "unreadable, unsupported or too many pixels".to_owned(),
        ));
    }
    // Read at most the cap (+1 to notice growth since the size check), never an unbounded stream.
    let mut bytes = Vec::new();
    File::open(image_path)?
        .take(MAX_TAG_COVER_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_TAG_COVER_BYTES {
        return Err(TagWriteError::BadCover(
            "larger than the size limit".to_owned(),
        ));
    }
    let mut picture = catch_unwind(AssertUnwindSafe(|| {
        Picture::from_reader(&mut Cursor::new(bytes))
    }))
    .map_err(|_| TagWriteError::Lofty("the tag library failed on this image".to_owned()))?
    .map_err(|e| TagWriteError::Lofty(e.to_string()))?;
    picture.set_pic_type(PictureType::CoverFront);
    picture.set_description(Some("Cover".to_owned()));
    Ok(picture)
}

/// Failure injection for tests: a test arms one point on its own thread and the next write that
/// reaches it fails. Compiled to no-ops outside tests. `pub(crate)` so the ReplayGain apply tests
/// can inject a failure through the same points.
pub(crate) mod fault {
    use super::TagWriteError;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    #[allow(clippy::enum_variant_names)]
    pub(crate) enum Point {
        /// Path backend: after the temp copy is edited, before it is renamed over the original.
        BeforeRename,
        /// Both backends: after the tag is edited in memory, before lofty saves it.
        BeforeSave,
        /// fd backend: after the write-back failed, before the restore starts.
        #[cfg(feature = "fd-io")]
        BeforeRestore,
    }

    #[cfg(test)]
    thread_local! {
        static ARMED: std::cell::Cell<Option<Point>> = const { std::cell::Cell::new(None) };
        static HITS: std::cell::RefCell<Vec<Point>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    #[cfg(test)]
    pub(crate) fn arm(point: Option<Point>) {
        ARMED.with(|a| a.set(point));
    }

    #[cfg(test)]
    pub(crate) fn take_hits() -> Vec<Point> {
        HITS.with(|h| std::mem::take(&mut *h.borrow_mut()))
    }

    /// Fails if `point` is armed (and disarms it).
    pub(super) fn check(point: Point) -> Result<(), TagWriteError> {
        #[cfg(test)]
        {
            hit(point);
            if ARMED.with(|a| a.get()) == Some(point) {
                ARMED.with(|a| a.set(None));
                return Err(TagWriteError::Lofty(format!("injected failure at {point:?}")));
            }
        }
        let _ = point;
        Ok(())
    }

    /// Records that `point` was reached.
    #[cfg(any(test, feature = "fd-io"))]
    pub(super) fn hit(point: Point) {
        #[cfg(test)]
        HITS.with(|h| h.borrow_mut().push(point));
        let _ = point;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::{TempDir, TestEnv, minimal_flac_bytes, write_png};

    #[test]
    fn write_batch_preserves_untouched_fields_and_reports_errors() {
        let dir = TempDir::new("tag-batch");
        let a = dir.join("a.flac");
        let b = dir.join("b.flac");
        let missing = dir.join("missing.flac");
        std::fs::write(&a, minimal_flac_bytes()).unwrap();
        std::fs::write(&b, minimal_flac_bytes()).unwrap();

        for (p, title, artist) in [(&a, "Track One", "Artist A"), (&b, "Track Two", "Artist B")] {
            TagWriter::write(
                p,
                &TagEdit {
                    title: Some(title.into()),
                    artist: Some(artist.into()),
                    album: Some("Old Album".into()),
                    year: Some(2020),
                    ..Default::default()
                },
            )
            .unwrap();
        }

        let batch = TagEdit {
            album: Some("New Album".into()),
            year: Some(2024),
            ..Default::default()
        };
        let (written, errs) =
            TagWriter::write_batch(&[a.clone(), missing.clone(), b.clone()], &batch);
        assert_eq!(written, 2);
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].0, missing);

        for (p, title, artist) in [(&a, "Track One", "Artist A"), (&b, "Track Two", "Artist B")] {
            let tf = Probe::open(p).unwrap().read().unwrap();
            let tag = tf.primary_tag().unwrap();
            assert_eq!(tag.title().as_deref(), Some(title));
            assert_eq!(tag.artist().as_deref(), Some(artist));
            assert_eq!(tag.album().as_deref(), Some("New Album"));
        }
    }

    #[test]
    fn writes_and_clears_embedded_lyrics_tag() {
        let dir = TempDir::new("tag-lyrics");
        let p = dir.join("track.flac");
        std::fs::write(&p, minimal_flac_bytes()).unwrap();

        let edit = TagEdit {
            lyrics: Some("[00:01.00]Hello\n[00:03.00]World".into()),
            ..Default::default()
        };
        assert!(!edit.is_empty());
        TagWriter::write(&p, &edit).unwrap();
        let doc = crate::lyrics::LyricsLoader::load(&p).unwrap();
        assert_eq!(doc.source, "TAG");
        assert!(doc.is_synced);
        assert_eq!(doc.lines[1].text, "World");

        TagWriter::write(
            &p,
            &TagEdit {
                lyrics: Some(String::new()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(crate::lyrics::LyricsLoader::load(&p).is_none());
    }

    #[test]
    fn opus_gets_r128_only_and_stale_replaygain_is_removed() {
        let dir = TempDir::new("tag-opus-r128");
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../contracts/fixtures/desktop-1.0.0/audio/Noise Lab/Opus Sampler/01 - Quiet Carrier.opus");
        let song = dir.join("song.opus");
        std::fs::copy(&src, &song).unwrap();
        // The 1.0.0 fixture carries REPLAYGAIN_* (rsgain wrote them into Opus).
        assert!(crate::replaygain::read_replaygain_tags(&song).track_gain_db.is_some());

        let rg = ReplayGainTags {
            track_gain_db: Some(-7.25),
            track_peak: Some(0.9),
            album_gain_db: Some(-6.5),
            album_peak: Some(0.95),
        };
        TagWriter::write(&song, &TagEdit { replay_gain: Some(rg), ..Default::default() }).unwrap();

        let tf = Probe::open(&song).unwrap().read().unwrap();
        let tag = tf.primary_tag().unwrap();
        assert_eq!(tag.get_string(ItemKey::R128TrackGain), Some("-3136"));
        assert_eq!(tag.get_string(ItemKey::R128AlbumGain), Some("-2944"));
        for key in [
            ItemKey::ReplayGainTrackGain,
            ItemKey::ReplayGainTrackPeak,
            ItemKey::ReplayGainAlbumGain,
            ItemKey::ReplayGainAlbumPeak,
        ] {
            assert!(tag.get_string(key).is_none(), "{key:?} left in an Opus file");
        }
        let back = crate::replaygain::read_replaygain_tags(&song);
        assert!((back.track_gain_db.unwrap() - -7.25).abs() <= 1.0 / 256.0);
        assert!((back.album_gain_db.unwrap() - -6.5).abs() <= 1.0 / 256.0);
        assert_eq!(back.track_peak, None);
    }

    // ---- ported from the Android core's tag_writer tests ----

    /// A stream-less FLAC plus some trailing "audio": lofty rewrites one unreliably when a tag
    /// grows or shrinks without bytes after the metadata.
    fn flac_bytes() -> Vec<u8> {
        let mut bytes = minimal_flac_bytes();
        bytes.extend(std::iter::repeat_n(0xFFu8, 4096));
        bytes
    }

    fn write_flac_file(path: &Path) {
        fs::write(path, flac_bytes()).unwrap();
    }

    fn flac_in(name: &str) -> (TestEnv, PathBuf) {
        let env = TestEnv::new(name);
        let song = env.music.join("song.flac");
        write_flac_file(&song);
        let seed = TagEdit {
            title: Some("Old".into()),
            artist: Some("Old Artist".into()),
            album: Some("Old Album".into()),
            track: Some(3),
            ..Default::default()
        };
        TagWriter::write(&song, &seed).unwrap();
        (env, song)
    }

    fn read_tag(path: &Path) -> Tag {
        Probe::open(path)
            .unwrap()
            .read()
            .unwrap()
            .primary_tag()
            .cloned()
            .expect("tag")
    }

    fn fixture(rel: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../contracts/fixtures/desktop-1.0.0/audio")
            .join(rel)
    }

    fn assert_no_tmp_files(dir: &Path) {
        let strays: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains(".tmp"))
            .collect();
        assert!(strays.is_empty(), "temp copies left behind: {strays:?}");
    }

    #[cfg(feature = "fd-io")]
    fn assert_dir_empty(dir: &Path) {
        let names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert!(names.is_empty(), "directory not empty: {names:?}");
    }

    #[test]
    fn empty_strings_and_zero_numbers_clear_fields() {
        let (_env, song) = flac_in("tag-clear");
        TagWriter::write(
            &song,
            &TagEdit {
                album_artist: Some("AA".into()),
                year: Some(1999),
                disc: Some(2),
                ..Default::default()
            },
        )
        .unwrap();
        let t = read_tag(&song);
        assert_eq!(
            (t.title().as_deref(), t.artist().as_deref()),
            (Some("Old"), Some("Old Artist"))
        );
        assert_eq!(t.date().map(|d| d.year), Some(1999));
        assert_eq!(t.disk(), Some(2));
        TagWriter::write(
            &song,
            &TagEdit {
                title: Some("  ".into()),
                artist: Some(String::new()),
                album: Some(" New ".into()),
                album_artist: Some(String::new()),
                year: Some(0),
                track: Some(0),
                disc: Some(0),
                ..Default::default()
            },
        )
        .unwrap();
        let t = read_tag(&song);
        assert_eq!(t.title(), None);
        assert_eq!(t.artist(), None);
        assert_eq!(t.album().as_deref(), Some("New"));
        assert_eq!(t.get_string(ItemKey::AlbumArtist), None);
        assert_eq!((t.date(), t.track(), t.disk()), (None, None, None));
    }

    #[test]
    fn cover_can_be_embedded_and_removed() {
        let (env, song) = flac_in("tag-cover");
        let img = env.music.join("cover.png");
        write_png(&img, [10, 20, 30]);
        TagWriter::write(
            &song,
            &TagEdit {
                cover_image: Some(img),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(read_tag(&song).pictures().len(), 1);
        TagWriter::write(
            &song,
            &TagEdit {
                remove_cover: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(read_tag(&song).pictures().is_empty());
    }

    #[test]
    fn a_huge_or_bogus_cover_is_refused_and_the_file_is_untouched() {
        let (env, song) = flac_in("tag-bad-cover");
        let before = fs::read(&song).unwrap();
        let huge = env.music.join("huge.png");
        let f = File::create(&huge).unwrap();
        f.set_len(MAX_TAG_COVER_BYTES + 1).unwrap();
        let junk = env.music.join("junk.png");
        fs::write(&junk, b"definitely not an image").unwrap();
        for cover in [huge, junk, env.music.join("missing.png"), env.music.clone()] {
            let edit = TagEdit {
                title: Some("Changed".into()),
                cover_image: Some(cover),
                ..Default::default()
            };
            assert!(TagWriter::write(&song, &edit).is_err());
        }
        assert_eq!(
            fs::read(&song).unwrap(),
            before,
            "a refused edit changes nothing"
        );
        assert_no_tmp_files(&env.music);
    }

    #[test]
    fn a_failed_write_keeps_the_original_and_cleans_up() {
        let env = TestEnv::new("tag-garbage");
        let bad = env.music.join("bad.flac");
        fs::write(&bad, b"this is not audio at all").unwrap();
        assert!(
            TagWriter::write(
                &bad,
                &TagEdit {
                    title: Some("x".into()),
                    ..Default::default()
                }
            )
            .is_err()
        );
        assert_eq!(fs::read(&bad).unwrap(), b"this is not audio at all");
        assert_eq!(fs::read_dir(&env.music).unwrap().count(), 1);
        // A missing file is an error too, not a panic.
        assert!(TagWriter::write(&env.music.join("nope.flac"), &TagEdit::default()).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn write_goes_through_a_symlink_to_the_real_file() {
        let (env, song) = flac_in("tag-symlink");
        let link = env.music.join("link.flac");
        std::os::unix::fs::symlink(&song, &link).unwrap();
        TagWriter::write(
            &link,
            &TagEdit {
                title: Some("Via link".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink(),
            "the link survives"
        );
        assert_eq!(read_tag(&song).title().as_deref(), Some("Via link"));
    }

    #[test]
    fn dsd_files_are_refused_untouched() {
        let dir = TempDir::new("tag-dsd");
        let edit = TagEdit {
            title: Some("x".into()),
            ..Default::default()
        };
        let bytes = b"arbitrary dsd bytes, never parsed by the tag writer".to_vec();
        for name in ["a.dsf", "b.DFF"] {
            let path = dir.join(name);
            fs::write(&path, &bytes).unwrap();
            let err = TagWriter::write(&path, &edit);
            assert!(
                matches!(err.as_ref(), Err(TagWriteError::ReadOnly)),
                "{name}: {err:?}"
            );
            assert_eq!(err.unwrap_err().to_string(), "DSD tags are read-only");
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
        assert_no_tmp_files(&dir);

        #[cfg(feature = "fd-io")]
        {
            let scratch = dir.join("scratch");
            let mut file = fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(dir.join("a.dsf"))
                .unwrap();
            let err = TagWriter::write_fd(&mut file, "dsf", &scratch, &edit);
            assert!(
                matches!(err.as_ref(), Err(TagWriteError::ReadOnly)),
                "{err:?}"
            );
            assert!(
                !scratch.exists(),
                "the fd backend must not touch scratch for DSD"
            );
        }
    }

    // ---- ReplayGain ----

    fn rg_all() -> ReplayGainTags {
        ReplayGainTags {
            track_gain_db: Some(-7.25),
            track_peak: Some(0.9),
            album_gain_db: Some(1.5),
            album_peak: Some(0.95),
        }
    }

    fn assert_rg_close(back: &ReplayGainTags) {
        assert!((back.track_gain_db.unwrap() + 7.25).abs() <= 0.005);
        assert!((back.album_gain_db.unwrap() - 1.5).abs() <= 0.005);
        assert!((back.track_peak.unwrap() - 0.9).abs() <= 1e-6);
        assert!((back.album_peak.unwrap() - 0.95).abs() <= 1e-6);
    }

    #[test]
    fn replaygain_roundtrips_and_formats_on_flac_and_mp3() {
        let dir = TempDir::new("tag-rg-path");
        let cases = [
            (
                "Synthetic Ensemble/Test Tones Vol. 1/01 - A440 Sine.flac",
                "flac",
            ),
            ("Sine Wave Collective/Square Roots/01 - Root Note.mp3", "mp3"),
        ];
        for (rel, ext) in cases {
            let song = dir.join(format!("song.{ext}"));
            fs::copy(fixture(rel), &song).unwrap();
            TagWriter::write(
                &song,
                &TagEdit {
                    replay_gain: Some(rg_all()),
                    ..Default::default()
                },
            )
            .unwrap();
            assert_rg_close(&crate::replaygain::read_replaygain_tags(&song));

            if ext == "flac" {
                let tf = Probe::open(&song).unwrap().read().unwrap();
                let tag = tf.primary_tag().unwrap();
                assert_eq!(
                    tag.get_string(ItemKey::ReplayGainTrackGain),
                    Some("-7.25 dB")
                );
                assert_eq!(
                    tag.get_string(ItemKey::ReplayGainAlbumGain),
                    Some("+1.50 dB")
                );
                assert_eq!(
                    tag.get_string(ItemKey::ReplayGainTrackPeak),
                    Some("0.900000")
                );
                assert_eq!(
                    tag.get_string(ItemKey::ReplayGainAlbumPeak),
                    Some("0.950000")
                );
            }
        }
    }

    #[test]
    fn non_finite_replaygain_values_are_not_written() {
        let dir = TempDir::new("tag-rg-nonfinite");
        let song = dir.join("song.flac");
        write_flac_file(&song);
        TagWriter::write(
            &song,
            &TagEdit {
                replay_gain: Some(ReplayGainTags {
                    track_gain_db: Some(f64::NAN),
                    track_peak: Some(-0.5),
                    album_gain_db: Some(f64::INFINITY),
                    album_peak: Some(-1.0),
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let tf = Probe::open(&song).unwrap().read().unwrap();
        for key in [
            ItemKey::ReplayGainTrackGain,
            ItemKey::ReplayGainTrackPeak,
            ItemKey::ReplayGainAlbumGain,
            ItemKey::ReplayGainAlbumPeak,
        ] {
            let got: Vec<String> = tf
                .tags()
                .iter()
                .flat_map(|t| t.get_strings(key))
                .map(str::to_owned)
                .collect();
            assert!(got.is_empty(), "{key:?} was written: {got:?}");
        }
        assert_eq!(
            crate::replaygain::read_replaygain_tags(&song),
            ReplayGainTags::default()
        );
    }

    #[test]
    fn r128_q78_converts_and_clamps() {
        assert_eq!(r128_q78(0.0), Some(-1280));
        assert_eq!(r128_q78(5.0), Some(0));
        assert_eq!(r128_q78(1.0e9), Some(i16::MAX));
        assert_eq!(r128_q78(-1.0e9), Some(i16::MIN));
        assert_eq!(r128_q78(f64::NAN), None);
        assert_eq!(r128_q78(f64::INFINITY), None);
        assert_eq!(r128_q78(f64::NEG_INFINITY), None);
    }

    // ---- fd backend ----

    #[cfg(feature = "fd-io")]
    #[test]
    fn fd_write_roundtrips_flac_mp3_and_opus() {
        let dir = TempDir::new("tag-fd-roundtrip");
        let scratch = dir.join("scratch");
        let cases = [
            (
                "Synthetic Ensemble/Test Tones Vol. 1/01 - A440 Sine.flac",
                "flac",
                false,
            ),
            (
                "Sine Wave Collective/Square Roots/01 - Root Note.mp3",
                "mp3",
                false,
            ),
            (
                "Noise Lab/Opus Sampler/01 - Quiet Carrier.opus",
                "opus",
                true,
            ),
        ];
        for (rel, ext, is_opus) in cases {
            let song = dir.join(format!("song.{ext}"));
            fs::copy(fixture(rel), &song).unwrap();
            let title = format!("FD {ext}");
            let mut file = fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&song)
                .unwrap();
            TagWriter::write_fd(
                &mut file,
                ext,
                &scratch,
                &TagEdit {
                    title: Some(title.clone()),
                    replay_gain: Some(rg_all()),
                    ..Default::default()
                },
            )
            .unwrap();
            drop(file);

            let tf = Probe::open(&song).unwrap().read().unwrap();
            let tag = tf.primary_tag().unwrap();
            assert_eq!(tag.title().as_deref(), Some(title.as_str()));
            if is_opus {
                assert_eq!(tag.get_string(ItemKey::R128TrackGain), Some("-3136"));
                assert_eq!(tag.get_string(ItemKey::R128AlbumGain), Some("-896"));
                for key in [
                    ItemKey::ReplayGainTrackGain,
                    ItemKey::ReplayGainTrackPeak,
                    ItemKey::ReplayGainAlbumGain,
                    ItemKey::ReplayGainAlbumPeak,
                ] {
                    assert!(tag.get_string(key).is_none(), "{key:?} left in Opus");
                }
                let back = crate::replaygain::read_replaygain_tags(&song);
                assert!((back.track_gain_db.unwrap() + 7.25).abs() <= 1.0 / 256.0);
                assert!((back.album_gain_db.unwrap() - 1.5).abs() <= 1.0 / 256.0);
                assert_eq!((back.track_peak, back.album_peak), (None, None));
            } else {
                assert_rg_close(&crate::replaygain::read_replaygain_tags(&song));
            }
            assert_dir_empty(&scratch);
        }
    }

    #[cfg(feature = "fd-io")]
    #[test]
    fn fd_shrinking_edit_truncates_like_the_path_backend() {
        let dir = TempDir::new("tag-fd-shrink");
        let scratch = dir.join("scratch");
        let rel = "Synthetic Ensemble/Test Tones Vol. 1/01 - A440 Sine.flac";
        let fd_song = dir.join("fd.flac");
        let path_song = dir.join("path.flac");
        fs::copy(fixture(rel), &fd_song).unwrap();
        fs::copy(fixture(rel), &path_song).unwrap();
        let cover = dir.join("cover.png");
        write_png(&cover, [1, 2, 3]);
        let embed = TagEdit {
            cover_image: Some(cover),
            ..Default::default()
        };
        TagWriter::write(&fd_song, &embed).unwrap();
        TagWriter::write(&path_song, &embed).unwrap();
        let with_cover = fs::metadata(&fd_song).unwrap().len();

        let edit = TagEdit {
            remove_cover: true,
            title: Some("Shorter".into()),
            ..Default::default()
        };
        let mut file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&fd_song)
            .unwrap();
        TagWriter::write_fd(&mut file, "flac", &scratch, &edit).unwrap();
        drop(file);
        TagWriter::write(&path_song, &edit).unwrap();

        let fd_len = fs::metadata(&fd_song).unwrap().len();
        assert!(fd_len < with_cover, "the fd edit must shrink the file");
        assert_eq!(
            fd_len,
            fs::metadata(&path_song).unwrap().len(),
            "the fd write-back must truncate like the path backend"
        );
        let tf = Probe::open(&fd_song).unwrap().read().unwrap();
        let tag = tf.primary_tag().unwrap();
        assert_eq!(tag.title().as_deref(), Some("Shorter"));
        assert!(tag.pictures().is_empty());
        assert_dir_empty(&scratch);
    }

    // ---- failure injection: path backend ----

    /// Arms a fault point and disarms it on drop, so a panicking test cannot leak the arm.
    struct ArmedFault;

    impl ArmedFault {
        fn new(point: fault::Point) -> Self {
            fault::arm(Some(point));
            Self
        }
    }

    impl Drop for ArmedFault {
        fn drop(&mut self) {
            fault::arm(None);
        }
    }

    #[test]
    fn path_faults_leave_the_original_and_no_temp_files() {
        let dir = TempDir::new("tag-fault-path");
        let song = dir.join("song.flac");
        write_flac_file(&song);
        let before = fs::read(&song).unwrap();
        let edit = TagEdit {
            title: Some("Changed".into()),
            ..Default::default()
        };
        for point in [fault::Point::BeforeRename, fault::Point::BeforeSave] {
            let _armed = ArmedFault::new(point);
            let err = TagWriter::write(&song, &edit);
            assert!(err.is_err(), "{point:?} did not fail the write");
            assert_eq!(fs::read(&song).unwrap(), before, "{point:?} changed the file");
            assert_no_tmp_files(&dir);
            let hits = fault::take_hits();
            assert!(hits.contains(&point), "{point:?} not reached, hits: {hits:?}");
        }
    }

    // ---- failure injection: fd backend ----

    /// A real file whose writes start failing after `fail_after` bytes of the first write-back.
    /// On restoring (`seek(0)` after a failed write) it either heals (`fail_restore == false`) or
    /// keeps failing (`fail_restore == true`).
    #[cfg(feature = "fd-io")]
    struct Flaky {
        inner: File,
        fail_after: Option<u64>,
        written: u64,
        fail_restore: bool,
        failed: bool,
    }

    #[cfg(feature = "fd-io")]
    impl Flaky {
        fn new(inner: File, fail_after: u64, fail_restore: bool) -> Self {
            Self {
                inner,
                fail_after: Some(fail_after),
                written: 0,
                fail_restore,
                failed: false,
            }
        }
    }

    #[cfg(feature = "fd-io")]
    impl Read for Flaky {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.inner.read(buf)
        }
    }

    #[cfg(feature = "fd-io")]
    impl Write for Flaky {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            match self.fail_after {
                Some(limit) if self.written >= limit => {
                    self.failed = true;
                    Err(io::Error::other("injected write failure"))
                }
                Some(limit) => {
                    let allowed = (limit - self.written).min(buf.len() as u64) as usize;
                    let n = self.inner.write(&buf[..allowed])?;
                    self.written += n as u64;
                    Ok(n)
                }
                None => {
                    let n = self.inner.write(buf)?;
                    self.written += n as u64;
                    Ok(n)
                }
            }
        }

        fn flush(&mut self) -> io::Result<()> {
            self.inner.flush()
        }
    }

    #[cfg(feature = "fd-io")]
    impl Seek for Flaky {
        fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
            let at = self.inner.seek(pos)?;
            if matches!(pos, SeekFrom::Start(0)) {
                self.written = 0;
                if self.failed && !self.fail_restore {
                    self.fail_after = None;
                    self.failed = false;
                }
            }
            Ok(at)
        }
    }

    #[cfg(feature = "fd-io")]
    impl RewriteTarget for Flaky {
        fn set_len(&mut self, len: u64) -> io::Result<()> {
            self.inner.set_len(len)
        }

        fn sync(&mut self) -> io::Result<()> {
            self.inner.sync_all()
        }
    }

    #[cfg(feature = "fd-io")]
    fn fixture_song(dir: &TempDir, name: &str) -> (PathBuf, Vec<u8>) {
        let song = dir.join(name);
        fs::copy(
            fixture("Synthetic Ensemble/Test Tones Vol. 1/01 - A440 Sine.flac"),
            &song,
        )
        .unwrap();
        let before = fs::read(&song).unwrap();
        (song, before)
    }

    #[cfg(feature = "fd-io")]
    #[test]
    fn fd_write_failure_restores_the_original() {
        let dir = TempDir::new("tag-fault-fd-restore");
        let scratch = dir.join("scratch");
        let (song, before) = fixture_song(&dir, "song.flac");
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&song)
            .unwrap();
        let mut target = Flaky::new(file, 1024, false);
        let err = TagWriter::write_fd(
            &mut target,
            "flac",
            &scratch,
            &TagEdit {
                title: Some("x".repeat(200)),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(
            matches!(err, TagWriteError::Io(_)),
            "a successful restore must not be RestoreFailed: {err:?}"
        );
        drop(target);

        assert_eq!(fs::read(&song).unwrap(), before, "restore must be exact");
        assert_dir_empty(&scratch);
        let hits = fault::take_hits();
        assert!(
            hits.contains(&fault::Point::BeforeRestore),
            "hits: {hits:?}"
        );
    }

    #[cfg(feature = "fd-io")]
    #[test]
    fn fd_restore_failure_keeps_the_backup() {
        let dir = TempDir::new("tag-fault-fd-restore-fail");
        let scratch = dir.join("scratch");
        let (song, before) = fixture_song(&dir, "song.flac");
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&song)
            .unwrap();
        let mut target = Flaky::new(file, 1024, true);
        let err = TagWriter::write_fd(
            &mut target,
            "flac",
            &scratch,
            &TagEdit {
                title: Some("x".repeat(200)),
                ..Default::default()
            },
        )
        .unwrap_err();
        let TagWriteError::RestoreFailed { backup, .. } = err else {
            panic!("expected RestoreFailed, got {err:?}");
        };
        drop(target);

        assert!(backup.exists(), "the backup must be kept");
        assert_eq!(backup.parent(), Some(scratch.as_path()));
        let kept_name = backup.file_name().unwrap().to_string_lossy();
        assert!(
            kept_name.starts_with(".tag-keep."),
            "a kept backup uses its own prefix, got {kept_name}"
        );
        assert_eq!(fs::read(&backup).unwrap(), before, "backup is the original");
        let names: Vec<String> = fs::read_dir(&scratch)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            vec![backup.file_name().unwrap().to_string_lossy().into_owned()],
            "only the backup remains in scratch"
        );
    }

    #[cfg(feature = "fd-io")]
    #[test]
    fn fd_before_save_fault_leaves_target_and_scratch_clean() {
        let dir = TempDir::new("tag-fault-fd-save");
        let scratch = dir.join("scratch");
        let song = dir.join("song.flac");
        write_flac_file(&song);
        let before = fs::read(&song).unwrap();
        let mut file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&song)
            .unwrap();
        let _armed = ArmedFault::new(fault::Point::BeforeSave);
        let err = TagWriter::write_fd(
            &mut file,
            "flac",
            &scratch,
            &TagEdit {
                title: Some("Changed".into()),
                ..Default::default()
            },
        );
        assert!(err.is_err(), "BeforeSave did not fail the write");
        drop(file);

        assert_eq!(fs::read(&song).unwrap(), before);
        assert_dir_empty(&scratch);
        let hits = fault::take_hits();
        assert!(hits.contains(&fault::Point::BeforeSave), "hits: {hits:?}");
    }

    #[cfg(feature = "fd-io")]
    #[test]
    fn sweep_scratch_removes_old_work_and_backup_copies() {
        use std::fs::FileTimes;

        let dir = TempDir::new("tag-sweep");
        let scratch = dir.join("scratch");
        fs::create_dir_all(&scratch).unwrap();
        let old = SystemTime::now() - Duration::from_secs(2 * 60 * 60);
        let touch = |name: &str, modified: SystemTime| -> PathBuf {
            let path = scratch.join(name);
            let file = File::create(&path).unwrap();
            file.set_times(FileTimes::new().set_modified(modified)).unwrap();
            path
        };
        let old_work = touch(".tag-work.flac.1-1.tmp.flac", old);
        let fresh_work = touch(".tag-work.flac.1-2.tmp.flac", SystemTime::now());
        // A killed-process backup is swept; a kept RestoreFailed backup never is.
        let old_backup = touch(".tag-backup.flac.1-3.tmp.flac", old);
        let old_keep = touch(".tag-keep.flac.1-4.tmp.flac", old);
        let fresh_keep = touch(".tag-keep.flac.1-5.tmp.flac", SystemTime::now());
        let unrelated = touch("unrelated.tmp", old);
        let old_dir = scratch.join(".tag-work.flac.1-6.tmp.flac");
        fs::create_dir(&old_dir).unwrap();

        assert_eq!(
            sweep_scratch(&scratch).unwrap(),
            2,
            "exactly the old work copy and the old backup"
        );
        assert!(!old_work.exists());
        assert!(!old_backup.exists(), "a killed-process backup is swept");
        assert!(fresh_work.exists(), "a recent work copy may belong to a live write");
        assert!(old_keep.exists(), "a kept backup is never swept");
        assert!(fresh_keep.exists(), "a kept backup is never swept");
        assert!(unrelated.exists());
        assert!(old_dir.is_dir(), "directories are not swept");

        assert_eq!(
            sweep_scratch(&dir.join("missing")).unwrap(),
            0,
            "a missing scratch dir is not an error"
        );
    }

    // ---- batch / edit metadata ----

    #[test]
    fn write_batch_with_a_bad_cover_fails_every_path_and_changes_nothing() {
        let dir = TempDir::new("tag-batch-bad-cover");
        let a = dir.join("a.flac");
        let b = dir.join("b.flac");
        write_flac_file(&a);
        write_flac_file(&b);
        let before_a = fs::read(&a).unwrap();
        let before_b = fs::read(&b).unwrap();
        let bad = dir.join("bad.png");
        fs::write(&bad, b"definitely not an image").unwrap();

        let edit = TagEdit {
            title: Some("Changed".into()),
            cover_image: Some(bad),
            ..Default::default()
        };
        let (written, errs) = TagWriter::write_batch(&[a.clone(), b.clone()], &edit);
        assert_eq!(written, 0);
        assert_eq!(errs.len(), 2);
        for path in [&a, &b] {
            assert!(
                errs.iter().any(|(p, _)| p == path),
                "no failure reported for {}",
                path.display()
            );
        }
        assert_eq!(fs::read(&a).unwrap(), before_a);
        assert_eq!(fs::read(&b).unwrap(), before_b);
        assert_no_tmp_files(&dir);
    }

    #[test]
    fn only_a_replay_gain_edit_is_not_empty() {
        assert!(TagEdit::default().is_empty());
        assert!(
            !TagEdit {
                replay_gain: Some(ReplayGainTags::default()),
                ..Default::default()
            }
            .is_empty(),
            "a ReplayGain-only edit must still be written"
        );
    }

    fn tag_fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/tags")
            .join(name)
    }

    /// ADR 0003 R4: write-then-read for every format lofty can write; the fd backend is covered
    /// too when the `fd-io` feature is on (Android SAF).
    #[test]
    fn every_writable_format_roundtrips() {
        let dir = TempDir::new("tag-formats");
        #[cfg(feature = "fd-io")]
        let scratch = dir.join("scratch");
        for name in ["tone.ogg", "tone.m4a", "tone-alac.m4a", "tone.wav", "tone.aiff", "tone.aac"] {
            #[cfg(feature = "fd-io")]
            let ext = Path::new(name).extension().unwrap().to_str().unwrap();
            let edit = TagEdit {
                title: Some(format!("Title {name}")),
                artist: Some("Artist".into()),
                replay_gain: Some(rg_all()),
                ..Default::default()
            };
            let by_path = dir.join(format!("path-{name}"));
            fs::copy(tag_fixture(name), &by_path).unwrap();
            TagWriter::write(&by_path, &edit).unwrap_or_else(|e| panic!("{name} path: {e}"));
            let tf = Probe::open(&by_path)
                .unwrap()
                .read()
                .unwrap_or_else(|e| panic!("{by_path:?}: {e}"));
            let tag = tf.primary_tag().expect("tag");
            assert_eq!(
                tag.title().as_deref(),
                Some(format!("Title {name}").as_str()),
                "{by_path:?}"
            );
            assert_eq!(tag.artist().as_deref(), Some("Artist"), "{by_path:?}");
            assert_rg_close(&crate::replaygain::read_replaygain_tags(&by_path));

            #[cfg(feature = "fd-io")]
            {
                let by_fd = dir.join(format!("fd-{name}"));
                fs::copy(tag_fixture(name), &by_fd).unwrap();
                let mut f = fs::OpenOptions::new().read(true).write(true).open(&by_fd).unwrap();
                TagWriter::write_fd(&mut f, ext, &scratch, &edit)
                    .unwrap_or_else(|e| panic!("{name} fd: {e}"));
                drop(f);
                assert_dir_empty(&scratch);

                let tf = Probe::open(&by_fd)
                    .unwrap()
                    .read()
                    .unwrap_or_else(|e| panic!("{by_fd:?}: {e}"));
                let tag = tf.primary_tag().expect("tag");
                assert_eq!(
                    tag.title().as_deref(),
                    Some(format!("Title {name}").as_str()),
                    "{by_fd:?}"
                );
                assert_eq!(tag.artist().as_deref(), Some("Artist"), "{by_fd:?}");
                assert_rg_close(&crate::replaygain::read_replaygain_tags(&by_fd));
                // Same size (lofty may order ID3v2 frames differently between runs).
                assert_eq!(
                    fs::metadata(&by_path).unwrap().len(),
                    fs::metadata(&by_fd).unwrap().len(),
                    "{name}: backends agree"
                );
            }
        }
        assert_no_tmp_files(&dir);
    }

    #[test]
    fn an_unwritable_format_is_an_error_and_stays_untouched() {
        let dir = TempDir::new("tag-wma");
        let song = dir.join("tone.wma");
        fs::copy(tag_fixture("tone.wma"), &song).unwrap();
        let before = fs::read(&song).unwrap();
        let edit = TagEdit { title: Some("x".into()), ..Default::default() };
        assert!(TagWriter::write(&song, &edit).is_err());
        #[cfg(feature = "fd-io")]
        {
            let scratch = dir.join("scratch");
            let mut f = fs::OpenOptions::new().read(true).write(true).open(&song).unwrap();
            assert!(TagWriter::write_fd(&mut f, "wma", &scratch, &edit).is_err());
            drop(f);
            assert_dir_empty(&scratch);
        }
        assert_eq!(fs::read(&song).unwrap(), before);
        assert_no_tmp_files(&dir);
    }

    /// Review finding: a partial edit of a 1.0.0-tagged Opus file must not lose the other side.
    #[test]
    fn a_partial_opus_edit_keeps_the_other_gain_as_r128() {
        let dir = TempDir::new("tag-opus-partial");
        let song = dir.join("song.opus");
        fs::copy(fixture("Noise Lab/Opus Sampler/01 - Quiet Carrier.opus"), &song).unwrap();
        let old = crate::replaygain::read_replaygain_tags(&song);
        let old_album = old.album_gain_db.expect("fixture has an album gain");

        let only_track = ReplayGainTags { track_gain_db: Some(-3.0), ..Default::default() };
        TagWriter::write(&song, &TagEdit { replay_gain: Some(only_track), ..Default::default() })
            .unwrap();
        let back = crate::replaygain::read_replaygain_tags(&song);
        assert!((back.track_gain_db.unwrap() + 3.0).abs() <= 1.0 / 256.0);
        assert!((back.album_gain_db.unwrap() - old_album).abs() <= 1.0 / 256.0);

        // No new gain at all: the existing values survive (now as R128).
        let nan = ReplayGainTags { track_gain_db: Some(f64::NAN), track_peak: Some(0.5), ..Default::default() };
        TagWriter::write(&song, &TagEdit { replay_gain: Some(nan), ..Default::default() }).unwrap();
        let again = crate::replaygain::read_replaygain_tags(&song);
        assert!((again.track_gain_db.unwrap() + 3.0).abs() <= 1.0 / 256.0);
        assert!((again.album_gain_db.unwrap() - old_album).abs() <= 1.0 / 256.0);
        let tf = Probe::open(&song).unwrap().read().unwrap();
        assert!(tf.primary_tag().unwrap().get_string(ItemKey::ReplayGainAlbumGain).is_none());
    }

    #[cfg(feature = "fd-io")]
    #[test]
    fn a_dotted_or_padded_dsd_extension_is_still_read_only() {
        let dir = TempDir::new("tag-fd-dsd-ext");
        let scratch = dir.join("scratch");
        let p = dir.join("a.bin");
        fs::write(&p, b"DSD ").unwrap();
        let mut f = fs::OpenOptions::new().read(true).write(true).open(&p).unwrap();
        for ext in [".dsf", "DSF ", ".DFF"] {
            let err = TagWriter::write_fd(&mut f, ext, &scratch, &TagEdit::default());
            assert!(matches!(err, Err(TagWriteError::ReadOnly)), "{ext}: {err:?}");
        }
        assert!(!scratch.exists());
    }

    #[test]
    fn a_long_file_name_still_gets_a_valid_temp_name() {
        let dir = TempDir::new("tag-long-name");
        // 80 CJK characters = 240 bytes, plus ".flac": within 255, but not with the temp prefix.
        let name = format!("{}.flac", "音".repeat(80));
        let song = dir.join(&name);
        fs::write(&song, flac_bytes()).unwrap();
        TagWriter::write(&song, &TagEdit { title: Some("Long".into()), ..Default::default() })
            .unwrap();
        assert_eq!(read_tag(&song).title().as_deref(), Some("Long"));
        assert_no_tmp_files(&dir);
    }
}
