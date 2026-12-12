//! Play counting: accumulates active listening time without counting seeks.

use azurose_core::PlayStats;

#[derive(Debug, Default)]
pub(crate) struct PlayTracker {
    track_id: Option<String>,
    heard_seconds: f64,
    last_pos: Option<f64>,
    recorded: bool,
    /// The finished listen of this play was handed out by [`PlayTracker::take_finished`].
    taken: bool,
}

impl PlayTracker {
    pub(crate) fn reset(&mut self, track_id: Option<String>) {
        self.reset_at(track_id, 0.0, 0.0);
    }

    pub(crate) fn reset_at(
        &mut self,
        track_id: Option<String>,
        start_pos: f64,
        initial_heard: f64,
    ) {
        self.track_id = track_id;
        self.heard_seconds = initial_heard.max(0.0);
        // Track playback from `start_pos` so resuming mid-track does not credit `0..start_pos`,
        // while a crossfade overlap can carry its initial heard credit forward.
        self.last_pos = Some(start_pos.max(0.0));
        self.recorded = false;
        self.taken = false;
    }

    #[cfg_attr(not(feature = "ytm"), allow(dead_code))] // resume is a YTM-only path
    pub(crate) fn snapshot_for_resume(&self, key: &str) -> Option<(f64, bool)> {
        if self.track_id.as_deref() == Some(key) && !self.taken {
            Some((self.heard_seconds, self.recorded))
        } else {
            None
        }
    }

    pub(crate) fn restore_at(
        &mut self,
        track_id: String,
        start_pos: f64,
        heard: f64,
        recorded: bool,
    ) {
        self.track_id = Some(track_id);
        self.heard_seconds = heard.max(0.0);
        self.last_pos = Some(start_pos.max(0.0));
        self.recorded = recorded;
        self.taken = false;
    }

    /// Listening time needed: the play threshold less one poll gap, since the polls never land
    /// exactly on the end (short tracks have to be heard in full, which the summed poll deltas never
    /// reach).
    fn needed(duration: f64) -> f64 {
        let full = PlayStats::threshold(duration);
        (full - Self::POLL_SLACK_S).max(full * 0.5)
    }

    /// The longest position poll interval (power-saver tier).
    const POLL_SLACK_S: f64 = 1.0;

    /// Accumulates active listening time without letting seeks trigger spurious play counts.
    pub(crate) fn on_time_pos(
        &mut self,
        pos: f64,
        duration: f64,
        is_playing: bool,
    ) -> Option<String> {
        let id = self.track_id.as_ref()?;
        if !is_playing {
            self.last_pos = Some(pos);
            return None;
        }
        // Keep accumulating after the play was counted: the listen history wants the full time.
        if let Some(prev) = self.last_pos {
            let delta = pos - prev;
            if delta > 0.0 && delta <= 2.5 {
                self.heard_seconds += delta;
            }
        }
        self.last_pos = Some(pos);
        if !self.recorded && self.heard_seconds >= Self::needed(duration) {
            self.recorded = true;
            Some(id.clone())
        } else {
            None
        }
    }

    /// `(track_id, heard_seconds)` of the current play iff it was counted and not yet taken.
    pub(crate) fn take_finished(&mut self) -> Option<(String, f64)> {
        if !self.recorded || self.taken {
            return None;
        }
        self.taken = true;
        Some((self.track_id.clone()?, self.heard_seconds))
    }
}

#[cfg(test)]
mod tests;
