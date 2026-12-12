use super::*;
use std::f64::consts::PI;

const DSD64: u32 = 2_822_400;
const DSD64_48: u32 = 3_072_000;

/// Deterministic byte source (xorshift).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.next() as u8).collect()
    }
}

/// Second-order delta-sigma modulator (two integrators, STF = 1, NTF = (1 - z^-1)^2).
/// Encodes `channels` copies of `signal(t)` (t in DSD samples) as interleaved DSD_U8.
fn dsm2(signal: impl Fn(usize) -> f64, byte_frames: usize, channels: usize) -> Vec<u8> {
    let mut states = vec![(0.0f64, 0.0f64, 0.0f64); channels];
    let mut out = vec![0u8; byte_frames * channels];
    for f in 0..byte_frames {
        for (c, (i1, i2, y)) in states.iter_mut().enumerate() {
            let mut byte = 0u8;
            for bit in 0..8 {
                let x = signal(f * 8 + bit);
                *i1 += x - *y;
                *i2 += *i1 - *y;
                *y = if *i2 >= 0.0 { 1.0 } else { -1.0 };
                byte = byte << 1 | u8::from(*y > 0.0);
            }
            out[f * channels + c] = byte;
        }
    }
    out
}

fn decode_all(dec: &mut DsdToPcm, input: &[u8]) -> Vec<i32> {
    let mut out = Vec::new();
    dec.process(input, &mut out);
    out
}

/// Channel `c` of interleaved PCM as floats (full scale 1.0).
fn channel(pcm: &[i32], channels: usize, c: usize) -> Vec<f64> {
    pcm.iter()
        .skip(c)
        .step_by(channels)
        .map(|&s| f64::from(s) / f64::from(i32::MAX))
        .collect()
}

/// Least-squares sine fit at `freq` (normalised to the sample rate) over a whole number of
/// periods: returns (amplitude, phase, residual rms).
fn fit_sine(x: &[f64], freq: f64) -> (f64, f64, f64) {
    let n = x.len() as f64;
    let w = 2.0 * PI * freq;
    let (mut i, mut q) = (0.0, 0.0);
    for (m, &v) in x.iter().enumerate() {
        i += v * (w * m as f64).sin();
        q += v * (w * m as f64).cos();
    }
    let (i, q) = (2.0 * i / n, 2.0 * q / n);
    let resid = x
        .iter()
        .enumerate()
        .map(|(m, &v)| {
            let e = v - (i * (w * m as f64).sin() + q * (w * m as f64).cos());
            e * e
        })
        .sum::<f64>();
    (i.hypot(q), q.atan2(i), (resid / n).sqrt())
}

fn db(x: f64) -> f64 {
    20.0 * x.log10()
}

fn magnitude(h: &[f64], f: f64) -> f64 {
    let w = 2.0 * PI * f;
    let (mut re, mut im) = (0.0, 0.0);
    for (n, &c) in h.iter().enumerate() {
        re += c * (w * n as f64).cos();
        im -= c * (w * n as f64).sin();
    }
    re.hypot(im)
}

/// (worst passband deviation dB over [0, fp], worst stopband dB over [stop, fs/2]), in Hz.
fn measure(h: &[f64], fs: f64, fp: f64, stop: f64) -> (f64, f64) {
    let mut ripple: f64 = 0.0;
    for i in 0..=400 {
        let f = fp * i as f64 / 400.0;
        ripple = ripple.max(db(magnitude(h, f / fs)).abs());
    }
    let mut worst = f64::MIN;
    let points = 6000;
    for i in 0..=points {
        let f = stop + (fs / 2.0 - stop) * i as f64 / points as f64;
        worst = worst.max(db(magnitude(h, f / fs)));
    }
    (ripple, worst)
}

fn all_configs() -> Vec<(u32, u32)> {
    let mut v = Vec::new();
    for base in [DSD64, DSD64_48] {
        for mult in [1, 2, 4, 8] {
            let dsd = base * mult;
            for k in 3..=9 {
                let out = dsd >> k;
                if out >= MIN_OUT_RATE {
                    v.push((dsd, out));
                }
            }
        }
    }
    v
}

