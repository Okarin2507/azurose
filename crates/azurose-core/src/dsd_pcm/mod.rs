//! DSD (1-bit) to PCM decimation, used when the output cannot take DSD natively.
//!
//! The decimation runs per channel in two parts:
//!
//! 1. A linear-phase FIR that runs directly on the bit stream and decimates by 8, so it yields one
//!    output per DSD byte. Its taps are grouped by 8, and each group is evaluated with a 256-entry
//!    table indexed by the byte value, so a byte costs one table lookup per group. The filter is
//!    flat over 0..24 kHz and removes everything that would alias into that band. DSD carries large
//!    noise-shaped ultrasonic noise, so stopband depth is what matters here.
//! 2. Zero or more halfband FIRs, each decimating by 2, until the requested rate. Each one is flat
//!    up to the final passband edge (22 kHz, lowered for 44.1/48 kHz output, see
//!    [`passband_edge_hz`]). It removes everything that would alias into that band and nothing
//!    more, so the early, fast stages stay very short.
//!
//! Every filter is a Kaiser-windowed sinc designed at construction for [`DESIGN_ATTEN_DB`] of
//! stopband attenuation. All filtering after the bit-level stage runs in `f64`.

use thiserror::Error;

/// Highest channel count accepted (DSF allows up to 6).
pub const MAX_CHANNELS: u16 = 8;
const MIN_OUT_RATE: u32 = 32_000;
const MIN_LOG2_FACTOR: u32 = 3;
const MAX_LOG2_FACTOR: u32 = 9;
const MIN_DSD_RATE: u32 = 1_000_000;
const MAX_DSD_RATE: u32 = 50_000_000;
const MIN_GAIN_DB: f32 = -96.0;
const MAX_GAIN_DB: f32 = 30.0;

/// Band the bit-level stage keeps flat and alias-free.
const STAGE1_KEEP_HZ: f64 = 24_000.0;
/// Kaiser design target for every stage (the tests check that each stage measures >= 110 dB).
const DESIGN_ATTEN_DB: f64 = 125.0;
/// Byte frames handled per internal block; bounds the scratch buffers.
const BLOCK_FRAMES: usize = 2048;
/// Initial bit-level history: the usual DSD idle pattern, so starting on silence is seamless.
const IDLE_BYTE: u8 = 0x69;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum DsdPcmError {
    #[error("unsupported channel count {0} (expected 1..={MAX_CHANNELS})")]
    Channels(u16),
    #[error("DSD rate {0} Hz is out of range")]
    DsdRate(u32),
    #[error(
        "PCM rate {out_rate} Hz is not DSD rate {dsd_rate} Hz / 2^k with k in 3..=9 and at least 32 kHz"
    )]
    OutRate { dsd_rate: u32, out_rate: u32 },
    #[error("gain {0} dB is out of range")]
    Gain(f32),
}

/// A decimate-by-2 halfband FIR of length `len = 4 * k - 1`: centre tap 0.5, every other tap
/// zero. `coeffs[e]` is the tap at distance `len / 2 - 2e` from the centre (`e = 0` outermost).
#[derive(Debug, Clone)]
struct HalfBand {
    coeffs: Vec<f64>,
    len: usize,
    /// The nonzero side taps in order, `coeffs` followed by `coeffs` reversed. They all fall on
    /// even window positions, so they form one contiguous dot product over the even phase.
    kernel: Vec<f64>,
}

impl HalfBand {
    fn k(&self) -> usize {
        self.coeffs.len()
    }

    /// The full impulse response, for frequency-response checks.
    #[cfg(test)]
    fn taps(&self) -> Vec<f64> {
        let mut h = vec![0.0; self.len];
        h[self.len / 2] = 0.5;
        for (e, &c) in self.coeffs.iter().enumerate() {
            h[2 * e] = c;
            h[self.len - 1 - 2 * e] = c;
        }
        h
    }

    /// Produces outputs while a full window is buffered, appends them to `dst`, and drops the
    /// consumed input.
    ///
    /// The input stream is the stage's samples after `len - 2` zeros of prefill, split by index
    /// parity into `st.even` and `st.odd`. Output `m` covers stream indices `2m .. 2m + len`. Its
    /// side taps hit `even[m .. m + 2k]` and its centre tap hits `odd[m + k - 1]`.
    fn run(&self, st: &mut HalfBandState, dst: &mut Vec<f64>) {
        let k = self.k();
        let mut m = 0;
        while st.even.len() - m >= 2 * k {
            let side = dot(&self.kernel, &st.even[m..m + 2 * k]);
            dst.push(side + 0.5 * st.odd[m + k - 1]);
            m += 1;
        }
        st.even.drain(..m);
        st.odd.drain(..m);
    }
}

