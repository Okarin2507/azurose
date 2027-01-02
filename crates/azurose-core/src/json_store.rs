use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

const STREAM_BUF_BYTES: usize = 64 * 1024;

pub(crate) enum LoadStatus<T> {
    /// Neither file exists.
    Missing,
    /// The primary file was present and parsed.
    Ok(T),
    /// The primary was missing or damaged, the backup parsed, and it was written back atomically
    /// as the live file.
    Restored(T),
    /// The primary exists but did not parse, and the backup is missing or unreadable.
    Corrupt,
}

/// [`load_with_backup`] serialised with `write_lock` whenever recovery is needed: a valid primary
/// is read without the lock, and recovery re-reads under the lock, so restoring `.bak` can never
/// clobber a concurrent writer's fresh save. (From the Android core's `fsutil.rs`.)
pub(crate) fn load_with_backup_locked<T>(
    path: &Path,
    backup: &Path,
    corrupt: &Path,
    write_lock: &Mutex<()>,
    parse: impl Fn(&[u8]) -> Option<T>,
) -> LoadStatus<T> {
    if let Ok(bytes) = fs::read(path)
        && let Some(value) = parse(&bytes)
    {
        return LoadStatus::Ok(value);
    }
    let _guard = write_lock.lock().unwrap_or_else(|p| p.into_inner());
    load_with_backup(path, backup, corrupt, parse)
}

/// Loads `path`, backing up any corrupt primary to `corrupt` and restoring from `backup`
/// (whether primary was corrupt or missing). Callers that write the file hold their write lock
/// (or use [`load_with_backup_locked`]).
pub(crate) fn load_with_backup<T>(
    path: &Path,
    backup: &Path,
    corrupt: &Path,
    parse: impl Fn(&[u8]) -> Option<T>,
) -> LoadStatus<T> {
    let primary_exists = path.exists();
    if primary_exists {
        if let Ok(bytes) = fs::read(path)
            && let Some(val) = parse(&bytes)
        {
            return LoadStatus::Ok(val);
        }
        let _ = fs::copy(path, corrupt);
    }
    if backup.exists()
        && let Ok(bytes) = fs::read(backup)
        && let Some(val) = parse(&bytes)
    {
        let _ = write_atomic(path, &bytes);
        return LoadStatus::Restored(val);
    }
    if primary_exists {
        LoadStatus::Corrupt
    } else {
        LoadStatus::Missing
    }
}

/// Streaming variant of [`load_with_backup_locked`]: reads directly through a buffered reader
/// so large JSON files (`library.json`) never sit in RAM alongside the deserialised struct.
pub(crate) fn load_with_backup_reader_locked<T>(
    path: &Path,
    backup: &Path,
    corrupt: &Path,
    write_lock: &Mutex<()>,
    parse: impl Fn(BufReader<File>) -> Option<T>,
) -> LoadStatus<T> {
    if let Ok(file) = File::open(path)
        && let Some(value) = parse(BufReader::with_capacity(STREAM_BUF_BYTES, file))
    {
        return LoadStatus::Ok(value);
    }
    let _guard = write_lock.lock().unwrap_or_else(|p| p.into_inner());
    load_with_backup_reader(path, backup, corrupt, parse)
}

/// Streaming variant of [`load_with_backup`]. Restores a valid backup via temp-file copy + rename
/// without loading the file bytes into memory.
pub(crate) fn load_with_backup_reader<T>(
    path: &Path,
    backup: &Path,
    corrupt: &Path,
    parse: impl Fn(BufReader<File>) -> Option<T>,
) -> LoadStatus<T> {
    let primary_exists = path.exists();
    if primary_exists {
        if let Ok(file) = File::open(path)
            && let Some(val) = parse(BufReader::with_capacity(STREAM_BUF_BYTES, file))
        {
            return LoadStatus::Ok(val);
        }
        let _ = fs::copy(path, corrupt);
    }
    if backup.exists()
        && let Ok(file) = File::open(backup)
        && let Some(val) = parse(BufReader::with_capacity(STREAM_BUF_BYTES, file))
    {
        let tmp = unique_sibling(path);
        if fs::copy(backup, &tmp).is_ok() {
            if fs::rename(&tmp, path).is_err() {
                let _ = fs::remove_file(&tmp);
            }
        } else {
            let _ = fs::remove_file(&tmp);
        }
        return LoadStatus::Restored(val);
    }
    if primary_exists {
        LoadStatus::Corrupt
    } else {
        LoadStatus::Missing
    }
}