#[test]
fn sine_decodes_at_right_amplitude_and_latency() {
    let amp = 0.4;
    let f0 = 1_000.0;
    for (dsd, out_rate, channels) in [
        (DSD64, 88_200, 2),
        (DSD64, 44_100, 1),
        (DSD64 * 2, 44_100, 2),
    ] {
        let fs = f64::from(dsd);
        let frames = dsd as usize / 8 / 2; // 0.5 s
        let input = dsm2(
            |t| amp * (2.0 * PI * f0 * t as f64 / fs).sin(),
            frames,
            channels,
        );
        let mut dec = DsdToPcm::new(dsd, channels as u16, out_rate, 6.0).unwrap();
        let pcm = decode_all(&mut dec, &input);
        let skip = 2_000;
        let len = out_rate as usize / 10; // 0.1 s = 100 whole periods of 1 kHz
        let want = amp * 10f64.powf(6.0 / 20.0);
        let w = f0 / f64::from(out_rate);
        for c in 0..channels {
            let x = channel(&pcm, channels, c);
            let (a, phase, resid) = fit_sine(&x[skip..skip + len], w);
            let err_db = db(a / want).abs();
            assert!(
                err_db < 0.02,
                "{dsd}->{out_rate}: amplitude {a} vs {want} ({err_db} dB)"
            );
            // y[skip + m] = A sin(w (skip + m - latency)), so the fitted phase is w (skip - latency).
            let expected = 2.0 * PI * w * (skip as f64 - dec.latency);
            let diff = (phase - expected).rem_euclid(2.0 * PI);
            let diff = if diff > PI { diff - 2.0 * PI } else { diff };
            let lat_err = diff.abs() / (2.0 * PI * w);
            assert!(
                lat_err < 0.05,
                "{dsd}->{out_rate}: latency off by {lat_err} frames"
            );
            if out_rate == 44_100 {
                // Limited by the test's 2nd-order modulator (~15 dB better per doubled rate).
                let snr = db(a / 2f64.sqrt() / resid);
                let floor = if dsd == DSD64 { 65.0 } else { 80.0 };
                assert!(snr > floor, "{dsd}->{out_rate}: SNR {snr} dB");
            }
        }
    }
}

#[test]
fn silence_pattern_decodes_to_nothing() {
    for (dsd, out_rate) in all_configs() {
        let mut dec = DsdToPcm::new(dsd, 2, out_rate, 6.0).unwrap();
        let frames = 1 << 14;
        let input = vec![0x69u8; frames * 2];
        // Silence from the very first frame, after construction and after a reset.
        for round in 0..2 {
            let pcm = decode_all(&mut dec, &input);
            assert!(!pcm.is_empty());
            let peak = pcm.iter().map(|&s| f64::from(s).abs()).fold(0.0, f64::max);
            let peak_db = db(peak.max(1.0) / f64::from(i32::MAX));
            assert!(
                peak_db < -100.0,
                "{dsd}->{out_rate} round {round}: {peak_db} dBFS"
            );
            decode_all(&mut dec, &Rng(7).bytes(999));
            dec.reset();
        }
    }
}

#[test]
fn chunked_input_matches_one_shot() {
    for (dsd, out_rate, channels) in [
        (DSD64, 88_200, 3usize),
        (DSD64 * 4, 44_100, 2),
        (DSD64, DSD64 / 8, 1),
        (DSD64_48 * 2, 48_000, 2),
    ] {
        let input = Rng(42).bytes(channels * (3 * BLOCK_FRAMES + 1234));
        let mut whole = DsdToPcm::new(dsd, channels as u16, out_rate, 6.0).unwrap();
        let expected = decode_all(&mut whole, &input);

        let mut dec = DsdToPcm::new(dsd, channels as u16, out_rate, 6.0).unwrap();
        let mut rng = Rng(9);
        let mut got = Vec::new();
        let mut frames = 0;
        let mut rest = &input[..];
        let mut i = 0;
        while !rest.is_empty() {
            let n = match i % 5 {
                0 => 0,
                1 => 1,
                2 => (rng.next() % channels as u64) as usize,
                3 => (rng.next() % (2 * BLOCK_FRAMES * channels) as u64) as usize + 1,
                _ => (rng.next() % 37) as usize,
            }
            .min(rest.len());
            frames += dec.process(&rest[..n], &mut got);
            rest = &rest[n..];
            i += 1;
        }
        assert_eq!(frames * channels, got.len());
        assert_eq!(got, expected, "{dsd}->{out_rate} x{channels}");
    }
}

