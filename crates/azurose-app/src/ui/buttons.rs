//! Material 3 Expressive buttons, chips, and uniform segmented controls.
//!
//! Designed for crisp, modern rendering without MSAA: secondary pills, filter chips, destructive
//! buttons, and segmented controls use smooth tonal surface elevation instead of 1px hairline
//! borders, and segmented pill groups always allocate symmetric equal widths per segment.

use iced::widget::{container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length};

use super::{dim, icons};
use crate::motion::button;
use crate::{Message, theme};

/// Material 3 Filled Button (`primary` container, `on_primary` label/icon, `38px` capsule).
pub fn filled_button<'a>(
    icon: Option<&'static str>,
    label: impl Into<String>,
    msg: Option<Message>,
) -> Element<'a, Message> {
    let enabled = msg.is_some();
    let label = label.into();
    let fg = if enabled {
        theme::t().on_primary
    } else {
        theme::t().disabled_content()
    };
    let mut inner = row![].spacing(8).align_y(Alignment::Center);
    if let Some(name) = icon {
        inner = inner.push(icons::icon(name, dim::ICON_SM, fg));
    }
    inner = inner.push(
        text(label)
            .size(dim::LABEL_LG)
            .font(theme::bold())
            .color(fg),
    );

    button(
        container(inner)
            .height(Length::Fixed(dim::BTN_H))
            .align_y(Alignment::Center),
    )
    .padding([0, 20])
    .style(move |_t, status| {
        let t = theme::t();
        let bg = if !enabled {
            t.disabled_container()
        } else {
            match status {
                button::Status::Hovered => t.primary_hover(),
                button::Status::Pressed => t.primary_pressed(),
                _ => t.primary,
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if enabled {
                t.on_primary
            } else {
                t.disabled_content()
            },
            border: theme::rounded(t.radius.full),
            ..Default::default()
        }
    })
    .on_press_maybe(msg)
    .into()
}

/// Material 3 Filled Tonal Button (`secondary_container` fill, `on_secondary_container` ink).
pub fn tonal_button<'a>(
    icon: Option<&'static str>,
    label: impl Into<String>,
    msg: Option<Message>,
) -> Element<'a, Message> {
    let enabled = msg.is_some();
    let label = label.into();
    let fg = if enabled {
        theme::t().on_secondary_container
    } else {
        theme::t().disabled_content()
    };
    let mut inner = row![].spacing(8).align_y(Alignment::Center);
    if let Some(name) = icon {
        inner = inner.push(icons::icon(name, dim::ICON_SM, fg));
    }
    inner = inner.push(
        text(label)
            .size(dim::LABEL_LG)
            .font(theme::bold())
            .color(fg),
    );

    button(
        container(inner)
            .height(Length::Fixed(dim::BTN_H))
            .align_y(Alignment::Center),
    )
    .padding([0, 18])
    .style(move |_t, status| {
        let t = theme::t();
        let bg = if !enabled {
            t.disabled_container()
        } else {
            match status {
                button::Status::Hovered => {
                    t.state_layer(t.secondary_container, t.on_secondary_container, 0.08)
                }
                button::Status::Pressed => {
                    t.state_layer(t.secondary_container, t.on_secondary_container, 0.12)
                }
                _ => t.secondary_container,
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if enabled {
                t.on_secondary_container
            } else {
                t.disabled_content()
            },
            border: theme::rounded(t.radius.full),
            ..Default::default()
        }
    })
    .on_press_maybe(msg)
    .into()
}

/// Material 3 Expressive Surface Pill Button (borderless `surface_container_high` at rest;
/// promotes to `secondary_container` when `active`). Replaces harsh 1px outlined pills.
pub fn surface_button<'a>(
    icon: Option<&'static str>,
    label: impl Into<String>,
    active: bool,
    msg: Option<Message>,
) -> Element<'a, Message> {
    let enabled = msg.is_some();
    let label = label.into();
    let fg = if !enabled {
        theme::t().disabled_content()
    } else if active {
        theme::t().on_secondary_container
    } else {
        theme::t().on_surface
    };
    let mut inner = row![].spacing(8).align_y(Alignment::Center);
    if let Some(name) = icon {
        inner = inner.push(icons::icon(
            name,
            dim::ICON_SM,
            if !enabled {
                theme::t().disabled_content()
            } else if active {
                theme::t().on_secondary_container
            } else {
                theme::t().primary
            },
        ));
    }
    inner = inner.push(
        text(label)
            .size(dim::LABEL_LG)
            .font(theme::bold())
            .color(fg),
    );

    button(
        container(inner)
            .height(Length::Fixed(dim::BTN_H))
            .align_y(Alignment::Center),
    )
    .padding([0, 18])
    .style(move |_t, status| {
        let t = theme::t();
        let bg = if !enabled {
            t.disabled_container()
        } else if active {
            match status {
                button::Status::Hovered => {
                    t.state_layer(t.secondary_container, t.on_secondary_container, 0.08)
                }
                button::Status::Pressed => {
                    t.state_layer(t.secondary_container, t.on_secondary_container, 0.12)
                }
                _ => t.secondary_container,
            }
        } else {
            let base = if t.dark {
                t.surface_container_high
            } else {
                t.surface_container_highest
            };
            match status {
                button::Status::Hovered => t.state_layer(base, t.on_surface, 0.08),
                button::Status::Pressed => t.state_layer(base, t.on_surface, 0.12),
                _ => base,
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: theme::rounded(t.radius.full),
            ..Default::default()
        }
    })
    .on_press_maybe(msg)
    .into()
}

