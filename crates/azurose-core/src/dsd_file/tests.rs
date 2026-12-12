use super::fixtures::{dff, dsf, id3_tag};
use super::*;
use std::io::Cursor;

fn probe_bytes(b: &[u8]) -> Result<DsdFileInfo, DsdFileError> {
    probe(&mut Cursor::new(b))
}

#[test]
fn dsf_without_id3() {
    // 3 block groups of 4096 bytes per channel; the last one is partly padding.
    let samples = 2 * 4096 * 8 + 1000;
    let b = dsf(2_822_400, 2, samples, 4096, 3, None);
    let info = probe_bytes(&b).unwrap();
    assert_eq!(
        info,
        DsdFileInfo {
            container: DsdContainer::Dsf,
            dsd_rate: 2_822_400,
            channels: 2,
            samples_per_channel: samples,
            data_offset: 92,
            data_len: 3 * 4096 * 2,
            block_size_per_channel: 4096,
            lsb_first: true,
            id3: None,
            dff_title: None,
            dff_artist: None,
        }
    );
    assert!((info.duration_secs() - samples as f64 / 2_822_400.0).abs() < 1e-12);
    assert_eq!(read_id3_blob(&mut Cursor::new(&b), &info), None);
}

#[test]
fn dsf_with_id3() {
    let tag = id3_tag("Song", "Band", None);
    let b = dsf(5_644_800, 1, 4096 * 8, 4096, 1, Some(&tag));
    let info = probe_bytes(&b).unwrap();
    assert_eq!(info.dsd_rate, 5_644_800);
    assert_eq!(info.channels, 1);
    assert_eq!(info.data_offset, 92);
    assert_eq!(info.data_len, 4096);
    let id3_at = 92 + 4096;
    assert_eq!(info.id3, Some((id3_at, tag.len() as u64)));
    assert_eq!(read_id3_blob(&mut Cursor::new(&b), &info).unwrap(), tag);
}

#[test]
fn dsf_msb_first_and_unsupported_format() {
    let mut b = dsf(2_822_400, 2, 8, 4096, 1, None);
    b[28 + 32..28 + 36].copy_from_slice(&8u32.to_le_bytes());
    assert!(!probe_bytes(&b).unwrap().lsb_first);
    b[28 + 16..28 + 20].copy_from_slice(&1u32.to_le_bytes());
    assert!(matches!(probe_bytes(&b), Err(DsdFileError::Unsupported(_))));
}

#[test]
fn dsf_truncated_data_is_clamped_and_header_truncation_errors() {
    let b = dsf(2_822_400, 2, 4 * 4096 * 8, 4096, 4, None);
    // Cut 100 bytes into the second block group: only the first, whole group is kept.
    let cut = &b[..92 + 2 * 4096 + 100];
    let info = probe_bytes(cut).unwrap();
    assert_eq!(info.data_len, 2 * 4096);
    assert_eq!(info.samples_per_channel, 4096 * 8);
    for len in [10, 40, 85] {
        assert!(
            matches!(probe_bytes(&b[..len]), Err(DsdFileError::Truncated)),
            "{len}"
        );
    }
}

#[test]
fn dsf_garbage_sizes_never_panic() {
    let tag = id3_tag("T", "A", None);
    let base = dsf(2_822_400, 2, 4096 * 8, 4096, 1, Some(&tag));
    // Corrupt every 8-byte header field with all-ones and with zero.
    for off in (4..92).step_by(4) {
        for fill in [0x00u8, 0xff] {
            let mut b = base.clone();
            b[off..off + 4].fill(fill);
            if let Ok(info) = probe_bytes(&b) {
                let _ = read_id3_blob(&mut Cursor::new(&b), &info);
                let _ = info.duration_secs();
            }
        }
    }
}

