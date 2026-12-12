//! YouTube Music events.
//!
//! Variants are always present (stable bridge surface); the implementation is feature-gated.

use super::super::types::{YtmAuthUiState, YtmVideoState};

#[derive(Debug, Clone)]
pub enum Event {
    Resolving(Option<String>),
    /// Music-video state without the decoded frame surface.
    VideoState(YtmVideoState),
    ToolStatus {
        ytdlp_version: Option<String>,
        js_runtime: Option<String>,
    },
    AuthImporting(bool),
    AuthUpdated {
        ui: YtmAuthUiState,
    },
}
