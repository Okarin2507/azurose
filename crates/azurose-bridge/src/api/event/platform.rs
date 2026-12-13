//! Platform (desktop integration) events.

use flutter_rust_bridge::frb;

use azurose_engine::protocol::event::platform as platform_events;

pub use azurose_engine::protocol::types::{
    DiscordRpcStatus, PowerProfile, RenderTier, WindowAction,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PlatformEventKind {
    #[default]
    PowerTierChanged,
    SystemColorScheme,
    TrayAvailable,
    DiscordRpcStatus,
    WindowCommand,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlatformEvent {
    pub kind: PlatformEventKind,
    pub power: Option<PowerTierDto>,
    /// `SystemColorScheme`: the desktop prefers dark.
    pub dark: Option<bool>,
    pub tray_available: Option<bool>,
    pub discord: Option<DiscordRpcStatus>,
    pub window: Option<WindowAction>,
}

impl From<platform_events::Event> for PlatformEvent {
    fn from(event: platform_events::Event) -> Self {
        use platform_events::Event as E;
        match event {
            E::PowerTierChanged { profile, tier } => Self {
                kind: PlatformEventKind::PowerTierChanged,
                power: Some(PowerTierDto { profile, tier }),
                ..Self::default()
            },
            E::SystemColorScheme { dark } => Self {
                kind: PlatformEventKind::SystemColorScheme,
                dark: Some(dark),
                ..Self::default()
            },
            E::TrayAvailable(available) => Self {
                kind: PlatformEventKind::TrayAvailable,
                tray_available: Some(available),
                ..Self::default()
            },
            E::DiscordRpcStatus(status) => Self {
                kind: PlatformEventKind::DiscordRpcStatus,
                discord: Some(status),
                ..Self::default()
            },
            E::WindowCommand(action) => Self {
                kind: PlatformEventKind::WindowCommand,
                window: Some(action),
                ..Self::default()
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerTierDto {
    pub profile: PowerProfile,
    pub tier: RenderTier,
}

#[frb(mirror(RenderTier))]
pub struct _RenderTier {
    pub enable_animations: bool,
    pub poll_interval_ms: u64,
    pub scan_threads: usize,
}

#[frb(mirror(PowerProfile))]
pub enum _PowerProfile {
    Performance,
    PowerSaver,
    Unknown,
}

#[frb(mirror(DiscordRpcStatus))]
pub enum _DiscordRpcStatus {
    Disabled,
    WaitingForDiscord,
    Connected,
    Rejected,
}

#[frb(mirror(WindowAction))]
pub enum _WindowAction {
    Raise,
    Toggle,
    ToggleMiniPlayer,
    Quit,
}
