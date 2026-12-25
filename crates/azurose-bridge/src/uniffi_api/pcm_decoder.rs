//! Streaming PCM decoder exposed over UniFFI for iOS playback of formats that `AVAudioFile`
//! does not open natively (DSF/DFF DSD via `azurose-core::dsd_pcm`, and Ogg Vorbis / Symphonia
//! containers). Output is interleaved little-endian `f32` PCM (`[-1.0, 1.0]`) ready for
//! `AVAudioPlayerNode` so PEQ, ReplayGain and crossfade work identically to native formats.

use std::fs::File;
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use azurose_core::dsd_file::{DsdContainer, DsdFileInfo, is_dsd_extension, probe as probe_dsd};
use azurose_core::dsd_pcm::{DsdToPcm, pick_pcm_rate};
use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::{Time, Timestamp};

/// Maximum PCM sample rate we decimate DSD down to for iOS `AVAudioEngine`.
const MAX_IOS_DSD_PCM_RATE: u32 = 176_400;
/// DSD 0 dB reference is 50 % modulation (+6 dB matches Android & desktop).
const DSD_GAIN_DB: f32 = 6.0;
const DFF_READ_BYTES: usize = 8192;

#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum PcmDecodeError {
    #[error("{0}")]
    Failed(String),
}

enum DecoderInner {
    Dsd(Box<DsdStream>),
    Symphonia(Box<SymphoniaStream>),
}

/// Streaming PCM decoder for one local audio file on iOS.
#[derive(uniffi::Object)]
pub struct IosPcmDecoder {
    sample_rate: u32,
    channels: u16,
    duration_s: f64,
    codec_label: String,
    inner: Mutex<DecoderInner>,
}

