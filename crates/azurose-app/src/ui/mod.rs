//! Material 3 / M3 Expressive UI component kit.
//!
//! All interactive buttons use [`crate::motion::button`] (never raw `iced::widget::button`) and all
//! colors and radii come from [`crate::theme::t`]. Views compose components from this module so
//! design tokens and widget styles stay centralized and easy to evolve or extend via plugins.

pub mod buttons;
pub mod checkbox;
pub mod dropdown;
mod icon_paths;
pub mod icons;
pub mod layout;
pub mod play_button;
pub mod progress;
pub mod reorder;
pub mod slider;
pub mod smooth_scroll;
pub mod switch;
pub mod video_surface;

pub use buttons::{
    danger_button, filled_button, filter_chip, icon_button_sized, media_icon_button,
    media_segmented_buttons, outlined_button, segmented_buttons, segmented_buttons_compact,
    surface_button, text_button, tonal_button,
};
pub use checkbox::checkbox;
pub use layout::{
    badge, card_style, divider, keycap, link_style, m3_tooltip, nav_item_style, section_card,
    section_card_labeled, setting_row,
};
pub use play_button::{play_button, play_button_filled};
pub use progress::{circular_progress, linear_progress};
pub use slider::{seek_bar, volume_slider};
pub use switch::{switch, switch_compact};

use iced::Color;

/// Converts a premultiplied-alpha `tiny_skia::Pixmap` to a straight-RGBA `iced` image handle.
/// Transparent pixels inherit `fringe_color`'s RGB so linear downsampling leaves zero dark fringe.
pub fn pixmap_to_handle(
    pixmap: &tiny_skia::Pixmap,
    fringe_color: Color,
) -> iced::widget::image::Handle {
    let [er, eg, eb, _] = fringe_color.into_rgba8();
    let mut bytes = Vec::with_capacity((pixmap.width() * pixmap.height() * 4) as usize);
    for px in pixmap.pixels() {
        if px.alpha() == 0 {
            bytes.extend_from_slice(&[er, eg, eb, 0]);
        } else {
            let c = px.demultiply();
            bytes.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
        }
    }
    iced::widget::image::Handle::from_rgba(pixmap.width(), pixmap.height(), bytes)
}

/// Unified Material 3 sizing and typography tokens.
pub mod dim {
    pub const BTN_H: f32 = 38.0;
    pub const CHIP_H: f32 = 32.0;
    pub const SEGMENT_H: f32 = 36.0;
    pub const ICON_BTN: f32 = 36.0;
    pub const ICON_BTN_SM: f32 = 30.0;

    pub const ICON_SM: f32 = 16.0;
    pub const ICON_MD: f32 = 18.0;

    pub const LABEL_LG: f32 = 13.0;
    pub const LABEL_MD: f32 = 12.0;
    pub const LABEL_SM: f32 = 11.0;
}