#[test]
fn dff_without_id3() {
    let b = dff(2_822_400, 2, b"DSD ", 1000, None, None);
    let info = probe_bytes(&b).unwrap();
    assert_eq!(info.container, DsdContainer::Dff);
    assert_eq!(info.dsd_rate, 2_822_400);
    assert_eq!(info.channels, 2);
    assert_eq!(info.data_len, 1000);
    assert_eq!(info.samples_per_channel, 1000 / 2 * 8);
    assert_eq!(
        &b[info.data_offset as usize - 12..info.data_offset as usize - 8],
        b"DSD "
    );
    assert_eq!(b[info.data_offset as usize], 0);
    assert_eq!(b[info.data_offset as usize + 999], (999 % 256) as u8);
    assert_eq!(info.block_size_per_channel, 0);
    assert!(!info.lsb_first);
    assert_eq!(info.id3, None);
    assert_eq!(info.dff_title, None);
    assert_eq!(info.dff_artist, None);
    assert!((info.duration_secs() - 4000.0 / 2_822_400.0).abs() < 1e-12);
}

#[test]
fn dff_with_id3_and_diin() {
    let tag = id3_tag("Song", "Band", Some("Album"));
    let b = dff(
        11_289_600,
        2,
        b"DSD ",
        64,
        Some(&tag),
        Some(("Dff Title", "Dff Artist")),
    );
    let info = probe_bytes(&b).unwrap();
    assert_eq!(info.dsd_rate, 11_289_600);
    assert_eq!(info.data_len, 64);
    assert_eq!(info.dff_title.as_deref(), Some("Dff Title"));
    assert_eq!(info.dff_artist.as_deref(), Some("Dff Artist"));
    let (off, len) = info.id3.unwrap();
    assert_eq!(len, tag.len() as u64);
    assert_eq!(&b[off as usize..off as usize + 3], b"ID3");
    assert_eq!(read_id3_blob(&mut Cursor::new(&b), &info).unwrap(), tag);
}

#[test]
fn dff_dst_is_rejected() {
    let b = dff(2_822_400, 2, b"DST ", 100, None, None);
    assert!(matches!(probe_bytes(&b), Err(DsdFileError::Unsupported(_))));
}

#[test]
fn dff_truncated_inputs_error_or_clamp() {
    let b = dff(2_822_400, 2, b"DSD ", 1000, None, None);
    assert!(matches!(probe_bytes(&b[..2]), Err(DsdFileError::NotDsd)));
    assert!(matches!(
        probe_bytes(&b[..10]),
        Err(DsdFileError::Truncated)
    ));
    // Cut inside PROP: no sound data chunk.
    assert!(probe_bytes(&b[..60]).is_err());
    // Cut inside the sound data: clamped.
    let data_offset = probe_bytes(&b).unwrap().data_offset as usize;
    let info = probe_bytes(&b[..data_offset + 100]).unwrap();
    assert_eq!(info.data_len, 100);
    for len in 0..b.len() {
        let _ = probe_bytes(&b[..len]);
    }
}

#[test]
fn garbage_is_not_dsd() {
    assert!(matches!(
        probe_bytes(b"fLaC\0\0\0\0"),
        Err(DsdFileError::NotDsd)
    ));
    assert!(matches!(probe_bytes(b""), Err(DsdFileError::NotDsd)));
    let mut b = dff(2_822_400, 2, b"DSD ", 10, None, None);
    b[12..16].copy_from_slice(b"AIFF");
    assert!(matches!(probe_bytes(&b), Err(DsdFileError::NotDsd)));
}

#[test]
fn id3_blob_is_refused_when_huge_or_not_id3() {
    let tag = id3_tag("T", "A", None);
    let b = dsf(2_822_400, 1, 8, 4096, 1, Some(&tag));
    let mut info = probe_bytes(&b).unwrap();
    let (off, _) = info.id3.unwrap();
    info.id3 = Some((off + 1, 20));
    assert_eq!(
        read_id3_blob(&mut Cursor::new(&b), &info),
        None,
        "not at an ID3 header"
    );
    // A header claiming a > 16 MiB tag in a container that is that large.
    let mut big = tag.clone();
    big[6..10].copy_from_slice(&[0x08, 0x00, 0x00, 0x00]);
    let b = dsf(2_822_400, 1, 8, 4096, 1, Some(&big));
    let mut info = probe_bytes(&b).unwrap();
    info.id3 = info.id3.map(|(o, _)| (o, MAX_ID3_BYTES + 100));
    assert_eq!(read_id3_blob(&mut Cursor::new(&b), &info), None);
}
