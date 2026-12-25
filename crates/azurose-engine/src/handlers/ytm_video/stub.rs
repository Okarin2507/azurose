//! The `ytm` feature is off: music-video methods are inert no-ops.
// The stub bodies keep the full coordinator API compiling without the feature.
#![allow(dead_code)]

use crate::coordinator::Coordinator;

/// No music-video worker exists without the feature.
pub(crate) enum YtmVideoMsg {}

pub(crate) struct YtmVideoState {
    pub(crate) msg_rx: Option<tokio::sync::mpsc::UnboundedReceiver<YtmVideoMsg>>,
}

impl YtmVideoState {
    pub(crate) fn new(_autoplay: bool) -> Self {
        Self { msg_rx: None }
    }

    pub(crate) fn protocol_state(&self) -> crate::protocol::types::YtmVideoState {
        crate::protocol::types::YtmVideoState::default()
    }
}

impl Coordinator {
    pub(crate) async fn set_ytm_video_view(&mut self, _open: bool) {}
    pub(crate) async fn set_ytm_video_active(&mut self, _on: bool) {}
    pub(crate) async fn on_ytm_video_file_loaded(&mut self) {}
    pub(crate) fn on_ytm_video_track_changed(&mut self) {}
    pub(crate) fn on_ytm_video_settings_changed(&mut self) {}
    pub(crate) async fn on_ytm_video_autoplay_changed(&mut self) {}
    pub(crate) fn reset_ytm_video(&mut self) {}
    pub(crate) fn expire_hidden_ytm_video(&mut self) {}
    pub(crate) fn ytm_song_position(&self) -> f64 {
        0.0
    }
    pub(crate) fn try_ytm_music_video_retry(&mut self, _key: &str) -> bool {
        false
    }
    pub(crate) fn take_ytm_music_video_fallback(&mut self, _key: &str) -> Option<f64> {
        None
    }
    pub(crate) fn sync_ytm_video_pending(&mut self) {}
    pub(crate) fn shutdown_ytm_video(&mut self) {}
    pub(crate) async fn handle_ytm_video_probe_done(&mut self, _done: Option<()>) {}
    pub(crate) async fn handle_ytm_video_resolve_done(&mut self, _done: Option<()>) {}
}
