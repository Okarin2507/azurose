//! Pure playback policies: position-tick throttling and the post-seek stale-position guard.
//!
//! These are kept free of coordinator state so they can be tested directly, as in the legacy
//! controller.

use std::time::{Duration, Instant};

use crate::protocol::types::PlaybackTickMode;

/// Position ticks closer together than this are merged unless the shown second changes.
pub(crate) const PLAYBACK_TICK_MIN: Duration = Duration::from_millis(250);

/// How long after a seek a far-off `time-pos` counts as a stale reply.
pub(crate) const SEEK_GUARD: Duration = Duration::from_millis(1500);

/// A position this close to the seek target means mpv has reached it.
pub(crate) const SEEK_GUARD_NEAR_S: f64 = 2.0;

/// Whether a periodic position tick is due.
///
/// Explicit state changes (`PlaybackState`: play/pause, seek, new track, duration change) always
/// bypass this check; it only throttles the periodic ticks.
pub(crate) fn playback_tick_due(
    mode: PlaybackTickMode,
    last: Option<(Instant, i64, bool, f64)>,
    now: Instant,
    position_s: f64,
    is_playing: bool,
    duration_s: f64,
) -> bool {
    let Some((at, second, playing, duration)) = last else {
        return true;
    };
    if playing != is_playing || (duration - duration_s).abs() > 0.001 {
        return true;
    }
    match mode {
        PlaybackTickMode::Active => {
            second != position_s.floor() as i64 || now.duration_since(at) >= PLAYBACK_TICK_MIN
        }
        PlaybackTickMode::Unfocused => second != position_s.floor() as i64,
        PlaybackTickMode::Paused => false,
    }
}

/// Whether changing the tick mode should force one playback event.
///
/// Resuming from `Paused` always emits (the UI missed everything); upgrading while playing emits
/// so the faster rate starts immediately; downgrades and paused-and-not-playing changes wait for
/// the next regular tick.
pub(crate) fn should_emit_on_tick_mode_change(
    prev: PlaybackTickMode,
    next: PlaybackTickMode,
    is_playing: bool,
) -> bool {
    prev != next
        && next != PlaybackTickMode::Paused
        && (prev == PlaybackTickMode::Paused || is_playing)
}

/// True for a `time-pos` that predates the last seek (the poll reply already in flight when the
/// seek was sent): it would snap the seek bar back to the old position for a moment. The guard
/// ends at the first position near the target, or after [`SEEK_GUARD`].
pub(crate) fn stale_after_seek(guard: &mut Option<(f64, Instant)>, t: f64, now: Instant) -> bool {
    let Some((target, at)) = *guard else {
        return false;
    };
    if now.saturating_duration_since(at) >= SEEK_GUARD || (t - target).abs() <= SEEK_GUARD_NEAR_S {
        *guard = None;
        return false;
    }
    true
}

#[cfg(test)]
mod tests;
