//! The 1 s housekeeping tick and the output status event.
//!
//! Ported from `legacy/desktop-iced/src/controller/audio.rs:1213-1424`. The mixer poll, live-filter
//! settle and bridge events now live in the backend (`PlaybackBackend::tick`/`poll_events`); this
//! module keeps the settings/session saves and the protocol side.

use std::time::Duration;
use crate::backend::PlaybackBackend as _;

use super::device::direct_status;
use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::DirectStatus;

impl Coordinator {
    /// The 1 s tick: let the backend poll its hardware, then save what the engine owns.
    pub(crate) async fn poll_external_mixer_and_save(&mut self) {
        self.mpv.tick().await;

        if let Some(since) = self.settings_dirty_since
            && since.elapsed() >= Duration::from_millis(800)
        {
            self.settings_dirty_since = None;
            self.save_settings_async();
        }

        // Playback position is saved every 15 s while playing, and on pause/seek/track change
        // through the explicit `save_session_state_async` calls.
        if self.is_playing && self.session_last_saved.elapsed() >= Duration::from_secs(15) {
            self.save_session_state_async();
        }
    }

    pub(crate) fn emit_direct_status(&self) {
        self.emit(EventKind::Audio(event::audio::Event::DirectStatus(
            self.direct_status(),
        )));
    }

    /// The current output/Direct status. Shared by `DirectStatus` events and the attach snapshot.
    pub(crate) fn direct_status(&self) -> DirectStatus {
        direct_status(&self.settings, &self.output_status)
    }
}
