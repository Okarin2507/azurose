//! YouTube Music (always present so the bridge surface is stable; off until P10).

use flutter_rust_bridge::frb;

use azurose_engine::protocol::event::ytm as ytm_events;

pub use azurose_engine::protocol::types::{YtmAuthUiState, YtmVideoState};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum YtmEventKind {
    #[default]
    Resolving,
    VideoState,
    ToolStatus,
    AuthImporting,
    AuthUpdated,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct YtmEvent {
    pub kind: YtmEventKind,
    /// `Resolving`: the track key being resolved; `None` clears.
    pub resolving: Option<String>,
    pub video: Option<YtmVideoState>,
    pub tool_status: Option<YtmToolStatusDto>,
    pub auth_importing: Option<bool>,
    pub auth: Option<YtmAuthUiState>,
}

impl From<ytm_events::Event> for YtmEvent {
    fn from(event: ytm_events::Event) -> Self {
        use ytm_events::Event as E;
        match event {
            E::Resolving(key) => Self {
                kind: YtmEventKind::Resolving,
                resolving: key,
                ..Self::default()
            },
            E::VideoState(state) => Self {
                kind: YtmEventKind::VideoState,
                video: Some(state),
                ..Self::default()
            },
            E::ToolStatus {
                ytdlp_version,
                js_runtime,
            } => Self {
                kind: YtmEventKind::ToolStatus,
                tool_status: Some(YtmToolStatusDto {
                    ytdlp_version,
                    js_runtime,
                }),
                ..Self::default()
            },
            E::AuthImporting(importing) => Self {
                kind: YtmEventKind::AuthImporting,
                auth_importing: Some(importing),
                ..Self::default()
            },
            E::AuthUpdated { ui } => Self {
                kind: YtmEventKind::AuthUpdated,
                auth: Some(ui),
                ..Self::default()
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtmToolStatusDto {
    pub ytdlp_version: Option<String>,
    pub js_runtime: Option<String>,
}

#[frb(mirror(YtmVideoState))]
pub struct _YtmVideoState {
    pub key: Option<String>,
    pub available: bool,
    pub loading: bool,
    pub mv_audio: bool,
    pub shown: bool,
    pub aspect: Option<f32>,
}

#[frb(mirror(YtmAuthUiState))]
pub struct _YtmAuthUiState {
    pub signed_in: bool,
    pub account_hint: Option<String>,
    pub needs_reauth: Option<String>,
    pub auth_epoch: u64,
}