/// Alias for [`surface_button`] kept for concise secondary-action call sites across views.
pub fn outlined_button<'a>(
    icon: Option<&'static str>,
    label: impl Into<String>,
    active: bool,
    msg: Option<Message>,
) -> Element<'a, Message> {
    surface_button(icon, label, active, msg)
}

/// Material 3 Text Button (`primary` label, transparent rest, subtle state layer on hover).
pub fn text_button<'a>(
    label: impl Into<String>,
    trailing_icon: Option<&'static str>,
    msg: Option<Message>,
) -> Element<'a, Message> {
    let enabled = msg.is_some();
    let label = label.into();
    let fg = if enabled {
        theme::t().primary
    } else {
        theme::t().disabled_content()
    };
    let mut inner = row![
        text(label)
            .size(dim::LABEL_LG)
            .font(theme::bold())
            .color(fg)
    ]
    .spacing(4)
    .align_y(Alignment::Center);
    if let Some(name) = trailing_icon {
        inner = inner.push(icons::icon(name, dim::ICON_SM, fg));
    }
    button(
        container(inner)
            .height(Length::Fixed(dim::BTN_H))
            .align_y(Alignment::Center),
    )
    .padding([0, 14])
    .style(move |_t, status| {
        let t = theme::t();
        let bg = if enabled && matches!(status, button::Status::Pressed) {
            theme::with_alpha(t.primary, 0.12)
        } else if enabled && matches!(status, button::Status::Hovered) {
            theme::with_alpha(t.primary, 0.08)
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: theme::rounded(t.radius.full),
            ..Default::default()
        }
    })
    .on_press_maybe(msg)
    .into()
}

/// Destructive M3 action: soft `error_container` tonal pill at rest, solid `error` when `armed`.
pub fn danger_button<'a>(
    label: impl Into<String>,
    armed: bool,
    msg: Option<Message>,
) -> Element<'a, Message> {
    let enabled = msg.is_some();
    let label = label.into();
    let t = theme::t();
    let fg = if !enabled {
        t.disabled_content()
    } else if armed {
        t.on_error
    } else {
        t.on_error_container
    };
    button(
        container(
            text(label)
                .size(dim::LABEL_LG)
                .font(theme::bold())
                .color(fg),
        )
        .height(Length::Fixed(dim::BTN_H))
        .align_y(Alignment::Center),
    )
    .padding([0, 18])
    .style(move |_t, status| {
        let t = theme::t();
        let bg = if !enabled {
            t.disabled_container()
        } else if armed {
            match status {
                button::Status::Hovered => t.state_layer(t.error, t.on_error, 0.08),
                button::Status::Pressed => t.state_layer(t.error, t.on_error, 0.12),
                _ => t.error,
            }
        } else {
            match status {
                button::Status::Hovered => {
                    t.state_layer(t.error_container, t.on_error_container, 0.08)
                }
                button::Status::Pressed => {
                    t.state_layer(t.error_container, t.on_error_container, 0.12)
                }
                _ => t.error_container,
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: theme::rounded(t.radius.full),
            ..Default::default()
        }
    })
    .on_press_maybe(msg)
    .into()
}

