//! Pure crossfade decision and equal-power curve.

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

    /// The curve itself lives in `azurose_core::backend` so the backend executes exactly the
    /// policy the engine decided on. Only the policy tests call it now (the backend steps the
    /// fade), but they are the contract for the shared function.
    #[cfg(test)]
    pub(crate) fn equal_power_gains(t: f64, base_vol: f64) -> (f64, f64) {
        azurose_core::backend::equal_power_gains(t, base_vol)
    }
}

#[cfg(test)]
mod tests;
