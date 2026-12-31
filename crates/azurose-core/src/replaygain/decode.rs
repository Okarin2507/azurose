//! In-process ReplayGain decoding with Symphonia (feature `rg-scan`, ADR 0003 R1).
//!
//! [`measure_file`] probes the container, picks the default audio track, decodes packet by packet
//! and feeds planar `f32` into [`crate::r128::R128Analyzer`]. Symphonia's gapless support
//! (its default `AudioDecoderOptions`) trims encoder delay and padding where the container carries
//! it (FLAC, WAV, MP3, ALAC, AIFF, Vorbis/OGG), and [`OpusTrim`] does the same for Opus; AAC-LC in MP4 has no gapless metadata in
//! Symphonia's format table and is measured as decoded.
//!
//! Chained Ogg streams (concatenated `OggS` links) are measured end to end: the demuxer reports
//! `ResetRequired` at a new physical stream, and the next audio track gets a fresh decoder while
//! the same analyzer keeps its filter and gating state. Links must agree on sample rate and
//! channel count; a different format is a typed [`DecodeError::UnsupportedContainer`] instead of
//! a partial measurement.
//!
//! Corrupt packets are skipped like `rsgain`/ffmpeg do: a `DecodeError` or `IoError` on one packet
//! does not abort the track, and an `UnexpectedEof` after audio started is the end of a truncated
//! file. More than 5% of the packets (or more than 50) must be skipped before the result is
//! rejected with [`DecodeError::Decode`] ("too many corrupt packets"), so a permanently damaged
//! file never yields a plausible but wrong value. Only when no audio frame at all could be decoded
//! is the file reported as [`DecodeError::NoAudio`]. Unsupported containers and codecs are typed
//! [`DecodeError`]s, so the scan reports one outcome per file and goes on.
//!
//! HE-AAC (SBR/PS) is rejected with [`DecodeError::UnsupportedCodec`] when the container signals
//! it: an MP4/M4A AudioSpecificConfig with an SBR/PS object type or sync extension, or the AAC
//! profile in the codec parameters. ADTS `.aac` carries no such signal in its parameters and
//! Symphonia only notices in-band SBR while decoding, so such a file is measured as its
//! band-limited AAC-LC core at the core sample rate (documented limitation, not an HE-AAC value).
//!
//! The whole decode is guarded with `catch_unwind`: Symphonia parses untrusted files, and a panic
//! must not escape a scan worker. The guard only works in an unwinding build, which is why the
//! workspace release profile keeps `panic = "unwind"` (WP2.8).

use std::fs::File;
use std::io::ErrorKind;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::well_known::CODEC_ID_AAC;
use symphonia::core::codecs::audio::well_known::profiles::{
    CODEC_PROFILE_AAC_HE, CODEC_PROFILE_AAC_HE_V2,
};
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoder};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, Track, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use thiserror::Error;

use crate::opus::{OpusTrim, make_audio_decoder};
use crate::r128::{R128Analyzer, R128TrackResult};

/// Typed reason for a chained stream whose links do not share one audio format.
const CHAINED_FORMAT_ERROR: &str = "chained streams with different formats";
/// The decoder this feature cannot run: SBR doubles the sample rate over the AAC-LC core.
const HE_AAC_ERROR: &str = "HE-AAC (SBR)";
/// Absolute number of corrupt packets tolerated even when they are under 5% of the file.
const MAX_CORRUPT_PACKETS: usize = 50;

