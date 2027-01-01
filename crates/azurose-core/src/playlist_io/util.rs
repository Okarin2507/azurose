//! Small helpers shared by the playlist and backup code.

use std::collections::HashSet;
use std::fs::{self, File};
use std::path::Path;

use super::PlaylistIoError;

pub(crate) fn write_file_direct_or_cleanup(
    dest: &Path,
    write_fn: impl FnOnce(File) -> Result<(), PlaylistIoError>,
) -> Result<(), PlaylistIoError> {
    let dest_fs = crate::paths::os_fs_path(dest);
    let file = File::create(dest_fs.as_ref())?;
    if let Err(err) = write_fn(file) {
        let _ = fs::remove_file(dest_fs.as_ref());
        return Err(err);
    }
    Ok(())
}

/// Allocates a free positive playlist ID starting at `wanted.max(1)` without colliding with `used`.
pub fn claim_next_id(used: &mut HashSet<i64>, wanted: i64) -> i64 {
    let mut id = wanted.max(1);
    while !used.insert(id) {
        id = id.checked_add(1).unwrap_or(1);
    }
    id
}

pub(crate) fn dedupe_preserving_order(iter: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in iter {
        if seen.insert(item.clone()) {
            out.push(item);
        }
    }
    out
}