#[test]
fn frame_bookkeeping() {
    for k in 3..=9u32 {
        let mut dec = DsdToPcm::new(DSD64 * 8, 2, (DSD64 * 8) >> k, 0.0).unwrap();
        let byte_frames = 10_001usize;
        let input = Rng(3).bytes(byte_frames * 2 + 1); // trailing half frame
        let mut out = Vec::new();
        let mut frames = 0;
        for piece in input.chunks(7) {
            frames += dec.process(piece, &mut out);
        }
        let per_out = 1usize << (k - 3);
        assert_eq!(frames, byte_frames / per_out, "k={k}");
        assert_eq!(out.len(), frames * 2);
        // Completing the half frame and adding the rest of a group yields exactly one more.
        let missing = per_out - byte_frames % per_out;
        let more = dec.process(&vec![0x69; missing * 2 - 1], &mut out);
        assert_eq!(more, 1, "k={k}");
    }
    // Mono, one byte at a time.
    let mut dec = DsdToPcm::new(DSD64, 1, DSD64 / 32, 0.0).unwrap();
    let mut out = Vec::new();
    let total: usize = (0..13).map(|_| dec.process(&[0x69], &mut out)).sum();
    assert_eq!(total, 3);
    assert_eq!(out.len(), 3);
}

#[test]
fn pick_pcm_rate_cases() {
    assert_eq!(pick_pcm_rate(DSD64, 384_000, |_| true), Some(352_800));
    assert_eq!(
        pick_pcm_rate(DSD64, 384_000, |r| matches!(r, 44_100 | 88_200 | 176_400)),
        Some(176_400)
    );
    assert_eq!(pick_pcm_rate(DSD64 * 2, 96_000, |_| true), Some(88_200));
    assert_eq!(pick_pcm_rate(DSD64_48, 48_000, |_| true), Some(48_000));
    assert_eq!(pick_pcm_rate(DSD64 * 8, 192_000, |_| true), Some(176_400));
    assert_eq!(pick_pcm_rate(DSD64, 40_000, |_| true), None);
    assert_eq!(pick_pcm_rate(DSD64, 384_000, |r| r == 48_000), None);
    // DSD512 down to 44.1 kHz needs k = 9 (allowed); k = 10 is not.
    assert_eq!(pick_pcm_rate(DSD64 * 8, 44_100, |_| true), Some(44_100));
    assert_eq!(pick_pcm_rate(DSD64 * 16, 44_100, |_| true), None);

    for (dsd, _) in all_configs() {
        for max in [32_000, 44_100, 48_000, 96_000, 192_000, 768_000, u32::MAX] {
            if let Some(r) = pick_pcm_rate(dsd, max, |_| true) {
                assert!(r <= max);
                DsdToPcm::new(dsd, 2, r, 6.0).unwrap();
            }
        }
    }
}

