use std::io::{Read, Seek, SeekFrom};

use flate2::read::DeflateDecoder;

use super::zip64::{find_eocd_offset, parse_eocd_and_zip64, resolve_entry_sizes};
use super::{
    CENTRAL_DIR_HEADER_SIG, FLAG_ENCRYPTED, FLAG_UTF8, LOCAL_FILE_HEADER_SIG, METHOD_DEFLATED,
    METHOD_STORED, ZipEntryInfo, ZipError,
};

const MAX_CENTRAL_DIR_BYTES: u64 = 128 * 1024 * 1024;
const STREAM_CHUNK_BYTES: usize = 8192;

/// Bounded PKWARE ZIP reader driven by the Central Directory so data-descriptor entries
/// (written by Java's `ZipOutputStream`) and ZIP64 archives work accurately.
pub(crate) struct ZipReader<R: Read + Seek> {
    reader: R,
    archive_len: u64,
    cd_offset: u64,
    entries: Vec<ZipEntryInfo>,
}

impl<R: Read + Seek> ZipReader<R> {
    pub(crate) fn open(mut reader: R, max_entries: usize) -> Result<Self, ZipError> {
        let archive_len = reader.seek(SeekFrom::End(0))?;
        if archive_len < 22 {
            return Err(ZipError::InvalidArchive(
                "file is shorter than a ZIP end-of-central-directory record".to_owned(),
            ));
        }

        let tail_len = archive_len.min(22 + u16::MAX as u64) as usize;
        let tail_start = archive_len - tail_len as u64;
        reader.seek(SeekFrom::Start(tail_start))?;
        let mut tail = vec![0u8; tail_len];
        reader.read_exact(&mut tail)?;

        let eocd_rel = find_eocd_offset(&tail).ok_or_else(|| {
            ZipError::InvalidArchive("missing ZIP end-of-central-directory record".to_owned())
        })?;
        let eocd_abs = tail_start + eocd_rel as u64;
        let (total_entries, cd_size, cd_offset) =
            parse_eocd_and_zip64(&mut reader, &tail[eocd_rel..eocd_rel + 22], eocd_abs)?;

        if total_entries > max_entries as u64 {
            return Err(ZipError::TooManyEntries { limit: max_entries });
        }
        if cd_size > MAX_CENTRAL_DIR_BYTES {
            return Err(ZipError::InvalidArchive(
                "central directory exceeds 128 MiB limit".to_owned(),
            ));
        }
        if cd_offset
            .checked_add(cd_size)
            .is_none_or(|end| end > eocd_abs)
        {
            return Err(ZipError::InvalidArchive(
                "central directory extends past EOCD".to_owned(),
            ));
        }
        if total_entries.saturating_mul(46) > cd_size {
            return Err(ZipError::InvalidArchive(
                "truncated central directory entry".to_owned(),
            ));
        }

        reader.seek(SeekFrom::Start(cd_offset))?;
        let mut cd_buf = vec![0u8; cd_size as usize];
        reader.read_exact(&mut cd_buf)?;

        let mut entries = Vec::with_capacity(total_entries as usize);
        let mut pos = 0usize;
        for _ in 0..total_entries {
            if pos + 46 > cd_buf.len() {
                return Err(ZipError::InvalidArchive(
                    "truncated central directory entry".to_owned(),
                ));
            }
            let h = &cd_buf[pos..pos + 46];
            if u32::from_le_bytes([h[0], h[1], h[2], h[3]]) != CENTRAL_DIR_HEADER_SIG {
                return Err(ZipError::InvalidArchive(
                    "invalid central directory header signature".to_owned(),
                ));
            }
            let flags = u16::from_le_bytes([h[8], h[9]]);
            let method = u16::from_le_bytes([h[10], h[11]]);
            let crc32 = u32::from_le_bytes([h[16], h[17], h[18], h[19]]);
            let comp32 = u32::from_le_bytes([h[20], h[21], h[22], h[23]]);
            let uncomp32 = u32::from_le_bytes([h[24], h[25], h[26], h[27]]);
            let name_len = u16::from_le_bytes([h[28], h[29]]) as usize;
            let extra_len = u16::from_le_bytes([h[30], h[31]]) as usize;
            let comment_len = u16::from_le_bytes([h[32], h[33]]) as usize;
            let disk_start = u16::from_le_bytes([h[34], h[35]]);
            let local32 = u32::from_le_bytes([h[42], h[43], h[44], h[45]]);
            pos += 46;

            if disk_start != 0 {
                return Err(ZipError::InvalidArchive(
                    "multi-disk ZIP entries are not supported".to_owned(),
                ));
            }
            let var_len = name_len + extra_len + comment_len;
            if pos + var_len > cd_buf.len() {
                return Err(ZipError::InvalidArchive(
                    "central directory entry overflows directory bounds".to_owned(),
                ));
            }

            let name_bytes = &cd_buf[pos..pos + name_len];
            let extra_bytes = &cd_buf[pos + name_len..pos + name_len + extra_len];
            pos += var_len;

            if name_bytes.contains(&0) {
                return Err(ZipError::PathTraversal(
                    String::from_utf8_lossy(name_bytes).into_owned(),
                ));
            }
            let raw_name = if (flags & FLAG_UTF8) != 0 {
                std::str::from_utf8(name_bytes)
                    .map_err(|_| {
                        ZipError::InvalidArchive("entry name is not valid UTF-8".to_owned())
                    })?
                    .to_owned()
            } else {
                String::from_utf8_lossy(name_bytes).into_owned()
            };

            let (uncompressed_size, compressed_size, local_header_offset) =
                resolve_entry_sizes(uncomp32, comp32, local32, extra_bytes)?;

            if local_header_offset >= cd_offset {
                return Err(ZipError::InvalidArchive(format!(
                    "entry '{raw_name}' local header overlaps central directory"
                )));
            }

            let is_dir = raw_name.ends_with('/') || raw_name.ends_with('\\');
            entries.push(ZipEntryInfo {
                raw_name,
                method,
                flags,
                crc32,
                compressed_size,
                uncompressed_size,
                local_header_offset,
                is_dir,
            });
        }

        Ok(Self {
            reader,
            archive_len,
            cd_offset,
            entries,
        })
    }

