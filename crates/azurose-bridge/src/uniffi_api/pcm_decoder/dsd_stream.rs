//! DSD (DSF / DFF) to float32 PCM, through the shared decimator in `azurose-core`.

use std::fs::File;
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::path::Path;

use azurose_core::dsd_file::{DsdContainer, DsdFileInfo, probe as probe_dsd};
use azurose_core::dsd_pcm::{DsdToPcm, pick_pcm_rate};

use super::{PcmDecodeError, f32_slice_to_le_bytes};

/// Maximum PCM sample rate we decimate DSD down to for iOS `AVAudioEngine`.
const MAX_IOS_DSD_PCM_RATE: u32 = 176_400;
/// DSD 0 dB reference is 50 % modulation (+6 dB matches Android & desktop).
const DSD_GAIN_DB: f32 = 6.0;
const DFF_READ_BYTES: usize = 8192;

pub(super) struct DsdStream {
    file: File,
    pub(super) info: DsdFileInfo,
    pub(super) out_rate: u32,
    pub(super) decimator: DsdToPcm,
    /// Current byte offset relative to `info.data_offset`.
    data_pos: u64,
    /// Remaining valid DSD bytes per channel (excluding DSF trailing block padding).
    remaining_dsd_bytes_per_ch: u64,
    pcm_i32: Vec<i32>,
    pending_f32: Vec<f32>,
    pending_pos: usize,
}

impl DsdStream {
    pub(super) fn open(path: &Path) -> Result<Self, PcmDecodeError> {
        let mut file = File::open(path).map_err(|e| PcmDecodeError::Failed(e.to_string()))?;
        let info = probe_dsd(&mut file).map_err(|e| PcmDecodeError::Failed(e.to_string()))?;
        let out_rate =
            pick_pcm_rate(info.dsd_rate, MAX_IOS_DSD_PCM_RATE, |_| true).ok_or_else(|| {
                PcmDecodeError::Failed(format!("unsupported DSD rate {}", info.dsd_rate))
            })?;
        let decimator = DsdToPcm::new(info.dsd_rate, info.channels, out_rate, DSD_GAIN_DB)
            .map_err(|e| PcmDecodeError::Failed(e.to_string()))?;
        file.seek(SeekFrom::Start(info.data_offset))
            .map_err(|e| PcmDecodeError::Failed(e.to_string()))?;
        let total_dsd_bytes_per_ch = info.samples_per_channel.div_ceil(8);
        Ok(Self {
            file,
            info,
            out_rate,
            decimator,
            data_pos: 0,
            remaining_dsd_bytes_per_ch: total_dsd_bytes_per_ch,
            pcm_i32: Vec::new(),
            pending_f32: Vec::new(),
            pending_pos: 0,
        })
    }

    pub(super) fn seek_seconds(&mut self, seconds: f64) -> Result<f64, PcmDecodeError> {
        let ch = u64::from(self.info.channels).max(1);
        let target_dsd_samples = (seconds * f64::from(self.info.dsd_rate)).round() as u64;
        let clamped_samples = target_dsd_samples.min(self.info.samples_per_channel);
        let target_byte_per_ch = clamped_samples / 8;

        let landed_byte_per_ch = match self.info.container {
            DsdContainer::Dsf => {
                let block = u64::from(self.info.block_size_per_channel).max(1);
                let group_idx = target_byte_per_ch / block;
                let group_size = block * ch;
                let max_groups = self.info.data_len / group_size;
                let idx = group_idx.min(max_groups);
                self.data_pos = idx * group_size;
                idx * block
            }
            DsdContainer::Dff => {
                let byte_offset = (target_byte_per_ch * ch).min(self.info.data_len);
                let aligned = (byte_offset / ch) * ch;
                self.data_pos = aligned;
                aligned / ch
            }
        };

        let total_dsd_bytes_per_ch = self.info.samples_per_channel.div_ceil(8);
        self.remaining_dsd_bytes_per_ch = total_dsd_bytes_per_ch.saturating_sub(landed_byte_per_ch);
        self.file
            .seek(SeekFrom::Start(self.info.data_offset + self.data_pos))
            .map_err(|e| PcmDecodeError::Failed(e.to_string()))?;
        self.decimator.reset();
        self.pending_f32.clear();
        self.pending_pos = 0;

        Ok((landed_byte_per_ch * 8) as f64 / f64::from(self.info.dsd_rate))
    }

