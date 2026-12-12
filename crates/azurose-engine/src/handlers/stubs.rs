//! The one place where WP3.2 step 2b/3 domains are stubbed.
//!
//! Step 2a ports the runtime, coordinator, persistence and the transport/audio/settings/
//! integrations domains. Library, collections/playlists, tags, listens, lyrics, ReplayGain, YTM
//! and the two-section queue arrive in later steps; until then their command arms log a warning
//! and do nothing, and the coordinator helpers they used return neutral values.
//!
//! This module is deleted as those handlers move in. Never grow protocol state here.

use std::path::PathBuf;

use azurose_audio_mpv::PlayTarget;
use azurose_core::{PlayableTrack, YtmTrack};
use tracing::warn;

use crate::coordinator::Coordinator;
use crate::protocol::Command;

impl Coordinator {
    pub(crate) fn not_yet_ported(&self, what: &str) {
        warn!(
            target: "azurose_engine::not_yet_ported",
            "{what}: not yet ported (WP3.2 step 2b/3)"
        );
    }

    pub(crate) fn handle_not_yet_ported(&self, cmd: Command) {
        let domain = match cmd {
            Command::Collections(_) => "Collections command",
            Command::Playlists(_) => "Playlists command",
            Command::Library(_) => "Library command",
            Command::Tags(_) => "Tags command",
            Command::Lyrics(_) => "Lyrics command",
            Command::History(_) => "History command",
            Command::Ytm(_) => "Ytm command",
            _ => "Command",
        };
        self.not_yet_ported(domain);
    }

    // --- Library (step 2b) -------------------------------------------------------------

    pub(crate) async fn sync_folder_watcher(&mut self) {
        self.not_yet_ported("sync_folder_watcher");
    }

    pub(crate) fn rescan_library(&mut self) {
        self.not_yet_ported("rescan_library");
    }

    pub(crate) fn handle_watched_paths(&mut self, _paths: Vec<PathBuf>) {
        self.not_yet_ported("handle_watched_paths");
    }

    pub(crate) fn start_startup_sync(&mut self) {
        self.not_yet_ported("start_startup_sync");
    }

    pub(crate) async fn open_uris(&mut self, _uris: Vec<String>) {
        self.not_yet_ported("open_uris");
    }

    // --- Listens (step 2b) -------------------------------------------------------------

    pub(crate) fn finalize_listen(&mut self) {
        // No-op until the listens handler owns `listen_current`.
    }

    pub(crate) fn begin_listen(&mut self, _track: &PlayableTrack, _pos_s: f64) {
        // No-op until the listens handler owns `listen_current`.
    }

    // --- Lyrics and accent colour (step 2b) --------------------------------------------

    pub(crate) fn load_lyrics_async(&mut self, _track: &PlayableTrack) {
        // No-op until the lyrics handler owns `lyrics_done_rx`.
    }

    pub(crate) fn load_accent_async(&mut self, _track: Option<&PlayableTrack>) {
        // No-op until the lyrics handler owns `accent_done_rx`.
    }

    // --- ReplayGain (step 2b) ----------------------------------------------------------

    pub(crate) fn spawn_rsgain_probe(&mut self, _warn_if_missing: bool) {
        // No-op until the ReplayGain handler is ported.
    }

    pub(crate) fn try_drain_deferred_replay_gain(&mut self) {
        // No-op until the ReplayGain handler is ported.
    }

    #[allow(dead_code)] // TODO(step2b): called by the ReplayGain scan handler
    pub(crate) fn forget_rg_tags(&mut self, _paths: &[PathBuf]) {}

    // --- Stream info (step 2b YTM) -----------------------------------------------------

    pub(crate) fn emit_cached_stream_info_for_current(&self) {
        // No-op until the YTM resolver owns the stream-info cache.
    }

    // --- YouTube Music (step 2b, feature-gated there) ----------------------------------

    pub(crate) fn init_ytm_auth_startup(&mut self) {}

    pub(crate) fn shutdown_ytm(&mut self) {}

    pub(crate) fn reset_ytm_video(&mut self) {}

    pub(crate) fn clear_ytm_runtime_state(&mut self) {}

    pub(crate) fn on_ytm_quality_changed(&mut self) {}

    pub(crate) fn on_ytm_video_settings_changed(&mut self) {}

    pub(crate) fn cancel_ytm_radio(&mut self) {}

    pub(crate) fn cancel_ytm_resolve(&mut self) {}

    pub(crate) fn cancel_ytm_preresolve(&mut self) {}

    pub(crate) fn reset_ytm_track_flags(&mut self) {}

    pub(crate) fn is_ytm_resolving(&self) -> bool {
        false
    }

    pub(crate) fn set_ytm_resolving_paused(&mut self, _paused: bool) -> bool {
        false
    }

    pub(crate) fn toggle_ytm_resolving_pause(&mut self) -> bool {
        false
    }

    pub(crate) fn set_ytm_resolving_seek(&mut self, _target: f64) -> bool {
        false
    }

    pub(crate) async fn try_ytm_premature_eof_retry(&mut self) -> bool {
        false
    }

    pub(crate) async fn try_ytm_playback_failed_retry(&mut self, _track: &PlayableTrack) -> bool {
        false
    }

    pub(crate) fn start_ytm_track(&mut self, _ytm: YtmTrack, _start_seconds: f64) {
        self.not_yet_ported("start_ytm_track");
    }

    pub(crate) fn cached_ytm_target(&self, _ytm: &YtmTrack) -> Option<(String, PlayTarget)> {
        None
    }

    pub(crate) fn on_ytm_file_loaded(&mut self) {}

    pub(crate) fn on_ytm_video_file_loaded(&mut self) {}

    pub(crate) fn clear_ytm_current_file_loaded(&mut self) {}

    pub(crate) fn on_ytm_video_track_changed(&mut self) {}

    pub(crate) fn maybe_preresolve_next_ytm(&mut self, _position_s: f64) {}

    pub(crate) fn maybe_trigger_ytm_autoplay_radio(&mut self) {}
}

/// The rescan root for a missing track (`legacy controller/library.rs`); library is 2b.
pub(crate) fn failed_track_rescan_target(
    _path: &std::path::Path,
    _folders: &[String],
) -> Option<PathBuf> {
    None
}