    pub(crate) fn entries(&self) -> &[ZipEntryInfo] {
        &self.entries
    }

    fn locate_entry_data(&mut self, entry: &ZipEntryInfo) -> Result<(), ZipError> {
        if entry
            .local_header_offset
            .checked_add(30)
            .is_none_or(|end| end > self.cd_offset)
        {
            return Err(ZipError::InvalidArchive(format!(
                "local file header out of bounds for '{}'",
                entry.raw_name
            )));
        }
        self.reader
            .seek(SeekFrom::Start(entry.local_header_offset))?;
        let mut lfh = [0u8; 30];
        self.reader.read_exact(&mut lfh)?;
        if u32::from_le_bytes([lfh[0], lfh[1], lfh[2], lfh[3]]) != LOCAL_FILE_HEADER_SIG {
            return Err(ZipError::InvalidArchive(format!(
                "invalid local file header signature for '{}'",
                entry.raw_name
            )));
        }
        let local_name_len = u16::from_le_bytes([lfh[26], lfh[27]]) as u64;
        let local_extra_len = u16::from_le_bytes([lfh[28], lfh[29]]) as u64;
        let data_start = entry
            .local_header_offset
            .checked_add(30 + local_name_len + local_extra_len)
            .ok_or_else(|| ZipError::InvalidArchive("entry offset overflow".to_owned()))?;
        if data_start
            .checked_add(entry.compressed_size)
            .is_none_or(|end| end > self.cd_offset)
        {
            return Err(ZipError::InvalidArchive(format!(
                "entry '{}' compressed payload extends past central directory",
                entry.raw_name
            )));
        }
        self.reader.seek(SeekFrom::Start(data_start))?;
        Ok(())
    }

    pub(crate) fn read_entry_bounded(
        &mut self,
        entry: &ZipEntryInfo,
        max_bytes: usize,
        ratio_grace: u64,
        max_ratio: u64,
    ) -> Result<Vec<u8>, ZipError> {
        if (entry.flags & FLAG_ENCRYPTED) != 0 {
            return Err(ZipError::EncryptedEntry {
                name: entry.raw_name.clone(),
            });
        }
        if entry.uncompressed_size > max_bytes as u64 {
            return Err(ZipError::EntryTooLarge {
                name: entry.raw_name.clone(),
                limit: max_bytes,
            });
        }
        if entry.uncompressed_size > ratio_grace
            && entry.uncompressed_size > max_ratio.saturating_mul(entry.compressed_size.max(1))
        {
            return Err(ZipError::ZipBomb {
                name: entry.raw_name.clone(),
            });
        }

        match entry.method {
            METHOD_STORED => {
                if entry.compressed_size != entry.uncompressed_size {
                    return Err(ZipError::InvalidArchive(format!(
                        "stored entry '{}' has mismatched sizes",
                        entry.raw_name
                    )));
                }
                self.locate_entry_data(entry)?;
                let mut out = vec![0u8; entry.uncompressed_size as usize];
                self.reader.read_exact(&mut out)?;
                if crc32fast::hash(&out) != entry.crc32 {
                    return Err(ZipError::CrcMismatch {
                        name: entry.raw_name.clone(),
                    });
                }
                Ok(out)
            }
            METHOD_DEFLATED => {
                self.locate_entry_data(entry)?;
                let initial_cap = (entry.uncompressed_size as usize)
                    .min(max_bytes)
                    .min(1024 * 1024);
                let mut out = Vec::with_capacity(initial_cap);
                let limited = (&mut self.reader).take(entry.compressed_size);
                let mut decoder = DeflateDecoder::new(limited);
                let mut buf = [0u8; STREAM_CHUNK_BYTES];
                loop {
                    let n = decoder.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    if out.len() + n > max_bytes {
                        return Err(ZipError::EntryTooLarge {
                            name: entry.raw_name.clone(),
                            limit: max_bytes,
                        });
                    }
                    let next_len = (out.len() + n) as u64;
                    if next_len > entry.uncompressed_size {
                        return Err(ZipError::ZipBomb {
                            name: entry.raw_name.clone(),
                        });
                    }
                    if next_len > ratio_grace
                        && next_len > max_ratio.saturating_mul(decoder.total_in().max(1))
                    {
                        return Err(ZipError::ZipBomb {
                            name: entry.raw_name.clone(),
                        });
                    }
                    out.extend_from_slice(&buf[..n]);
                }
                if out.len() as u64 != entry.uncompressed_size {
                    return Err(ZipError::InvalidArchive(format!(
                        "entry '{}' uncompressed size mismatch",
                        entry.raw_name
                    )));
                }
                if crc32fast::hash(&out) != entry.crc32 {
                    return Err(ZipError::CrcMismatch {
                        name: entry.raw_name.clone(),
                    });
                }
                Ok(out)
            }
            other => Err(ZipError::UnsupportedCompression {
                name: entry.raw_name.clone(),
                method: other,
            }),
        }
    }

