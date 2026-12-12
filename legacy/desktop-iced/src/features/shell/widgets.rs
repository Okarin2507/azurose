use iced::widget::{column, row, text};
use iced::{Alignment, Background, Color, Element};

use crate::motion::{self, Marker, button};
use crate::{Message, theme, ui};

pub(crate) fn title_block<'a>(label: &str) -> Element<'a, Message> {
    text(label.to_owned())
        .size(26)
        .font(theme::bold())
        .color(theme::t().on_surface)
        .into()
}

/// Underline tab strip shared by Stats and YouTube Music: transparent text buttons (primary when
/// active), an animated `tab_indicator` underline and a divider. `active == None` hides the
/// underline. Pass `trailing` to put extra controls on the right of the strip, above the divider.
pub(crate) fn underline_tabs<'a>(
    items: Vec<(String, Message)>,
    active: Option<usize>,
    trailing: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let t = theme::t();
    let mut tabs = row![].spacing(4).align_y(Alignment::Center);
    for (i, (label, msg)) in items.into_iter().enumerate() {
        let is_active = active == Some(i);
        tabs = tabs.push(
            button(text(label).size(14.0).font(theme::bold()))
                .padding([8, 14])
                .style(move |_t, status| {
                    let t = theme::t();
                    let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(if hot {
                            theme::with_alpha(t.on_surface, 0.06)
                        } else {
                            Color::TRANSPARENT
                        })),
                        text_color: if is_active {
                            t.primary
                        } else {
                            t.on_surface_variant
                        },
                        border: theme::rounded(t.radius.small),
                        ..Default::default()
                    }
                })
                .on_press(msg),
        );
    }
    let strip = motion::tab_indicator(
        active,
        Marker::Underline {
            color: t.primary,
            height: 3.0,
            inset: 8.0,
            radius: 1.5,
        },
        tabs,
    );
    let top: Element<'a, Message> = match trailing {
        Some(extra) => row![strip, iced::widget::space::horizontal(), extra]
            .spacing(10)
            .align_y(Alignment::Center)
            .into(),
        None => strip,
    };
    column![top, ui::divider()].spacing(4).into()
}
