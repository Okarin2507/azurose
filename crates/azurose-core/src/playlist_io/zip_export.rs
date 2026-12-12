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
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::playlist_io::read_backup_zip;

    const CONTENT_COVER: &str = "c_abababababababababababab.png";
    const COLLECTIONS: &str = r#"{"liked":[],"playlists":[{"id":1,"name":"Mix","coverArt":"covers/c_abababababababababababab.png","trackIds":[]}],"smart":null}"#;

    fn bundle_with(
        playlist_covers: Vec<crate::playlist_io::BackupCoverFile>,
        listen_files: Vec<BackupListenFile>,
    ) -> BackupBundle {
        BackupBundle {
            collections_json: Some(COLLECTIONS.to_owned()),
            stats_json: None,
            settings_json: None,
            playlist_covers,
            listen_files,
        }
    }

    #[test]
    fn round_trip_preserves_content_and_legacy_covers_and_listens() {
        let original = bundle_with(
            vec![
                crate::playlist_io::BackupCoverFile {
                    name: "native_pl_c_bfb699419e76ebbb2dd40cc4.png".to_owned(),
                    bytes: vec![0x89, b'P', b'N', b'G', 0],
                },
                crate::playlist_io::BackupCoverFile {
                    name: CONTENT_COVER.to_owned(),
                    bytes: vec![0x89, b'P', b'N', b'G', 1],
                },
            ],
            vec![
                BackupListenFile {
                    name: "2025.jsonl".to_owned(),
                    bytes: b"{\"track\":\"a\"}\n".to_vec(),
                },
                BackupListenFile {
                    name: "2026.jsonl".to_owned(),
                    bytes: b"{\"track\":\"b\"}\n{\"track\":\"c\"}\n".to_vec(),
                },
            ],
        );
        let zip = write_backup_zip(Cursor::new(Vec::new()), &original)
            .expect("write zip")
            .into_inner();
        let back = read_backup_zip(Cursor::new(zip)).expect("re-read zip");
        assert_eq!(back.playlist_covers, original.playlist_covers);
        assert_eq!(back.listen_files, original.listen_files);
    }

    #[test]
    fn rejects_an_invalid_cover_name() {
        let bundle = bundle_with(
            vec![crate::playlist_io::BackupCoverFile {
                name: "c_short.png".to_owned(),
                bytes: vec![1],
            }],
            Vec::new(),
        );
        let err = write_backup_zip(Cursor::new(Vec::new()), &bundle).unwrap_err();
        assert!(
            matches!(err, PlaylistIoError::InvalidCover { ref name, .. } if name == "c_short.png"),
            "{err:?}"
        );
    }

    #[test]
    fn rejects_an_invalid_listen_name() {
        let bundle = bundle_with(
            Vec::new(),
            vec![BackupListenFile {
                name: "notes.jsonl".to_owned(),
                bytes: vec![1],
            }],
        );
        let err = write_backup_zip(Cursor::new(Vec::new()), &bundle).unwrap_err();
        assert!(
            matches!(err, PlaylistIoError::InvalidJson { file: "listens/", .. }),
            "{err:?}"
        );
    }
}
