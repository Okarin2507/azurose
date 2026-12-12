//! Window chrome and shared shell widgets: titlebar, top navigation bar, player bar, mini player.

pub mod format;
pub mod mini_player;
pub mod player_bar;
pub mod titlebar;
pub mod topbar;
pub mod widgets;

pub(crate) use format::{albums as fmt_albums, fmt_audio_rate, tracks as fmt_tracks};
pub use mini_player::render_mini_player;
