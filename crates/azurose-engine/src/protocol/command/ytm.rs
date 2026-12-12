//! YouTube Music commands.
//!
//! Variants are always present so the bridge surface is stable; the implementation is
//! feature-gated (`ytm`, off until P10).

use std::path::PathBuf;

use azurose_core::{YtmBrowserSource, YtmTrack};

use super::super::types::RedactedString;

#[derive(Debug, Clone)]
pub enum Command {
    ProbeTools,
    ImportCookiesFile(PathBuf),
    ImportCookiesHeader(RedactedString),
    /// Imports from the first of these browsers (chosen one first) with a signed-in session.
    ImportCookiesBrowser(Vec<YtmBrowserSource>),
    SignOut,
    DismissReauthNotice,
    ReportAuthExpired {
        auth_epoch: u64,
        reason: String,
    },
    StartRadio(YtmTrack),
    /// Fullscreen Now Playing is open: look up the music video of the current track. `false`
    /// turns video off.
    SetVideoView(bool),
    /// Cover | Video toggle. Turning video off keeps the music video's audio playing.
    SetVideoActive(bool),
}
