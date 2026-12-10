use azurose_core::Track;
use iced::widget::text::Wrapping;
use iced::widget::{column, container, hover, row, space, text, tooltip};
use iced::{Alignment, Color, Element, Length, Padding};

use super::{fit, fit_owned};
use crate::media::covers::render_cover;
use crate::motion::button;
use crate::overlays::context_menu;
use crate::ui::icons;
use crate::ui::reorder;
use crate::{App, Message, format_mm_ss, theme, ui};

fn mini_eq_glyph<'a>(color: Color) -> Element<'a, Message> {
    row![
        container(space::horizontal())
            .width(2)
            .height(7)
            .style(theme::fill_style(color)),
        container(space::horizontal())
            .width(2)
            .height(12)
            .style(theme::fill_style(color)),
        container(space::horizontal())
            .width(2)
            .height(9)
            .style(theme::fill_style(color)),
    ]
    .spacing(2)
    .align_y(Alignment::End)
    .into()
}

pub(super) fn disc_header<'a>(disc: i32) -> Element<'a, Message> {
    row![
        icons::icon("disc", 16.0, theme::t().on_surface_variant),
        text(format!("Disc {disc}"))
            .size(13)
            .font(theme::bold())
            .color(theme::t().on_surface_variant),
        ui::divider(),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .padding(Padding {
        top: 18.0,
        right: 0.0,
        bottom: 8.0,
        left: 0.0,
    })
    .into()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn track_row<'a>(
    app: &'a App,
    track: &'a Track,
    number: usize,
    album_artist: Option<&str>,
    album_year: i32,
    show_cover: bool,
    removable_playlist: Option<i64>,
    play: Message,
    accent: Color,
) -> Element<'a, Message> {
    let _span = tracing::trace_span!("track_row").entered();
    let active = app
        .current_track
        .as_ref()
        .is_some_and(|cur| cur.local_id() == Some(track.id.as_str()));
    let is_liked = app.liked_set.contains(&track.id);

    let number_cell: Element<'a, Message> = if active {
        mini_eq_glyph(accent)
    } else {
        text(format!("{number:02}"))
            .size(14)
            .color(theme::t().on_surface_variant)
            .into()
    };

    let edge = container(space::horizontal())
        .width(2)
        .height(42)
        .style(theme::fill_style(Color::TRANSPARENT));

    let mut body = row![
        edge,
        container(number_cell).width(48).align_x(Alignment::Center),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    if show_cover {
        let cover = app.covers.get_first(&[
            track.cover_thumb_path.as_deref(),
            track.cover_full_path.as_deref(),
        ]);
        body = body.push(render_cover(
            cover,
            42.0,
            theme::t().radius.small,
            accent,
            &track.title,
        ));
    }

    // Reserve a single aligned 64 px action zone (`heart` [30] + spacing [4] + `more` [30])
    // before the 76 px duration column so hover controls appear without shifting the heart.
    let static_heart: Element<'a, Message> = if is_liked {
        container(icons::icon("heartfilled", 16.0, theme::t().tertiary))
            .width(30)
            .align_x(Alignment::Center)
            .into()
    } else {
        space::horizontal().width(30).into()
    };

    // Text on an active row sits on Material's secondary_container fill.
    let muted = if active {
        theme::t().on_secondary_container
    } else {
        theme::t().on_surface_variant
    };
    body = body
        .push(
            column![
                text(fit(&track.title, 760.0, 14.0).into_owned())
                    .size(14)
                    .font(theme::bold())
                    .color(if active {
                        theme::t().on_secondary_container
                    } else {
                        theme::t().on_surface
                    })
                    .wrapping(Wrapping::None),
                text(fit_owned(track.artist.clone(), 760.0, 12.0))
                    .size(12)
                    .color(muted)
                    .wrapping(Wrapping::None),
            ]
            .spacing(3)
            .width(Length::Fill),
        )
        .push(container(static_heart).width(64).align_x(Alignment::Start))
        .push(
            container(text(format_mm_ss(track.duration)).size(13).color(muted))
                .width(76)
                .align_x(Alignment::Center),
        );

    let base_btn = button(container(body).padding([10, 0]))
        .width(Length::Fill)
        .padding(0)
        .style(ui::nav_item_style(active))
        .on_press(play);

    let track_id_like = track.id.clone();
    // The menu closures borrow the track and clone it only when a menu actually opens: building
    // each visible row used to clone the whole `Track` twice.
    let album_artist: std::rc::Rc<str> = album_artist.unwrap_or_default().into();
    let aa_for_rclick = album_artist.clone();

    let heart_btn = reorder::no_drag(ui::m3_tooltip(
        ui::icon_button_sized(
            if is_liked { "heartfilled" } else { "heart" },
            16.0,
            30.0,
            is_liked,
            Some(theme::t().tertiary),
            Some(Message::ToggleLike(track_id_like)),
        ),
        if is_liked {
            "Remove from Favorites"
        } else {
            "Add to Favorites"
        },
        tooltip::Position::Top,
    ));
    let more_btn = reorder::no_drag(context_menu::left_trigger(
        ui::m3_tooltip(
            ui::icon_button_sized("more", 18.0, 30.0, false, None, Some(Message::Noop)),
            "More actions",
            tooltip::Position::Top,
        ),
        move |pos| Message::OpenTrackMenu {
            track: track.clone(),
            album_artist: album_artist.to_string(),
            album_year,
            removable_playlist,
            pos,
        },
    ));

    let hover_controls = container(
        row![heart_btn, more_btn]
            .spacing(4)
            .width(64)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .align_x(Alignment::End)
    .align_y(Alignment::Center)
    .padding(Padding::ZERO.right(88.0));

    let row_hovered = hover(base_btn, hover_controls);
    context_menu::trigger(row_hovered, move |pos| Message::OpenTrackMenu {
        track: track.clone(),
        album_artist: aa_for_rclick.to_string(),
        album_year,
        removable_playlist,
        pos,
    })
}
