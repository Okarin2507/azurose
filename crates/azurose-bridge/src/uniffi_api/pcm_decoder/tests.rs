use std::path::Path;

use super::*;

/// A minimal valid stereo DSD64 DFF file around `dsd_data`.
fn dff_file(dsd_data: &[u8]) -> Vec<u8> {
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
    body.extend_from_slice(dsd_data);

    let mut file = Vec::new();
    file.extend_from_slice(b"FRM8");
    file.extend_from_slice(&(body.len() as u64).to_be_bytes());
    file.extend_from_slice(&body);
    file
}

fn read_all(dec: &IosPcmDecoder) -> Vec<u8> {
    let mut all = Vec::new();
    loop {
        let chunk = dec.read_f32_bytes(1000).unwrap();
        if chunk.is_empty() {
            return all;
        }
        all.extend_from_slice(&chunk);
    }
}

#[test]
fn continue_from_joins_two_dsd_tracks_like_one_file() {
    let dir = std::env::temp_dir().join(format!("azurose-pcm-join-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = |name: &str| dir.join(name).to_string_lossy().into_owned();
    // A loud, non-idle bit pattern, so a filter that restarts at the join is visible.
    let whole: Vec<u8> = (0..32_768u32)
        .map(|i| if (i / 64) % 3 == 0 { 0xF7 } else { 0xB5 })
        .collect();
    let (first, second) = whole.split_at(16_384);
    std::fs::write(path("whole.dff"), dff_file(&whole)).unwrap();
    std::fs::write(path("a.dff"), dff_file(first)).unwrap();
    std::fs::write(path("b.dff"), dff_file(second)).unwrap();

    let expected = read_all(&IosPcmDecoder::open(path("whole.dff")).unwrap());
    let a = Arc::new(IosPcmDecoder::open(path("a.dff")).unwrap());
    let mut joined = read_all(&a);
    let b = IosPcmDecoder::open(path("b.dff")).unwrap();
    assert!(b.continue_from(a.clone()));
    joined.extend_from_slice(&read_all(&b));
    assert_eq!(joined, expected);

    // Without the hand-over the second track restarts its filters.
    let cold = read_all(&IosPcmDecoder::open(path("b.dff")).unwrap());
    assert_ne!(cold, expected[expected.len() - cold.len()..]);
    assert!(!a.continue_from(a.clone()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn opens_and_decodes_synthetic_dff_and_seeks() {
    let dir = std::env::temp_dir().join(format!("azurose-pcm-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let dff_path = dir.join("tone.dff");

    // Alternating DSD silence.
    let file = dff_file(&[0x69u8; 4096]);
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

fn open_fixture(name: &str) -> IosPcmDecoder {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../azurose-core/tests/fixtures/pcm")
        .join(name);
    IosPcmDecoder::open(path.to_string_lossy().into_owned()).unwrap()
}

fn samples(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect()
}

/// Signal-to-error ratio against the sweep the fixtures were made from (see their README).
fn sweep_snr_db(pcm: &[f32], sample_rate: u32) -> f64 {
    let (mut signal, mut error) = (0.0, 0.0);
    for (i, sample) in pcm.iter().enumerate() {
        let t = i as f64 / f64::from(sample_rate);
        let expected = 0.4 * (std::f64::consts::TAU * (200.0 * t + 60.0 * t * t)).sin();
        signal += expected * expected;
        error += (f64::from(*sample) - expected).powi(2);
    }
    10.0 * (signal / error).log10()
}

#[test]
fn ogg_tracks_decode_to_exactly_their_own_frames() {
    for (name, label, rate) in [("sweep.opus", "OPUS", 48_000), ("sweep.ogg", "VORBIS", 22_050)] {
        let dec = open_fixture(name);
        assert_eq!(dec.codec_label(), label);
        assert_eq!((dec.sample_rate(), dec.channels()), (rate, 1), "{name}");
        assert!((dec.duration_s() - 7.51).abs() < 1e-3, "{name}: {}", dec.duration_s());
        let pcm = samples(&read_all(&dec));
        // No encoder delay in front and no padding behind, or a gapless join would have a gap.
        assert_eq!(pcm.len(), (7.51 * f64::from(rate)).round() as usize, "{name}");
        let snr = sweep_snr_db(&pcm, rate);
        assert!(snr > 15.0, "{name}: {snr:.1} dB");
    }
}

#[test]
fn ogg_seeks_land_on_the_exact_frame() {
    for name in ["sweep.opus", "sweep.ogg"] {
        let dec = open_fixture(name);
        let whole = samples(&read_all(&dec));
        let rate = f64::from(dec.sample_rate());
        // Backwards and forwards, the start, and inside the last Ogg page.
        for seconds in [3.3, 0.0, 0.01, 6.4, 7.45, 1.0, 7.2] {
            let landed = dec.seek_seconds(seconds).unwrap();
            assert!((landed - seconds).abs() <= 1.0 / rate, "{name}: {landed}");
            let rest = samples(&read_all(&dec));
            let expected = &whole[(seconds * rate).round() as usize..];
            assert_eq!(rest.len(), expected.len(), "{name} from {seconds}");
            let worst = rest
                .iter()
                .zip(expected)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f32::max);
            assert!(worst < 2e-3, "{name} from {seconds}: {worst}");
        }
        // Past the end: nothing left to play, and no error.
        assert!(dec.seek_seconds(60.0).unwrap() <= dec.duration_s() + 1e-6);
        assert!(read_all(&dec).is_empty(), "{name}");
    }
}

#[test]
fn surround_opus_is_mixed_down_to_stereo() {
    let dec = open_fixture("surround-back-right.opus");
    assert_eq!(dec.channels(), 2);
    let pcm = samples(&read_all(&dec));
    assert_eq!(pcm.len(), 24_000 * 2);
    let peak = |channel: usize| {
        pcm.iter().skip(channel).step_by(2).fold(0.0f32, |max, s| max.max(s.abs()))
    };
    assert!(peak(0) < 0.01, "left {}", peak(0));
    assert!(peak(1) > 0.1, "right {}", peak(1));
}