/// Standard Icon Button (typically [`dim::ICON_BTN`] 36×36 or [`dim::ICON_BTN_SM`] 30×30):
/// transparent at rest; active toggles tint the icon in `active_color` (or `primary`).
pub fn icon_button_sized<'a>(
    icon: &'static str,
    icon_size: f32,
    box_size: f32,
    active: bool,
    active_color: Option<Color>,
    msg: Option<Message>,
) -> Element<'a, Message> {
    let t = theme::t();
    let enabled = msg.is_some();
    let fg = if !enabled {
        t.disabled_content()
    } else if active {
        active_color.unwrap_or(t.primary)
    } else {
        t.on_surface_variant
    };
    let content = container(icons::icon(icon, icon_size, fg))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center);
    button(content)
        .width(Length::Fixed(box_size))
        .height(Length::Fixed(box_size))
        .padding(0)
        .style(move |_t, status| {
            let t = theme::t();
            let hovered = enabled && matches!(status, button::Status::Hovered);
            let pressed = enabled && matches!(status, button::Status::Pressed);
            let tint = if active {
                active_color.unwrap_or(t.primary)
            } else {
                t.on_surface
            };
            let bg = if pressed {
                theme::with_alpha(tint, 0.14)
            } else if hovered {
                theme::with_alpha(tint, 0.08)
            } else {
                Color::TRANSPARENT
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: fg,
                border: theme::rounded(t.radius.full),
                ..Default::default()
            }
        })
        .on_press_maybe(msg)
        .into()
}

/// Icon Button over cover art (always light-on-dark media palette):
/// transparent at rest, active state tints the icon in `media_primary`.
pub fn media_icon_button<'a>(
    icon: &'static str,
    icon_size: f32,
    box_size: f32,
    active: bool,
    msg: Option<Message>,
) -> Element<'a, Message> {
    let t = theme::t();
    let enabled = msg.is_some();
    let fg = if !enabled {
        theme::with_alpha(t.on_media, 0.38)
    } else if active {
        t.media_primary
    } else {
        t.on_media_soft
    };
    let content = container(icons::icon(icon, icon_size, fg))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center);
    button(content)
        .width(Length::Fixed(box_size))
        .height(Length::Fixed(box_size))
        .padding(0)
        .style(move |_t, status| {
            let t = theme::t();
            let tint = if active { t.media_primary } else { t.on_media };
            let bg = if enabled && matches!(status, button::Status::Pressed) {
                theme::with_alpha(tint, 0.16)
            } else if enabled && matches!(status, button::Status::Hovered) {
                theme::with_alpha(tint, 0.10)
            } else {
                Color::TRANSPARENT
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: t.on_media,
                border: theme::rounded(t.radius.full),
                ..Default::default()
            }
        })
        .on_press_maybe(msg)
        .into()
}

/// Material 3 Expressive Filter Chip (`32px` borderless capsule, `surface_container_high` at rest,
/// `secondary_container` when selected).
pub fn filter_chip<'a>(
    label: impl Into<String>,
    selected: bool,
    msg: Option<Message>,
) -> Element<'a, Message> {
    let enabled = msg.is_some();
    let t = theme::t();
    let fg = if !enabled {
        t.disabled_content()
    } else if selected {
        t.on_secondary_container
    } else {
        t.on_surface_variant
    };
    let inner = text(label.into())
        .size(dim::LABEL_MD)
        .font(theme::bold())
        .color(fg);

    button(
        container(inner)
            .height(Length::Fixed(dim::CHIP_H))
            .align_y(Alignment::Center),
    )
    .padding([0, 14])
    .style(move |_t, status| {
        let t = theme::t();
        let hovered = enabled && matches!(status, button::Status::Hovered);
        let pressed = enabled && matches!(status, button::Status::Pressed);
        let rest_bg = if t.dark {
            t.surface_container_high
        } else {
            t.surface_container_highest
        };
        let bg = if !enabled {
            t.disabled_container()
        } else if selected {
            if pressed {
                t.state_layer(t.secondary_container, t.on_secondary_container, 0.12)
            } else if hovered {
                t.state_layer(t.secondary_container, t.on_secondary_container, 0.08)
            } else {
                t.secondary_container
            }
        } else if pressed {
            t.state_layer(rest_bg, t.on_surface, 0.12)
        } else if hovered {
            t.state_layer(rest_bg, t.on_surface, 0.08)
        } else {
            rest_bg
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: theme::rounded(t.radius.full),
            ..Default::default()
        }
    })
    .on_press_maybe(msg)
    .into()
}

/// Material 3 Expressive Floating Pill-Track Segmented Control.
///
/// Segments are ALWAYS equal-width: when `fill_parent` is `true`, segments divide the available
/// container evenly (`Length::FillPortion(1)`); when `false`, every segment shares the uniform
/// width computed from the longest label so short and long labels never look lopsided.
pub fn segmented_buttons<'a>(
    segments: Vec<(String, bool, Option<Message>)>,
    fill_parent: bool,
) -> Element<'a, Message> {
    segmented_buttons_inner(segments, fill_parent, 14, false)
}

