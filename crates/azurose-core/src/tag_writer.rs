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
        let dest = fs::canonicalize(crate::paths::os_fs_path(path).as_ref())
            .map_err(|e| TagWriteError::Lofty(e.to_string()))?;
        // Same directory (so the rename never crosses a filesystem) and same extension (lofty
        // recognises the format by it).
        let tmp = unique_sibling(&dest);
        let outcome = fs::copy(&dest, &tmp)
            .map_err(|e| TagWriteError::Lofty(e.to_string()))
            .and_then(|_| edit_guarded(&tmp, edit, cover))
            // Flush the new bytes before the rename, so a power loss cannot leave an empty file.
            // Windows `FlushFileBuffers` requires write access (`GENERIC_WRITE`), whereas
            // `File::open` opens read-only and returns `ERROR_ACCESS_DENIED` (os error 5).
            .and_then(|()| {
                fs::OpenOptions::new()
                    .write(true)
                    .open(&tmp)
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
    let image_fs = crate::paths::os_fs_path(image_path);
    let meta = fs::metadata(image_fs.as_ref())?;
    if !meta.is_file() {
        return Err(TagWriteError::BadCover("not a file".to_owned()));
    }
    if meta.len() > MAX_TAG_COVER_BYTES {
        return Err(TagWriteError::BadCover(format!(
            "larger than {} MiB",
            MAX_TAG_COVER_BYTES / (1024 * 1024)
        )));
    }
    if !crate::covers::ImageLimits::is_sane_path(image_fs.as_ref()) {
        return Err(TagWriteError::BadCover(
            "unreadable, unsupported or too many pixels".to_owned(),
        ));
    }
    // Read at most the cap (+1 to notice growth since the size check), never an unbounded stream.
    let mut bytes = Vec::new();
    File::open(image_fs.as_ref())?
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
#[path = "tag_writer_fault.rs"]
pub(crate) mod fault;

#[cfg(test)]
#[path = "tag_writer_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "tag_writer_fd_tests.rs"]
mod fd_tests;
