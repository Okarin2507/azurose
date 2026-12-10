use azurose_core::SmartPlaylists;
use iced::widget::{
    column, container, pick_list, row, scrollable, space, text, text_input, tooltip,
};
use iced::{Alignment, Element, Length, Size};

use crate::overlays::dialogs;
use crate::ui::smooth_scroll::smooth;
use crate::{Message, SmartDraft, SmartFieldOption, SmartOpOption, SmartSortOption, theme, ui};

pub(crate) fn smart_editor_modal(window_size: Size, draft: &SmartDraft) -> Element<'_, Message> {
    let field_opts: Vec<SmartFieldOption> = SmartPlaylists::FIELDS
        .iter()
        .map(|f| SmartFieldOption {
            key: f.key,
            label: f.label,
        })
        .collect();
    let sort_opts: Vec<SmartSortOption> = SmartPlaylists::SORTS
        .iter()
        .map(|&(key, label)| SmartSortOption { key, label })
        .collect();
    let selected_sort = sort_opts.iter().find(|s| s.key == draft.sort).copied();
    let can_save = !draft.name.trim().is_empty();

    let mut rule_rows = column![].spacing(8);
    let can_remove = draft.rules.len() > 1;
    for (i, rule) in draft.rules.iter().enumerate() {
        let cur_field = SmartPlaylists::field(&rule.field);
        let op_opts: Vec<SmartOpOption> = cur_field
            .ops
            .iter()
            .map(|&op| SmartOpOption {
                op,
                label: SmartPlaylists::op_label(op),
            })
            .collect();
        let selected_field = field_opts.iter().find(|f| f.key == rule.field).copied();
        let selected_op = op_opts.iter().find(|o| o.op == rule.op).copied();
        let needs_val = SmartPlaylists::needs_value(&rule.op);

        let mut r = row![
            pick_list(field_opts.clone(), selected_field, move |f| {
                Message::SmartRuleFieldChanged(i, f)
            })
            .text_size(12)
            .padding([8, 10])
            .width(Length::Fixed(146.0))
            .style(theme::pick_style)
            .menu_style(theme::pick_menu_style),
            pick_list(op_opts, selected_op, move |o| Message::SmartRuleOpChanged(
                i, o
            ))
            .text_size(12)
            .padding([8, 10])
            .width(Length::Fixed(166.0))
            .style(theme::pick_style)
            .menu_style(theme::pick_menu_style),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if needs_val {
            let mut val_input = text_input(cur_field.hint, &rule.value)
                .size(13)
                .padding([8, 10])
                .style(theme::input_style)
                .on_input(move |v| Message::SmartRuleValueChanged(i, v))
                .width(Length::Fill);
            if can_save {
                val_input = val_input.on_submit(Message::SaveSmartPlaylist);
            }
            r = r.push(val_input);
        } else {
            r = r.push(space::horizontal().width(Length::Fill));
        }

        if can_remove {
            r = r.push(ui::m3_tooltip(
                ui::icon_button_sized(
                    "x",
                    16.0,
                    32.0,
                    false,
                    None,
                    Some(Message::RemoveSmartRule(i)),
                ),
                "Remove this rule",
                tooltip::Position::Top,
            ));
        } else {
            r = r.push(space::horizontal().width(32));
        }
        rule_rows = rule_rows.push(r);
    }

    let match_line = row![
        text("Match")
            .size(13.0)
            .color(theme::t().on_surface_variant),
        ui::segmented_buttons(
            vec![
                (
                    "All".to_owned(),
                    draft.match_all,
                    Some(Message::SmartDraftMatchAllChanged(true)),
                ),
                (
                    "Any".to_owned(),
                    !draft.match_all,
                    Some(Message::SmartDraftMatchAllChanged(false)),
                ),
            ],
            false,
        ),
        text("of these rules")
            .size(13.0)
            .color(theme::t().on_surface_variant),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let add_rule_btn =
        ui::outlined_button(Some("plus"), "Add rule", false, Some(Message::AddSmartRule));

    let mut limit_input = text_input("None", &draft.limit)
        .size(13)
        .padding([8, 10])
        .style(theme::input_style)
        .on_input(Message::SmartDraftLimitChanged)
        .width(Length::Fixed(110.0));
    if can_save {
        limit_input = limit_input.on_submit(Message::SaveSmartPlaylist);
    }

    let order_row = row![
        text("Order")
            .size(12.0)
            .font(theme::bold())
            .color(theme::t().on_surface_variant),
        pick_list(sort_opts, selected_sort, Message::SmartDraftSortChanged)
            .text_size(12)
            .padding([8, 10])
            .width(Length::Fixed(190.0))
            .style(theme::pick_style)
            .menu_style(theme::pick_menu_style),
        space::horizontal().width(16),
        text("Limit")
            .size(12.0)
            .font(theme::bold())
            .color(theme::t().on_surface_variant),
        limit_input,
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let preview = if draft.match_count == 1 {
        "1 track matches".to_owned()
    } else {
        format!("{} match", crate::features::fmt_tracks(draft.match_count))
    };

    let mut name_input = text_input("Playlist name…", &draft.name)
        .size(13)
        .padding([10, 12])
        .style(theme::input_style)
        .on_input(Message::SmartDraftNameChanged)
        .width(Length::Fill);
    if can_save {
        name_input = name_input.on_submit(Message::SaveSmartPlaylist);
    }

    let body = column![
        name_input,
        match_line,
        container(smooth(scrollable(rule_rows).style(theme::scroll_style))).max_height(220.0),
        add_rule_btn,
        order_row,
        text(preview)
            .size(12)
            .font(theme::bold())
            .color(theme::t().primary),
    ]
    .spacing(14)
    .into();

    let save_label = if draft.id > 0 { "Save" } else { "Create" };
    let footer = row![
        space::horizontal(),
        ui::text_button("Cancel", None, Some(Message::CancelSmartPlaylist)),
        ui::filled_button(
            None,
            save_label,
            can_save.then_some(Message::SaveSmartPlaylist),
        ),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into();

    let heading = if draft.id > 0 {
        "Edit smart playlist"
    } else {
        "New smart playlist"
    };
    dialogs::modal_frame_sized(
        dialogs::ModalChrome {
            title: heading,
            width: (window_size.width - 48.0).clamp(360.0, 640.0),
            header_right: None,
        },
        body,
        footer,
        Some(Message::CancelSmartPlaylist),
    )
}
