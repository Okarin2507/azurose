use std::io::Cursor;

use super::*;
use crate::zip_archive::ZipWriter;

const COLLECTIONS: &str = r#"{"liked":[],"playlists":[],"smart":null}"#;

fn zip_with(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in entries {
        zip.add_deflated(name, data).expect("deflate entry");
    }
    zip.finish().expect("finish zip").into_inner()
}

/// Rewrites the declared uncompressed size of one central-directory entry, so a tiny archive
/// can exercise the size budgets without allocating the bytes.
fn forge_central_uncompressed_size(zip: &mut [u8], index: usize, size: u32) {
    let eocd = zip
        .windows(4)
        .rposition(|w| w == [0x50, 0x4b, 0x05, 0x06])
        .expect("EOCD");
    let count = u16::from_le_bytes([zip[eocd + 10], zip[eocd + 11]]) as usize;
    assert!(index < count, "entry {index} of {count}");
    let mut pos =
        u32::from_le_bytes(zip[eocd + 16..eocd + 20].try_into().unwrap()) as usize;
    for i in 0..count {
        assert_eq!(&zip[pos..pos + 4], &[0x50, 0x4b, 0x01, 0x02]);
        let name_len = u16::from_le_bytes([zip[pos + 28], zip[pos + 29]]) as usize;
        let extra_len = u16::from_le_bytes([zip[pos + 30], zip[pos + 31]]) as usize;
        let comment_len = u16::from_le_bytes([zip[pos + 32], zip[pos + 33]]) as usize;
        if i == index {
            zip[pos + 24..pos + 28].copy_from_slice(&size.to_le_bytes());
            return;
        }
        pos += 46 + name_len + extra_len + comment_len;
    }
}

fn expect_too_large(err: PlaylistIoError) -> (&'static str, String) {
    match err {
        PlaylistIoError::TooLarge { what, limit } => (what, limit),
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn reads_listen_files_at_depth_two_and_three() {
    let zip = zip_with(&[
        (FILE_COLLECTIONS, COLLECTIONS.as_bytes()),
        ("listens/2025.jsonl", b"{\"year\":2025}\n"),
        ("backup/listens/2026.jsonl", b"{\"year\":2026}\n"),
    ]);
    let bundle = read_backup_zip(Cursor::new(zip)).unwrap();
    let got: Vec<_> = bundle
        .listen_files
        .into_iter()
        .map(|f| (f.name, f.bytes))
        .collect();
    assert_eq!(
        got,
        vec![
            ("2025.jsonl".to_owned(), b"{\"year\":2025}\n".to_vec()),
            ("2026.jsonl".to_owned(), b"{\"year\":2026}\n".to_vec()),
        ]
    );
}

#[test]
fn ignores_invalid_listen_names() {
    let zip = zip_with(&[
        (FILE_COLLECTIONS, COLLECTIONS.as_bytes()),
        ("listens/notes.jsonl", b"x"),
        ("listens/1234567.jsonl", b"x"),
        ("listens/.jsonl", b"x"),
        ("listens/2025.JSONL", b"x"),
        ("listens/2025.jsonl.bak", b"x"),
        ("listens/2025.jpg", b"x"),
    ]);
    let bundle = read_backup_zip(Cursor::new(zip)).unwrap();
    assert!(bundle.listen_files.is_empty(), "{:?}", bundle.listen_files);
}

#[test]
fn duplicate_listen_names_keep_the_first_entry() {
    let zip = zip_with(&[
        (FILE_COLLECTIONS, COLLECTIONS.as_bytes()),
        ("listens/2025.jsonl", b"first"),
        ("nested/listens/2025.jsonl", b"second"),
        ("listens/2026.jsonl", b"other"),
    ]);
    let bundle = read_backup_zip(Cursor::new(zip)).unwrap();
    let got: Vec<_> = bundle
        .listen_files
        .into_iter()
        .map(|f| (f.name, f.bytes))
        .collect();
    assert_eq!(
        got,
        vec![
            ("2025.jsonl".to_owned(), b"first".to_vec()),
            ("2026.jsonl".to_owned(), b"other".to_vec()),
        ]
    );
}

#[test]
fn rejects_a_listen_file_over_the_per_file_budget() {
    let mut zip = zip_with(&[
        (FILE_COLLECTIONS, COLLECTIONS.as_bytes()),
        ("listens/2025.jsonl", b"x"),
    ]);
    forge_central_uncompressed_size(
        &mut zip,
        1,
        (MAX_BACKUP_LISTEN_FILE_BYTES + 1) as u32,
    );
    let (what, limit) = expect_too_large(read_backup_zip(Cursor::new(zip)).unwrap_err());
    assert_eq!(what, "A listening-history file");
    assert_eq!(limit, "32 MiB");
}

#[test]
fn rejects_listens_over_the_total_budget() {
    let mut zip = zip_with(&[
        (FILE_COLLECTIONS, COLLECTIONS.as_bytes()),
        ("listens/2024.jsonl", b"x"),
        ("listens/2025.jsonl", b"y"),
    ]);
    // The first file is read for real; the second would push the history past 128 MiB.
    forge_central_uncompressed_size(
        &mut zip,
        2,
        (MAX_BACKUP_LISTENS_TOTAL_BYTES + 1) as u32,
    );
    let (what, limit) = expect_too_large(read_backup_zip(Cursor::new(zip)).unwrap_err());
    assert_eq!(what, "The listening history");
    assert_eq!(limit, "128 MiB");
}

#[test]
fn rejects_more_listen_files_than_the_count_budget() {
    let names: Vec<String> = (0..=MAX_BACKUP_LISTEN_FILES)
        .map(|i| format!("listens/{}.jsonl", 1000 + i))
        .collect();
    let mut entries: Vec<(&str, &[u8])> = vec![(FILE_COLLECTIONS, COLLECTIONS.as_bytes())];
    entries.extend(names.iter().map(|n| (n.as_str(), b"x".as_slice())));
    let zip = zip_with(&entries);
    let (what, limit) = expect_too_large(read_backup_zip(Cursor::new(zip)).unwrap_err());
    assert_eq!(what, "The listening history");
    assert_eq!(limit, "200 files");
}

#[test]
fn inspect_counts_listen_files_without_reading_them() {
    let zip = zip_with(&[
        (FILE_COLLECTIONS, COLLECTIONS.as_bytes()),
        ("listens/2025.jsonl", b"x"),
        ("nested/listens/2026.jsonl", b"y"),
        ("listens/2025.jsonl", b"duplicate"),
    ]);
    let summary = inspect_backup_zip(Cursor::new(zip)).unwrap();
    assert_eq!(summary.listen_files, 2);
    assert!(summary.has_collections);
    assert!(!summary.is_single_playlist_export);
}

#[test]
fn listen_name_validation_matches_android() {
    for ok in ["1.jsonl", "2025.jsonl", "123456.jsonl"] {
        assert!(BackupListenFile::is_valid_name(ok), "{ok}");
    }
    for bad in [
        "",
        ".jsonl",
        "2025.jpg",
        "2025.jsonl.bak",
        "1234567.jsonl",
        "20a5.jsonl",
        "2025.JSONL",
        "a/2025.jsonl",
        "../2025.jsonl",
    ] {
        assert!(!BackupListenFile::is_valid_name(bad), "{bad}");
    }
}