    pub(crate) fn drain_ignored_entry(
        &mut self,
        entry: &ZipEntryInfo,
        total_ignored: &mut u64,
        max_ignored: u64,
        ratio_grace: u64,
        max_ratio: u64,
    ) -> Result<(), ZipError> {
        if entry.uncompressed_size > max_ignored || entry.compressed_size > max_ignored {
            return Err(ZipError::ZipBomb {
                name: entry.raw_name.clone(),
            });
        }
        if entry.uncompressed_size > ratio_grace
            && entry.uncompressed_size > max_ratio.saturating_mul(entry.compressed_size.max(1))
        {
            return Err(ZipError::ZipBomb {
                name: entry.raw_name.clone(),
            });
        }
        if entry.compressed_size == 0 && entry.uncompressed_size == 0 {
            return Ok(());
        }

        self.locate_entry_data(entry)?;

        if (entry.flags & FLAG_ENCRYPTED) != 0
            || !matches!(entry.method, METHOD_STORED | METHOD_DEFLATED)
        {
            *total_ignored = total_ignored.saturating_add(entry.uncompressed_size);
            return check_ignored_totals(
                &entry.raw_name,
                *total_ignored,
                max_ignored,
                ratio_grace,
                max_ratio,
                self.archive_len,
            );
        }

        if entry.method == METHOD_STORED {
            if entry.compressed_size != entry.uncompressed_size {
                return Err(ZipError::InvalidArchive(format!(
                    "stored entry '{}' has mismatched sizes",
                    entry.raw_name
                )));
            }
            *total_ignored = total_ignored.saturating_add(entry.uncompressed_size);
            return check_ignored_totals(
                &entry.raw_name,
                *total_ignored,
                max_ignored,
                ratio_grace,
                max_ratio,
                self.archive_len,
            );
        }

        let limited = (&mut self.reader).take(entry.compressed_size);
        let mut decoder = DeflateDecoder::new(limited);
        let mut buf = [0u8; STREAM_CHUNK_BYTES];
        let mut entry_out = 0u64;
        loop {
            let n = decoder.read(&mut buf)?;
            if n == 0 {
                break;
            }
            entry_out = entry_out.saturating_add(n as u64);
            *total_ignored = total_ignored.saturating_add(n as u64);
            if entry_out > ratio_grace
                && entry_out > max_ratio.saturating_mul(decoder.total_in().max(1))
            {
                return Err(ZipError::ZipBomb {
                    name: entry.raw_name.clone(),
                });
            }
            check_ignored_totals(
                &entry.raw_name,
                *total_ignored,
                max_ignored,
                ratio_grace,
                max_ratio,
                self.archive_len,
            )?;
        }
        Ok(())
    }
}

fn check_ignored_totals(
    name: &str,
    total_ignored: u64,
    max_ignored: u64,
    ratio_grace: u64,
    max_ratio: u64,
    archive_len: u64,
) -> Result<(), ZipError> {
    if total_ignored > max_ignored {
        return Err(ZipError::ZipBomb {
            name: name.to_owned(),
        });
    }
    if total_ignored > ratio_grace && total_ignored > max_ratio.saturating_mul(archive_len.max(1)) {
        return Err(ZipError::ZipBomb {
            name: name.to_owned(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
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
}