/// Input history of one halfband stage for one channel, split by stream-index parity.
#[derive(Debug, Clone)]
struct HalfBandState {
    even: Vec<f64>,
    odd: Vec<f64>,
}

impl HalfBandState {
    fn new(hb: &HalfBand, extra: usize) -> Self {
        let k = hb.k();
        let mut st = Self {
            even: Vec::with_capacity(2 * k + extra / 2 + 4),
            odd: Vec::with_capacity(2 * k + extra / 2 + 4),
        };
        st.reset(hb);
        st
    }

    /// Zero prefill of `len - 2 = 4k - 3` samples: `2k - 1` even ones and `2k - 2` odd ones.
    fn reset(&mut self, hb: &HalfBand) {
        let k = hb.k();
        self.even.clear();
        self.even.resize(2 * k - 1, 0.0);
        self.odd.clear();
        self.odd.resize(2 * k - 2, 0.0);
    }

    fn feed(&mut self, x: &[f64]) {
        for &v in x {
            if self.even.len() == self.odd.len() {
                self.even.push(v);
            } else {
                self.odd.push(v);
            }
        }
    }
}

/// Dot product with four independent accumulators (equal-length slices).
fn dot(a: &[f64], b: &[f64]) -> f64 {
    let (ca, ra) = a.as_chunks::<4>();
    let (cb, rb) = b.as_chunks::<4>();
    let mut acc = [0.0f64; 4];
    for (x, y) in ca.iter().zip(cb) {
        acc[0] += x[0] * y[0];
        acc[1] += x[1] * y[1];
        acc[2] += x[2] * y[2];
        acc[3] += x[3] * y[3];
    }
    let mut sum = (acc[0] + acc[1]) + (acc[2] + acc[3]);
    for (x, y) in ra.iter().zip(rb) {
        sum += x * y;
    }
    sum
}

#[derive(Debug, Clone)]
struct ChannelState {
    /// Bit-level history (`groups - 1` bytes) followed by the current block's bytes.
    s1: Vec<u8>,
    hb: Vec<HalfBandState>,
    /// Output of the stage just run; after the last stage, the block's final-rate samples.
    tmp: Vec<f64>,
}

/// Streaming DSD to PCM decimator. See the module docs for the filter structure.
#[derive(Debug, Clone)]
pub struct DsdToPcm {
    out_rate: u32,
    channels: u16,
    /// Bit-level stage: `groups` tap groups of 8, as one 256-entry table per group, ordered
    /// oldest byte first.
    groups: usize,
    lut: Vec<[f64; 256]>,
    halfbands: Vec<HalfBand>,
    chans: Vec<ChannelState>,
    /// Bytes of an incomplete trailing byte frame from the previous `process` call.
    pending: [u8; MAX_CHANNELS as usize],
    pending_len: usize,
    /// Linear gain times `i32::MAX`.
    scale: f64,
    /// Total group delay in output frames (exact).
    latency: f64,
}

impl DsdToPcm {
    /// `dsd_rate`: 1-bit rate per channel (2_822_400 = DSD64, 3_072_000 for the 48 kHz family,
    /// up to DSD512 and beyond). `out_rate` must be `dsd_rate / 2^k` with k in 3..=9, and at
    /// least 32 kHz. `gain_db` applies to the output. DSD's 0 dB reference is 50 % modulation,
    /// so callers normally pass +6.0.
    pub fn new(
        dsd_rate: u32,
        channels: u16,
        out_rate: u32,
        gain_db: f32,
    ) -> Result<Self, DsdPcmError> {
        if channels == 0 || channels > MAX_CHANNELS {
            return Err(DsdPcmError::Channels(channels));
        }
        if !(MIN_DSD_RATE..=MAX_DSD_RATE).contains(&dsd_rate) {
            return Err(DsdPcmError::DsdRate(dsd_rate));
        }
        let log2_factor = decimation_log2(dsd_rate, out_rate)
            .ok_or(DsdPcmError::OutRate { dsd_rate, out_rate })?;
        if !gain_db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
            return Err(DsdPcmError::Gain(gain_db));
        }

        let stage1 = design_stage1(dsd_rate as f64);
        let groups = stage1.len() / 8;
        let lut = byte_tables(&stage1);

        let fp = passband_edge_hz(out_rate);
        let halfbands: Vec<HalfBand> = (0..log2_factor - MIN_LOG2_FACTOR)
            .map(|s| {
                let stage_out = (dsd_rate >> (MIN_LOG2_FACTOR + s + 1)) as f64;
                design_halfband(stage_out, fp)
            })
            .collect();