#[test]
fn invalid_arguments_are_rejected() {
    use DsdPcmError::*;
    assert_eq!(
        DsdToPcm::new(DSD64, 0, 88_200, 6.0).unwrap_err(),
        Channels(0)
    );
    assert_eq!(
        DsdToPcm::new(DSD64, 9, 88_200, 6.0).unwrap_err(),
        Channels(9)
    );
    assert_eq!(DsdToPcm::new(0, 2, 88_200, 6.0).unwrap_err(), DsdRate(0));
    assert!(matches!(
        DsdToPcm::new(DSD64, 2, DSD64 / 4, 6.0),
        Err(OutRate { .. })
    ));
    assert!(matches!(
        DsdToPcm::new(DSD64, 2, 96_000, 6.0),
        Err(OutRate { .. })
    ));
    assert!(matches!(
        DsdToPcm::new(DSD64, 2, DSD64 / 128, 6.0),
        Err(OutRate { .. })
    ));
    assert!(matches!(
        DsdToPcm::new(DSD64 * 16, 2, DSD64 * 16 / 1024, 6.0),
        Err(OutRate { .. })
    ));
    assert!(matches!(
        DsdToPcm::new(DSD64, 2, 0, 6.0),
        Err(OutRate { .. })
    ));
    assert!(matches!(
        DsdToPcm::new(DSD64, 2, 88_200, f32::NAN),
        Err(Gain(_))
    ));
    assert!(matches!(
        DsdToPcm::new(DSD64, 2, 88_200, 100.0),
        Err(Gain(_))
    ));
    let ok = DsdToPcm::new(DSD64, 2, 88_200, 6.0).unwrap();
    assert_eq!((ok.out_rate(), ok.channels()), (88_200, 2));
    assert!(ok.latency_frames() > 0);
}

/// The LUT/polyphase runtime path against a naive convolution of the designed taps, with
/// different data per channel (catches bit order, deinterleave and phase slips).
#[test]
fn runtime_matches_naive_reference() {
    for (dsd, out_rate) in [(DSD64, DSD64 / 8), (DSD64, 44_100), (DSD64_48 * 4, 192_000)] {
        let channels = 2;
        let frames = 5_000;
        let input = Rng(11).bytes(frames * channels);
        let gain_db = -12.0f32;
        let mut dec = DsdToPcm::new(dsd, channels as u16, out_rate, gain_db).unwrap();
        let got = decode_all(&mut dec, &input);
        let scale = 10f64.powf(f64::from(gain_db) / 20.0) * f64::from(i32::MAX);

        let h1 = design_stage1(f64::from(dsd));
        for c in 0..channels {
            // Idle history, then this channel's bits MSB first as +-1.
            let mut bits = Vec::new();
            for &b in std::iter::repeat_n(&IDLE_BYTE, h1.len() / 8 - 1)
                .chain(input.iter().skip(c).step_by(channels))
            {
                bits.extend(
                    (0..8)
                        .rev()
                        .map(|i| if b >> i & 1 == 1 { 1.0 } else { -1.0 }),
                );
            }
            let pre = h1.len() - 8; // bits of idle history
            let mut x: Vec<f64> = (0..frames)
                .map(|n| {
                    let end = pre + 8 * n + 7; // newest bit of byte n
                    h1.iter().enumerate().map(|(t, &c)| c * bits[end - t]).sum()
                })
                .collect();
            for hb in &dec.halfbands {
                let taps = hb.taps();
                let mut s = vec![0.0; hb.len - 2];
                s.extend_from_slice(&x);
                x = (0..x.len() / 2)
                    .map(|m| {
                        taps.iter()
                            .enumerate()
                            .map(|(t, &c)| c * s[2 * m + t])
                            .sum()
                    })
                    .collect();
            }
            let ours = channel(&got, channels, c);
            assert_eq!(ours.len(), x.len());
            for (m, (&a, &b)) in ours.iter().zip(&x).enumerate() {
                let diff = (a * f64::from(i32::MAX) - b * scale).abs();
                assert!(
                    diff <= 2.0,
                    "{dsd}->{out_rate} ch{c} frame {m}: off by {diff} LSB"
                );
            }
        }
    }
}

#[test]
fn full_scale_saturates() {
    // All ones = +1 DC = +6 dB over DSD full scale; with +6 dB gain it must clip, not wrap.
    let mut dec = DsdToPcm::new(DSD64, 1, 88_200, 6.0).unwrap();
    let pcm = decode_all(&mut dec, &vec![0xFF; 20_000]);
    assert_eq!(*pcm.last().unwrap(), i32::MAX);
    let pcm = decode_all(&mut dec, &vec![0x00; 20_000]);
    assert_eq!(*pcm.last().unwrap(), -i32::MAX);
}

