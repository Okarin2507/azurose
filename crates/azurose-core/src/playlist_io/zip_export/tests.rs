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
