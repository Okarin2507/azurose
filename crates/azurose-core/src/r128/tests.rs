use super::*;
use std::f64::consts::PI;

fn sine_s16le(sample_rate: u32, freq_hz: f64, amplitude: f64, seconds: f64) -> Vec<u8> {
    let frames = (f64::from(sample_rate) * seconds) as usize;
    let mut out = Vec::with_capacity(frames * 4);
    for i in 0..frames {
        let v = amplitude * (2.0 * PI * freq_hz * (i as f64) / f64::from(sample_rate)).sin();
        let s = (v * 32767.0).round().clamp(-32768.0, 32767.0) as i16;
        out.extend_from_slice(&s.to_le_bytes());
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// Stereo sine as normalized f64 samples (L == R), for re-encoding into each PCM format.
fn sine_samples(sample_rate: u32, amplitude: f64, seconds: f64) -> Vec<f64> {
    let frames = (f64::from(sample_rate) * seconds) as usize;
    (0..frames)
        .flat_map(|i| {
            let v = amplitude * (2.0 * PI * 997.0 * (i as f64) / f64::from(sample_rate)).sin();
            [v, v]
        })
        .collect()
}

/// One mono f32 plane.
fn sine_plane(frames: usize, sample_rate: u32, freq_hz: f64, amplitude: f64) -> Vec<f32> {
    (0..frames)
        .map(|i| {
            (amplitude * (2.0 * PI * freq_hz * (i as f64) / f64::from(sample_rate)).sin()) as f32
        })
        .collect()
}

fn analyze(channels: u8, feed: impl FnOnce(&mut R128Analyzer)) -> R128TrackResult {
    let mut a = R128Analyzer::new(48_000, channels);
    feed(&mut a);
    a.finish()
}

fn analyze_planar(channels: u8, planes: &[&[f32]]) -> R128TrackResult {
    let mut a = R128Analyzer::new(48_000, channels);
    a.feed_planar_f32(planes);
    a.finish()
}

fn assert_close(a: &R128TrackResult, b: &R128TrackResult, tol: f32, what: &str) {
    assert!(
        (a.integrated_lufs - b.integrated_lufs).abs() < tol,
        "{what}: lufs {} vs {}",
        a.integrated_lufs,
        b.integrated_lufs
    );
    assert!(
        (a.gain_db - b.gain_db).abs() < tol,
        "{what}: gain {} vs {}",
        a.gain_db,
        b.gain_db
    );
    assert!(
        (a.peak - b.peak).abs() < 0.001,
        "{what}: peak {} vs {}",
        a.peak,
        b.peak
    );
}

#[test]
fn sine_wave_loudness_matches_ebu_r128_across_sample_rates() {
    // Stereo 997 Hz sine at amplitude 0.5 (-6.02 dBFS peak -> ~-9.03 dBFS RMS per ch -> ~-6.02 LKFS stereo).
    // ReplayGain 2.0 target is -18.0 LUFS, so gain should be ~ -12.0 dB across 44.1, 48, and 96 kHz.
    for sr in [44_100u32, 48_000, 96_000] {
        let pcm = sine_s16le(sr, 997.0, 0.5, 2.0);
        let mut analyzer = R128Analyzer::new(sr, 2);
        analyzer.feed_s16le(&pcm);
        let res = analyzer.finish();
        assert!((res.peak - 0.5).abs() < 0.01, "sr={sr} peak={}", res.peak);
        assert!(
            (res.integrated_lufs - (-6.0)).abs() < 0.6,
            "sr={sr} lufs={}",
            res.integrated_lufs
        );
        assert!(
            (res.gain_db - (-12.0)).abs() < 0.6,
            "sr={sr} gain_db={}",
            res.gain_db
        );
    }
}

#[test]
fn silence_returns_zero_gain_and_album_pooling_works() {
    let mut silent = R128Analyzer::new(48_000, 2);
    silent.feed_s16le(&vec![0u8; 48_000 * 4]);
    let s_res = silent.finish();
    assert_eq!((s_res.gain_db, s_res.peak), (0.0, 0.0));
    // One second has gating blocks, but every block is below the absolute gate: no loudness.
    assert!(!s_res.block_energies.is_empty());
    assert_eq!(s_res.integrated_lufs, f32::NEG_INFINITY);

    let mut loud = R128Analyzer::new(48_000, 2);
    loud.feed_s16le(&sine_s16le(48_000, 997.0, 0.5, 1.5));
    let l_res = loud.finish();

    let mut quiet = R128Analyzer::new(48_000, 2);
    quiet.feed_s16le(&sine_s16le(48_000, 997.0, 0.125, 1.5));
    let q_res = quiet.finish();

    let (alb_gain, alb_peak) = compute_album_replay_gain_iter([&l_res, &q_res]);
    assert!((alb_peak - l_res.peak).abs() < 0.01);
    assert!(alb_gain > l_res.gain_db && alb_gain < q_res.gain_db);

    // The borrowed-iterator form pools identically to a contiguous copy of all blocks.
    let (iter_gain, iter_peak) = compute_album_replay_gain_iter([&l_res, &q_res]);
    assert_eq!((iter_gain, iter_peak), (alb_gain, alb_peak));
    let pooled: Vec<f64> = [&l_res, &q_res]
        .iter()
        .flat_map(|t| t.block_energies.clone())
        .collect();
    let expected = REPLAYGAIN_TARGET_LUFS - integrated_loudness_lufs(&pooled).unwrap();
    assert!((f64::from(alb_gain) - expected).abs() < 1e-4);
    let album_lufs = album_loudness_lufs([&l_res, &q_res]).unwrap();
    assert!((f64::from(album_lufs) - integrated_loudness_lufs(&pooled).unwrap()).abs() < 1e-4);
}

#[test]
fn all_pcm_formats_agree_on_loudness_and_peak() {
    let samples = sine_samples(48_000, 0.5, 1.5);
    let s16: Vec<u8> = samples
        .iter()
        .flat_map(|v| ((v * 32_767.0).round() as i16).to_le_bytes())
        .collect();
    let s24: Vec<u8> = samples
        .iter()
        .flat_map(|v| {
            let b = ((v * 8_388_607.0).round() as i32).to_le_bytes();
            [b[0], b[1], b[2]]
        })
        .collect();
    let s32: Vec<u8> = samples
        .iter()
        .flat_map(|v| ((v * 2_147_483_647.0).round() as i32).to_le_bytes())
        .collect();
    let f32le: Vec<u8> = samples
        .iter()
        .flat_map(|v| (*v as f32).to_le_bytes())
        .collect();

    let r16 = analyze(2, |a| a.feed_s16le(&s16));
    let r24 = analyze(2, |a| a.feed_s24le(&s24));
    let r32 = analyze(2, |a| a.feed_s32le(&s32));
    let rf = analyze(2, |a| a.feed_f32le(&f32le));
    assert!(
        (r16.integrated_lufs - (-6.0)).abs() < 0.6,
        "lufs={}",
        r16.integrated_lufs
    );
    assert_close(&r16, &r24, 0.01, "s24le");
    assert_close(&r16, &r32, 0.01, "s32le");
    assert_close(&r16, &rf, 0.01, "f32le");
}

#[test]
fn s24le_sign_extends_negative_samples() {
    // -0.5 full scale (0xC00000) must read as a negative half-scale sample, not +0.75.
    assert!((decode_s24le(&[0x00, 0x00, 0xC0]) + 0.5).abs() < 1e-6);

    // A 0.5 s sine reaches both signs; a broken sign extension would report ~0.75.
    let frames = 24_000;
    let mut pcm = Vec::with_capacity(frames * 3);
    for i in 0..frames {
        let v = -0.5 * (2.0 * PI * 997.0 * (i as f64) / 48_000.0).sin();
        let b = ((v * 8_388_607.0).round() as i32).to_le_bytes();
        pcm.extend_from_slice(&[b[0], b[1], b[2]]);
    }
    let r = analyze(1, |a| a.feed_s24le(&pcm));
    assert!((r.peak - 0.5).abs() < 1e-3, "peak={}", r.peak);
}

#[test]
fn stereo_fast_path_matches_general_path() {
    let samples = sine_samples(48_000, 0.3, 1.2);
    let s16: Vec<u8> = samples
        .iter()
        .flat_map(|v| ((v * 32_767.0).round() as i16).to_le_bytes())
        .collect();
    let f32le: Vec<u8> = samples
        .iter()
        .flat_map(|v| (*v as f32).to_le_bytes())
        .collect();

    let fast16 = analyze(2, |a| a.feed_pcm::<2>(&s16, true, decode_s16le));
    let slow16 = analyze(2, |a| a.feed_pcm::<2>(&s16, false, decode_s16le));
    assert_eq!(fast16.block_energies, slow16.block_energies);
    assert_eq!((fast16.peak, fast16.gain_db), (slow16.peak, slow16.gain_db));

    // Split feeds carry filter state across calls identically on both paths.
    let mut fast = R128Analyzer::new(48_000, 2);
    let mut slow = R128Analyzer::new(48_000, 2);
    for chunk in f32le.chunks(4_096 * 8) {
        fast.feed_pcm::<4>(chunk, true, decode_f32le);
        slow.feed_pcm::<4>(chunk, false, decode_f32le);
    }
    assert_eq!(fast.finish().block_energies, slow.finish().block_energies);
}

#[test]
fn non_finite_float_samples_are_ignored() {
    let samples = sine_samples(48_000, 0.5, 1.0);
    let clean: Vec<u8> = samples
        .iter()
        .flat_map(|v| (*v as f32).to_le_bytes())
        .collect();
    let mut dirty = clean.clone();
    for (i, bad) in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY]
        .into_iter()
        .cycle()
        .take(30)
        .enumerate()
    {
        let at = (i * 997 + 13) * 4;
        dirty[at..at + 4].copy_from_slice(&bad.to_le_bytes());
    }
    let r_clean = analyze(2, |a| a.feed_f32le(&clean));
    let r_dirty = analyze(2, |a| a.feed_f32le(&dirty));
    assert!(
        r_dirty.peak.is_finite()
            && r_dirty.gain_db.is_finite()
            && r_dirty.integrated_lufs.is_finite()
    );
    assert!(r_dirty.peak <= 0.5 + 1e-3, "peak={}", r_dirty.peak);
    assert_close(&r_clean, &r_dirty, 0.1, "nan/inf");

    // A buffer of only non-finite samples behaves like silence.
    let junk: Vec<u8> = std::iter::repeat_n(f32::NAN.to_le_bytes(), 48_000)
        .flatten()
        .collect();
    let r_junk = analyze(2, |a| a.feed_f32le(&junk));
    assert_eq!((r_junk.gain_db, r_junk.peak), (0.0, 0.0));
    assert_eq!(r_junk.integrated_lufs, f32::NEG_INFINITY);
}

#[test]
fn short_track_has_no_loudness_or_peak() {
    for seconds in [0.2, 0.39] {
        let pcm = sine_s16le(48_000, 997.0, 0.5, seconds);
        let r = analyze(2, |a| a.feed_s16le(&pcm));
        assert!(r.block_energies.is_empty(), "{seconds} s");
        assert_eq!(r.integrated_lufs, f32::NEG_INFINITY, "{seconds} s");
        assert_eq!((r.gain_db, r.peak), (0.0, 0.0), "{seconds} s");
    }

    // One full 400 ms block starts at 0.4 s.
    let pcm = sine_s16le(48_000, 997.0, 0.5, 0.41);
    let r = analyze(2, |a| a.feed_s16le(&pcm));
    assert_eq!(r.block_energies.len(), 1);
    assert!((r.integrated_lufs - (-6.0)).abs() < 1.0);

    // Partial frames at the end of a buffer are dropped, never read out of bounds.
    let r_odd = analyze(2, |a| a.feed_s16le(&pcm[..pcm.len() - 3]));
    assert_eq!(r_odd.block_energies.len(), 1);
}

#[test]
fn channel_weights_match_libebur128_layouts() {
    let weights = |n: usize| -> Vec<f64> { (0..n).map(|c| channel_weight(c, n)).collect() };
    assert_eq!(weights(1), vec![1.0]);
    assert_eq!(weights(2), vec![1.0, 1.0]);
    assert_eq!(weights(3), vec![1.0, 1.0, 1.0]);
    assert_eq!(weights(4), vec![1.0, 1.0, 1.41, 1.41]);
    assert_eq!(weights(5), vec![1.0, 1.0, 1.0, 1.41, 1.41]);
    assert_eq!(weights(6), vec![1.0, 1.0, 1.0, 0.0, 1.41, 1.41]);
    assert_eq!(weights(8), vec![1.0, 1.0, 1.0, 0.0, 1.41, 1.41, 0.0, 0.0]);
    assert_eq!(weights(7)[6], 0.0);
}

#[test]
fn channels_above_six_are_ignored_by_loudness() {
    let sr = 48_000u32;
    let frames = (sr * 2) as usize;
    let quiet = sine_plane(frames, sr, 997.0, 0.2);
    let loud = sine_plane(frames, sr, 1_500.0, 0.9);
    let silence = vec![0.0f32; frames];

    let mut with = R128Analyzer::new(sr, 8);
    with.feed_planar_f32(&[&quiet, &quiet, &quiet, &quiet, &quiet, &quiet, &loud, &loud]);
    let with = with.finish();

    let mut without = R128Analyzer::new(sr, 8);
    without.feed_planar_f32(&[
        &quiet, &quiet, &quiet, &quiet, &quiet, &quiet, &silence, &silence,
    ]);
    let without = without.finish();

    assert_eq!(with.block_energies, without.block_energies);
    assert!((with.peak - 0.9).abs() < 1e-3);
    assert!((without.peak - 0.2).abs() < 1e-3);
}

#[test]
fn planar_f32_matches_interleaved_f32() {
    let samples = sine_samples(48_000, 0.5, 1.5);
    let interleaved: Vec<u8> = samples
        .iter()
        .flat_map(|v| (*v as f32).to_le_bytes())
        .collect();
    let left: Vec<f32> = samples.iter().step_by(2).map(|v| *v as f32).collect();
    let right = left.clone();

    let interleaved_result = analyze(2, |a| a.feed_f32le(&interleaved));
    let planar_result = analyze_planar(2, &[&left, &right]);
    assert_eq!(
        interleaved_result.block_energies,
        planar_result.block_energies
    );
    assert_eq!(
        (interleaved_result.gain_db, interleaved_result.peak),
        (planar_result.gain_db, planar_result.peak)
    );

    // Extra planes are ignored.
    let mut extra = R128Analyzer::new(48_000, 2);
    extra.feed_planar_f32(&[&left, &right, &left]);
    assert_eq!(
        extra.finish().block_energies,
        interleaved_result.block_energies
    );

    // A plane shorter than 400 ms produces no block.
    let mut short = R128Analyzer::new(48_000, 2);
    short.feed_planar_f32(&[&left[..1_000]]);
    assert!(short.finish().block_energies.is_empty());
}

#[test]
fn gain_is_not_clamped() {
    let sr = 48_000u32;
    let frames = (sr * 2) as usize;

    // A very quiet track gets more than the old +24 dB cap.
    let quiet = sine_plane(frames, sr, 997.0, 0.001);
    let r = analyze_planar(2, &[&quiet, &quiet]);
    assert!(r.integrated_lufs.is_finite());
    assert!(r.gain_db > 24.0, "gain={}", r.gain_db);
    assert!(
        (f64::from(r.gain_db) - (REPLAYGAIN_TARGET_LUFS - f64::from(r.integrated_lufs))).abs()
            < 1e-3
    );

    // A very loud track gets less than the old -40 dB cap; the peak stays clamped.
    let loud = sine_plane(frames, sr, 997.0, 100.0);
    let r = analyze_planar(2, &[&loud, &loud]);
    assert!(r.gain_db < -40.0, "gain={}", r.gain_db);
    assert_eq!(r.peak, 10.0);
}

#[test]
fn clip_prevention_matches_rsgain_semantics() {
    // Non-positive gains are not adjusted.
    assert_eq!(clip_prevented_gain_db(-6.0, 0.5), -6.0);
    assert_eq!(clip_prevented_gain_db(0.0, 0.5), 0.0);
    // A positive gain whose boosted peak stays below 0 dBFS is untouched.
    assert_eq!(clip_prevented_gain_db(5.0, 0.1), 5.0);
    // 17.4 dB on a 0.5 peak would reach +11.4 dBFS: lowered to 6.0206 dB.
    let capped = clip_prevented_gain_db(17.4, 0.5);
    assert!((capped - 6.0206).abs() < 1e-3, "capped={capped}");
    // A peak above 0 dBFS makes even a small positive gain negative.
    let capped = clip_prevented_gain_db(3.0, 2.0);
    assert!((capped - (-6.0206)).abs() < 1e-3, "capped={capped}");
    // A zero or unknown peak does not limit.
    assert_eq!(clip_prevented_gain_db(12.0, 0.0), 12.0);
    assert_eq!(clip_prevented_gain_db(12.0, f32::NAN), 12.0);
}

#[test]
fn track_and_album_clip_prevention_use_their_peak() {
    fn result_with_lufs(lufs: f64, peak: f32) -> R128TrackResult {
        let energy = 10f64.powf((lufs + 0.691) / 10.0);
        R128TrackResult {
            gain_db: (REPLAYGAIN_TARGET_LUFS - lufs) as f32,
            peak,
            integrated_lufs: lufs as f32,
            block_energies: vec![energy; 10],
        }
    }

    let t1 = result_with_lufs(-36.0, 0.5);
    let t2 = result_with_lufs(-36.0, 0.9);
    // Raw gain is 18 dB; each track is capped by its own peak.
    assert!((track_gain_with_clip_prevention(&t1) - 6.0206).abs() < 1e-3);
    assert!((track_gain_with_clip_prevention(&t2) - 0.9151).abs() < 1e-3);
    // The album is capped by the album peak (0.9), not by a single track's peak.
    assert!((album_loudness_lufs([&t1, &t2]).unwrap() - (-36.0)).abs() < 1e-3);
    let (album_gain, album_peak) = album_gain_with_clip_prevention([&t1, &t2]);
    assert!(
        (album_gain - 0.9151).abs() < 1e-3,
        "album gain={album_gain}"
    );
    assert!((album_peak - 0.9).abs() < 1e-6);
}

#[test]
fn short_and_gated_tracks_contribute_no_album_blocks_or_peak() {
    let normal = analyze(2, |a| a.feed_s16le(&sine_s16le(48_000, 997.0, 0.5, 1.5)));
    let short = analyze(2, |a| a.feed_s16le(&sine_s16le(48_000, 997.0, 0.9, 0.2)));
    assert!(short.block_energies.is_empty());

    let album_lufs = album_loudness_lufs([&normal, &short]).unwrap();
    assert!((album_lufs - normal.integrated_lufs).abs() < 1e-4);
    let (gain, peak) = compute_album_replay_gain_iter([&normal, &short]);
    assert!((gain - normal.gain_db).abs() < 1e-4);
    assert!((peak - normal.peak).abs() < 1e-6);

    // An album of only short tracks has no loudness, gain or peak.
    assert!(album_loudness_lufs([&short]).is_none());
    assert_eq!(compute_album_replay_gain_iter([&short]), (0.0, 0.0));
}