#[test]
fn filter_specs_hold_for_every_configuration() {
    let mut min_s1 = f64::MAX;
    let mut min_hb = f64::MAX;
    let mut max_ripple: f64 = 0.0;
    for (dsd, out_rate) in all_configs() {
        let fs = f64::from(dsd);
        let dec = DsdToPcm::new(dsd, 1, out_rate, 0.0).unwrap();
        let fp = passband_edge_hz(out_rate);

        let h1 = design_stage1(fs);
        assert_eq!(h1.len(), dec.groups * 8);
        let (r1, s1) = measure(&h1, fs, STAGE1_KEEP_HZ, fs / 8.0 - STAGE1_KEEP_HZ);
        assert!(s1 < -110.0, "{dsd}: bit-level stopband {s1} dB");
        assert!(r1 < 0.001, "{dsd}: bit-level ripple {r1} dB");
        min_s1 = min_s1.min(-s1);

        let mut stage_desc = vec![format!("s1:{}", h1.len())];
        for (s, hb) in dec.halfbands.iter().enumerate() {
            let ro = f64::from(dsd >> (4 + s));
            let (r, st) = measure(&hb.taps(), 2.0 * ro, fp, ro - fp);
            assert!(st < -110.0, "{dsd}->{out_rate} stage {s}: stopband {st} dB");
            assert!(r < 0.001, "{dsd}->{out_rate} stage {s}: ripple {r} dB");
            min_hb = min_hb.min(-st);
            stage_desc.push(format!("hb:{}", hb.len));
        }

        // Composite passband ripple of the whole chain.
        let band = if dec.halfbands.is_empty() {
            STAGE1_KEEP_HZ
        } else {
            fp
        };
        let mut ripple: f64 = 0.0;
        for i in 0..=400 {
            let f = band * i as f64 / 400.0;
            let mut g = magnitude(&h1, f / fs);
            for (s, hb) in dec.halfbands.iter().enumerate() {
                g *= magnitude(&hb.taps(), f / (2.0 * f64::from(dsd >> (4 + s))));
            }
            ripple = ripple.max(db(g).abs());
        }
        assert!(
            ripple < 0.01,
            "{dsd}->{out_rate}: composite ripple {ripple} dB"
        );
        max_ripple = max_ripple.max(ripple);
        println!(
            "{dsd} -> {out_rate}: {} | flat to {fp} Hz, latency {:.2} frames",
            stage_desc.join(" "),
            dec.latency
        );
    }
    println!(
        "worst stopband: bit-level {min_s1:.1} dB, halfband {min_hb:.1} dB; worst composite ripple {max_ripple:.2e} dB"
    );
}

/// `cargo test -p azurose-core --release dsd_pcm -- --ignored --nocapture`
#[test]
#[ignore]
fn bench_real_time_factor() {
    for (dsd, out_rate, secs) in [
        (DSD64, 88_200, 20),
        (DSD64, 44_100, 20),
        (DSD64 * 4, DSD64 / 2, 5),
        (DSD64 * 4, 176_400, 5),
        (DSD64 * 4, 44_100, 5),
        (DSD64 * 8, 352_800, 3),
    ] {
        let channels = 2;
        let input = Rng(1).bytes(dsd as usize / 8 * channels * secs);
        let mut dec = DsdToPcm::new(dsd, channels as u16, out_rate, 6.0).unwrap();
        let mut out = Vec::with_capacity(out_rate as usize * channels * secs + 64);
        let start = std::time::Instant::now();
        for piece in input.chunks(64 * 1024) {
            dec.process(piece, &mut out);
        }
        let elapsed = start.elapsed().as_secs_f64();
        println!(
            "DSD {dsd} -> {out_rate} stereo: {secs} s of audio in {:.1} ms = {:.0}x real time",
            elapsed * 1e3,
            secs as f64 / elapsed
        );
        assert_eq!(out.len(), out_rate as usize * channels * secs);
    }
}
