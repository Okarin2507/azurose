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
//!    `passband_edge_hz`). It removes everything that would alias into that band and nothing
//!    more, so the early, fast stages stay very short.
//!
//! Every filter is a Kaiser-windowed sinc designed at construction for `DESIGN_ATTEN_DB` of
//! stopband attenuation. All filtering after the bit-level stage runs in `f64`.

mod converter;

pub use converter::{DsdPcmError, DsdToPcm, MAX_CHANNELS, pick_pcm_rate};

#[cfg(test)]
use converter::{BLOCK_FRAMES, IDLE_BYTE, MIN_OUT_RATE, STAGE1_KEEP_HZ, design_stage1, passband_edge_hz};

#[cfg(test)]
mod tests;
