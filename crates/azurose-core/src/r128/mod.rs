//! Pure-Rust ITU-R BS.1770-4 / EBU R128 loudness & sample-peak analyzer for ReplayGain 2.0.
//!
//! Computes integrated loudness (LUFS) with 400 ms overlapping blocks (100 ms hop), dual-stage
//! gating (-70 LKFS absolute gate and -10 LU relative gate), and ReplayGain 2.0 target loudness
//! (-18.0 LUFS), plus pooled album gain across all tracks of an album.
//!
//! The behaviour matches `libebur128` / `rsgain` where the WP2.7 owner decisions bind it
//! (ADR 0003):
//!
//! - Channel weights follow the libebur128 layouts: 1–3 channels all 1.0; 4 channels
//!   `1.0, 1.0, 1.41, 1.41`; 5 channels `1.0, 1.0, 1.0, 1.41, 1.41`; 6 channels
//!   `1.0, 1.0, 1.0, 0.0 (LFE), 1.41, 1.41`; with more than 6 channels the first six keep the
//!   6-channel weights and every channel at index 6 or above is ignored (weight 0.0).
//! - A track shorter than one 400 ms block has no loudness: [`R128TrackResult::integrated_lufs`]
//!   is `f32::NEG_INFINITY`, gain and peak are 0.0 (rsgain reports the same), and it contributes
//!   no block energies or peak to album pooling. The same applies when every block falls below
//!   the absolute gate (for example a silent track): rsgain reports no loudness and a zero peak.
//! - The ReplayGain gain is **not** clamped to a range (Android 1.0.1 clamped to [-40, +24] dB);
//!   only the sample peak is clamped to [0, 10]. Non-finite input samples are ignored.
//! - Clip prevention (rsgain `-c p`) is a separate step: [`track_gain_with_clip_prevention`] and
//!   [`album_gain_with_clip_prevention`] lower a positive gain until the peak reaches 0 dBFS.
//!
//! Input is decoded PCM. Android feeds interleaved bytes ([`R128Analyzer::feed_s16le`],
//! [`R128Analyzer::feed_s24le`], [`R128Analyzer::feed_s32le`], [`R128Analyzer::feed_f32le`]);
//! a Symphonia-style decoder can feed one `f32` plane per channel through
//! [`R128Analyzer::feed_planar_f32`].

use std::f64::consts::PI;

/// ReplayGain 2.0 reference loudness in LUFS (matches `rsgain` / `loudgain` / `foobar2000`).
pub const REPLAYGAIN_TARGET_LUFS: f64 = -18.0;

/// Absolute gating threshold in LKFS (ITU-R BS.1770-4).
const ABSOLUTE_GATE_LKFS: f64 = -70.0;
/// Relative gating offset in LU below the ungated-above-absolute mean.
const RELATIVE_GATE_LU: f64 = -10.0;
/// Maximum peak allowed by clip prevention, linear (0 dBFS).
pub const MAX_PEAK_LINEAR: f64 = 1.0;

#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn new(b0: f64, b1: f64, b2: f64, a1: f64, a2: f64) -> Self {
        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

#[inline(always)]
fn decode_s16le(b: &[u8]) -> f64 {
    f64::from(i16::from_le_bytes([b[0], b[1]])) / 32_768.0
}

#[inline(always)]
fn decode_s24le(b: &[u8]) -> f64 {
    // Sign-extend the packed 24-bit sample through the top of an i32.
    f64::from(i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) / 8_388_608.0
}

#[inline(always)]
fn decode_s32le(b: &[u8]) -> f64 {
    f64::from(i32::from_le_bytes([b[0], b[1], b[2], b[3]])) / 2_147_483_648.0
}

