//! Official music videos for YouTube Music tracks (Fullscreen Now Playing).
//!
//! The decoded surface ([`azurose_audio_mpv::VideoFrameSlot`]) is deliberately internal: the
//! protocol only exposes [`crate::protocol::types::YtmVideoState`] (no frame handle) until the
//! platform surface is designed in WP3.3/P10.
//!
//! Port of `legacy/desktop-iced/src/controller/ytm_video.rs`.

#[cfg(feature = "ytm")]
mod imp;
#[cfg(feature = "ytm")]
pub(crate) use imp::{YtmVideoMsg, YtmVideoState};

#[cfg(not(feature = "ytm"))]
mod stub;
#[cfg(not(feature = "ytm"))]
pub(crate) use stub::{YtmVideoMsg, YtmVideoState};

use crate::coordinator::Coordinator;

impl Coordinator {
    pub(crate) async fn handle_ytm_video_msg(&mut self, msg: Option<YtmVideoMsg>) {
        #[cfg(feature = "ytm")]
        match msg {
            Some(super::ytm_video::imp::YtmVideoMsg::Probe(done)) => {
                self.handle_ytm_video_probe_done(Some(done)).await;
            }
            Some(super::ytm_video::imp::YtmVideoMsg::Resolve(done)) => {
                self.handle_ytm_video_resolve_done(Some(done)).await;
            }
            None => self.ytm_video.msg_rx = None,
        }
        #[cfg(not(feature = "ytm"))]
        {
            let _ = msg;
        }
    }
}
