//! Platform (desktop/Linux) events delivered to the UI.
//!
//! Media-session publishing, tray, power tier, system colour scheme and window commands are
//! `PlatformServices` concerns (WP3.4); the protocol only carries the resulting state.

use super::super::types::{DiscordRpcStatus, PowerProfile, RenderTier, WindowAction};

#[derive(Debug, Clone)]
pub enum Event {
    PowerTierChanged {
        profile: PowerProfile,
        tier: RenderTier,
    },
    /// The desktop's light/dark preference, at startup and on every change.
    SystemColorScheme {
        dark: bool,
    },
    TrayAvailable(bool),
    DiscordRpcStatus(DiscordRpcStatus),
    WindowCommand(WindowAction),
}