        let chans = (0..channels)
            .map(|_| {
                let mut s1 = Vec::with_capacity(groups - 1 + BLOCK_FRAMES);
                s1.resize(groups - 1, IDLE_BYTE);
                let hb = halfbands
                    .iter()
                    .enumerate()
                    .map(|(s, h)| HalfBandState::new(h, BLOCK_FRAMES >> s))
                    .collect();
                ChannelState {
                    s1,
                    hb,
                    tmp: Vec::with_capacity(BLOCK_FRAMES + 4),
                }
            })
            .collect();

        let latency = latency_frames_exact(stage1.len(), &halfbands, log2_factor);
        Ok(Self {
            out_rate,
            channels,
            groups,
            lut,
            halfbands,
            chans,
            pending: [0; MAX_CHANNELS as usize],
            pending_len: 0,
            scale: 10f64.powf(f64::from(gain_db) / 20.0) * f64::from(i32::MAX),
            latency,
        })
    }

    /// `input` holds interleaved DSD_U8 byte frames: one byte per channel per 8 DSD samples, MSB
    /// the earliest sample, bit 1 = +1, bit 0 = -1. Any length works. An incomplete trailing
    /// byte frame is buffered until the next call. Appends interleaved i32 PCM (full scale =
    /// `i32::MAX`, saturating) to `out` and returns the number of frames appended. Each output
    /// frame takes `2^(k-3)` byte frames, so the total count never depends on how the input was
    /// split into calls.
    pub fn process(&mut self, mut input: &[u8], out: &mut Vec<i32>) -> usize {
        let ch = usize::from(self.channels);
        let mut frames = 0;
        if self.pending_len > 0 {
            let take = (ch - self.pending_len).min(input.len());
            self.pending[self.pending_len..self.pending_len + take].copy_from_slice(&input[..take]);
            self.pending_len += take;
            input = &input[take..];
            if self.pending_len < ch {
                return 0;
            }
            self.pending_len = 0;
            let frame = self.pending;
            frames += self.run_block(&frame[..ch], out);
        }
        let full = input.len() / ch * ch;
        for block in input[..full].chunks(BLOCK_FRAMES * ch) {
            frames += self.run_block(block, out);
        }
        let rest = &input[full..];
        self.pending[..rest.len()].copy_from_slice(rest);
        self.pending_len = rest.len();
        frames
    }

    /// Clears all filter history and any buffered partial frame, as if newly constructed.
    pub fn reset(&mut self) {
        for st in &mut self.chans {
            st.s1.clear();
            st.s1.resize(self.groups - 1, IDLE_BYTE);
            for (b, h) in st.hb.iter_mut().zip(&self.halfbands) {
                b.reset(h);
            }
            st.tmp.clear();
        }
        self.pending_len = 0;
    }

    pub fn out_rate(&self) -> u32 {
        self.out_rate
    }

    pub fn channels(&self) -> u16 {
        self.channels
    }

    /// Total group delay of the filter chain in output frames, rounded. Output frame `m` shows
    /// the input as it was `latency` frames earlier.
    #[cfg(test)]
    pub(crate) fn latency_frames(&self) -> u32 {
        self.latency.round() as u32
    }

    /// Total group delay of the filter chain in seconds (not rounded).
    pub fn latency_seconds(&self) -> f64 {
        self.latency / f64::from(self.out_rate)
    }

    /// Runs whole byte frames (`bytes.len()` is a multiple of the channel count) through the
    /// chain and appends the resulting PCM frames to `out`.
    fn run_block(&mut self, bytes: &[u8], out: &mut Vec<i32>) -> usize {
        let ch = usize::from(self.channels);
        let keep = self.groups - 1;
        for (c, st) in self.chans.iter_mut().enumerate() {
            st.tmp.clear();
            st.s1.extend(bytes.iter().skip(c).step_by(ch));
            bit_stage(&self.lut, &st.s1, &mut st.tmp);
            let len = st.s1.len();
            st.s1.copy_within(len - keep.., 0);
            st.s1.truncate(keep);

            for (hb, hs) in self.halfbands.iter().zip(&mut st.hb) {
                hs.feed(&st.tmp);
                st.tmp.clear();
                hb.run(hs, &mut st.tmp);
            }
        }

        let n = self.chans[0].tmp.len();
        debug_assert!(self.chans.iter().all(|st| st.tmp.len() == n));
        out.reserve(n * ch);
        let scale = self.scale;
        let max = f64::from(i32::MAX);
        for i in 0..n {
            for st in &self.chans {
                // Symmetric clipping to +-i32::MAX.
                out.push((st.tmp[i] * scale).round().clamp(-max, max) as i32);
            }
        }
        n
    }
}

