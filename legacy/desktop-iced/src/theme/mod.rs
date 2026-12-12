use azurose_core::{AppSettings, ColorSchemePref, CoverPalette};
use iced::widget::container;
use iced::{Background, Border, Color, Shadow, Theme, Vector, theme};

mod animator;
mod font;
mod tokens;
pub use animator::ThemeAnimator;
pub use font::{bold, canvas_font, init_family};
pub use tokens::{Tokens, install, t};

pub fn color_from_rgb8(rgb: [u8; 3]) -> Color {
    Color::from_rgb8(rgb[0], rgb[1], rgb[2])
}

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

/// `AZUROSE_THEME=dark|light|material-dark|material-light`: the screenshot harness's color scheme.
pub fn env_override() -> Option<bool> {
    match std::env::var("AZUROSE_THEME").ok()?.as_str() {
        "dark" | "material-dark" => Some(true),
        "light" | "material-light" => Some(false),
        other => {
            tracing::warn!(theme = other, "unknown AZUROSE_THEME");
            None
        }
    }
}

/// The Material 3 token set the settings, the desktop's preference and the playing cover call for.
pub fn resolve(
    settings: &AppSettings,
    forced_dark: Option<bool>,
    system_dark: bool,
    palette: CoverPalette,
) -> Tokens {
    let dark = forced_dark.unwrap_or(match settings.color_scheme {
        ColorSchemePref::System => system_dark,
        ColorSchemePref::Dark => true,
        ColorSchemePref::Light => false,
    });
    Tokens::material(palette, dark)
}

/// The iced theme behind the default widget styles.
pub fn iced_theme(tokens: &Tokens) -> Theme {
    Theme::custom(
        "Azurose Material",
        theme::Palette {
            background: tokens.surface,
            text: tokens.on_surface,
            primary: tokens.primary,
            success: tokens.secondary,
            warning: tokens.tertiary,
            danger: tokens.error,
        },
    )
}

/// Rounded surface border with zero stroke.
pub fn rounded(radius: f32) -> Border {
    Border {
        color: Color::TRANSPARENT,
        width: 0.0,
        radius: radius.into(),
    }
}

/// Outlined control border (`1 px`).
pub fn outlined(color: Color, radius: f32) -> Border {
    Border {
        color,
        width: 1.0,
        radius: radius.into(),
    }
}

/// Elevation-3 dialog container style (`surface_container_high`, `28px` corners, M3 shadow).
pub fn modal_style(_theme: &Theme) -> container::Style {
    let t = t();
    container::Style {
        background: Some(Background::Color(t.surface_container_high)),
        border: rounded(t.radius.extra_large),
        text_color: Some(t.on_surface),
        shadow: Shadow {
            color: with_alpha(t.shadow, 0.45),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        },
        ..Default::default()
    }
}

/// Thin floating pill scrollbar.
pub fn scroll_style(
    theme: &Theme,
    status: iced::widget::scrollable::Status,
) -> iced::widget::scrollable::Style {
    use iced::widget::scrollable::{Status, default};
    let t = t();
    let mut style = default(theme, status);
    let hot = matches!(
        status,
        Status::Hovered {
            is_vertical_scrollbar_hovered: true,
            ..
        } | Status::Dragged { .. }
    );
    for rail in [&mut style.vertical_rail, &mut style.horizontal_rail] {
        rail.background = None;
        rail.border = Border::default();
        rail.scroller.background =
            Background::Color(with_alpha(t.outline, if hot { 0.85 } else { 0.45 }));
        rail.scroller.border.radius = t.radius.full.into();
    }
    style
}

/// A flat rectangle of one color (dividers, spacers, meter segments).
pub fn fill_style(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(Background::Color(color)),
        ..Default::default()
    }
}

/// Material 3 dropdown field (borderless `surface_container_high` at rest, crisp primary focus ring when open).
pub fn pick_style(
    _theme: &Theme,
    status: iced::widget::pick_list::Status,
) -> iced::widget::pick_list::Style {
    use iced::widget::pick_list::Status;
    let t = t();
    let open = matches!(status, Status::Opened { .. });
    let hovered = matches!(status, Status::Hovered | Status::Opened { .. });
    iced::widget::pick_list::Style {
        text_color: t.on_surface,
        placeholder_color: t.on_surface_variant,
        handle_color: if hovered {
            t.primary
        } else {
            t.on_surface_variant
        },
        background: Background::Color(if hovered && !open {
            t.state_layer(t.surface_container_high, t.on_surface, 0.08)
        } else {
            t.surface_container_high
        }),
        border: Border {
            color: if open { t.primary } else { Color::TRANSPARENT },
            width: if open { 1.5 } else { 0.0 },
            radius: t.radius.small.into(),
        },
    }
}

/// Material 3 exposed dropdown menu (`surface_container_high`, `secondary_container` selection).
pub fn pick_menu_style(_theme: &Theme) -> iced::overlay::menu::Style {
    let t = t();
    iced::overlay::menu::Style {
        background: Background::Color(t.surface_container_high),
        border: rounded(t.radius.medium),
        text_color: t.on_surface,
        selected_text_color: t.on_secondary_container,
        selected_background: Background::Color(t.secondary_container),
        shadow: Shadow {
            color: with_alpha(t.shadow, 0.35),
            offset: Vector::new(0.0, 6.0),
            blur_radius: 18.0,
        },
    }
}

/// Material 3 text field (borderless `surface_container_high` fill, crisp primary focus ring).
pub fn input_style(
    _theme: &Theme,
    status: iced::widget::text_input::Status,
) -> iced::widget::text_input::Style {
    use iced::widget::text_input::Status;
    let t = t();
    let focused = matches!(status, Status::Focused { .. });
    let hovered = matches!(status, Status::Hovered);
    iced::widget::text_input::Style {
        background: Background::Color(if hovered && !focused {
            t.state_layer(t.surface_container_high, t.on_surface, 0.08)
        } else {
            t.surface_container_high
        }),
        border: Border {
            color: if focused {
                t.primary
            } else {
                Color::TRANSPARENT
            },
            width: if focused { 1.5 } else { 0.0 },
            radius: t.radius.small.into(),
        },
        icon: t.on_surface_variant,
        placeholder: t.on_surface_muted,
        value: t.on_surface,
        selection: with_alpha(t.primary, 0.28),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_follows_settings_system_preference_and_override() {
        let pal = CoverPalette::DEFAULT;
        let mut s = AppSettings {
            color_scheme: ColorSchemePref::Light,
            ..AppSettings::default()
        };
        assert!(!resolve(&s, None, true, pal).dark);
        s.color_scheme = ColorSchemePref::Dark;
        assert!(resolve(&s, None, false, pal).dark);
        s.color_scheme = ColorSchemePref::System;
        assert!(resolve(&s, None, true, pal).dark);
        assert!(!resolve(&s, None, false, pal).dark);

        assert!(resolve(&s, Some(true), false, pal).dark);
        assert!(!resolve(&s, Some(false), true, pal).dark);
    }
}
