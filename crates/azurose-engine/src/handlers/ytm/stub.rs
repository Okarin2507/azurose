//! The `ytm` feature is off: YTM state and methods are inert no-ops.
// The stub bodies keep the full coordinator API compiling without the feature.
#![allow(dead_code)]
//!
//! Mirrors `legacy/desktop-iced/src/controller/ytm.rs`'s `#[cfg(not(feature = "youtube-music"))]`
//! module. Protocol variants stay present; commands do nothing.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use crate::backend::MediaItem;
use azurose_core::{LyricsDoc, PlayableTrack, YtmTrack};

use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{NoticeKind, RedactedString};

pub(crate) type YtmLyricsAuth = ();

/// No YTM worker exists without the feature.
pub(crate) enum YtmMsg {}

pub(crate) fn fetch_ytm_timed_lyrics(
    _video_id: &str,
    _auth: &YtmLyricsAuth,
    _cancel: &AtomicBool,
) -> (Option<LyricsDoc>, Option<String>) {
    (None, None)
}

pub(crate) fn ytm_plain_lyrics_doc(_plain: &str) -> Option<LyricsDoc> {
    None
}

pub(crate) struct YtmState {
    pub(crate) msg_rx: Option<tokio::sync::mpsc::UnboundedReceiver<YtmMsg>>,
}

impl YtmState {
    pub(crate) fn new() -> Self {
        Self { msg_rx: None }
    }

    /// No YTM resolver exists without the feature: nothing is ever resolving.
    pub(crate) fn resolving_key(&self) -> Option<String> {
        None
    }

    pub(crate) fn auth_ui(&self) -> crate::protocol::types::YtmAuthUiState {
        crate::protocol::types::YtmAuthUiState::default()
    }

    pub(crate) fn auth_importing(&self) -> bool {
        false
    }
}

impl Coordinator {
    pub(crate) fn is_ytm_resolving(&self) -> bool {
        false
    }

    pub(crate) fn on_ytm_file_loaded(&mut self) {}
    pub(crate) fn reset_ytm_track_flags(&mut self) {}
    pub(crate) fn clear_ytm_current_file_loaded(&mut self) {}
    pub(crate) fn cancel_ytm_resolve(&mut self) {}
    pub(crate) fn cancel_ytm_preresolve(&mut self) {}
    pub(crate) fn cancel_ytm_preresolve_unless_matches(&mut self, _video_id: &str) {}
    pub(crate) fn cancel_ytm_radio(&mut self) {}
    pub(crate) fn shutdown_ytm(&mut self) {}
    pub(crate) fn clear_ytm_runtime_state(&mut self) {}
    pub(crate) fn warm_ytm_player_if_needed(&mut self) {}
    pub(crate) fn init_ytm_auth_startup(&mut self) {}
    pub(crate) fn import_ytm_cookies_file(&mut self, _path: PathBuf) {}
    pub(crate) fn import_ytm_cookies_header(&mut self, _raw: RedactedString) {}
    pub(crate) fn import_ytm_cookies_browser(
        &mut self,
        _sources: Vec<azurose_core::YtmBrowserSource>,
    ) {
    }
    pub(crate) fn sign_out_ytm(&mut self) {}
    pub(crate) fn dismiss_ytm_reauth_notice(&mut self) {}
    pub(crate) fn expire_ytm_auth(&mut self, _expected_epoch: u64, _reason: String) {}
    pub(crate) fn handle_ytm_auth_task_done(&mut self, _done: Option<()>) {}
    pub(crate) fn ytm_lyrics_auth(&self) -> YtmLyricsAuth {}

    pub(crate) async fn start_ytm_radio(&mut self, _seed: YtmTrack) {}
    pub(crate) fn maybe_trigger_ytm_autoplay_radio(&mut self) {}
    pub(crate) async fn handle_ytm_radio_done(&mut self, _done: Option<()>) {}

    pub(crate) fn toggle_ytm_resolving_pause(&mut self) -> bool {
        false
    }

    pub(crate) fn set_ytm_resolving_paused(&mut self, _paused: bool) -> bool {
        false
    }

    pub(crate) fn set_ytm_resolving_seek(&mut self, _sec: f64) -> bool {
        false
    }

    pub(crate) fn cached_ytm_item(&self, _ytm: &YtmTrack) -> Option<MediaItem> {
        None
    }

    pub(crate) fn emit_cached_stream_info_for_current(&self) {}

    pub(crate) async fn start_ytm_track(
        &mut self,
        _ytm: YtmTrack,
        _start_pos: f64,
        _retried_transient: bool,
        _resume_tracker: Option<(f64, bool)>,
    ) {
        self.mpv_loaded_track_id = None;
        self.is_playing = false;
        self.notice(NoticeKind::Warn, "Built without YouTube Music support");
        self.emit(EventKind::Ytm(event::ytm::Event::Resolving(None)));
    }

    pub(crate) async fn handle_ytm_resolve_done(&mut self, _done: Option<()>) {}

    pub(crate) fn maybe_preresolve_next_ytm(&mut self, _pos_s: f64) {}

    pub(crate) async fn handle_ytm_preresolve_done(&mut self, _done: Option<()>) {}

    pub(crate) async fn try_ytm_premature_eof_retry(&mut self) -> bool {
        false
    }

    pub(crate) async fn try_ytm_playback_failed_retry(&mut self, _track: &PlayableTrack) -> bool {
        false
    }

    pub(crate) async fn on_ytm_quality_changed(&mut self) {}

    pub(crate) fn probe_ytm_tools_lazy(&mut self, _force: bool) {}

    pub(crate) fn handle_ytm_tool_probe_done(&mut self, _status: Option<()>) {}

    pub(crate) fn spawn_ytm_listen_link(&mut self, _track: &PlayableTrack, _start_ms: i64) {}

    pub(crate) fn handle_ytm_listen_link_done(
        &mut self,
        _msg: Option<(String, i64, Option<String>)>,
    ) {
    }

    pub(crate) fn ensure_ytm_track_art(&mut self, _ytm: &YtmTrack) {}

    pub(crate) fn emit_ytm_stream_info(
        &self,
        _key: &str,
        _codec: String,
        _bitrate_kbps: i32,
        _sample_rate: i32,
    ) {
    }
}