/// Why a file could not be measured.
#[derive(Debug, Error)]
pub enum DecodeError {
    #[error("cannot open the audio file: {0}")]
    Open(#[source] std::io::Error),
    #[error("the file has no decodable audio track")]
    NoAudioTrack,
    #[error("the container is not supported: {0}")]
    UnsupportedContainer(String),
    #[error("the codec is not supported: {0}")]
    UnsupportedCodec(String),
    #[error("the container could not be read: {0}")]
    Probe(String),
    #[error("demuxing failed: {0}")]
    Demux(String),
    #[error("decoding failed: {0}")]
    Decode(String),
    #[error("no audio frame could be decoded: {0}")]
    NoAudio(String),
    #[error("the audio decoder panicked on this file")]
    Panic,
}

/// Measures one file's integrated loudness and sample peak with the in-process decoder.
///
/// Runs the probe and decode on the calling thread; a scan worker calls it per file. The returned
/// [`R128TrackResult`] is exactly what [`crate::r128::R128Analyzer::finish`] produces, so it feeds
/// the same ReplayGain apply pipeline as a platform decoder.
///
/// Chained Ogg links are measured back to back when their sample rate and channel count match;
/// links with a different format are [`DecodeError::UnsupportedContainer`]. HE-AAC is rejected
/// where the container signals SBR/PS (MP4/M4A); ADTS `.aac` with only in-band SBR cannot be
/// detected up front and is measured as its AAC-LC core.
pub fn measure_file(path: &Path) -> Result<R128TrackResult, DecodeError> {
    measure_guarded(|| measure_file_unguarded(path))
}

/// Runs `decode` behind the panic guard that [`measure_file`] uses, so a decoder panic becomes
/// [`DecodeError::Panic`] instead of unwinding into the scan worker.
fn measure_guarded<F>(decode: F) -> Result<R128TrackResult, DecodeError>
where
    F: FnOnce() -> Result<R128TrackResult, DecodeError>,
{
    catch_unwind(AssertUnwindSafe(decode)).unwrap_or(Err(DecodeError::Panic))
}

/// One decoded audio format, compared across chained Ogg links.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AudioFormat {
    rate: u32,
    channels: usize,
}

