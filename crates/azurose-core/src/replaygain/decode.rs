//! In-process ReplayGain decoding with Symphonia (feature `rg-scan`, ADR 0003 R1).
//!
//! [`measure_file`] probes the container, picks the default audio track, decodes packet by packet
//! and feeds planar `f32` into [`crate::r128::R128Analyzer`]. Symphonia's gapless support
//! (its default `AudioDecoderOptions`) trims encoder delay and padding where the container carries
//! it (FLAC, WAV, MP3, ALAC, AIFF, Vorbis/OGG); AAC-LC in MP4 has no gapless metadata in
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
use symphonia::core::codecs::audio::{
    AudioCodecParameters, AudioDecoder, AudioDecoderOptions,
};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use thiserror::Error;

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

    let (mut track_id, mut decoder, mut codec) = {
        let track = format
            .default_track(TrackType::Audio)
            .ok_or(DecodeError::NoAudioTrack)?;
        let params = track
            .codec_params
            .as_ref()
            .and_then(CodecParameters::audio)
            .ok_or(DecodeError::NoAudioTrack)?;
        (track.id, make_decoder(params)?, params.codec)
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
            after_chain_boundary = false;
        }

        packets += 1;
        let mut rebuild_decoder = false;
        match decoder.decode(&packet) {
            Ok(buffer) => {
                let channels = buffer.spec().channels().count();
                let frames = buffer.frames();
                if channels == 0 || frames == 0 {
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
                let planar: Vec<&[f32]> = planes.iter().map(Vec::as_slice).collect();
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
    format
        .tracks()
        .iter()
        .find(|track| track.id == track_id)
        .and_then(|track| track.codec_params.as_ref())
        .and_then(CodecParameters::audio)
}

/// Builds a decoder, turning a container-signalled HE-AAC stream into a precise typed error.
fn make_decoder(params: &AudioCodecParameters) -> Result<Box<dyn AudioDecoder>, DecodeError> {
    if is_he_aac(params) {
        return Err(DecodeError::UnsupportedCodec(HE_AAC_ERROR.to_owned()));
    }
    symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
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
mod tests {
    use std::f64::consts::PI;
    use std::path::PathBuf;

    use super::*;
    use crate::test_util::TempDir;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/tags")
            .join(name)
    }

    fn contract_fixture(rel: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../contracts/fixtures/desktop-1.0.0/audio")
            .join(rel)
    }

    /// Writes a real 16-bit PCM WAV and returns its `(sample_rate, channels, data_bytes)`.
    fn write_s16_wav(
        path: &Path,
        sample_rate: u32,
        channels: u16,
        seconds: f64,
        amplitude: f64,
    ) -> (u32, u16, Vec<u8>) {
        let frames = (f64::from(sample_rate) * seconds) as usize;
        let mut data = Vec::with_capacity(frames * usize::from(channels) * 2);
        for frame in 0..frames {
            let t = frame as f64 / f64::from(sample_rate);
            let sample = (2.0 * PI * 440.0 * t).sin() * amplitude;
            let value = (sample * 32_767.0).round() as i16;
            for _ in 0..channels {
                data.extend_from_slice(&value.to_le_bytes());
            }
        }
        let block_align = channels * 2;
        let byte_rate = sample_rate * u32::from(block_align);
        let mut wav = Vec::with_capacity(44 + data.len());
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&channels.to_le_bytes());
        wav.extend_from_slice(&sample_rate.to_le_bytes());
        wav.extend_from_slice(&byte_rate.to_le_bytes());
        wav.extend_from_slice(&block_align.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
        wav.extend_from_slice(&data);
        std::fs::write(path, wav).unwrap();
        (sample_rate, channels, data)
    }

    #[test]
    fn decodes_every_supported_container_fixture() {
        for name in [
            "tone.wav",
            "tone.m4a",
            "tone-alac.m4a",
            "tone.ogg",
            "tone.aiff",
            "tone.aac",
        ] {
            let result =
                measure_file(&fixture(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
            // The fixtures are 0.2 s tones, shorter than one 400 ms gating block: decoding must
            // succeed and produce the documented "no loudness" result.
            assert!(
                result.integrated_lufs == f32::NEG_INFINITY,
                "{name}: unexpected loudness ({result:?})"
            );
            assert!(result.block_energies.is_empty(), "{name}");
        }
    }

    #[test]
    fn corrupt_and_unsupported_files_are_typed_errors() {
        let dir = TempDir::new("decode-errors");
        let junk = dir.join("junk.flac");
        std::fs::write(&junk, b"this is not audio at all").unwrap();
        assert!(matches!(
            measure_file(&junk),
            Err(DecodeError::Probe(_))
                | Err(DecodeError::UnsupportedContainer(_))
                | Err(DecodeError::NoAudio(_))
        ));

        let wma = dir.join("tone.wma");
        std::fs::copy(fixture("tone.wma"), &wma).unwrap();
        assert!(matches!(
            measure_file(&wma),
            Err(DecodeError::UnsupportedContainer(_))
                | Err(DecodeError::UnsupportedCodec(_))
                | Err(DecodeError::Probe(_))
        ));
    }

    #[test]
    fn wav_matches_direct_s16le_measurement() {
        let dir = TempDir::new("decode-wav-pcm");
        let path = dir.join("pcm.wav");
        let (sample_rate, channels, pcm) = write_s16_wav(&path, 44_100, 2, 1.5, 0.3);

        let measured = measure_file(&path).expect("measure generated wav");
        let mut analyzer = R128Analyzer::new(sample_rate, channels as u8);
        analyzer.feed_s16le(&pcm);
        let direct = analyzer.finish();

        assert!(measured.integrated_lufs.is_finite(), "{measured:?}");
        assert!(
            (f64::from(measured.integrated_lufs) - f64::from(direct.integrated_lufs)).abs() <= 0.01,
            "wav {measured:?} vs direct {direct:?}"
        );
        assert!(
            (f64::from(measured.peak) - f64::from(direct.peak)).abs() <= 1e-4,
            "wav {measured:?} vs direct {direct:?}"
        );
        // `test_util::write_flac` writes only a STREAMINFO header with no audio frames, so a
        // real-PCM FLAC cannot be generated in a normal test; the WAV case covers the
        // decoder-versus-analyzer agreement.
    }

    #[test]
    fn chained_ogg_measures_every_link() {
        let chained = measure_file(&fixture("chained.ogg")).expect("chained ogg");
        // The reference WAV is the concatenated PCM of both links (see the fixture README).
        let reference = measure_file(&fixture("chained-reference.wav")).expect("reference wav");
        assert!(chained.integrated_lufs.is_finite(), "{chained:?}");
        assert!(
            (f64::from(chained.integrated_lufs) - f64::from(reference.integrated_lufs)).abs()
                <= 0.1,
            "chained {chained:?} vs reference {reference:?}"
        );
        assert!(
            (chained.peak - reference.peak).abs() <= 1e-3,
            "chained {chained:?} vs reference {reference:?}"
        );
    }

    #[test]
    fn truncated_files_stop_at_end_of_stream() {
        let dir = TempDir::new("decode-truncated");
        let wav = dir.join("cut.wav");
        write_s16_wav(&wav, 44_100, 2, 1.5, 0.3);
        let full_len = std::fs::metadata(&wav).unwrap().len();
        let file = std::fs::OpenOptions::new().write(true).open(&wav).unwrap();
        file.set_len(full_len * 3 / 5).unwrap();
        drop(file);
        let result = measure_file(&wav).expect("a truncated wav is measured up to its last packet");
        assert!(result.integrated_lufs.is_finite(), "{result:?}");

        let flac = dir.join("cut.flac");
        std::fs::copy(
            contract_fixture("Synthetic Ensemble/Test Tones Vol. 1/01 - A440 Sine.flac"),
            &flac,
        )
        .unwrap();
        let full_len = std::fs::metadata(&flac).unwrap().len();
        let file = std::fs::OpenOptions::new().write(true).open(&flac).unwrap();
        file.set_len(full_len * 7 / 10).unwrap();
        drop(file);
        let result = measure_file(&flac).expect("a truncated flac is measured up to its last packet");
        assert!(result.integrated_lufs.is_finite(), "{result:?}");
    }

    #[test]
    fn too_many_corrupt_packets_is_an_error_threshold() {
        assert!(!too_many_corrupt(0, 0));
        assert!(!too_many_corrupt(1, 20), "exactly 5% is still accepted");
        assert!(too_many_corrupt(2, 20), "above 5% is rejected");
        assert!(!too_many_corrupt(50, 100_000));
        assert!(too_many_corrupt(51, 100_000), "more than 50 is rejected");
    }

    #[test]
    fn panics_in_the_decode_are_reported_as_panic() {
        // No known input makes Symphonia panic, so this exercises the guard `measure_file` wraps
        // around the decode: the `Panic` variant is only produced by that `catch_unwind`.
        let result = measure_guarded(|| -> Result<R128TrackResult, DecodeError> {
            panic!("injected decoder panic")
        });
        assert!(matches!(result, Err(DecodeError::Panic)));
    }

    #[test]
    fn he_aac_is_detected_from_the_audio_specific_config() {
        // AAC-LC, 44.1 kHz, stereo: 00010 0100 0010 0 0 0.
        assert!(!audio_specific_config_is_he_aac(&[0x12, 0x10]));
        // Explicit SBR object type (5), 24 kHz core, stereo.
        assert!(audio_specific_config_is_he_aac(&[0x2b, 0x10]));
        // AAC-LC with the backward-compatible 0x2B7 sync extension, SBR present.
        let mut bytes = vec![0x12, 0x10];
        let mut bits = BitWriter::new();
        bits.write(0x2b7, 11).write(5, 5).write(1, 1).write(3, 4);
        bytes.extend_from_slice(&bits.finish());
        assert!(audio_specific_config_is_he_aac(&bytes));
        // Same extension with sbrPresentFlag = 0 means no SBR.
        let mut bits = BitWriter::new();
        bits.write(0x2b7, 11).write(5, 5).write(0, 1);
        let mut bytes = vec![0x12, 0x10];
        bytes.extend_from_slice(&bits.finish());
        assert!(!audio_specific_config_is_he_aac(&bytes));

        // The AAC profile in the codec parameters is enough on its own.
        let mut params = AudioCodecParameters::new();
        params.codec = CODEC_ID_AAC;
        params.profile = Some(CODEC_PROFILE_AAC_HE);
        assert!(is_he_aac(&params));
        match make_decoder(&params) {
            Err(DecodeError::UnsupportedCodec(message)) => assert_eq!(message, HE_AAC_ERROR),
            Ok(_) => panic!("HE-AAC must not have a decoder"),
            Err(error) => panic!("wrong error for HE-AAC: {error}"),
        }
        params.profile = None;
        assert!(!is_he_aac(&params));
    }

    /// MSB-first bit writer for the AudioSpecificConfig test vectors.
    struct BitWriter {
        bytes: Vec<u8>,
        position: usize,
    }

    impl BitWriter {
        fn new() -> Self {
            Self {
                bytes: Vec::new(),
                position: 0,
            }
        }

        fn write(&mut self, value: u32, count: u32) -> &mut Self {
            for shift in (0..count).rev() {
                if self.position.is_multiple_of(8) {
                    self.bytes.push(0);
                }
                let bit = (value >> shift) & 1;
                *self.bytes.last_mut().unwrap() |= (bit as u8) << (7 - self.position % 8);
                self.position += 1;
            }
            self
        }

        fn finish(self) -> Vec<u8> {
            self.bytes
        }
    }
}
