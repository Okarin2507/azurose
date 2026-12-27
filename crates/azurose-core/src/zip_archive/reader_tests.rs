use std::io::Cursor;

use super::*;
use crate::playlist_io::PlaylistIoError;
use crate::playlist_io::zip_read::validate_and_split_entry_path;
use crate::zip_archive::{ZipError, ZipWriter};

fn stored_archive(name: &str, data: &[u8]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Vec::new());
    writer.add_stored(name, data).unwrap();
    writer.finish().unwrap()
}

fn patch_all(bytes: &mut [u8], from: &[u8], to: &[u8]) {
    assert_eq!(from.len(), to.len());
    let mut patched = 0usize;
    for i in 0..=bytes.len() - from.len() {
        if &bytes[i..i + from.len()] == from {
            bytes[i..i + from.len()].copy_from_slice(to);
            patched += 1;
        }
    }
    assert!(patched > 0, "pattern not found in archive");
}

#[test]
fn round_trip_stored_and_deflated_entries() {
    let mut writer = ZipWriter::new(Vec::new());
    writer.add_stored("a.txt", b"hello").unwrap();
    writer.add_deflated("dir/b.bin", &[7u8; 5000]).unwrap();
    let bytes = writer.finish().unwrap();
    let mut reader = ZipReader::open(Cursor::new(bytes), 16).unwrap();
    let entries = reader.entries().to_vec();
    assert_eq!(entries.len(), 2);
    let first = reader
        .read_entry_bounded(&entries[0], 1 << 20, u64::MAX, u64::MAX)
        .unwrap();
    assert_eq!(first, b"hello");
    let second = reader
        .read_entry_bounded(&entries[1], 1 << 20, u64::MAX, u64::MAX)
        .unwrap();
    assert_eq!(second, vec![7u8; 5000]);
}

#[test]
fn crc_mismatch_is_rejected() {
    let mut bytes = stored_archive("data.bin", b"hello world hello world");
    let at = bytes
        .windows(5)
        .position(|w| w == b"hello")
        .expect("payload present");
    bytes[at] ^= 0xFF;
    let mut reader = ZipReader::open(Cursor::new(bytes), 16).unwrap();
    let entry = reader.entries()[0].clone();
    let err = reader
        .read_entry_bounded(&entry, 1 << 20, u64::MAX, u64::MAX)
        .unwrap_err();
    assert!(
        matches!(err, ZipError::CrcMismatch { .. }),
        "expected CRC mismatch, got {err:?}"
    );
}

#[test]
fn traversal_and_absolute_entry_names_are_rejected() {
    for (placeholder, crafted) in [
        ("ZZevilZZZZZ", "../evil.txt"),
        ("ZZabsZZZZZZZZ", "/abs/evil.txt"),
    ] {
        let mut bytes = stored_archive(placeholder, b"x");
        patch_all(&mut bytes, placeholder.as_bytes(), crafted.as_bytes());
        let reader = ZipReader::open(Cursor::new(bytes), 16).unwrap();
        assert_eq!(reader.entries()[0].raw_name, crafted);
        let err = validate_and_split_entry_path(crafted).unwrap_err();
        assert!(
            matches!(err, PlaylistIoError::Zip(ZipError::PathTraversal(_))),
            "expected path traversal rejection for {crafted:?}, got {err:?}"
        );
    }
    // A NUL byte in a central-directory name is rejected by the reader itself.
    let mut bytes = stored_archive("evilname.txt", b"x");
    patch_all(&mut bytes, b"evilname.txt", b"\0vilname.txt");
    let err = ZipReader::open(Cursor::new(bytes), 16)
        .err()
        .expect("NUL entry name must be rejected");
    assert!(matches!(err, ZipError::PathTraversal(_)), "got {err:?}");
}

#[test]
fn encrypted_entry_in_central_directory_is_rejected() {
    let mut bytes = stored_archive("secret.txt", b"classified");
    // Set general-purpose bit 0 (encrypted) directly in the central directory header.
    let cd_pos = bytes
        .windows(4)
        .position(|w| w == [0x50, 0x4b, 0x01, 0x02])
        .expect("central directory signature");
    bytes[cd_pos + 8] |= FLAG_ENCRYPTED as u8;
    let mut reader = ZipReader::open(Cursor::new(bytes), 16).unwrap();
    let entry = reader.entries()[0].clone();
    assert_ne!(entry.flags & FLAG_ENCRYPTED, 0);
    let err = reader
        .read_entry_bounded(&entry, 1 << 20, u64::MAX, u64::MAX)
        .unwrap_err();
    assert!(
        matches!(err, ZipError::EncryptedEntry { .. }),
        "expected encrypted rejection, got {err:?}"
    );
}

