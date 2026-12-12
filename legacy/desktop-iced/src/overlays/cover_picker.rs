use iced::widget::text::Wrapping;
use iced::widget::{column, container, image, row, scrollable, space, text, text_input, tooltip};
use iced::{Alignment, Background, Color, Element, Length};

use crate::features::library as pages;
use crate::media::cover_fetch::Picker;
use crate::motion::button;
use crate::overlays::dialogs;
use crate::ui::smooth_scroll::smooth;
use crate::{App, Message, theme, ui};

fn chip_badge<'a>(label: &'a str, color: Color) -> Element<'a, Message> {
    ui::badge(label, theme::with_alpha(color, 0.14), color)
}

pub(crate) fn cover_picker_modal<'a>(app: &'a App, p: &'a Picker) -> Element<'a, Message> {
    const COLS: usize = 5;
    const THUMB: f32 = 116.0;
    let field_label = |label: &'static str| {
        text(label)
            .size(12.0)
            .font(theme::bold())
            .color(theme::t().on_surface_variant)
    };
    let busy = p.downloading;
    let input = |value: &str, on: fn(String) -> Message| {
        let t = text_input("", value)
            .size(13)
            .padding([8, 12])
            .style(theme::input_style)
            .width(Length::Fill);
        if busy {
            t
        } else {
            t.on_input(on).on_submit(Message::CoverPickerSearch)
        }
    };
    let search_btn = ui::m3_tooltip(
        ui::tonal_button(
            Some("search"),
            "Search",
            (!busy && !p.searching()).then_some(Message::CoverPickerSearch),
        ),
        "Search the enabled online services for this album's cover",
        tooltip::Position::Top,
    );

    let query_row = row![
        column![
            field_label("Artist"),
            input(&p.artist, Message::CoverPickerArtist)
        ]
        .spacing(4)
        .width(Length::FillPortion(2)),
        column![
            field_label("Album"),
            input(&p.album, Message::CoverPickerAlbum)
        ]
        .spacing(4)
        .width(Length::FillPortion(3)),
        search_btn,
    ]
    .spacing(12)
    .align_y(Alignment::End);

    let service_state = |pending: bool, n: usize| {
        if pending {
            "Searching…".to_owned()
        } else {
            format!("{n} found")
        }
    };
    let mut status_items: Vec<Element<'_, Message>> = Vec::new();
    let mut push_status = |label: &'static str, color: Color, state: String| {
        status_items.push(
            text(label)
                .size(12.0)
                .font(theme::bold())
                .color(color)
                .into(),
        );
        status_items.push(
            text(state)
                .size(12.0)
                .color(theme::t().on_surface_variant)
                .into(),
        );
    };
    if app.settings.artwork_itunes {
        push_status(
            "iTunes",
            theme::t().primary,
            service_state(p.itunes_pending, p.itunes.len()),
        );
    }
    if app.settings.artwork_deezer {
        push_status(
            "Deezer",
            theme::t().tertiary,
            service_state(p.deezer_pending, p.deezer.len()),
        );
    }
    if app.settings.artwork_musicbrainz {
        let state = if !p.musicbrainz_pending && p.album.trim().is_empty() {
            "Needs an album".to_owned()
        } else {
            service_state(p.musicbrainz_pending, p.musicbrainz.len())
        };
        push_status("MusicBrainz", theme::t().secondary, state);
    }
    if app.settings.artwork_discogs {
        let state = if app.settings.discogs_token.trim().is_empty() {
            "Needs token".to_owned()
        } else {
            service_state(p.discogs_pending, p.discogs.len())
        };
        push_status("Discogs", theme::t().on_surface_variant, state);
    }
    if status_items.is_empty() {
        status_items.push(
            text("No online APIs enabled in settings")
                .size(12.0)
                .color(theme::t().error)
                .into(),
        );
    }
    let status = row(status_items)
        .spacing(6)
        .align_y(Alignment::Center)
        .wrap()
        .vertical_spacing(4);

    let cards: Vec<Element<'_, Message>> = p
        .items()
        .map(|f| {
            let c = &f.cand;
            let selected = p.selected.as_deref() == Some(c.thumb_url.as_str());
            let (chip_label, chip_color) = match c.source {
                "iTunes" => ("iTunes", theme::t().primary),
                "Deezer" => ("Deezer", theme::t().tertiary),
                "Discogs" => ("Discogs", theme::t().on_surface_variant),
                _ => ("CAA", theme::t().secondary),
            };
            let mut chips = row![chip_badge(chip_label, chip_color)].spacing(4);
            if c.best {
                chips = chips.push(chip_badge("Best match", theme::t().tertiary));
            }
            let meta = match &c.year {
                Some(y) => format!("{} · {y}", c.artist),
                None => c.artist.clone(),
            };
            let body = column![
                container(
                    image(f.thumb.clone())
                        .width(Length::Fill)
                        .height(Length::Fixed(THUMB))
                        .content_fit(iced::ContentFit::Cover)
                        .border_radius(theme::t().radius.small),
                )
                .width(Length::Fill)
                .style(|_t| container::Style {
                    background: Some(Background::Color(theme::t().surface_container_highest)),
                    border: theme::rounded(theme::t().radius.small),
                    ..Default::default()
                }),
                text(pages::fit(&c.title, THUMB, 11.0).into_owned())
                    .size(11)
                    .font(theme::bold())
                    .color(theme::t().on_surface)
                    .wrapping(Wrapping::None),
                text(pages::fit(&meta, THUMB, 11.0).into_owned())
                    .size(11)
                    .color(theme::t().on_surface_variant)
                    .wrapping(Wrapping::None),
                chips,
            ]
            .spacing(5);
            ui::m3_tooltip(
                button(body)
                    .padding(6)
                    .width(Length::Fill)
                    .style(ui::card_style(selected))
                    .on_press_maybe(
                        (!busy).then(|| Message::CoverPickerSelect(c.thumb_url.clone())),
                    ),
                format!("{} · {} ({})", c.title, meta, chip_label),
                tooltip::Position::Top,
            )
        })
        .collect();

    let mut active_names = Vec::new();
    if app.settings.artwork_itunes {
        active_names.push("iTunes");
    }
    if app.settings.artwork_deezer {
        active_names.push("Deezer");
    }
    if app.settings.artwork_musicbrainz {
        active_names.push("MusicBrainz");
    }
    if app.settings.artwork_discogs && !app.settings.discogs_token.trim().is_empty() {
        active_names.push("Discogs");
    }
    let active_summary = active_names.join(" / ");

    let grid: Element<'_, Message> = if cards.is_empty() {
        let again = "Edit the query and search again".to_owned();
        let (title, sub): (String, String) = if p.searching() {
            ("Scanning remote index…".to_owned(), active_summary)
        } else if let Some(e) = &p.error {
            (e.clone(), again)
        } else {
            ("No covers found".to_owned(), again)
        };
        container(
            column![
                text(title)
                    .size(13)
                    .font(theme::bold())
                    .color(if p.searching() {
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
        let mut rows = column![].spacing(10);
        let mut cards = cards.into_iter().peekable();
        while cards.peek().is_some() {
            let mut r = row![].spacing(10);
            for _ in 0..COLS {
                match cards.next() {
                    Some(c) => r = r.push(c),
                    None => r = r.push(space::horizontal().width(Length::Fill)),
                }
            }
            rows = rows.push(r);
        }
        smooth(
            scrollable(rows)
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new()
                        .width(6)
                        .scroller_width(6)
                        .spacing(6),
                ))
                .height(Length::Fill)
                .style(theme::scroll_style),
        )
    };
    let grid_h = (app.window_size.height - 260.0).clamp(220.0, 392.0);
    let grid_box = container(grid)
        .height(Length::Fixed(grid_h))
        .width(Length::Fill)
        .padding(10)
        .style(|_t| container::Style {
            background: Some(Background::Color(theme::t().surface_container_low)),
            border: theme::rounded(theme::t().radius.medium),
            ..Default::default()
        });

    let body = column![query_row, status, grid_box]
        .spacing(12)
        .width(Length::Fill)
        .into();

    let left: Element<'_, Message> = if busy {
        text("Downloading full res…")
            .size(12)
            .font(theme::bold())
            .color(theme::t().primary)
            .into()
    } else if let (Some(e), false) = (&p.error, p.items().next().is_none()) {
        text(e.as_str()).size(12).color(theme::t().error).into()
    } else if let Some(c) = p.selected_candidate() {
        text(pages::fit(&format!("{}{}", "Selected · ", c.title), 330.0, 12.0).into_owned())
            .size(12)
            .color(theme::t().on_surface_variant)
            .into()
    } else {
        space::horizontal().into()
    };
    let cancel_btn = ui::text_button("Cancel", None, Some(Message::CoverPickerClose));
    let use_btn = ui::filled_button(
        None,
        "Use cover",
        (!busy && p.selected.is_some()).then_some(Message::CoverPickerUse),
    );
    let footer = row![left, space::horizontal(), cancel_btn, use_btn]
        .spacing(12)
        .align_y(Alignment::Center)
        .into();

    let total = p.total_found();
    dialogs::modal_frame_sized(
        dialogs::ModalChrome {
            title: "Cover search",
            width: (app.window_size.width - 48.0).clamp(360.0, 760.0),
            header_right: Some(
                text(format!("{total} results"))
                    .size(12)
                    .color(theme::t().on_surface_variant)
                    .into(),
            ),
        },
        body,
        footer,
        Some(Message::CoverPickerClose),
    )
}