/// Bit-level FIR over `s1` (history followed by new bytes): one output per window of
/// `lut.len()` bytes, appended to `dst`. Common table counts get a fully unrolled loop.
fn bit_stage(lut: &[[f64; 256]], s1: &[u8], dst: &mut Vec<f64>) {
    match lut.len() {
        8 => bit_stage_fixed::<8>(lut, s1, dst),
        9 => bit_stage_fixed::<9>(lut, s1, dst),
        10 => bit_stage_fixed::<10>(lut, s1, dst),
        11 => bit_stage_fixed::<11>(lut, s1, dst),
        12 => bit_stage_fixed::<12>(lut, s1, dst),
        groups => {
            for w in s1.windows(groups) {
                let acc = lut.iter().zip(w).map(|(t, &b)| t[usize::from(b)]).sum();
                dst.push(acc);
            }
        }
    }
}

fn bit_stage_fixed<const G: usize>(lut: &[[f64; 256]], s1: &[u8], dst: &mut Vec<f64>) {
    let Ok(lut) = <&[[f64; 256]; G]>::try_from(lut) else {
        unreachable!("table count")
    };
    let n = (s1.len() + 1).saturating_sub(G);
    let start = dst.len();
    dst.resize(start + n, 0.0);
    for (o, i) in dst[start..].iter_mut().zip(0..n) {
        let Ok(w) = <&[u8; G]>::try_from(&s1[i..i + G]) else {
            unreachable!()
        };
        // Two independent sums shorten the floating-point dependency chain.
        let (mut a, mut b) = (0.0, 0.0);
        let mut g = 0;
        while g + 1 < G {
            a += lut[g][usize::from(w[g])];
            b += lut[g + 1][usize::from(w[g + 1])];
            g += 2;
        }
        if g < G {
            a += lut[g][usize::from(w[g])];
        }
        *o = a + b;
    }
}

/// The PCM rate to decimate to. Returns the largest `dsd_rate / 2^k` (k >= 3) that `DsdToPcm`
/// accepts, that is <= `max_rate`, and for which `accept(rate)` is true. Returns `None` if
/// there is no such rate.
pub fn pick_pcm_rate(dsd_rate: u32, max_rate: u32, accept: impl Fn(u32) -> bool) -> Option<u32> {
    if !(MIN_DSD_RATE..=MAX_DSD_RATE).contains(&dsd_rate) {
        return None;
    }
    (MIN_LOG2_FACTOR..=MAX_LOG2_FACTOR)
        .filter(|&k| dsd_rate.is_multiple_of(1 << k))
        .map(|k| dsd_rate >> k)
        .find(|&r| r >= MIN_OUT_RATE && r <= max_rate && accept(r))
}

/// `k` such that `out_rate == dsd_rate / 2^k` exactly, within the supported range.
fn decimation_log2(dsd_rate: u32, out_rate: u32) -> Option<u32> {
    if out_rate < MIN_OUT_RATE {
        return None;
    }
    (MIN_LOG2_FACTOR..=MAX_LOG2_FACTOR).find(|&k| u64::from(out_rate) << k == u64::from(dsd_rate))
}

/// Upper edge of the flat, alias-free band at the final rate: 22 kHz when the output rate
/// leaves room for a transition band, otherwise 2.05 kHz below Nyquist (20 kHz at 44.1 kHz,
/// 21.95 kHz at 48 kHz).
fn passband_edge_hz(out_rate: u32) -> f64 {
    (f64::from(out_rate) / 2.0 - 2_050.0).min(22_000.0)
}

/// Bit-level stage taps: lowpass at `fs/16`, flat to 24 kHz, stopband from `fs/8 - 24 kHz`.
/// The length is a multiple of 8.
fn design_stage1(fs: f64) -> Vec<f64> {
    let stop = fs / 8.0 - STAGE1_KEEP_HZ;
    let width = (stop - STAGE1_KEEP_HZ) / fs;
    let len = kaiser_len(DESIGN_ATTEN_DB, width).div_ceil(8) * 8;
    let fc = (STAGE1_KEEP_HZ + stop) / 2.0 / fs;
    let beta = kaiser_beta(DESIGN_ATTEN_DB);
    let i0_beta = bessel_i0(beta);
    let mid = (len - 1) as f64 / 2.0;
    let mut h: Vec<f64> = (0..len)
        .map(|n| {
            let t = n as f64 - mid;
            let r = t / mid;
            let w = bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt()) / i0_beta;
            2.0 * fc * sinc(2.0 * fc * t) * w
        })
        .collect();
    // Exact symmetry, then unity DC gain.
    for n in 0..len / 2 {
        h[len - 1 - n] = h[n];
    }
    let sum: f64 = h.iter().sum();
    h.iter_mut().for_each(|x| *x /= sum);
    h
}

