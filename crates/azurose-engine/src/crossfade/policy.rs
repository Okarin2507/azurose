//! Pure crossfade decision and equal-power curve.

use std::f64::consts::FRAC_PI_2;

use azurose_core::PlayableTrack;

use crate::protocol::types::RepeatMode;

pub(crate) struct CrossfadeMath;

impl CrossfadeMath {
    /// Whether a crossfade applies between two different queue slots.
    pub(crate) fn should_crossfade(
        crossfade_seconds: i32,
        repeat: RepeatMode,
        is_direct: bool,
        shuffle: bool,
        current: &PlayableTrack,
        next: &PlayableTrack,
    ) -> bool {
        // Direct output: one stream on the card. HTTP streams do not crossfade in Phase 1.
        if crossfade_seconds <= 0
            || repeat == RepeatMode::One
            || is_direct
            || !current.is_local()
            || !next.is_local()
        {
            return false;
        }
        // An album heard in order stays gapless.
        if !shuffle && !current.album().is_empty() && current.album() == next.album() {
            return false;
        }
        // Too short to overlap.
        current.duration() <= 0.0 || current.duration() >= f64::from(crossfade_seconds) * 2.0 + 2.0
    }

    pub(crate) fn equal_power_gains(t: f64, base_vol: f64) -> (f64, f64) {
        let t = t.clamp(0.0, 1.0);
        let base = base_vol.clamp(0.0, 1.0);
        let theta = t * FRAC_PI_2;
        let fade_out = base * theta.cos().max(0.0).cbrt();
        let fade_in = base * theta.sin().max(0.0).cbrt();
        (fade_out, fade_in)
    }
}

#[cfg(test)]
mod tests;