    pub(super) fn read_f32_bytes(&mut self, max_frames: usize) -> Result<Vec<u8>, PcmDecodeError> {
        let ch = usize::from(self.info.channels).max(1);
        let want_samples = max_frames * ch;
        let mut out = Vec::with_capacity(want_samples);

        while out.len() < want_samples {
            if self.pending_pos < self.pending_f32.len() {
                let take =
                    (want_samples - out.len()).min(self.pending_f32.len() - self.pending_pos);
                out.extend_from_slice(&self.pending_f32[self.pending_pos..self.pending_pos + take]);
                self.pending_pos += take;
                continue;
            }
            if !self.fill_next_block()? {
                break;
            }
        }
        Ok(f32_slice_to_le_bytes(&out))
    }

    fn fill_next_block(&mut self) -> Result<bool, PcmDecodeError> {
        self.pending_f32.clear();
        self.pending_pos = 0;
        if self.data_pos >= self.info.data_len || self.remaining_dsd_bytes_per_ch == 0 {
            return Ok(false);
        }

        let ch = usize::from(self.info.channels).max(1);
        let interleaved = match self.info.container {
            DsdContainer::Dsf => {
                let block = self.info.block_size_per_channel as usize;
                let group_size = block * ch;
                if self.data_pos + group_size as u64 > self.info.data_len {
                    return Ok(false);
                }
                let mut group = vec![0u8; group_size];
                if let Err(e) = self.file.read_exact(&mut group) {
                    if e.kind() == ErrorKind::UnexpectedEof {
                        return Ok(false);
                    }
                    return Err(PcmDecodeError::Failed(e.to_string()));
                }
                self.data_pos += group_size as u64;
                let valid_bytes = (block as u64).min(self.remaining_dsd_bytes_per_ch) as usize;
                self.remaining_dsd_bytes_per_ch -= valid_bytes as u64;
                let mut dst = vec![0u8; valid_bytes * ch];
                for i in 0..valid_bytes {
                    for c in 0..ch {
                        let b = group[c * block + i];
                        dst[i * ch + c] = if self.info.lsb_first {
                            b.reverse_bits()
                        } else {
                            b
                        };
                    }
                }
                dst
            }
            DsdContainer::Dff => {
                let remaining_bytes = (self.info.data_len - self.data_pos) as usize;
                let want = remaining_bytes.min(DFF_READ_BYTES);
                let aligned = (want / ch) * ch;
                if aligned == 0 {
                    return Ok(false);
                }
                let mut buf = vec![0u8; aligned];
                let n = self
                    .file
                    .read(&mut buf)
                    .map_err(|e| PcmDecodeError::Failed(e.to_string()))?;
                let usable = (n / ch) * ch;
                if usable == 0 {
                    return Ok(false);
                }
                self.data_pos += usable as u64;
                let bytes_per_ch = (usable / ch) as u64;
                self.remaining_dsd_bytes_per_ch =
                    self.remaining_dsd_bytes_per_ch.saturating_sub(bytes_per_ch);
                buf.truncate(usable);
                buf
            }
        };

        self.pcm_i32.clear();
        self.decimator.process(&interleaved, &mut self.pcm_i32);
        const SCALE: f32 = 1.0 / (i32::MAX as f32);
        self.pending_f32.extend(
            self.pcm_i32
                .iter()
                .map(|&s| (s as f32 * SCALE).clamp(-1.0, 1.0)),
        );
        Ok(!self.pending_f32.is_empty() || self.data_pos < self.info.data_len)
    }
}
