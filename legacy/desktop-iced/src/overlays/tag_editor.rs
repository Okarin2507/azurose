use iced::widget::{column, container, image, row, space, text, text_input, tooltip};
use iced::{Alignment, Background, Element, Length};

use crate::features::library as pages;
use crate::overlays::dialogs;
use crate::ui::icons;
use crate::{App, Message, TagDraft, TagField, theme, ui};

fn tag_input<'a>(
    placeholder: &str,
    value: &str,
    field: TagField,
    editable: bool,
) -> Element<'a, Message> {
    let ti = text_input(placeholder, value)
        .size(13)
        .padding([8, 12])
        .style(theme::input_style)
        .width(Length::Fill);
    if editable {
        ti.on_input(move |s| Message::SetTagField(field, s))
            .on_submit(Message::SaveTrackTags)
            .into()
    } else {
        ti.into()
    }
}

pub(crate) fn tag_editor_modal<'a>(app: &'a App, draft: &'a TagDraft) -> Element<'a, Message> {
    let field_label = |label: &'static str| {
        text(label)
            .size(12.0)
            .font(theme::bold())
            .color(theme::t().on_surface_variant)
    };
    let cover_handle = draft
        .cover_preview
        .as_deref()
        .and_then(|p| app.covers.get_first(&[Some(p)]));
    let cover_box: Element<'a, Message> = if let Some(h) = cover_handle {
        image(h.clone())
            .width(Length::Fixed(194.0))
            .height(Length::Fixed(194.0))
            .content_fit(iced::ContentFit::Cover)
            .border_radius(theme::t().radius.medium)
            .into()
    } else {
        icons::icon("disc", 48.0, theme::t().on_surface_variant)
    };
    let framed_cover = container(cover_box)
        .width(196)
        .height(196)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(|_t| container::Style {
            background: Some(Background::Color(theme::t().surface_container)),
            border: theme::rounded(theme::t().radius.medium),
            ..Default::default()
        });

    let idle = !draft.saving && draft.fetching.is_none();
    let editable = !draft.saving;
    let cover_btns = row![
        container(ui::outlined_button(
            None,
            "Change",
            false,
            idle.then_some(Message::TagPickCover),
        ))
        .width(Length::Fill)
        .align_x(Alignment::Center),
        container(ui::outlined_button(
            None,
            "Remove",
            false,
            idle.then_some(Message::TagRemoveCover),
        ))
        .width(Length::Fill)
        .align_x(Alignment::Center),
    ]
    .spacing(8);
    let fetch_btn = container(ui::m3_tooltip(
        ui::tonal_button(
            None,
            if draft.fetching.is_some() {
                "Searching…"
            } else {
                "Fetch online"
            },
            idle.then_some(Message::TagFetchCover),
        ),
        "Search iTunes and MusicBrainz for this album's cover",
        tooltip::Position::Top,
    ))
    .width(Length::Fill)
    .align_x(Alignment::Center);

    let cover_note = if draft.fetching.is_some() {
        "iTunes / MusicBrainz".to_owned()
    } else if let (Some(_), Some(src)) = (&draft.new_cover, draft.cover_source) {
        format!("Found on {src}")
    } else if draft.new_cover.is_some() {
        "New cover selected".to_owned()
    } else if draft.remove_cover {
        "Cover will be removed".to_owned()
    } else {
        String::new()
    };
    let mut left_col = column![framed_cover, cover_btns, fetch_btn]
        .spacing(8)
        .width(196);
    if !cover_note.is_empty() {
        left_col = left_col.push(
            text(cover_note)
                .size(12.0)
                .color(theme::t().on_surface_variant),
        );
    }

    let mut fields = column![].spacing(4).width(Length::Fill);
    if draft.is_track {
        fields = fields
            .push(field_label("Title"))
            .push(tag_input("", &draft.title, TagField::Title, editable))
            .push(space::vertical().height(6))
            .push(field_label("Artist"))
            .push(tag_input("", &draft.artist, TagField::Artist, editable))
            .push(space::vertical().height(6));
    }
    fields = fields
        .push(field_label("Album"))
        .push(tag_input("", &draft.album, TagField::Album, editable))
        .push(space::vertical().height(6))
        .push(field_label("Album artist"))
        .push(tag_input(
            "Empty: the track artists decide",
            &draft.album_artist,
            TagField::AlbumArtist,
            editable,
        ))
        .push(space::vertical().height(6));

    let mut num_row = row![
        column![
            field_label("Year"),
            tag_input("", &draft.year, TagField::Year, editable),
        ]
        .spacing(4)
        .width(Length::Fill),
    ]
    .spacing(12)
    .width(Length::Fill);
    if draft.is_track {
        num_row = num_row
            .push(
                column![
                    field_label("Track #"),
                    tag_input("", &draft.track, TagField::Track, editable),
                ]
                .spacing(4)
                .width(Length::Fill),
            )
            .push(
                column![
                    field_label("Disc #"),
                    tag_input("", &draft.disc, TagField::Disc, editable),
                ]
                .spacing(4)
                .width(Length::Fill),
            );
    }
    fields = fields.push(num_row);
    if draft.is_track {
        let lyric_info = draft.lyrics_status.as_ref().map_or_else(
            || "LRCLIB / NetEase / KuGou / Lyrics.ovh".to_owned(),
            Clone::clone,
        );
        let lyric_col = if draft.pending_lyrics.is_some() || draft.lyrics_status.is_some() {
            theme::t().primary
        } else {
            theme::t().on_surface_variant
        };
        let mut lyric_actions = row![].spacing(6).align_y(Alignment::Center);
        if draft.pending_lyrics.is_some() {
            lyric_actions = lyric_actions.push(ui::m3_tooltip(
                ui::text_button(
                    "Clear",
                    None,
                    editable.then_some(Message::TagClearStagedLyrics),
                ),
                "Discard the staged lyrics",
                tooltip::Position::Top,
            ));
        }
        lyric_actions = lyric_actions.push(ui::m3_tooltip(
            ui::tonal_button(
                Some("download"),
                "Fetch lyrics",
                idle.then_some(Message::TagFetchLyrics),
            ),
            "Search LRCLIB, NetEase, KuGou and Lyrics.ovh for these lyrics",
            tooltip::Position::Top,
        ));
        let lyrics_box = container(
            row![
                column![
                    field_label("Lyrics"),
                    text(lyric_info).size(12).color(lyric_col),
                ]
                .spacing(2)
                .width(Length::Fill),
                lyric_actions,
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding([10, 12])
        .width(Length::Fill)
        .style(|_t| container::Style {
            background: Some(Background::Color(theme::t().surface_container_low)),
            border: theme::rounded(theme::t().radius.medium),
            ..Default::default()
        });
        fields = fields.push(space::vertical().height(6)).push(lyrics_box);
    }
    fields = fields.push(space::vertical().height(8)).push(
        text("Written into the files. Only changed fields are written.")
            .size(12.0)
            .color(theme::t().on_surface_variant),
    );
    if let Some(status) = &app.tag_status {
        let (msg, col) = match status {
            Ok(s) => (s.as_str(), theme::t().primary),
            Err(e) => (e.as_str(), theme::t().error),
        };
        fields = fields
            .push(space::vertical().height(6))
            .push(text(msg).size(12).color(col));
    }

    let body = row![left_col, fields]
        .spacing(24)
        .width(Length::Fill)
        .into();

    let saving_indicator: Element<'a, Message> = if draft.saving {
        text("Writing tags…")
            .size(12)
            .font(theme::bold())
            .color(theme::t().primary)
            .into()
    } else {
        space::horizontal().into()
    };

    let cancel_btn = ui::text_button("Cancel", None, editable.then_some(Message::CloseTagEditor));
    let save_btn = ui::filled_button(None, "Save", editable.then_some(Message::SaveTrackTags));
    let footer = row![saving_indicator, space::horizontal(), cancel_btn, save_btn]
        .spacing(12)
        .align_y(Alignment::Center)
        .into();

    let header_right = text(pages::fit(&draft.target_label, 340.0, 12.0).into_owned())
        .size(12)
        .color(theme::t().on_surface_variant)
        .into();

    dialogs::modal_frame_sized(
        dialogs::ModalChrome {
            title: if draft.is_track {
                "Edit tags"
            } else {
                "Edit album tags"
            },
            width: (app.window_size.width - 48.0).clamp(360.0, 620.0),
            header_right: Some(header_right),
        },
        body,
        footer,
        editable.then_some(Message::CloseTagEditor),
    )
}
