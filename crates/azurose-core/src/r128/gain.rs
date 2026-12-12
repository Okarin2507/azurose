//! ReplayGain 2.0 gains from measured loudness: album pooling and clip prevention.

use super::R128TrackResult;
use super::REPLAYGAIN_TARGET_LUFS;
use super::analyzer::gated_loudness_lufs;

/// Maximum peak allowed by clip prevention, linear (0 dBFS).
pub const MAX_PEAK_LINEAR: f64 = 1.0;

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