#[test]
fn compression_ratio_bomb_is_rejected_both_declared_and_streaming() {
    let mut writer = ZipWriter::new(Vec::new());
    writer.add_deflated("zeros.bin", &vec![0u8; 100_000]).unwrap();
    let bytes = writer.finish().unwrap();

    // 1. Declared-size check rejects immediately.
    let mut reader = ZipReader::open(Cursor::new(bytes.clone()), 16).unwrap();
    let entry = reader.entries()[0].clone();
    let err = reader
        .read_entry_bounded(&entry, 10_000_000, 1024, 10)
        .unwrap_err();
    assert!(
        matches!(err, ZipError::ZipBomb { .. }),
        "expected declared zip-bomb rejection, got {err:?}"
    );

    // 2. Streaming check catches a header that lies about uncompressed_size.
    let mut forged = bytes;
    let cd_pos = forged
        .windows(4)
        .position(|w| w == [0x50, 0x4b, 0x01, 0x02])
        .expect("central directory signature");
    forged[cd_pos + 24..cd_pos + 28].copy_from_slice(&512u32.to_le_bytes());
    let mut reader = ZipReader::open(Cursor::new(forged), 16).unwrap();
    let entry = reader.entries()[0].clone();
    let err = reader
        .read_entry_bounded(&entry, 10_000_000, 1024, 10)
        .unwrap_err();
    assert!(
        matches!(err, ZipError::ZipBomb { .. }),
        "expected streaming zip-bomb rejection, got {err:?}"
    );
}

#[test]
fn zip64_eocd_and_locator_round_trip() {
    let mut bytes = stored_archive("note.txt", b"zip64-ok");
    let eocd_pos = bytes
        .windows(4)
        .rposition(|w| w == [0x50, 0x4b, 0x05, 0x06])
        .expect("EOCD signature");
    let cd_entries = u16::from_le_bytes([bytes[eocd_pos + 10], bytes[eocd_pos + 11]]) as u64;
    let cd_size = u32::from_le_bytes(bytes[eocd_pos + 12..eocd_pos + 16].try_into().unwrap()) as u64;
    let cd_offset = u32::from_le_bytes(bytes[eocd_pos + 16..eocd_pos + 20].try_into().unwrap()) as u64;
    let eocd_tail = bytes.split_off(eocd_pos);

    // Insert a ZIP64 EOCD + ZIP64 EOCD Locator right before the standard EOCD with 0xFFFF/0xFFFFFFFF sentinels.
    let z64_eocd_off = bytes.len() as u64;
    bytes.extend_from_slice(&0x0606_4b50u32.to_le_bytes()); // ZIP64 EOCD sig
    bytes.extend_from_slice(&44u64.to_le_bytes()); // remaining size
    bytes.extend_from_slice(&45u16.to_le_bytes()); // version made by
    bytes.extend_from_slice(&45u16.to_le_bytes()); // version needed
    bytes.extend_from_slice(&0u32.to_le_bytes()); // disk
    bytes.extend_from_slice(&0u32.to_le_bytes()); // cd disk
    bytes.extend_from_slice(&cd_entries.to_le_bytes());
    bytes.extend_from_slice(&cd_entries.to_le_bytes());
    bytes.extend_from_slice(&cd_size.to_le_bytes());
    bytes.extend_from_slice(&cd_offset.to_le_bytes());

    // ZIP64 EOCD Locator (20 bytes)
    bytes.extend_from_slice(&0x0706_4b50u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&z64_eocd_off.to_le_bytes());
    bytes.extend_from_slice(&1u32.to_le_bytes());

    // Standard EOCD with ZIP64 sentinels
    let mut eocd = eocd_tail;
    eocd[8..10].copy_from_slice(&0xFFFFu16.to_le_bytes());
    eocd[10..12].copy_from_slice(&0xFFFFu16.to_le_bytes());
    eocd[12..16].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
    eocd[16..20].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
    bytes.extend_from_slice(&eocd);

    let mut reader = ZipReader::open(Cursor::new(bytes), 16).unwrap();
    let entry = reader.entries()[0].clone();
    let data = reader
        .read_entry_bounded(&entry, 1024, u64::MAX, u64::MAX)
        .unwrap();
    assert_eq!(data, b"zip64-ok");
}
