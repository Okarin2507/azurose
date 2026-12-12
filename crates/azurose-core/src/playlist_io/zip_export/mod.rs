//! ZIP container writing for backup bundles (`BackupBundle` semantics live in `crate::backup`).

use std::collections::HashSet;
use std::io::Write;

use crate::zip_archive::ZipWriter;

use super::cover_names::{
    BackupBundle, BackupListenFile, is_android_cover_filename, is_content_cover_filename,
};
use super::{FILE_COLLECTIONS, FILE_SETTINGS, FILE_STATS, PlaylistIoError};

/// Writes a backup bundle as an Azurose ZIP archive.
pub fn write_backup_zip<W: Write>(writer: W, bundle: &BackupBundle) -> Result<W, PlaylistIoError> {
    let mut zip = ZipWriter::new(writer);
    if let Some(collections) = &bundle.collections_json {
        zip.add_deflated(FILE_COLLECTIONS, collections.as_bytes())?;
    }
    if let Some(stats) = &bundle.stats_json {
        zip.add_deflated(FILE_STATS, stats.as_bytes())?;
    }
    if let Some(settings) = &bundle.settings_json {
        zip.add_deflated(FILE_SETTINGS, settings.as_bytes())?;
    }
    let mut seen_covers = HashSet::new();
    for cover in &bundle.playlist_covers {
        if !(is_android_cover_filename(&cover.name) || is_content_cover_filename(&cover.name)) {
            return Err(PlaylistIoError::InvalidCover {
                name: cover.name.clone(),
                reason: "cover name is not Android-compatible (expected native_pl_* or c_<24 hex>.<ext>)",
            });
        }
        if seen_covers.insert(cover.name.clone()) {
            zip.add_stored(&format!("covers/{}", cover.name), &cover.bytes)?;
        }
    }
    let mut seen_listens = HashSet::new();
    for listen in &bundle.listen_files {
        if !BackupListenFile::is_valid_name(&listen.name) {
            return Err(PlaylistIoError::InvalidJson {
                file: "listens/",
                message: format!("unexpected history file name '{}'", listen.name),
            });
        }
        if seen_listens.insert(listen.name.clone()) {
            zip.add_deflated(&format!("listens/{}", listen.name), &listen.bytes)?;
        }
    }
    Ok(zip.finish()?)
}


#[cfg(test)]
mod tests;
