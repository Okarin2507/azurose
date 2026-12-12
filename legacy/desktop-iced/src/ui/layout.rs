//! Shared Material 3 Expressive structural layout blocks, cards, setting rows, keycaps, badges,
//! and tooltips. Views compose these primitives instead of hardcoding styling inline.

use iced::widget::{column, container, row, space, text, tooltip};
use iced::{Alignment, Background, Border, Color, Element, Length, Shadow, Vector};

use super::{dim, icons};
use crate::motion::button;
use crate::{Message, theme};

/// Small tonal badge / metadata pill (`radius.extra_small`, `11px Bold`, borderless).
pub fn badge<'a>(label: impl Into<String>, bg: Color, fg: Color) -> Element<'a, Message> {
    container(
        text(label.into())
            .size(dim::LABEL_SM)
            .font(theme::bold())
            .color(fg),
    )
    .padding([2, 8])
    .style(move |_t| container::Style {
        background: Some(Background::Color(bg)),
        border: theme::rounded(theme::t().radius.extra_small),
        ..Default::default()
    })
    .into()
}

/// Styled keyboard shortcut keycap pill (used in Settings → Shortcuts and the `?` modal).
pub fn keycap<'a>(label: impl Into<String>) -> Element<'a, Message> {
    container(
        text(label.into())
            .size(dim::LABEL_MD)
            .font(theme::bold())
            .color(theme::t().on_surface)
            .wrapping(iced::widget::text::Wrapping::None),
    )
    .padding([4, 10])
    .style(|_t| {
        let t = theme::t();
        container::Style {
            background: Some(Background::Color(t.surface_container_highest)),
            border: theme::rounded(t.radius.small),
            ..Default::default()
        }
    })
    .into()
}

/// Material 3 Plain Tooltip (`inverse_surface` container, `inverse_on_surface` label, `6px` corners).
pub fn m3_tooltip<'a>(
    content: impl Into<Element<'a, Message>>,
    tip: impl Into<String>,
    pos: tooltip::Position,
) -> Element<'a, Message> {
    tooltip(
        content,
        container(
            text(tip.into())
                .size(12.0)
                .color(theme::t().inverse_on_surface)
                .wrapping(iced::widget::text::Wrapping::Word),
        )
        .max_width(340.0)
        .padding([6, 10])
        .style(|_t| {
            let t = theme::t();
            container::Style {
                background: Some(Background::Color(t.inverse_surface)),
                border: theme::rounded(t.radius.small),
                shadow: Shadow {
                    color: theme::with_alpha(t.shadow, 0.35),
                    offset: Vector::new(0.0, 3.0),
                    blur_radius: 10.0,
                },
                ..Default::default()
            }
        }),
        pos,
    )
    .gap(8)
    .delay(std::time::Duration::from_millis(220))
    .snap_within_viewport(true)
    .into()
}

/// Material 3 horizontal `1px` `outline_subtle` divider.
pub fn divider<'a>() -> Element<'a, Message> {
    container(space::horizontal())
        .width(Length::Fill)
        .height(Length::Fixed(1.0))
        .style(theme::fill_style(theme::t().outline_subtle))
        .into()
}

/// Material 3 section card (`surface_container_low`, `16px` corners).
pub fn section_card<'a>(title: &str, body: Element<'a, Message>) -> Element<'a, Message> {
    section_card_labeled(None, title, None, body)
}

/// Material 3 section card with optional leading icon and subtitle for clear visual hierarchy.
pub fn section_card_labeled<'a>(
    icon: Option<&'static str>,
    title: &str,
    subtitle: Option<&str>,
    body: Element<'a, Message>,
) -> Element<'a, Message> {
    let t = theme::t();
    let mut head_row = row![].spacing(8).align_y(Alignment::Center);
    if let Some(name) = icon {
        head_row = head_row.push(icons::icon(name, 16.0, t.primary));
    }
    head_row = head_row.push(
        text(title.to_owned())
            .size(14.0)
            .font(theme::bold())
            .color(t.primary),
    );
    let header: Element<'a, Message> = match subtitle {
        Some(sub) => column![
            head_row,
            text(sub.to_owned())
                .size(12.0)
                .color(t.on_surface_variant)
                .wrapping(iced::widget::text::Wrapping::Word),
        ]
        .spacing(4)
        .into(),
        None => head_row.into(),
    };
    let card_col = column![header, body].spacing(14).width(Length::Fill);
    container(card_col)
        .padding([18, 22])
        .width(Length::Fill)
        .style(|_t| {
            let t = theme::t();
            container::Style {
                background: Some(Background::Color(t.surface_container_low)),
                border: theme::rounded(t.radius.large),
                text_color: Some(t.on_surface),
                ..Default::default()
            }
        })
        .into()
}

/// Consistent Settings row with bold primary label, concise inline subtitle, rich hover tooltip,
/// and trailing control. Users can understand every setting at a glance and hover for full detail.
pub fn setting_row<'a>(
    label: &'a str,
    subtitle: &'a str,
    tooltip_detail: &'a str,
    control: Element<'a, Message>,
) -> Element<'a, Message> {
    let t = theme::t();
    let copy = column![
        text(label)
            .size(14.0)
            .font(theme::bold())
            .color(t.on_surface),
        text(subtitle)
            .size(12.0)
            .color(t.on_surface_variant)
            .wrapping(iced::widget::text::Wrapping::Word),
    ]
    .spacing(2)
    .width(Length::Fill);

    let labeled: Element<'a, Message> = if tooltip_detail.is_empty() || tooltip_detail == subtitle {
        copy.into()
    } else {
        m3_tooltip(copy, tooltip_detail, tooltip::Position::Top)
    };

    row![labeled, control]
        .spacing(20)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

/// Material 3 list/nav row style (`secondary_container` when active, `state_layer` on hover).
pub fn nav_item_style(active: bool) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let t = theme::t();
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if active {
                if hovered {
                    t.state_layer(t.secondary_container, t.on_secondary_container, 0.08)
                } else {
                    t.secondary_container
                }
            } else if hovered {
                theme::with_alpha(t.on_surface, 0.08)
            } else {
                Color::TRANSPARENT
            })),
            text_color: if active {
                t.on_secondary_container
            } else if hovered {
                t.on_surface
            } else {
                t.on_surface_variant
            },
            border: theme::rounded(t.radius.small),
            ..Default::default()
        }
    }
}

/// Material 3 media/selectable card style.
pub fn card_style(selected: bool) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let t = theme::t();
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if selected && hovered {
            t.surface_container_highest
        } else if selected || hovered {
            t.surface_container_high
        } else {
            t.surface_container_low
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: t.on_surface,
            border: Border {
                color: if selected { t.primary } else { Color::TRANSPARENT },
                width: if selected { 2.0 } else { 0.0 },
                radius: t.radius.medium.into(),
            },
            ..Default::default()
        }
    }
}

/// Plain text link button (artist names).
pub fn link_style(color: Color) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_t, st| button::Style {
        background: None,
        text_color: if matches!(st, button::Status::Hovered | button::Status::Pressed) {
            theme::t().primary
        } else {
            color
        },
        border: Border::default(),
        ..Default::default()
    }
}