/// Compact M3 Expressive Segmented Control (`6px` horizontal segment pad, ideal for popups).
pub fn segmented_buttons_compact<'a>(
    segments: Vec<(String, bool, Option<Message>)>,
    fill_parent: bool,
) -> Element<'a, Message> {
    segmented_buttons_inner(segments, fill_parent, 6, false)
}

/// Translucent glass segmented control for Full-Screen media views (light-on-dark `on_media`
/// tokens, uniform equal-width pills).
pub fn media_segmented_buttons<'a>(
    segments: Vec<(String, bool, Option<Message>)>,
) -> Element<'a, Message> {
    segmented_buttons_inner(segments, false, 14, true)
}

/// Uniform segment width in pixels when the segmented control sizes to its content.
fn uniform_segment_width(segments: &[(String, bool, Option<Message>)], pad_h: u16) -> f32 {
    let max_text_px = segments
        .iter()
        .map(|(lbl, _, _)| {
            lbl.chars()
                .map(|c| if c.is_ascii() { 8.0 } else { 12.2 })
                .sum::<f32>()
        })
        .fold(0.0_f32, f32::max);
    let effective_pad = pad_h.max(8) as f32;
    (max_text_px * 1.08 + effective_pad * 2.0 + 4.0).clamp(62.0, 168.0)
}

fn segmented_buttons_inner<'a>(
    segments: Vec<(String, bool, Option<Message>)>,
    fill_parent: bool,
    pad_h: u16,
    on_media: bool,
) -> Element<'a, Message> {
    let inner_h = dim::SEGMENT_H - 6.0;
    let uniform_w = if fill_parent {
        None
    } else {
        Some(uniform_segment_width(&segments, pad_h))
    };

    let mut row_el = row![].spacing(3).align_y(Alignment::Center);
    if fill_parent {
        row_el = row_el.width(Length::Fill);
    }

    for (label, selected, msg) in segments {
        let enabled = msg.is_some();
        let t = theme::t();
        let fg = if on_media {
            if !enabled {
                theme::with_alpha(t.on_media, 0.38)
            } else if selected {
                t.on_media
            } else {
                theme::with_alpha(t.on_media, 0.72)
            }
        } else if !enabled {
            t.disabled_content()
        } else if selected {
            t.on_secondary_container
        } else {
            t.on_surface_variant
        };
        let inner = text(label)
            .size(dim::LABEL_MD)
            .font(theme::bold())
            .color(fg)
            .wrapping(iced::widget::text::Wrapping::None);
        let content = container(inner)
            .width(Length::Fill)
            .height(Length::Fixed(inner_h))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center);

        let mut btn = button(content)
            .padding([0, if fill_parent { pad_h } else { 8 }])
            .style(move |_t, status| {
                let t = theme::t();
                let hovered = enabled && matches!(status, button::Status::Hovered);
                let pressed = enabled && matches!(status, button::Status::Pressed);
                let bg = if on_media {
                    if selected {
                        theme::with_alpha(
                            t.on_media,
                            if pressed || hovered { 0.26 } else { 0.20 },
                        )
                    } else if hovered || pressed {
                        theme::with_alpha(t.on_media, 0.10)
                    } else {
                        Color::TRANSPARENT
                    }
                } else if !enabled {
                    if selected {
                        t.disabled_container()
                    } else {
                        Color::TRANSPARENT
                    }
                } else if selected {
                    if pressed {
                        t.state_layer(t.secondary_container, t.on_secondary_container, 0.12)
                    } else if hovered {
                        t.state_layer(t.secondary_container, t.on_secondary_container, 0.08)
                    } else {
                        t.secondary_container
                    }
                } else if pressed {
                    theme::with_alpha(t.on_surface, 0.12)
                } else if hovered {
                    theme::with_alpha(t.on_surface, 0.07)
                } else {
                    Color::TRANSPARENT
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: fg,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: t.radius.full.into(),
                    },
                    ..Default::default()
                }
            })
            .on_press_maybe(msg);
        btn = match uniform_w {
            Some(w) => btn.width(Length::Fixed(w)),
            None => btn.width(Length::FillPortion(1)),
        };
        row_el = row_el.push(btn);
    }

    let mut track = container(row_el)
        .padding(3)
        .height(Length::Fixed(dim::SEGMENT_H))
        .align_y(Alignment::Center)
        .style(move |_t| {
            let t = theme::t();
            container::Style {
                background: Some(Background::Color(if on_media {
                    theme::with_alpha(t.on_media, 0.10)
                } else if t.dark {
                    t.surface_container_high
                } else {
                    t.surface_container_highest
                })),
                border: theme::rounded(t.radius.full),
                ..Default::default()
            }
        });
    if fill_parent {
        track = track.width(Length::Fill);
    }
    track.into()
}
