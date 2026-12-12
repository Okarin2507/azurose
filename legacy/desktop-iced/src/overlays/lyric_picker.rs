use iced::widget::text::Wrapping;
use iced::widget::{column, container, row, scrollable, space, text, text_input, tooltip};
use iced::{Alignment, Background, Color, Element, Length};

use crate::features::library as pages;
use crate::media::lyrics_fetch::{LyricPicker, Service, SourceState};
use crate::motion::button;
use crate::overlays::dialogs;
use crate::ui::smooth_scroll::smooth;
use crate::{App, Message, theme, ui};

fn chip_badge<'a>(label: &'a str, color: Color) -> Element<'a, Message> {
    ui::badge(label, theme::with_alpha(color, 0.14), color)
}

pub(crate) fn lyric_picker_modal<'a>(app: &'a App, p: &'a LyricPicker) -> Element<'a, Message> {
    let field_label = |label: &'static str| {
        text(label)
            .size(12.0)
            .font(theme::bold())
            .color(theme::t().on_surface_variant)
    };
    let busy = p.saving_lrc;
    let searching = p.is_searching();

    let input = |value: &str, on: fn(String) -> Message| {
        let t = text_input("", value)
            .size(13)
            .padding([8, 12])
            .style(theme::input_style)
            .width(Length::Fill);
        if busy {
            t
        } else {
            t.on_input(on).on_submit(Message::LyricPickerSearch)
        }
    };

    let search_btn = ui::m3_tooltip(
        ui::tonal_button(
            Some("search"),
            "Search",
            (!busy && !searching).then_some(Message::LyricPickerSearch),
        ),
        "Search LRCLIB, NetEase, KuGou and Lyrics.ovh for these lyrics",
        tooltip::Position::Top,
    );

    let query_row = row![
        column![
            field_label("Title"),
            input(&p.title, Message::LyricPickerTitle)
        ]
        .spacing(4)
        .width(Length::FillPortion(3)),
        column![
            field_label("Artist"),
            input(&p.artist, Message::LyricPickerArtist)
        ]
        .spacing(4)
        .width(Length::FillPortion(2)),
        column![
            field_label("Album"),
            input(&p.album, Message::LyricPickerAlbum)
        ]
        .spacing(4)
        .width(Length::FillPortion(2)),
        search_btn,
    ]
    .spacing(10)
    .align_y(Alignment::End);

    let mut status_items: Vec<Element<'_, Message>> = Vec::new();
    for (service, color) in [
        (Service::Lrclib, theme::t().primary),
        (Service::Netease, theme::t().tertiary),
        (Service::Kugou, theme::t().secondary),
        (Service::LyricsOvh, theme::t().on_surface_variant),
    ]
    .into_iter()
    {
        let tag = match service {
            Service::Lrclib => "LRCLIB",
            Service::Netease => "NetEase",
            Service::Kugou => "KuGou",
            Service::LyricsOvh => "Lyrics.ovh",
        };
        let state_txt = match p.source_state(service) {
            Some(SourceState::Searching) => "Searching…".to_owned(),
            Some(SourceState::Done(n)) => format!("{n} found"),
            Some(SourceState::Failed(err)) => err.clone(),
            None => "Off".to_owned(),
        };
        status_items.push(text(tag).size(12.0).font(theme::bold()).color(color).into());
        status_items.push(
            text(state_txt)
                .size(12.0)
                .color(theme::t().on_surface_variant)
                .into(),
        );
    }
    let status = row(status_items)
        .spacing(6)
        .align_y(Alignment::Center)
        .wrap()
        .vertical_spacing(4);

    let body_h = (app.window_size.height - 270.0).clamp(240.0, 360.0);

    let left_list: Element<'_, Message> = if p.items.is_empty() {
        let (title, sub): (String, String) = if searching {
            (
                "Querying lyrics APIs…".to_owned(),
                "LRCLIB · NetEase · KuGou · Lyrics.ovh".to_owned(),
            )
        } else if let Some(err) = &p.error {
            (err.clone(), "Edit the query and search again".to_owned())
        } else {
            (
                "No lyrics found".to_owned(),
                "Edit title / artist and search again".to_owned(),
            )
        };
        container(
            column![
                text(title)
                    .size(13)
                    .font(theme::bold())
                    .color(if searching {
                        theme::t().primary
                    } else {
                        theme::t().on_surface_variant
                    }),
                text(sub).size(12.0).color(theme::t().on_surface_variant),
            ]
            .spacing(6)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
    } else {
        let cards: Vec<Element<'_, Message>> = p
            .items
            .iter()
            .map(|c| {
                let selected = p.selected_id.as_deref() == Some(c.id.as_str());
                let synced = c.is_synced();
                let (source_label, source_color) = match c.source {
                    "LRCLIB" => ("LRCLIB", theme::t().primary),
                    "NetEase" => ("NetEase", theme::t().tertiary),
                    "KuGou" => ("KuGou", theme::t().secondary),
                    _ => ("Lyrics.ovh", theme::t().on_surface_variant),
                };
                let mut chips = row![
                    chip_badge(
                        if synced { "Synced" } else { "Plain" },
                        if synced {
                            theme::t().primary
                        } else {
                            theme::t().secondary
                        },
                    ),
                    chip_badge(source_label, source_color),
                ]
                .spacing(4)
                .align_y(Alignment::Center);
                if c.best {
                    chips = chips.push(chip_badge("Best match", theme::t().tertiary));
                }
                if let Some(dur) = c.duration_s {
                    chips = chips.push(space::horizontal()).push(
                        text(crate::format_mm_ss(dur))
                            .size(11)
                            .color(theme::t().on_surface_variant),
                    );
                }
                let sub = if c.album.is_empty() {
                    c.artist.clone()
                } else if c.artist.is_empty() {
                    c.album.clone()
                } else {
                    format!("{} · {}", c.artist, c.album)
                };
                let content = column![
                    chips,
                    text(pages::fit(&c.title, 240.0, 12.0).into_owned())
                        .size(12)
                        .font(theme::bold())
                        .color(theme::t().on_surface)
                        .wrapping(Wrapping::None),
                    text(pages::fit(&sub, 240.0, 11.0).into_owned())
                        .size(11)
                        .color(theme::t().on_surface_variant)
                        .wrapping(Wrapping::None),
                ]
                .spacing(4);

                ui::m3_tooltip(
                    button(content)
                        .padding([8, 10])
                        .width(Length::Fill)
                        .style(ui::card_style(selected))
                        .on_press_maybe((!busy).then(|| Message::LyricPickerSelect(c.id.clone()))),
                    format!("{} · {} ({})", c.title, sub, source_label),
                    tooltip::Position::Top,
                )
            })
            .collect();

        smooth(
            scrollable(column(cards).spacing(6))
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new()
                        .width(6)
                        .scroller_width(6)
                        .spacing(4),
                ))
                .height(Length::Fill)
                .style(theme::scroll_style),
        )
    };

    let left_box = container(left_list)
        .width(Length::Fixed(276.0))
        .height(Length::Fixed(body_h))
        .padding(8)
        .style(|_t| container::Style {
            background: Some(Background::Color(theme::t().surface_container_low)),
            border: theme::rounded(theme::t().radius.medium),
            ..Default::default()
        });

    let right_preview: Element<'_, Message> = if let Some(cand) = p.selected() {
        let txt = cand.best_text().unwrap_or("");
        smooth(
            scrollable(
                container(
                    text(txt)
                        .size(13)
                        .color(theme::t().on_surface)
                        .wrapping(Wrapping::WordOrGlyph),
                )
                .width(Length::Fill)
                .padding([2, 6]),
            )
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new()
                    .width(6)
                    .scroller_width(6)
                    .spacing(4),
            ))
            .height(Length::Fill)
            .style(theme::scroll_style),
        )
    } else {
        container(
            text(if searching {
                "Waiting for lyric preview…"
            } else {
                "Select a candidate to preview lyrics"
            })
            .size(12)
            .color(theme::t().on_surface_variant),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
    };

    let right_box = container(right_preview)
        .width(Length::Fill)
        .height(Length::Fixed(body_h))
        .padding(10)
        .style(|_t| container::Style {
            background: Some(Background::Color(theme::t().surface_container_low)),
            border: theme::rounded(theme::t().radius.medium),
            ..Default::default()
        });

    let body = column![query_row, status, row![left_box, right_box].spacing(10)]
        .spacing(12)
        .width(Length::Fill)
        .into();

    let selected_cand = p.selected();
    let can_apply = !busy && selected_cand.and_then(|c| c.best_text()).is_some();

    let left_status: Element<'_, Message> = if busy {
        text("Writing .lrc…")
            .size(12)
            .font(theme::bold())
            .color(theme::t().primary)
            .into()
    } else if let Some(c) = selected_cand {
        let kind = if c.is_synced() { "Synced" } else { "Plain" };
        let line_count = c.best_text().map_or(0, |t| t.lines().count());
        text(format!("{} · {} ({} lines)", c.source, kind, line_count))
            .size(12)
            .color(theme::t().on_surface_variant)
            .into()
    } else if let Some(err) = &p.error {
        text(err.as_str()).size(12).color(theme::t().error).into()
    } else {
        space::horizontal().into()
    };

    let cancel_btn = ui::text_button("Cancel", None, (!busy).then_some(Message::LyricPickerClose));

    let save_lrc_btn = ui::m3_tooltip(
        ui::outlined_button(
            None,
            "Save .lrc",
            false,
            can_apply.then_some(Message::LyricPickerSaveLrc),
        ),
        "Writes a sidecar .lrc file right next to the audio file immediately.",
        tooltip::Position::Top,
    );

    let embed_btn = ui::m3_tooltip(
        ui::filled_button(
            None,
            "Embed on save",
            can_apply.then_some(Message::LyricPickerStageEmbed),
        ),
        "Stages these lyrics in the tag editor to be embedded into the audio file when you click Save.",
        tooltip::Position::Top,
    );

    let footer = row![
        left_status,
        space::horizontal(),
        cancel_btn,
        save_lrc_btn,
        embed_btn
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .into();

    dialogs::modal_frame_sized(
        dialogs::ModalChrome {
            title: "Lyric search",
            width: (app.window_size.width - 48.0).clamp(420.0, 740.0),
            header_right: Some(
                text(format!("{} results", p.items.len()))
                    .size(12)
                    .color(theme::t().on_surface_variant)
                    .into(),
            ),
        },
        body,
        footer,
        (!busy).then_some(Message::LyricPickerClose),
    )
}
