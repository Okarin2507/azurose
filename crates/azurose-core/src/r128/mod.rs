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

mod analyzer;
mod gain;

pub use analyzer::{
    R128Analyzer, R128TrackResult, album_loudness_lufs, integrated_loudness_lufs,
};
pub use gain::{
    MAX_PEAK_LINEAR, album_gain_with_clip_prevention, clip_prevented_gain_db,
    compute_album_replay_gain_iter, track_gain_with_clip_prevention,
};

#[cfg(test)]
use analyzer::{channel_weight, decode_f32le, decode_s16le, decode_s24le};

/// ReplayGain 2.0 reference loudness in LUFS (matches `rsgain` / `loudgain` / `foobar2000`).
pub const REPLAYGAIN_TARGET_LUFS: f64 = -18.0;

#[cfg(test)]
mod tests;