/// Atomically writes `bytes` to `path` via a unique sibling temp file, keeping any existing `path`
/// as `backup` first. Caller must already hold any cross-thread store lock.
pub(crate) fn save_atomic_bytes(
    path: &Path,
    backup: Option<&Path>,
    bytes: &[u8],
) -> std::io::Result<()> {
    save_atomic_writer(path, backup, |w| w.write_all(bytes))
}

/// Streaming variant of [`save_atomic_bytes`]: writes through a buffered temp file so callers do
/// not need to allocate a full intermediate `Vec<u8>`.
pub(crate) fn save_atomic_writer(
    path: &Path,
    backup: Option<&Path>,
    write: impl FnOnce(&mut BufWriter<File>) -> std::io::Result<()>,
) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = unique_sibling(path);
    let write_res = (|| -> std::io::Result<()> {
        let file = File::create(&tmp)?;
        let mut writer = BufWriter::with_capacity(STREAM_BUF_BYTES, file);
        write(&mut writer)?;
        writer.flush()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    if let Some(bak) = backup
        && path.exists()
    {
        keep_as_backup(path, bak);
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

/// Makes `bak` hold the current `path` before `path` is replaced by a rename.
///
/// A hard link costs nothing, where a copy rewrote the whole file (a large `library.json`) on
/// every save. The rename that follows gives `path` a new inode, so the two only share one for
/// that moment and a later in-place edit of `path` never reaches `bak`. File systems without
/// hard links fall back to the copy.
///
/// Never writes into an existing `bak`: if an earlier rename failed it may still be a link to
/// `path`, and copying onto it would truncate the primary. When it can't be removed, the old
/// backup is kept.
fn keep_as_backup(path: &Path, bak: &Path) {
    match fs::remove_file(bak) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return,
    }
    if fs::hard_link(path, bak).is_err() && !bak.exists() {
        let _ = fs::copy(path, bak);
    }
}

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// A fresh sibling path of `dest` for staging a write: unique per process and call, and it keeps
/// `dest`'s extension (format sniffers such as lofty look at it). Same directory means the final
/// `rename` never crosses a filesystem. (From the Android core's `fsutil.rs`.)
pub(crate) fn unique_sibling(dest: &Path) -> PathBuf {
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = dest.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    // Keep the temp name within the usual 255-byte file-name limit: a long original name is
    // replaced by a short fixed one (the extension, which lofty needs, is kept).
    let name = if name.len() > 200 { "azurose" } else { name };
    let tmp_name = match dest.extension().and_then(|e| e.to_str()) {
        Some(ext) => format!(".{name}.{}-{seq}.tmp.{ext}", std::process::id()),
        None => format!(".{name}.{}-{seq}.tmp", std::process::id()),
    };
    dest.with_file_name(tmp_name)
}

/// Writes `bytes` to a unique sibling temp file and renames it over `dest`, so readers see either
/// the old or the new file (never a truncated one) even if the process dies or two writers race.
/// No backup is kept. (From the Android core's `fsutil.rs`.)
pub(crate) fn write_atomic(dest: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = unique_sibling(dest);
    let tmp_fs = crate::paths::os_fs_path(&tmp);
    let dest_fs = crate::paths::os_fs_path(dest);
    if let Err(e) = fs::write(tmp_fs.as_ref(), bytes) {
        let _ = fs::remove_file(tmp_fs.as_ref());
        return Err(e);
    }
    if let Err(e) = fs::rename(tmp_fs.as_ref(), dest_fs.as_ref()) {
        let _ = fs::remove_file(tmp_fs.as_ref());
        return Err(e);
    }
    Ok(())
}

pub(crate) fn save_atomic_locked(
    lock: &Mutex<()>,
    path: &Path,
    backup: Option<&Path>,
    bytes: &[u8],
) -> std::io::Result<()> {
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    save_atomic_bytes(path, backup, bytes)
}

pub(crate) fn save_atomic_writer_locked(
    lock: &Mutex<()>,
    path: &Path,
    backup: Option<&Path>,
    write: impl FnOnce(&mut BufWriter<File>) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    save_atomic_writer(path, backup, write)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempDir;
    use serde_json::Value;

    #[test]
    fn backup_holds_the_previous_save_and_ignores_later_in_place_edits() {
        let dir = TempDir::new("json-store-bak");
        let path = dir.join("data.json");
        let bak = dir.join("data.json.bak");

        save_atomic_bytes(&path, Some(&bak), b"one").unwrap();
        assert!(!bak.exists(), "nothing to back up on the first save");
        save_atomic_bytes(&path, Some(&bak), b"two").unwrap();
        save_atomic_bytes(&path, Some(&bak), b"three").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"three");
        assert_eq!(fs::read(&bak).unwrap(), b"two");
        let strays = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().contains(".tmp"))
            .count();
        assert_eq!(strays, 0);

        // The backup is a separate file once the save is done: rewriting the primary in place
        // (an editor, a crash mid-write) must leave it alone.
        fs::write(&path, b"garbage").unwrap();
        assert_eq!(fs::read(&bak).unwrap(), b"two");

        let status = load_with_backup(&path, &bak, &dir.join("data.json.corrupt"), |b| {
            (b != b"garbage").then(|| b.to_vec())
        });
        assert!(matches!(status, LoadStatus::Restored(ref v) if v == b"two"));
        assert_eq!(fs::read(&path).unwrap(), b"two");
    }

    #[test]
    fn write_atomic_writes_overwrites_and_keeps_no_temp_or_backup() {
        let dir = TempDir::new("json-store-atomic");
        let dest = dir.join("a.flac");

        write_atomic(&dest, b"one").unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"one");

        write_atomic(&dest, b"two").unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"two");

        let mut names: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, vec!["a.flac".to_string()]);
    }

    #[test]
    fn unique_sibling_is_unique_in_dest_dir_and_keeps_extension() {
        let dir = TempDir::new("json-store-sibling");
        let dest = dir.join("a.flac");

        let one = unique_sibling(&dest);
        let two = unique_sibling(&dest);
        assert_ne!(one, two);
        assert_eq!(one.parent(), Some(dir.path()));
        assert_eq!(two.parent(), Some(dir.path()));
        assert_eq!(one.extension(), dest.extension());
        assert_eq!(two.extension(), dest.extension());
    }

    #[test]
    fn backup_is_a_hard_link_that_a_later_in_place_edit_cannot_reach() {
        let dir = TempDir::new("json-store-hardlink");
        let path = dir.join("data.json");
        let bak = dir.join("data.json.bak");
        save_atomic_bytes(&path, Some(&bak), b"one").unwrap();
        assert!(!bak.exists(), "nothing to back up on the first save");
        save_atomic_bytes(&path, Some(&bak), b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert_eq!(fs::read(&bak).unwrap(), b"one");

        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let live = fs::metadata(&path).unwrap();
            let backup = fs::metadata(&bak).unwrap();
            assert_ne!(live.ino(), backup.ino(), "the backup is the previous inode");
        }

        // Editing the live file in place (an editor, a crash mid-write) leaves the backup alone.
        fs::write(&path, b"garbage").unwrap();
        assert_eq!(fs::read(&bak).unwrap(), b"one");
    }

    #[test]
    fn load_recovers_from_the_backup_when_the_primary_is_missing_or_corrupt() {
        let dir = TempDir::new("json-store-recover");
        let path = dir.join("data.json");
        let bak = dir.join("data.json.bak");
        let corrupt = dir.join("data.json.corrupt");
        let parse = |bytes: &[u8]| serde_json::from_slice::<Value>(bytes).ok();
        fs::write(&bak, br#"{"value":7}"#).unwrap();

        // Missing primary (not just a damaged one): the backup is restored as the live file.
        match load_with_backup(&path, &bak, &corrupt, parse) {
            LoadStatus::Restored(v) => assert_eq!(v["value"], 7),
            _ => panic!("missing primary must recover from the backup"),
        }
        assert_eq!(fs::read(&path).unwrap(), br#"{"value":7}"#);

        // Corrupt primary: kept aside, backup wins.
        fs::write(&path, b"{oops").unwrap();
        match load_with_backup(&path, &bak, &corrupt, parse) {
            LoadStatus::Restored(v) => assert_eq!(v["value"], 7),
            _ => panic!("corrupt primary must recover from the backup"),
        }
        assert_eq!(fs::read(&corrupt).unwrap(), b"{oops");
        assert_eq!(fs::read(&path).unwrap(), br#"{"value":7}"#);

        // No backup and nothing parseable.
        fs::remove_file(&bak).unwrap();
        fs::write(&path, b"{oops").unwrap();
        assert!(matches!(
            load_with_backup(&path, &bak, &corrupt, parse),
            LoadStatus::Corrupt
        ));
        fs::remove_file(&path).unwrap();
        assert!(matches!(
            load_with_backup(&path, &bak, &corrupt, parse),
            LoadStatus::Missing
        ));
    }

    #[test]
    fn load_with_backup_locked_fast_paths_a_valid_primary_without_the_lock() {
        let dir = TempDir::new("json-store-locked");
        let path = dir.join("data.json");
        let bak = dir.join("data.json.bak");
        let corrupt = dir.join("data.json.corrupt");
        let lock = Mutex::new(());
        fs::write(&path, b"good").unwrap();

        // Parsing a valid primary happens before any lock is taken.
        let status = load_with_backup_locked(&path, &bak, &corrupt, &lock, |bytes| {
            assert!(
                lock.try_lock().is_ok(),
                "a valid primary must not take the write lock"
            );
            Some(bytes.to_vec())
        });
        assert!(matches!(status, LoadStatus::Ok(ref v) if v == b"good"));

        // Corrupt primary + a good backup: recovery under the lock reports Restored and rewrites it.
        fs::write(&path, b"bad").unwrap();
        fs::write(&bak, b"good").unwrap();
        let parse = |bytes: &[u8]| (bytes == b"good").then(|| bytes.to_vec());
        let status = load_with_backup_locked(&path, &bak, &corrupt, &lock, parse);
        assert!(matches!(status, LoadStatus::Restored(ref v) if v == b"good"));
        assert_eq!(fs::read(&path).unwrap(), b"good");
        assert_eq!(fs::read(&corrupt).unwrap(), b"bad");
    }

    #[test]
    fn streaming_load_with_backup_reader_fast_paths_and_restores() {
        use std::io::Read;

        let dir = TempDir::new("json-store-stream");
        let path = dir.join("data.json");
        let bak = dir.join("data.json.bak");
        let corrupt = dir.join("data.json.corrupt");
        let lock = Mutex::new(());
        let parse_good = |mut r: BufReader<File>| {
            let mut buf = Vec::new();
            r.read_to_end(&mut buf).ok()?;
            (buf == b"good").then_some(buf)
        };

        fs::write(&path, b"good").unwrap();
        let status = load_with_backup_reader_locked(&path, &bak, &corrupt, &lock, |mut r| {
            assert!(
                lock.try_lock().is_ok(),
                "a valid primary must be read without holding the write lock"
            );
            let mut buf = Vec::new();
            r.read_to_end(&mut buf).ok()?;
            Some(buf)
        });
        assert!(matches!(status, LoadStatus::Ok(ref v) if v == b"good"));

        fs::write(&path, b"bad").unwrap();
        fs::write(&bak, b"good").unwrap();
        let status = load_with_backup_reader_locked(&path, &bak, &corrupt, &lock, parse_good);
        assert!(matches!(status, LoadStatus::Restored(ref v) if v == b"good"));
        assert_eq!(fs::read(&path).unwrap(), b"good");
        assert_eq!(fs::read(&corrupt).unwrap(), b"bad");
    }

    #[test]
    fn save_atomic_writer_cleans_up_temp_on_error() {
        let dir = TempDir::new("json-store-stream-err");
        let path = dir.join("data.json");
        let bak = dir.join("data.json.bak");
        save_atomic_writer(&path, Some(&bak), |w| w.write_all(b"old")).unwrap();

        let err = save_atomic_writer(&path, Some(&bak), |w| {
            w.write_all(b"partial")?;
            Err(std::io::Error::other("boom"))
        });
        assert!(err.is_err());
        assert_eq!(fs::read(&path).unwrap(), b"old");
        assert!(!bak.exists());
        let strays = fs::read_dir(dir.path())
            .unwrap()
            .filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().contains(".tmp"))
            .count();
        assert_eq!(strays, 0);
    }
}