/// `lut[g][b]`: contribution of the byte at window position `g` (0 = oldest) with value `b`.
/// The window covers taps oldest to newest. Bit `i` (from the LSB) of the newest byte is
/// sample `x[m - i]`, which meets tap `h[i]`.
fn byte_tables(h: &[f64]) -> Vec<[f64; 256]> {
    let groups = h.len() / 8;
    (0..groups)
        .map(|g| {
            let j = groups - 1 - g; // age of this byte, in bytes
            let mut table = [0.0; 256];
            for (b, slot) in table.iter_mut().enumerate() {
                *slot = (0..8)
                    .map(|i| {
                        let tap = h[8 * j + i];
                        if b >> i & 1 == 1 { tap } else { -tap }
                    })
                    .sum();
            }
            table
        })
        .collect()
}

/// Halfband decimating from `2 * out_rate` to `out_rate`, flat to `fp`, with stopband from
/// `out_rate - fp` (everything that would fold into `0..fp`).
fn design_halfband(out_rate: f64, fp: f64) -> HalfBand {
    let width = (out_rate - 2.0 * fp) / (2.0 * out_rate);
    let est = kaiser_len(DESIGN_ATTEN_DB, width);
    let k = (est + 1).div_ceil(4).max(1);
    let len = 4 * k - 1;
    let centre = (len - 1) as f64 / 2.0;
    let beta = kaiser_beta(DESIGN_ATTEN_DB);
    let i0_beta = bessel_i0(beta);
    let mut coeffs: Vec<f64> = (0..k)
        .map(|e| {
            let offset = centre - (2 * e) as f64; // odd distance from the centre
            let r = offset / centre;
            let w = bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt()) / i0_beta;
            0.5 * sinc(offset / 2.0) * w
        })
        .collect();
    // Side taps summing to 0.5 give exactly unity gain at DC and zero gain at Nyquist.
    let side: f64 = 2.0 * coeffs.iter().sum::<f64>();
    coeffs.iter_mut().for_each(|c| *c *= 0.5 / side);
    let kernel = coeffs.iter().chain(coeffs.iter().rev()).copied().collect();
    HalfBand {
        coeffs,
        len,
        kernel,
    }
}

/// Group delay of the whole chain in output frames. Output frame `m` nominally stands for DSD
/// sample `m * 2^k`, and the delay is how far its content lags that.
fn latency_frames_exact(stage1_len: usize, halfbands: &[HalfBand], log2_factor: u32) -> f64 {
    // Final output 0, walked back to a (fractional) index in each stage's input.
    let mut v = 0.0;
    for hb in halfbands.iter().rev() {
        // Output m is centred on input index 2m + 1 - (len - 1) / 2 (zero prefill of len - 2).
        v = 2.0 * v + 1.0 - (hb.len - 1) as f64 / 2.0;
    }
    // Bit-level output n is centred on DSD sample 8n + 7 - (len - 1) / 2.
    let t = 8.0 * v + 7.0 - (stage1_len - 1) as f64 / 2.0;
    -t / f64::from(1u32 << log2_factor)
}

fn sinc(x: f64) -> f64 {
    if x == 0.0 {
        1.0
    } else {
        let px = std::f64::consts::PI * x;
        px.sin() / px
    }
}

/// Kaiser window `beta` for a stopband attenuation of `atten_db`.
fn kaiser_beta(atten_db: f64) -> f64 {
    if atten_db > 50.0 {
        0.1102 * (atten_db - 8.7)
    } else if atten_db >= 21.0 {
        0.5842 * (atten_db - 21.0).powf(0.4) + 0.07886 * (atten_db - 21.0)
    } else {
        0.0
    }
}

/// Kaiser's length estimate for `atten_db` and a transition width in cycles per sample.
fn kaiser_len(atten_db: f64, width: f64) -> usize {
    ((atten_db - 7.95) / (14.36 * width)).ceil() as usize + 1
}

/// Modified Bessel function of the first kind, order 0 (power series).
fn bessel_i0(x: f64) -> f64 {
    let q = x * x / 4.0;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut k = 1.0;
    while term > sum * 1e-17 {
        term *= q / (k * k);
        sum += term;
        k += 1.0;
    }
    sum
}

#[cfg(test)]
mod tests;
