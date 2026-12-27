use super::*;
#[cfg(feature = "fd-io")]
use super::tests::assert_dir_empty;
use super::tests::{
    assert_no_tmp_files, assert_rg_close, fixture, flac_bytes, read_tag, rg_all, write_flac_file,
};
use crate::test_util::TempDir;
#[cfg(feature = "fd-io")]
use crate::test_util::write_png;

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
