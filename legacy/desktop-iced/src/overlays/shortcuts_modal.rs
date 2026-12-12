use iced::widget::{column, container, row, scrollable, space, text};
use iced::{Alignment, Element, Length, Padding};

use crate::features::settings::shortcuts::{SHORTCUT_GROUPS, keycap_group};
use crate::overlays::dialogs::{ModalChrome, modal_frame_sized};
use crate::ui::smooth_scroll::smooth;
use crate::{Message, theme, ui};

pub(crate) fn view_shortcuts_modal<'a>() -> Element<'a, Message> {
    let t = theme::t();
    let mut sections = column![].spacing(14);

    for group in SHORTCUT_GROUPS {
        let mut group_col = column![
            row![
                ui::icons::icon(group.icon, 15.0, t.primary),
                text(group.title)
                    .size(13.0)
                    .font(theme::bold())
                    .color(t.primary),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            ui::divider(),
        ]
        .spacing(6);

        for entry in group.entries {
            group_col = group_col.push(
                row![
                    text(entry.action)
                        .size(13.0)
                        .color(t.on_surface)
                        .width(Length::Fill),
                    keycap_group(entry.keys),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            );
        }
        sections = sections.push(group_col);
    }

    let body = container(smooth(
        scrollable(container(sections).padding(Padding::ZERO.right(10.0)))
            .height(Length::Fixed(420.0))
            .style(theme::scroll_style),
    ))
    .width(Length::Fill)
    .into();

    let footer = row![
        text(format!("Azurose {}", env!("CARGO_PKG_VERSION")))
            .size(12.0)
            .font(theme::bold())
            .color(t.on_surface_variant),
        space::horizontal(),
        ui::text_button("Close", None, Some(Message::ToggleShortcutsModal)),
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into();

    modal_frame_sized(
        ModalChrome {
            title: "Keyboard shortcuts",
            width: 520.0,
            header_right: None,
        },
        body,
        footer,
        Some(Message::ToggleShortcutsModal),
    )
}
