//! YouTube Music: feature-gated handlers, state and off-thread results.
//!
//! Port of `legacy/desktop-iced/src/controller/ytm.rs`. Variants are always present in the
//! protocol; the implementation only compiles with the `ytm` engine feature (off by default).

#[cfg(feature = "ytm")]
mod auth;
#[cfg(feature = "ytm")]
mod playback;
#[cfg(feature = "ytm")]
mod radio;
#[cfg(feature = "ytm")]
mod state;
#[cfg(feature = "ytm")]
mod stream;

#[cfg(not(feature = "ytm"))]
mod stub;

#[cfg(feature = "ytm")]
pub(crate) use state::{
    YtmMsg, YtmState, download_and_cache_ytm_art, fetch_ytm_timed_lyrics, ytm_plain_lyrics_doc,
};
#[cfg(not(feature = "ytm"))]
pub(crate) use stub::{YtmMsg, YtmState};

use crate::coordinator::Coordinator;
use crate::protocol::command::ytm::Command as YtmCommand;

impl Coordinator {
    pub(crate) async fn handle_ytm_command(&mut self, cmd: YtmCommand) {
        match cmd {
            YtmCommand::ProbeTools => self.probe_ytm_tools_lazy(true),
            YtmCommand::ImportCookiesFile(path) => self.import_ytm_cookies_file(path),
            YtmCommand::ImportCookiesHeader(raw) => self.import_ytm_cookies_header(raw),
            YtmCommand::ImportCookiesBrowser(sources) => self.import_ytm_cookies_browser(sources),
            YtmCommand::SignOut => self.sign_out_ytm(),
            YtmCommand::DismissReauthNotice => self.dismiss_ytm_reauth_notice(),
            YtmCommand::ReportAuthExpired { auth_epoch, reason } => {
                self.expire_ytm_auth(auth_epoch, reason)
            }
            YtmCommand::StartRadio(track) => self.start_ytm_radio(track).await,
            YtmCommand::SetVideoView(open) => self.set_ytm_video_view(open).await,
            YtmCommand::SetVideoActive(on) => self.set_ytm_video_active(on).await,
        }
    }

    pub(crate) async fn handle_ytm_msg(&mut self, msg: Option<YtmMsg>) {
        #[cfg(feature = "ytm")]
        match msg {
            Some(super::ytm::state::YtmMsg::Resolve(done)) => {
                self.handle_ytm_resolve_done(Some(done)).await;
            }
            Some(super::ytm::state::YtmMsg::Preresolve(done)) => {
                self.handle_ytm_preresolve_done(Some(done)).await;
            }
            Some(super::ytm::state::YtmMsg::Radio(done)) => {
                self.handle_ytm_radio_done(Some(done)).await;
            }
            Some(super::ytm::state::YtmMsg::Auth(done)) => {
                self.handle_ytm_auth_task_done(Some(done));
            }
            Some(super::ytm::state::YtmMsg::ToolProbe(status)) => {
                self.handle_ytm_tool_probe_done(status);
            }
            Some(super::ytm::state::YtmMsg::ListenLink(link)) => {
                self.handle_ytm_listen_link_done(link);
            }
            Some(super::ytm::state::YtmMsg::ArtCached {
                track_key,
                video_id,
                cached,
            }) => {
                self.handle_ytm_art_cached(track_key, video_id, cached);
            }
            None => self.ytm.msg_rx = None,
        }
        #[cfg(not(feature = "ytm"))]
        {
            let _ = msg;
        }
    }
}

#[cfg(all(test, feature = "ytm"))]
mod tests;
