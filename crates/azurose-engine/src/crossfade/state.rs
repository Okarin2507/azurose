//! The engine-side state of an active crossfade.
//!
//! The spare stream, its volume curve and the swap live in the backend (`MpvBackend` on the
//! desktop). The engine keeps only what it needs for decisions and protocol events: the target
//! item's runtime key, its queue slot and its path (so tag writes and ReplayGain deferrals can
//! avoid the file being played by the spare stream).

use azurose_core::PlayableTrack;
use azurose_core::backend::PlaybackBackend;

use crate::protocol::types::QueueRef;

struct ActiveFade {
    track: PlayableTrack,
    target_ref: QueueRef,
}

/// The single active fade, if any. Never active on Direct output.
#[derive(Default)]
pub(crate) struct CrossfadeState {
    active: Option<ActiveFade>,
}

impl CrossfadeState {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn is_active(&self) -> bool {
        self.active.is_some()
    }

    pub(crate) fn active_target(&self) -> Option<(&str, QueueRef)> {
        self.active
            .as_ref()
            .map(|fade| (fade.track.runtime_key(), fade.target_ref))
    }

    pub(crate) fn active_target_path(&self) -> Option<&str> {
        self.active
            .as_ref()
            .and_then(|fade| fade.track.local_track())
            .map(|t| t.file_path.as_str())
    }

    /// The full target item, kept because the queue may be edited while the fade runs.
    pub(crate) fn active_track(&self) -> Option<&PlayableTrack> {
        self.active.as_ref().map(|fade| &fade.track)
    }

    /// Records the fade the backend just started.
    pub(crate) fn begin(&mut self, track: PlayableTrack, target_ref: QueueRef) {
        self.active = Some(ActiveFade { track, target_ref });
    }

    /// Forgets the fade without touching the backend (used after a swap completed).
    pub(crate) fn clear(&mut self) {
        self.active = None;
    }

    /// Cancels the fade in the backend when one is active and forgets it.
    pub(crate) fn cancel(
        &mut self,
        backend: &mut dyn PlaybackBackend,
        restore_vol: f64,
        muted: bool,
    ) {
        if self.active.take().is_some() {
            backend.cancel_crossfade(restore_vol, muted);
        }
    }
}
