//! Azurose native Linux music player binary.
//!
//! Top-level module boundaries:
//! - [`app`]: iced application state, messages, update handlers, shortcuts, view mirrors.
//! - [`controller`]: async coordinator owning all authoritative runtime state.
//! - [`playback`]: queue ordering, play tracking, crossfade, and library sort/view logic.
//! - [`media`]: off-thread image/cover caches and online artwork/lyrics fetchers.
//! - [`theme`] / [`motion`]: Material 3 dynamic tokens, typography, and motion curves.
//! - [`ui`]: modular Material 3 Expressive component kit and shared primitives.
//! - [`overlays`]: modals, dialogs, popups, context menus, pickers, and toasts.
//! - [`features`]: modular user-facing feature views and shell chrome.

mod app;
mod controller;
mod devshot;
mod features;
mod media;
mod motion;
mod overlays;
mod playback;
mod theme;
mod ui;

pub use app::*;

fn main() -> iced::Result {
    app::run()
}
