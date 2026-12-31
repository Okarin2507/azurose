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
fn opus_matches_the_signal_it_was_encoded_from() {
    let opus = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pcm/sweep.opus");
    let measured = measure_file(&opus).expect("measure opus");
    // The sweep the fixture was encoded from (see the fixture README).
    let pcm: Vec<f32> = (0..360_480)
        .map(|frame| {
            let t = f64::from(frame) / 48_000.0;
            (0.4 * (2.0 * PI * (200.0 * t + 60.0 * t * t)).sin()) as f32
        })
        .collect();
    let mut analyzer = R128Analyzer::new(48_000, 1);
    analyzer.feed_planar_f32(&[&pcm]);
    let direct = analyzer.finish();
    assert!(
        (measured.integrated_lufs - direct.integrated_lufs).abs() <= 0.2,
        "opus {measured:?} vs source {direct:?}"
    );
    assert_eq!(measured.block_energies.len(), direct.block_energies.len());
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
