//! In-process ReplayGain decoding with Symphonia (feature `rg-scan`, ADR 0003 R1).
//!
//! [`measure_file`] probes the container, picks the default audio track, decodes packet by packet
//! and feeds planar `f32` into [`crate::r128::R128Analyzer`]. Symphonia's gapless support
//! (its default `AudioDecoderOptions`) trims encoder delay and padding where the container carries
//! it (FLAC, WAV, MP3, ALAC, AIFF, Vorbis/OGG); AAC-LC in MP4 has no gapless metadata in
//! Symphonia's format table and is measured as decoded.
//!
//! Corrupt packets are skipped like `rsgain`/ffmpeg do: a `DecodeError` or `IoError` on one packet
//! does not abort the track. A decoder `ResetRequired` (chained OGG streams) ends the scan at the
//! stream boundary; the first chain is measured. Only when no audio frame at all could be decoded
//! is the file reported as an error. Unsupported containers and codecs are typed
//! [`DecodeError`]s, so the scan reports one outcome per file and goes on.
//!
//! The whole decode is guarded with `catch_unwind`: Symphonia parses untrusted files, and a panic
//! must not escape a scan worker. The guard only works in an unwinding build, which is why the
//! workspace release profile keeps `panic = "unwind"` (WP2.8).

use std::fs::File;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use thiserror::Error;

use crate::r128::{R128Analyzer, R128TrackResult};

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
pub fn measure_file(path: &Path) -> Result<R128TrackResult, DecodeError> {
    catch_unwind(AssertUnwindSafe(|| measure_file_unguarded(path)))
        .unwrap_or(Err(DecodeError::Panic))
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

    let track_id = {
        let track = format
            .default_track(TrackType::Audio)
            .ok_or(DecodeError::NoAudioTrack)?;
        track.id
    };
    let codec_params = format
        .tracks()
        .iter()
        .find(|track| track.id == track_id)
        .and_then(|track| track.codec_params.as_ref())
        .and_then(|params| params.audio())
        .ok_or(DecodeError::NoAudioTrack)?;

    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(codec_params, &AudioDecoderOptions::default())
        .map_err(|error| DecodeError::UnsupportedCodec(error.to_string()))?;

    let mut analyzer: Option<R128Analyzer> = None;
    let mut planes: Vec<Vec<f32>> = Vec::new();
    let mut skipped = 0usize;
    let mut last_error: Option<String> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) | Err(SymphoniaError::ResetRequired) => break,
            Err(error) => return Err(DecodeError::Demux(error.to_string())),
        };
        if packet.track_id != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(buffer) => {
                let channels = buffer.spec().channels().count();
                let frames = buffer.frames();
                if channels == 0 || frames == 0 {
                    continue;
                }
                let analyzer = analyzer.get_or_insert_with(|| {
                    R128Analyzer::new(buffer.spec().rate(), channels.min(u8::MAX as usize) as u8)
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
            Err(SymphoniaError::ResetRequired) => break,
            Err(SymphoniaError::Unsupported(feature)) => {
                return Err(DecodeError::UnsupportedCodec(feature.to_owned()));
            }
            Err(error) => return Err(DecodeError::Decode(error.to_string())),
        }
    }

    let Some(analyzer) = analyzer else {
        let detail = match last_error {
            Some(error) => format!("{skipped} corrupt packet(s), last error: {error}"),
            None => "the track has no audio packets".to_owned(),
        };
        return Err(DecodeError::NoAudio(detail));
    };
    Ok(analyzer.finish())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::test_util::TempDir;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/tags")
            .join(name)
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
}
