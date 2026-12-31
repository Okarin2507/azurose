//! Streaming PCM decoder exposed over UniFFI for iOS playback of formats that `AVAudioFile`
//! does not open natively: DSF/DFF DSD through `azurose-core::dsd_pcm` (`dsd_stream`), and Ogg
//! Vorbis and Ogg Opus through Symphonia (`symphonia_stream`). Output is interleaved
//! little-endian `f32` PCM (`[-1.0, 1.0]`) ready for `AVAudioPlayerNode`, so PEQ, ReplayGain and
//! crossfade work identically to native formats.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use azurose_core::dsd_file::is_dsd_extension;

mod dsd_stream;
mod symphonia_stream;
#[cfg(test)]
mod tests;

use dsd_stream::DsdStream;
use symphonia_stream::SymphoniaStream;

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

    /// Carries the DSD decimation filter history over from `previous`, the track that plays right
    /// before this one, so a gapless join has no filter warm-up dip. Call it once `previous` has
    /// reached end-of-stream and before the first read of this decoder. Returns `false`, and
    /// changes nothing, when the two streams do not share the same DSD layout (Vorbis and Opus
    /// need no such hand-over: their padding is trimmed exactly).
    pub fn continue_from(&self, previous: Arc<IosPcmDecoder>) -> bool {
        if std::ptr::eq(self, Arc::as_ptr(&previous)) {
            return false;
        }
        // Clone first and release that lock, so two decoders never hold both locks at once.
        let (dsd_rate, decimator) = match &*previous.lock_inner() {
            DecoderInner::Dsd(prev) => (prev.info.dsd_rate, prev.decimator.clone()),
            DecoderInner::Symphonia(_) => return false,
        };
        match &mut *self.lock_inner() {
            DecoderInner::Dsd(dsd)
                if dsd.info.dsd_rate == dsd_rate
                    && dsd.decimator.channels() == decimator.channels()
                    && dsd.decimator.out_rate() == decimator.out_rate() =>
            {
                dsd.decimator = decimator;
                true
            }
            _ => false,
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