fn measure_file_unguarded(path: &Path) -> Result<R128TrackResult, DecodeError> {
    let file = File::open(path).map_err(DecodeError::Open)?;
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|extension| extension.to_str()) {
        hint.with_extension(extension);
    }

    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            source,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|error| match error {
            SymphoniaError::Unsupported(feature) => {
                DecodeError::UnsupportedContainer(feature.to_owned())
            }
            other => DecodeError::Probe(other.to_string()),
        })?;

    let (mut track_id, mut decoder, mut codec, mut opus) = {
        let track = format
            .default_track(TrackType::Audio)
            .ok_or(DecodeError::NoAudioTrack)?;
        let params = track
            .codec_params
            .as_ref()
            .and_then(CodecParameters::audio)
            .ok_or(DecodeError::NoAudioTrack)?;
        (
            track.id,
            make_decoder(params)?,
            params.codec,
            OpusTrim::for_track(track),
        )
    };

    let mut analyzer: Option<R128Analyzer> = None;
    let mut analyzer_format: Option<AudioFormat> = None;
    let mut planes: Vec<Vec<f32>> = Vec::new();
    let mut packets = 0usize;
    let mut skipped = 0usize;
    let mut last_error: Option<String> = None;
    // A chained Ogg link starts a new physical stream; the demuxer replaces its track list and
    // returns `ResetRequired`. The next audio packet then picks up the new link's track.
    let mut after_chain_boundary = false;

    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(SymphoniaError::ResetRequired) => {
                after_chain_boundary = true;
                continue;
            }
            Err(SymphoniaError::IoError(error)) if error.kind() == ErrorKind::UnexpectedEof => {
                // A truncated file is measured up to the last complete packet.
                break;
            }
            Err(error) => return Err(DecodeError::Demux(error.to_string())),
        };

        if packet.track_id != track_id || after_chain_boundary {
            let Some(params) = audio_params(&*format, packet.track_id) else {
                // A video/subtitle track, or a link that does not carry audio (yet): skip it and
                // keep looking for the next audio track.
                continue;
            };
            if params.codec != codec {
                return Err(DecodeError::UnsupportedContainer(
                    CHAINED_FORMAT_ERROR.to_owned(),
                ));
            }
            ensure_compatible(params, analyzer_format)?;
            decoder = make_decoder(params)?;
            track_id = packet.track_id;
            codec = params.codec;
            opus = track_by_id(&*format, track_id).and_then(OpusTrim::for_track);
            after_chain_boundary = false;
        }

        packets += 1;
        let mut rebuild_decoder = false;
        match decoder.decode(&packet) {
            Ok(buffer) => {
                let channels = buffer.spec().channels().count();
                let frames = buffer.frames();
                let audible = opus.map_or(0..frames, |opus| opus.audible(&packet, frames));
                if channels == 0 || audible.is_empty() {
                    continue;
                }
                let current = AudioFormat {
                    rate: buffer.spec().rate(),
                    channels,
                };
                match analyzer_format {
                    Some(expected) if expected != current => {
                        return Err(DecodeError::UnsupportedContainer(
                            CHAINED_FORMAT_ERROR.to_owned(),
                        ));
                    }
                    Some(_) => {}
                    None => analyzer_format = Some(current),
                }
                let analyzer = analyzer.get_or_insert_with(|| {
                    R128Analyzer::new(current.rate, channels.min(u8::MAX as usize) as u8)
                });
                buffer.copy_to_vecs_planar::<f32>(&mut planes);
                if let Some(opus) = opus {
                    opus.order_planes(&mut planes);
                }
                let planar: Vec<&[f32]> = planes.iter().map(|plane| &plane[audible.clone()]).collect();
                analyzer.feed_planar_f32(&planar);
            }
            Err(SymphoniaError::DecodeError(message)) => {
                skipped += 1;
                last_error = Some(message.to_owned());
            }
            Err(SymphoniaError::IoError(error)) => {
                skipped += 1;
                last_error = Some(error.to_string());
            }
            Err(SymphoniaError::ResetRequired) => {
                // The decoder's stream changed format without a new demuxer track. Rebuild it for
                // the same track; the next decoded buffer is checked against the analyzer format.
                rebuild_decoder = true;
            }
            Err(SymphoniaError::Unsupported(feature)) => {
                return Err(DecodeError::UnsupportedCodec(feature.to_owned()));
            }
            Err(error) => return Err(DecodeError::Decode(error.to_string())),
        }

        if rebuild_decoder {
            let params = audio_params(&*format, track_id).ok_or_else(|| {
                DecodeError::Decode("the decoder reset without codec parameters".to_owned())
            })?;
            decoder = make_decoder(params)?;
        }
    }

    let Some(analyzer) = analyzer else {
        let detail = match last_error {
            Some(error) => format!("{skipped} corrupt packet(s), last error: {error}"),
            None => "the track has no audio packets".to_owned(),
        };
        return Err(DecodeError::NoAudio(detail));
    };
    if too_many_corrupt(skipped, packets) {
        return Err(DecodeError::Decode("too many corrupt packets".to_owned()));
    }
    Ok(analyzer.finish())
}

/// The audio codec parameters of `track_id`, or `None` for a non-audio (or unknown) track.
fn audio_params(
    format: &dyn FormatReader,
    track_id: u32,
) -> Option<&AudioCodecParameters> {
    track_by_id(format, track_id)
        .and_then(|track| track.codec_params.as_ref())
        .and_then(CodecParameters::audio)
}

fn track_by_id(format: &dyn FormatReader, track_id: u32) -> Option<&Track> {
    format.tracks().iter().find(|track| track.id == track_id)
}

/// Builds a decoder, turning a container-signalled HE-AAC stream into a precise typed error.
fn make_decoder(params: &AudioCodecParameters) -> Result<Box<dyn AudioDecoder>, DecodeError> {
    if is_he_aac(params) {
        return Err(DecodeError::UnsupportedCodec(HE_AAC_ERROR.to_owned()));
    }
    make_audio_decoder(params)
        .map_err(|error| DecodeError::UnsupportedCodec(error.to_string()))
}

/// Rejects a new chained link early when its declared format differs from the analyzer's.
fn ensure_compatible(
    params: &AudioCodecParameters,
    current: Option<AudioFormat>,
) -> Result<(), DecodeError> {
    let Some(current) = current else {
        return Ok(());
    };
    let rate_matches = params.sample_rate.is_none_or(|rate| rate == current.rate);
    let channels_match = params
        .channels
        .as_ref()
        .is_none_or(|channels| channels.count() == current.channels);
    if rate_matches && channels_match {
        Ok(())
    } else {
        Err(DecodeError::UnsupportedContainer(
            CHAINED_FORMAT_ERROR.to_owned(),
        ))
    }
}

