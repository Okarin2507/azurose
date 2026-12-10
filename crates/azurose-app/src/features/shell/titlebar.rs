use iced::widget::{container, mouse_area, row, space, stack};
use iced::{Alignment, Background, Color, Element, Length, Padding, Vector, mouse, window};

use crate::motion::{button, dur};
use crate::{Message, motion, theme};
use crate::ui::icons;

pub(crate) const TITLEBAR_HEIGHT: f32 = 34.0;

pub(crate) fn title_strip<'a>() -> Element<'a, Message> {
    let win_btn = |icon_name: &'static str, size: f32, is_close: bool, msg: Message| {
        let t = theme::t();
        let hover_fg = if is_close { t.on_error } else { t.on_surface };
        motion::hover_scope(
            dur::SHORT_2,
            button(
                container(motion::hover_icon(
                    icons::handle(icon_name),
                    size,
                    t.on_surface_variant,
                    hover_fg,
                    dur::SHORT_2.as_millis() as u64,
                    Vector::ZERO,
                ))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
            )
            .width(32)
            .height(26)
            .padding(0)
            .style(move |_t, status| {
                let t = theme::t();
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(Background::Color(if hovered {
                        if is_close {
                            t.error
                        } else {
                            theme::with_alpha(t.on_surface, 0.10)
                        }
                    } else {
                        Color::TRANSPARENT
                    })),
                    text_color: if hovered && is_close {
                        t.on_error
                    } else if hovered {
                        t.on_surface
                    } else {
                        t.on_surface_variant
                    },
                    border: theme::rounded(t.radius.full),
                    ..Default::default()
                }
            })
            .on_press(msg),
        )
    };

    container(
        row![
            mouse_area(space::horizontal().width(Length::Fill).height(Length::Fill))
                .interaction(mouse::Interaction::Grab)
                .on_press(Message::DragMainWindow),
            row![
                win_btn("minus", 14.0, false, Message::MinimizeMainWindow),
                win_btn("square", 11.0, false, Message::ToggleMaximizeMainWindow),
                win_btn("x", 14.0, true, Message::RequestCloseMainWindow),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        ]
        .padding(Padding {
            top: 0.0,
            right: 8.0,
            bottom: 0.0,
            left: 0.0,
        })
        .align_y(Alignment::Center)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(TITLEBAR_HEIGHT)
    .into()
}

/// Thin non-blocking 4px edge and corner resize strips for the borderless main window.
pub(crate) fn resize_handles<'a>(show_titlebar: bool) -> Element<'a, Message> {
    use window::Direction;
    let strip = |w: Length, h: Length, dir: Direction, cursor: mouse::Interaction| {
        mouse_area(space::horizontal().width(w).height(h))
            .interaction(cursor)
            .on_press(Message::ResizeMainWindow(dir))
    };

    // Keep top edge clear of the right-hand min/max/close buttons (`112 px`) when titlebar is visible.
    let mut top_row = row![
        strip(
            Length::Fixed(8.0),
            Length::Fixed(8.0),
            Direction::NorthWest,
            mouse::Interaction::ResizingDiagonallyDown,
        ),
        strip(
            Length::Fill,
            Length::Fixed(4.0),
            Direction::North,
            mouse::Interaction::ResizingVertically,
        ),
    ]
    .width(Length::Fill)
    .align_y(Alignment::Start);
    if !show_titlebar {
        top_row = top_row.push(strip(
            Length::Fixed(8.0),
            Length::Fixed(8.0),
            Direction::NorthEast,
            mouse::Interaction::ResizingDiagonallyUp,
        ));
    }
    let top = container(top_row)
        .padding(Padding::ZERO.right(if show_titlebar { 112.0 } else { 0.0 }))
        .width(Length::Fill)
        .align_y(Alignment::Start);

    let sides = row![
        container(strip(
            Length::Fixed(4.0),
            Length::Fill,
            Direction::West,
            mouse::Interaction::ResizingHorizontally,
        ))
        .padding(Padding::ZERO.top(8.0))
        .height(Length::Fill),
        space::horizontal().width(Length::Fill),
        container(strip(
            Length::Fixed(4.0),
            Length::Fill,
            Direction::East,
            mouse::Interaction::ResizingHorizontally,
        ))
        .padding(Padding::ZERO.top(if show_titlebar {
            TITLEBAR_HEIGHT
        } else {
            8.0
        }))
        .height(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill);

    let bottom = row![
        strip(
            Length::Fixed(10.0),
            Length::Fixed(10.0),
            Direction::SouthWest,
            mouse::Interaction::ResizingDiagonallyUp,
        ),
        strip(
            Length::Fill,
            Length::Fixed(4.0),
            Direction::South,
            mouse::Interaction::ResizingVertically,
        ),
        strip(
            Length::Fixed(10.0),
            Length::Fixed(10.0),
            Direction::SouthEast,
            mouse::Interaction::ResizingDiagonallyDown,
        ),
    ]
    .width(Length::Fill)
    .align_y(Alignment::End);

    stack![
        top,
        sides,
        container(bottom)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(Alignment::End),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}