#[inline(always)]
fn decode_f32le(b: &[u8]) -> f64 {
    f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Computes the two ITU-R BS.1770-4 K-weighting biquad stages for `sample_rate` Hz using the
/// bilinear transform (exact match to ITU-R BS.1770-4 Table 1 at 48 kHz and `libebur128` at all
/// other sample rates).
fn k_weighting_filters(sample_rate: u32) -> (Biquad, Biquad) {
    let fs = f64::from(sample_rate.max(8_000));

    // Stage 1: Acoustic head-effect high-shelf (+4 dB above ~1681.97 Hz, Q = 0.7071752369554196).
    let f0_pre = 1681.974450955533;
    let g_pre = 3.999843853973347;
    let q_pre = 0.7071752369554196;
    let k = (PI * f0_pre / fs).tan();
    let vh = 10f64.powf(g_pre / 20.0);
    let vb = vh.powf(0.4996667741545416);
    let a0 = 1.0 + k / q_pre + k * k;
    let pre = Biquad::new(
        (vh + vb * k / q_pre + k * k) / a0,
        2.0 * (k * k - vh) / a0,
        (vh - vb * k / q_pre + k * k) / a0,
        2.0 * (k * k - 1.0) / a0,
        (1.0 - k / q_pre + k * k) / a0,
    );

    // Stage 2: Revised Low-frequency B-curve (RLB) high-pass (~38.135 Hz, Q = 0.5003270373238773).
    let f0_rlb = 38.13547087602444;
    let q_rlb = 0.5003270373238773;
    let kr = (PI * f0_rlb / fs).tan();
    let ar0 = 1.0 + kr / q_rlb + kr * kr;
    let rlb = Biquad::new(
        1.0,
        -2.0,
        1.0,
        2.0 * (kr * kr - 1.0) / ar0,
        (1.0 - kr / q_rlb + kr * kr) / ar0,
    );

    (pre, rlb)
}

/// Channel weighting factor `G_i` per ITU-R BS.1770-4 as applied by libebur128/rsgain: 1.0 for
/// L/R/C, 0.0 for LFE, 1.41 for Ls/Rs. With more than 6 channels only the first six count.
fn channel_weight(ch: usize, total_channels: usize) -> f64 {
    match total_channels {
        0..=3 => 1.0,
        4 => match ch {
            0 | 1 => 1.0,
            _ => 1.41,
        },
        5 => {
            if ch < 3 {
                1.0
            } else {
                1.41
            }
        }
        _ => match ch {
            0..=2 => 1.0,
            3 => 0.0, // LFE
            4 | 5 => 1.41,
            _ => 0.0, // 7.1 and wider layouts: libebur128/rsgain ignore these channels.
        },
    }
}

/// Result of analyzing one audio track with EBU R128.
#[derive(Debug, Clone)]
pub struct R128TrackResult {
    /// ReplayGain 2.0 gain in dB, before clip prevention. 0.0 when there is no loudness.
    pub gain_db: f32,
    /// Measured sample peak, clamped to [0, 10]. 0.0 when there is no loudness (as rsgain).
    pub peak: f32,
    /// Integrated loudness in LUFS; `f32::NEG_INFINITY` when no gating block survived.
    pub integrated_lufs: f32,
    /// Per-400ms-block weighted mean-square energies (retained for exact pooled album gating).
    pub block_energies: Vec<f64>,
}

/// Streaming EBU R128 loudness & peak analyzer for a single track.
pub struct R128Analyzer {
    channels: usize,
    filters: Vec<(Biquad, Biquad)>,
    weights: Vec<f64>,
    hop_frames: usize,
    frames_in_hop: usize,
    cur_hop_energy: f64,
    /// Last 4 consecutive 100 ms hop energies forming a sliding 400 ms block.
    hop_ring: [f64; 4],
    hop_count: usize,
    block_energies: Vec<f64>,
    peak: f64,
}

impl R128Analyzer {
    pub fn new(sample_rate: u32, channels: u8) -> Self {
        let ch = usize::from(channels.max(1));
        let (pre, rlb) = k_weighting_filters(sample_rate);
        let filters = vec![(pre, rlb); ch];
        let weights = (0..ch).map(|c| channel_weight(c, ch)).collect();
        // 100 ms hop -> 4 hops = 400 ms gating block (75% overlap).
        let hop_frames = ((u64::from(sample_rate.max(8_000)) + 5) / 10).max(1) as usize;
        Self {
            channels: ch,
            filters,
            weights,
            hop_frames,
            frames_in_hop: 0,
            cur_hop_energy: 0.0,
            hop_ring: [0.0; 4],
            hop_count: 0,
            block_energies: Vec::new(),
            peak: 0.0,
        }
    }

    /// Feeds interleaved signed 16-bit little-endian PCM bytes (`S16_LE`).
    pub fn feed_s16le(&mut self, bytes: &[u8]) {
        let fast = self.channels == 2;
        self.feed_pcm::<2>(bytes, fast, decode_s16le);
    }

    /// Feeds interleaved signed 24-bit little-endian packed PCM bytes (`S24_3LE`, 3 bytes/sample).
    pub fn feed_s24le(&mut self, bytes: &[u8]) {
        let fast = self.channels == 2;
        self.feed_pcm::<3>(bytes, fast, decode_s24le);
    }

    /// Feeds interleaved signed 32-bit little-endian PCM bytes (`S32_LE`).
    pub fn feed_s32le(&mut self, bytes: &[u8]) {
        let fast = self.channels == 2;
        self.feed_pcm::<4>(bytes, fast, decode_s32le);
    }

    /// Feeds interleaved IEEE-754 32-bit little-endian float PCM bytes (`F32_LE`). Non-finite
    /// samples (NaN / ±Inf) are ignored.
    pub fn feed_f32le(&mut self, bytes: &[u8]) {
        let fast = self.channels == 2;
        self.feed_pcm::<4>(bytes, fast, decode_f32le);
    }

    /// Feeds one planar `f32` slice per channel (Symphonia style).
    ///
    /// Frame `i` reads `planes[c][i]` for each analyzer channel `c`. The number of frames fed is
    /// the shortest plane, so a caller may hand over the blocks of one decoded packet; extra
    /// planes beyond the analyzer's channel count are ignored, and non-finite samples are
    /// skipped. Calls may be split anywhere: filter and gating state carry across calls.
    pub fn feed_planar_f32(&mut self, planes: &[&[f32]]) {
        let frames = planes.iter().map(|p| p.len()).min().unwrap_or(0);
        for i in 0..frames {
            let mut frame_energy = 0.0;
            for (c, plane) in planes.iter().take(self.channels).enumerate() {
                let x = f64::from(plane[i]);
                if !x.is_finite() {
                    continue;
                }
                let abs_x = x.abs();
                if abs_x > self.peak {
                    self.peak = abs_x;
                }
                let (pre, rlb) = &mut self.filters[c];
                let y = rlb.process(pre.process(x));
                frame_energy += self.weights[c] * y * y;
            }
            self.push_frame_energy(frame_energy);
        }
    }

    /// Shared interleaved-PCM loop. `decode` maps one `BPS`-byte sample to `[-1.0, 1.0)`; a
    /// non-finite result skips that sample. `stereo_fast` selects the 2-channel path that keeps
    /// both channels' biquad state and the peak in locals instead of indexing `self.filters`.
    #[inline(always)]
    fn feed_pcm<const BPS: usize>(
        &mut self,
        bytes: &[u8],
        stereo_fast: bool,
        decode: fn(&[u8]) -> f64,
    ) {
        if stereo_fast && self.channels == 2 {
            let (mut l_pre, mut l_rlb) = self.filters[0];
            let (mut r_pre, mut r_rlb) = self.filters[1];
            let (wl, wr) = (self.weights[0], self.weights[1]);
            let mut peak = self.peak;
            for frame in bytes.chunks_exact(2 * BPS) {
                let mut frame_energy = 0.0;
                let xl = decode(&frame[..BPS]);
                if xl.is_finite() {
                    peak = peak.max(xl.abs());
                    let y = l_rlb.process(l_pre.process(xl));
                    frame_energy += wl * y * y;
                }
                let xr = decode(&frame[BPS..]);
                if xr.is_finite() {
                    peak = peak.max(xr.abs());
                    let y = r_rlb.process(r_pre.process(xr));
                    frame_energy += wr * y * y;
                }
                self.push_frame_energy(frame_energy);
            }
            self.filters[0] = (l_pre, l_rlb);
            self.filters[1] = (r_pre, r_rlb);
            self.peak = peak;
            return;
        }

        let frame_bytes = self.channels * BPS;
        if frame_bytes == 0 {
            return;
        }
        for frame in bytes.chunks_exact(frame_bytes) {
            let mut frame_energy = 0.0;
            for (c, sample) in frame.as_chunks::<BPS>().0.iter().enumerate() {
                let x = decode(sample);
                if !x.is_finite() {
                    continue;
                }
                let abs_x = x.abs();
                if abs_x > self.peak {
                    self.peak = abs_x;
                }
                let (pre, rlb) = &mut self.filters[c];
                let y = rlb.process(pre.process(x));
                frame_energy += self.weights[c] * y * y;
            }
            self.push_frame_energy(frame_energy);
        }
    }

    #[inline]
    fn push_frame_energy(&mut self, frame_energy: f64) {
        self.cur_hop_energy += frame_energy;
        self.frames_in_hop += 1;
        if self.frames_in_hop >= self.hop_frames {
            let mean_hop = self.cur_hop_energy / (self.hop_frames as f64);
            self.hop_ring[self.hop_count % 4] = mean_hop;
            self.hop_count += 1;
            self.cur_hop_energy = 0.0;
            self.frames_in_hop = 0;
            if self.hop_count >= 4 {
                let block_mean = 0.25
                    * (self.hop_ring[0] + self.hop_ring[1] + self.hop_ring[2] + self.hop_ring[3]);
                self.block_energies.push(block_mean);
            }
        }
    }

    /// Finalizes integrated loudness, ReplayGain 2.0 track gain, and sample peak.
    ///
    /// A track with no surviving 400 ms block (shorter than 400 ms, or every block below the
    /// absolute gate) gets `integrated_lufs = f32::NEG_INFINITY`, `gain_db = 0.0` and
    /// `peak = 0.0`, exactly like rsgain; its measured peak is deliberately not reported and its
    /// (empty) block list adds nothing to [`album_loudness_lufs`].
    pub fn finish(self) -> R128TrackResult {
        let Some(lufs) = integrated_loudness_lufs(&self.block_energies) else {
            return R128TrackResult {
                gain_db: 0.0,
                peak: 0.0,
                integrated_lufs: f32::NEG_INFINITY,
                block_energies: self.block_energies,
            };
        };
        R128TrackResult {
            gain_db: (REPLAYGAIN_TARGET_LUFS - lufs) as f32,
            peak: self.peak.clamp(0.0, 10.0) as f32,
            integrated_lufs: lufs as f32,
            block_energies: self.block_energies,
        }
    }
}

/// Computes exact EBU R128 integrated loudness (LUFS) from 400 ms block mean-square energies.
pub fn integrated_loudness_lufs(blocks: &[f64]) -> Option<f64> {
    gated_loudness_lufs(blocks.iter().copied())
}

/// Dual-gated integrated loudness over any re-iterable sequence of block energies (two streaming
/// passes over `blocks`; nothing is collected).
fn gated_loudness_lufs<I: Iterator<Item = f64> + Clone>(blocks: I) -> Option<f64> {
    // Absolute gate threshold in linear mean-square power: 10^((-70 + 0.691) / 10).
    let abs_thresh = 10f64.powf((ABSOLUTE_GATE_LKFS + 0.691) / 10.0);
    let mut sum1 = 0.0;
    let mut cnt1 = 0usize;
    for e in blocks.clone() {
        if e > abs_thresh {
            sum1 += e;
            cnt1 += 1;
        }
    }
    if cnt1 == 0 {
        return None;
    }
    let gamma_a = -0.691 + 10.0 * (sum1 / (cnt1 as f64)).log10();
    let rel_thresh = 10f64.powf((gamma_a + RELATIVE_GATE_LU + 0.691) / 10.0);

    let mut sum2 = 0.0;
    let mut cnt2 = 0usize;
    for e in blocks {
        if e > abs_thresh && e > rel_thresh {
            sum2 += e;
            cnt2 += 1;
        }
    }
    if cnt2 == 0 {
        return None;
    }
    let lufs = -0.691 + 10.0 * (sum2 / (cnt2 as f64)).log10();
    lufs.is_finite().then_some(lufs)
}

/// Computes pooled EBU R128 album gain and peak across multiple analyzed tracks: pools every
/// track's block energies in two streaming passes without cloning tracks or concatenating their
/// blocks. Tracks without blocks (shorter than 400 ms, or fully gated) contribute nothing.
///
/// The gain is the raw pooled gain; apply [`clip_prevented_gain_db`] (or use
/// [`album_gain_with_clip_prevention`]) before writing tags.
pub fn compute_album_replay_gain_iter<'a, I>(tracks: I) -> (f32, f32)
where
    I: IntoIterator<Item = &'a R128TrackResult>,
    I::IntoIter: Clone,
{
    let tracks = tracks.into_iter();
    let max_peak = tracks.clone().map(|t| t.peak).fold(0.0f32, f32::max);
    let blocks = tracks.flat_map(|t| t.block_energies.iter().copied());
    let gain_db = gated_loudness_lufs(blocks)
        .map(|l| (REPLAYGAIN_TARGET_LUFS - l) as f32)
        .unwrap_or(0.0);
    (gain_db, max_peak)
}

/// Album integrated loudness (LUFS) from every track's pooled gating blocks, or `None` when no
/// block survives the gate. Tracks shorter than one 400 ms block contribute nothing.
pub fn album_loudness_lufs<'a, I>(tracks: I) -> Option<f32>
where
    I: IntoIterator<Item = &'a R128TrackResult>,
    I::IntoIter: Clone,
{
    gated_loudness_lufs(
        tracks
            .into_iter()
            .flat_map(|t| t.block_energies.iter().copied()),
    )
    .map(|lufs| lufs as f32)
}

/// Clip prevention with rsgain `-c p` semantics: only a positive gain is lowered, and only when
/// `peak * 10^(gain/20)` would exceed 0 dBFS ([`MAX_PEAK_LINEAR`]), i.e. the gain is capped at
/// `20 * log10(1 / peak)`. A non-positive or non-finite gain, and a zero or non-finite peak, are
/// returned unchanged. `peak` above 1.0 (a clipped float source) yields a negative cap.
pub fn clip_prevented_gain_db(gain_db: f32, peak: f32) -> f32 {
    if !gain_db.is_finite() || gain_db <= 0.0 || !peak.is_finite() || peak <= 0.0 {
        return gain_db;
    }
    let cap_db = 20.0 * (MAX_PEAK_LINEAR / f64::from(peak)).log10();
    if f64::from(gain_db) > cap_db {
        cap_db as f32
    } else {
        gain_db
    }
}

/// The track gain to write, with clip prevention applied against the track's own sample peak.
pub fn track_gain_with_clip_prevention(result: &R128TrackResult) -> f32 {
    clip_prevented_gain_db(result.gain_db, result.peak)
}

/// Pooled album gain and peak, with clip prevention applied against the album peak.
pub fn album_gain_with_clip_prevention<'a, I>(tracks: I) -> (f32, f32)
where
    I: IntoIterator<Item = &'a R128TrackResult>,
    I::IntoIter: Clone,
{
    let (gain_db, peak) = compute_album_replay_gain_iter(tracks);
    (clip_prevented_gain_db(gain_db, peak), peak)
}

#[cfg(test)]
mod tests;