/// More than 5% of the audio packets (or more than 50 in absolute terms) skipped is a wrong value.
fn too_many_corrupt(skipped: usize, packets: usize) -> bool {
    skipped > MAX_CORRUPT_PACKETS || skipped.saturating_mul(20) > packets
}

/// Whether the codec parameters signal HE-AAC (SBR/PS), which this decoder would otherwise render
/// as a band-limited AAC-LC core.
fn is_he_aac(params: &AudioCodecParameters) -> bool {
    if params.codec != CODEC_ID_AAC {
        return false;
    }
    if matches!(
        params.profile,
        Some(profile) if profile == CODEC_PROFILE_AAC_HE || profile == CODEC_PROFILE_AAC_HE_V2
    ) {
        return true;
    }
    params
        .extra_data
        .as_deref()
        .is_some_and(audio_specific_config_is_he_aac)
}

/// Reads the MPEG-4 AudioSpecificConfig enough to spot an explicit SBR/PS object type or the
/// backward-compatible SBR sync extension after an AAC-LC GASpecificConfig. Unknown layouts are
/// left to the decoder (they fail there as a typed unsupported-codec error).
fn audio_specific_config_is_he_aac(asc: &[u8]) -> bool {
    let mut bits = Bits::new(asc);
    let Some(object_type) = read_audio_object_type(&mut bits) else {
        return false;
    };
    if skip_sampling_frequency(&mut bits).is_none() || bits.read(4).is_none() {
        return false;
    }
    match object_type {
        // Explicit SBR / PS: the core object type follows the extension sample rate.
        5 | 29 => true,
        // AAC-LC GASpecificConfig, where an SBR sync extension may follow.
        2 => lc_sbr_sync_extension(&mut bits),
        _ => false,
    }
}

/// Skips `frameLengthFlag`, `dependsOnCoreCoder` and `extensionFlag`, then looks for the 0x2B7
/// sync extension with `sbrPresentFlag == 1`. Version-3 extensions are not parsed here; the
/// decoder rejects them anyway.
fn lc_sbr_sync_extension(bits: &mut Bits<'_>) -> bool {
    if bits.read(1).is_none() {
        return false;
    }
    match bits.read(1) {
        Some(1) => {
            if bits.read(14).is_none() {
                return false;
            }
        }
        Some(_) => {}
        None => return false,
    }
    if bits.read(1) != Some(0) || bits.remaining() < 16 {
        return false;
    }
    if bits.read(11) != Some(0x2b7) {
        return false;
    }
    match read_audio_object_type(bits) {
        Some(5) | Some(29) => bits.read(1) == Some(1),
        _ => false,
    }
}

/// MSB-first bit reader over the AudioSpecificConfig bytes.
struct Bits<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> Bits<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, position: 0 }
    }

    fn remaining(&self) -> usize {
        self.data.len() * 8 - self.position
    }

    fn read(&mut self, count: u32) -> Option<u32> {
        if self.remaining() < count as usize {
            return None;
        }
        let mut value = 0u32;
        for _ in 0..count {
            let byte = self.data[self.position / 8];
            let bit = 7 - (self.position % 8);
            value = (value << 1) | u32::from((byte >> bit) & 1);
            self.position += 1;
        }
        Some(value)
    }
}

/// Audio object type, including the 6-bit escape for index 31.
fn read_audio_object_type(bits: &mut Bits<'_>) -> Option<u32> {
    let object_type = bits.read(5)?;
    if object_type == 31 {
        Some(32 + bits.read(6)?)
    } else {
        Some(object_type)
    }
}

/// Sampling-frequency index, including the 24-bit explicit escape.
fn skip_sampling_frequency(bits: &mut Bits<'_>) -> Option<()> {
    let index = bits.read(4)?;
    if index == 0xf {
        bits.read(24)?;
    }
    Some(())
}

#[cfg(test)]
#[path = "decode_tests.rs"]
mod tests;