#[uniffi::export]
impl IosPcmDecoder {
    #[uniffi::constructor]
    pub fn open(path: String) -> Result<Self, PcmDecodeError> {
        let file_path = Path::new(&path);
        let ext = file_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default();
        if is_dsd_extension(ext) {
            let stream = DsdStream::open(file_path)?;
            let sample_rate = stream.out_rate;
            let channels = stream.info.channels;
            let duration_s = stream.info.duration_secs();
            let codec_label = azurose_core::dsd_file::codec_label(stream.info.dsd_rate).to_owned();
            return Ok(Self {
                sample_rate,
                channels,
                duration_s,
                codec_label,
                inner: Mutex::new(DecoderInner::Dsd(Box::new(stream))),
            });
        }
        let stream = SymphoniaStream::open(file_path)?;
        let sample_rate = stream.sample_rate;
        let channels = stream.channels;
        let duration_s = stream.duration_s;
        let codec_label = stream.codec_label.clone();
        Ok(Self {
            sample_rate,
            channels,
            duration_s,
            codec_label,
            inner: Mutex::new(DecoderInner::Symphonia(Box::new(stream))),
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn channels(&self) -> u16 {
        self.channels
    }

    pub fn duration_s(&self) -> f64 {
        self.duration_s
    }

    pub fn codec_label(&self) -> String {
        self.codec_label.clone()
    }

    /// Seeks to `seconds` from the start of the stream and returns the actual landed position in
    /// seconds.
    pub fn seek_seconds(&self, seconds: f64) -> Result<f64, PcmDecodeError> {
        let clamped = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };
        match &mut *self.lock_inner() {
            DecoderInner::Dsd(dsd) => dsd.seek_seconds(clamped),
            DecoderInner::Symphonia(sym) => sym.seek_seconds(clamped),
        }
    }

    /// Reads up to `max_frames` interleaved little-endian `f32` PCM frames. Returns an empty
    /// buffer at end-of-stream.
    pub fn read_f32_bytes(&self, max_frames: u32) -> Result<Vec<u8>, PcmDecodeError> {
        let frames = max_frames.max(1) as usize;
        match &mut *self.lock_inner() {
            DecoderInner::Dsd(dsd) => dsd.read_f32_bytes(frames),
            DecoderInner::Symphonia(sym) => sym.read_f32_bytes(frames),
        }
    }
}

impl IosPcmDecoder {
    fn lock_inner(&self) -> MutexGuard<'_, DecoderInner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }
}

// -----------------------------------------------------------------------------------------------
// DSD (DSF / DFF) -> float32 PCM stream
// -----------------------------------------------------------------------------------------------

struct DsdStream {
    file: File,
    info: DsdFileInfo,
    out_rate: u32,
    decimator: DsdToPcm,
    /// Current byte offset relative to `info.data_offset`.
    data_pos: u64,
    /// Remaining valid DSD bytes per channel (excluding DSF trailing block padding).
    remaining_dsd_bytes_per_ch: u64,
    pcm_i32: Vec<i32>,
    pending_f32: Vec<f32>,
    pending_pos: usize,
}

impl DsdStream {
    fn open(path: &Path) -> Result<Self, PcmDecodeError> {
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

    fn seek_seconds(&mut self, seconds: f64) -> Result<f64, PcmDecodeError> {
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

    fn read_f32_bytes(&mut self, max_frames: usize) -> Result<Vec<u8>, PcmDecodeError> {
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

// -----------------------------------------------------------------------------------------------
// Symphonia (Ogg Vorbis, FLAC, MP3, WAV, AIFF, AAC, ALAC...) -> float32 PCM stream
// -----------------------------------------------------------------------------------------------

struct SymphoniaStream {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    sample_rate: u32,
    channels: u16,
    duration_s: f64,
    codec_label: String,
    planes: Vec<Vec<f32>>,
    pending_f32: Vec<f32>,
    pending_pos: usize,
}

impl SymphoniaStream {
    fn open(path: &Path) -> Result<Self, PcmDecodeError> {
        let file = File::open(path).map_err(|e| PcmDecodeError::Failed(e.to_string()))?;
        let source = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        let format = symphonia::default::get_probe()
            .probe(
                &hint,
                source,
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .map_err(|e| PcmDecodeError::Failed(e.to_string()))?;

        let track = format
            .default_track(TrackType::Audio)
            .ok_or_else(|| PcmDecodeError::Failed("no audio track".to_owned()))?;
        let track_id = track.id;
        let params = track
            .codec_params
            .as_ref()
            .and_then(CodecParameters::audio)
            .ok_or_else(|| PcmDecodeError::Failed("missing audio codec parameters".to_owned()))?;
        let sample_rate = params
            .sample_rate
            .ok_or_else(|| PcmDecodeError::Failed("unknown sample rate".to_owned()))?;
        let channels = params
            .channels
            .as_ref()
            .map(|c| c.count())
            .unwrap_or(2)
            .clamp(1, 8) as u16;
        let duration_s = match (track.num_frames, track.time_base) {
            (Some(frames), Some(tb)) if frames > 0 => Timestamp::try_from(frames)
                .ok()
                .and_then(|ts| tb.calc_time(ts))
                .map(|t| t.as_secs_f64())
                .unwrap_or_else(|| {
                    if sample_rate > 0 {
                        frames as f64 / f64::from(sample_rate)
                    } else {
                        0.0
                    }
                }),
            (Some(frames), None) if frames > 0 && sample_rate > 0 => {
                frames as f64 / f64::from(sample_rate)
            }
            _ => 0.0,
        };
        let ext_upper = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("PCM")
            .to_ascii_uppercase();
        let codec_label = if ext_upper == "OGG" || ext_upper == "OGA" {
            "VORBIS".to_owned()
        } else {
            ext_upper
        };
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(params, &AudioDecoderOptions::default())
            .map_err(|e| PcmDecodeError::Failed(e.to_string()))?;

        Ok(Self {
            format,
            decoder,
            track_id,
            sample_rate,
            channels,
            duration_s,
            codec_label,
            planes: Vec::new(),
            pending_f32: Vec::new(),
            pending_pos: 0,
        })
    }

    fn seek_seconds(&mut self, seconds: f64) -> Result<f64, PcmDecodeError> {
        let time = Time::try_from_secs_f64(seconds)
            .ok_or_else(|| PcmDecodeError::Failed("invalid seek time".to_owned()))?;
        let seeked = self
            .format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time,
                    track_id: Some(self.track_id),
                },
            )
            .map_err(|e| PcmDecodeError::Failed(e.to_string()))?;
        self.decoder.reset();
        self.pending_f32.clear();
        self.pending_pos = 0;
        let landed = if self.sample_rate > 0 {
            seeked.actual_ts.get().max(0) as f64 / f64::from(self.sample_rate)
        } else {
            seconds
        };
        Ok(landed)
    }

    fn read_f32_bytes(&mut self, max_frames: usize) -> Result<Vec<u8>, PcmDecodeError> {
        let ch = usize::from(self.channels).max(1);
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
            if !self.decode_next_packet()? {
                break;
            }
        }
        Ok(f32_slice_to_le_bytes(&out))
    }

    fn decode_next_packet(&mut self) -> Result<bool, PcmDecodeError> {
        self.pending_f32.clear();
        self.pending_pos = 0;
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => return Ok(false),
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(SymphoniaError::IoError(e)) if e.kind() == ErrorKind::UnexpectedEof => {
                    return Ok(false);
                }
                Err(e) => return Err(PcmDecodeError::Failed(e.to_string())),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(buf) => {
                    let frames = buf.frames();
                    let ch = buf.spec().channels().count();
                    if frames == 0 || ch == 0 {
                        continue;
                    }
                    buf.copy_to_vecs_planar::<f32>(&mut self.planes);
                    let out_ch = usize::from(self.channels).min(self.planes.len());
                    self.pending_f32.reserve(frames * out_ch);
                    for i in 0..frames {
                        for plane in self.planes.iter().take(out_ch) {
                            self.pending_f32.push(plane[i].clamp(-1.0, 1.0));
                        }
                    }
                    return Ok(true);
                }
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(SymphoniaError::IoError(e)) if e.kind() == ErrorKind::UnexpectedEof => {
                    return Ok(false);
                }
                Err(e) => return Err(PcmDecodeError::Failed(e.to_string())),
            }
        }
    }
}

#[cfg(target_endian = "little")]
fn f32_slice_to_le_bytes(samples: &[f32]) -> Vec<u8> {
    let byte_len = std::mem::size_of_val(samples);
    let mut bytes = vec![0u8; byte_len];
    // SAFETY: `f32` has no padding and little-endian layout matches `to_le_bytes()`.
    unsafe {
        std::ptr::copy_nonoverlapping(samples.as_ptr().cast::<u8>(), bytes.as_mut_ptr(), byte_len);
    }
    bytes
}

#[cfg(target_endian = "big")]
fn f32_slice_to_le_bytes(samples: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(samples.len() * 4);
    for s in samples {
        bytes.extend_from_slice(&s.to_le_bytes());
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_and_decodes_synthetic_dff_and_seeks() {
        let dir = std::env::temp_dir().join(format!("azurose-pcm-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dff_path = dir.join("tone.dff");

        // Build a minimal valid stereo DSD64 DFF file (256 bytes of alternating 0x69 DSD silence).
        let dsd_data = vec![0x69u8; 4096];
        let mut prop_payload = Vec::new();
        prop_payload.extend_from_slice(b"SND ");
        // FS chunk: 4 + 8 + 4 = 16
        prop_payload.extend_from_slice(b"FS  ");
        prop_payload.extend_from_slice(&4u64.to_be_bytes());
        prop_payload.extend_from_slice(&2_822_400u32.to_be_bytes());
        // CHNL chunk: 4 + 8 + (2 + 4 + 4) = 22
        prop_payload.extend_from_slice(b"CHNL");
        prop_payload.extend_from_slice(&10u64.to_be_bytes());
        prop_payload.extend_from_slice(&2u16.to_be_bytes());
        prop_payload.extend_from_slice(b"SLFTSRGT");
        // CMPR chunk: 4 + 8 + 5 = 17 (+1 pad = 18)
        prop_payload.extend_from_slice(b"CMPR");
        prop_payload.extend_from_slice(&5u64.to_be_bytes());
        prop_payload.extend_from_slice(b"DSD \0");
        prop_payload.push(0); // even padding

        let mut body = Vec::new();
        body.extend_from_slice(b"DSD ");
        // FVER
        body.extend_from_slice(b"FVER");
        body.extend_from_slice(&4u64.to_be_bytes());
        body.extend_from_slice(&0x0105_0000u32.to_be_bytes());
        // PROP
        body.extend_from_slice(b"PROP");
        body.extend_from_slice(&(prop_payload.len() as u64).to_be_bytes());
        body.extend_from_slice(&prop_payload);
        // DSD data
        body.extend_from_slice(b"DSD ");
        body.extend_from_slice(&(dsd_data.len() as u64).to_be_bytes());
        body.extend_from_slice(&dsd_data);

        let mut file = Vec::new();
        file.extend_from_slice(b"FRM8");
        file.extend_from_slice(&(body.len() as u64).to_be_bytes());
        file.extend_from_slice(&body);
        std::fs::write(&dff_path, &file).unwrap();

        let dec = IosPcmDecoder::open(dff_path.to_string_lossy().into_owned()).unwrap();
        assert_eq!(dec.channels(), 2);
        assert!(dec.sample_rate() >= 44_100);
        assert!(dec.codec_label().starts_with("DSD"));
        let chunk = dec.read_f32_bytes(1024).unwrap();
        assert!(!chunk.is_empty());
        assert_eq!(chunk.len() % (2 * 4), 0);
        let landed = dec.seek_seconds(0.0).unwrap();
        assert!(landed >= 0.0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
