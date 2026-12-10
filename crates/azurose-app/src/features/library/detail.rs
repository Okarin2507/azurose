use iced::widget::{
    column, container, hover, responsive, row, scrollable, space, text, text_input, tooltip,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Radians, Vector};
use std::time::Duration;

use super::DetailCtx;
use super::cards::{char_width_px, empty_state, fit, visible_row_range};
use super::rows::{disc_header, track_row};
use crate::app::DetailRows;
use crate::media::covers::{render_artist_cover, render_cover};
use crate::motion::button;
use crate::ui::smooth_scroll::smooth_tracked;
use crate::{App, DetailItem, Message, PlaylistView, motion, theme, ui};
use crate::ui::icons;

/// Detail pages track their scroll offset in steps of this many px (`App::detail_scroll_y`).
pub const DETAIL_SCROLL_STEP: f32 = 32.0;

/// The header color of a page without a cover.
pub fn no_cover_tint() -> Color {
    theme::t().surface_container_highest
}

/// Everything the detail page needs besides the track list.
pub struct DetailSpec<'a> {
    pub ctx: DetailCtx,
    pub chip: &'a str,
    pub title: String,
    pub artist: Option<String>,
    pub year: Option<i32>,
    pub quality: Option<&'a str>,
    pub cover: Option<&'a iced::widget::image::Handle>,
    pub tint: Color,
    pub show_cover_col: bool,
    pub extra: Option<Element<'a, Message>>,
    /// Clickable `(display_name, artist_key)` links shown in the album header.
    pub artist_links: Vec<(String, String)>,
    pub body: Option<Element<'a, Message>>,
    pub meta_text: Option<String>,
    pub is_liked_cover: bool,
    pub change_cover_artist: Option<String>,
    pub change_cover_playlist: Option<i64>,
    pub rename_playlist_id: Option<i64>,
    /// Album artist/year for the row menus, hoisted here so `track_row` does no per-row lookup.
    pub album_artist: Option<String>,
    pub album_year: i32,
}

pub fn detail_page<'a>(
    app: &'a App,
    spec: DetailSpec<'a>,
    detail_rows: DetailRows<'a>,
    accent: Color,
) -> Element<'a, Message> {
    let track_count = detail_rows.track_count;
    let tint = spec.tint;
    let tint_alpha = if spec.is_liked_cover {
        1.0
    } else {
        app.detail_tint_alpha()
    };
    let name_for_cover = spec.title.clone();
    let cover_radius = theme::t().radius.large;

    let cover_inner: Element<'a, Message> = if spec.is_liked_cover {
        container(icons::icon("heart", 72.0, theme::t().on_primary))
            .width(222)
            .height(222)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(move |_t| {
                let t = theme::t();
                container::Style {
                    border: theme::rounded(cover_radius),
                    background: Some(Background::Gradient(
                        iced::gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_4 * 3.0))
                            .add_stop(0.0, t.primary)
                            .add_stop(1.0, t.tertiary)
                            .into(),
                    )),
                    ..Default::default()
                }
            })
            .into()
    } else if let Some(pid) = spec.change_cover_playlist {
        let base_cov = render_cover(spec.cover, 222.0, cover_radius, accent, &name_for_cover);
        let overlay_btn = button(
            container(
                column![
                    icons::icon("image", 32.0, theme::t().on_media),
                    text("Change image")
                        .size(12)
                        .font(theme::bold())
                        .color(theme::t().on_media),
                ]
                .spacing(8)
                .align_x(Alignment::Center),
            )
            .width(222)
            .height(222)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
        )
        .padding(0)
        .style(move |_t, _s| button::Style {
            background: Some(Background::Color(theme::with_alpha(theme::t().scrim, 0.6))),
            text_color: theme::t().on_media,
            border: theme::rounded(cover_radius),
            ..Default::default()
        })
        .on_press(Message::PickPlaylistCover(pid));
        match spec.cover {
            Some(c) => motion::hover_scope(
                Duration::from_millis(200),
                iced::widget::stack![
                    base_cov,
                    overlay_btn,
                    motion::under_image(c.clone(), 222.0, cover_radius)
                ],
            ),
            None => hover(base_cov, overlay_btn),
        }
    } else if let Some(artist_key) = spec.change_cover_artist {
        let base_cov = render_artist_cover(spec.cover, 222.0, cover_radius);
        let overlay_btn = button(
            container(
                column![
                    icons::icon("image", 32.0, theme::t().on_media),
                    text("Change image")
                        .size(12)
                        .font(theme::bold())
                        .color(theme::t().on_media),
                ]
                .spacing(8)
                .align_x(Alignment::Center),
            )
            .width(222)
            .height(222)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
        )
        .padding(0)
        .style(move |_t, _s| button::Style {
            background: Some(Background::Color(theme::with_alpha(theme::t().scrim, 0.6))),
            text_color: theme::t().on_media,
            border: theme::rounded(cover_radius),
            ..Default::default()
        })
        .on_press(Message::PickArtistCover(artist_key));
        match spec.cover {
            Some(c) => motion::hover_scope(
                Duration::from_millis(200),
                iced::widget::stack![
                    base_cov,
                    overlay_btn,
                    motion::under_image(c.clone(), 222.0, cover_radius)
                ],
            ),
            None => hover(base_cov, overlay_btn),
        }
    } else {
        render_cover(spec.cover, 222.0, cover_radius, accent, &name_for_cover)
    };

    let picture = container(cover_inner).style(move |_t| container::Style {
        background: Some(Background::Color(theme::t().surface_container_high)),
        border: theme::rounded(cover_radius),
        ..Default::default()
    });
    let cover: Element<'a, Message> = container(picture)
        .padding(Padding {
            top: 0.0,
            left: 0.0,
            right: 10.0,
            bottom: 0.0,
        })
        .width(232)
        .height(222)
        .into();

    let title = spec.title.clone();
    let title_box_h = if title.chars().count() <= 20 {
        52.0
    } else {
        100.0
    };
    let rename_pid = spec.rename_playlist_id;
    let title_el: Element<'a, Message> = if let Some(pid) = rename_pid
        && app.renaming_playlist == Some(pid)
    {
        container(
            row![
                container(
                    text_input("Playlist name...", &app.rename_playlist_buf)
                        .id(app.rename_playlist_input_id.clone())
                        .style(theme::input_style)
                        .on_input(Message::RenamePlaylistInput)
                        .on_submit(Message::RenamePlaylistSubmit(pid))
                        .size(20)
                        .padding([10, 14])
                        .width(Length::Fill),
                )
                .width(Length::Fill)
                .max_width(340.0),
                ui::filled_button(None, "Save", Some(Message::RenamePlaylistSubmit(pid))),
                ui::icon_button_sized(
                    "x",
                    18.0,
                    38.0,
                    false,
                    None,
                    Some(Message::CancelRenamePlaylist),
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .into()
    } else {
        responsive(move |size| {
            let pencil_reserve = if rename_pid.is_some() { 46.0 } else { 0.0 };
            let avail_w = (size.width - pencil_reserve).max(120.0);
            let n = title.chars().count() as f32;
            let fits = |sz: f32, lines: f32| n * sz * 0.64 <= avail_w * lines;
            let (big, mid, small) = (38.0, 28.0, 24.0);
            let (sz, lines) = if fits(big, 2.0) {
                (big, 2.0)
            } else if fits(mid, 3.0) {
                (mid, 3.0)
            } else {
                (small, 3.0)
            };
            let heading = container(
                text(title.clone())
                    .size(sz)
                    .font(theme::bold())
                    .color(theme::t().on_surface)
                    .line_height(iced::widget::text::LineHeight::Absolute((sz * 1.22).into())),
            )
            .max_height(sz * 1.22 * lines + 6.0)
            .clip(true);
            let content: Element<'_, Message> = if let Some(pid) = rename_pid {
                let edit_btn = ui::m3_tooltip(
                    ui::icon_button_sized(
                        "pencil",
                        18.0,
                        36.0,
                        false,
                        None,
                        Some(Message::StartRenamePlaylist(pid)),
                    ),
                    "Rename playlist",
                    tooltip::Position::Top,
                );
                row![heading, edit_btn]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .into()
            } else {
                heading.into()
            };
            container(content)
                .height(Length::Fill)
                .align_y(Alignment::Center)
                .into()
        })
        .height(Length::Fixed(title_box_h))
        .into()
    };

    let dot = || {
        container(space::horizontal())
            .width(4)
            .height(4)
            .style(theme::fill_style(theme::t().on_surface_variant))
    };
    let mut meta = row![].spacing(14).align_y(Alignment::Center);
    if !spec.artist_links.is_empty() {
        const BUDGET: f32 = 420.0;
        const SEP_W: f32 = 18.0;
        const MORE_W: f32 = 38.0;
        const MIN_ITEM_W: f32 = 72.0;

        let count = spec.artist_links.len();
        let widths: Vec<f32> = spec
            .artist_links
            .iter()
            .map(|(name, _)| name.chars().map(|c| char_width_px(c, 14.0)).sum::<f32>())
            .collect();
        let raw_total: f32 = widths.iter().sum::<f32>() + count.saturating_sub(1) as f32 * SEP_W;

        let mut links = row![icons::icon("user", 15.0, theme::t().on_surface)]
            .spacing(6)
            .align_y(Alignment::Center);
        if raw_total <= BUDGET {
            for (i, (name, key)) in spec.artist_links.into_iter().enumerate() {
                if i > 0 {
                    links = links.push(text("·").size(14).color(theme::t().on_surface_variant));
                }
                links = links.push(
                    button(text(name).size(14))
                        .padding(0)
                        .style(ui::link_style(theme::t().on_surface))
                        .on_press(Message::OpenArtist(key)),
                );
            }
        } else {
            // Fit as many clickable artists as fit inside `BUDGET` without pushing year/quality off-screen.
            let max_shown = (((BUDGET - MORE_W + SEP_W) / (MIN_ITEM_W + SEP_W)).floor() as usize)
                .clamp(1, count);
            let show_all = max_shown == count
                && (count as f32 * MIN_ITEM_W + count.saturating_sub(1) as f32 * SEP_W) <= BUDGET;
            let shown = if show_all {
                count
            } else {
                max_shown.min(count.saturating_sub(1)).max(1)
            };
            let remaining = count - shown;
            let avail = (BUDGET
                - shown.saturating_sub(1) as f32 * SEP_W
                - if remaining > 0 { SEP_W + MORE_W } else { 0.0 })
            .max(MIN_ITEM_W);
            let per_max = avail / shown as f32;
            for (i, (name, key)) in spec.artist_links.into_iter().take(shown).enumerate() {
                if i > 0 {
                    links = links.push(text("·").size(14).color(theme::t().on_surface_variant));
                }
                links = links.push(
                    button(text(fit(&name, per_max, 14.0).into_owned()).size(14))
                        .padding(0)
                        .style(ui::link_style(theme::t().on_surface))
                        .on_press(Message::OpenArtist(key)),
                );
            }
            if remaining > 0 {
                links = links
                    .push(text("·").size(14).color(theme::t().on_surface_variant))
                    .push(
                        text(format!("+{remaining}"))
                            .size(13)
                            .color(theme::t().on_surface_variant),
                    );
            }
        }
        meta = meta.push(links);
    } else if let Some(a) = &spec.artist {
        let label = row![
            icons::icon("user", 15.0, theme::t().on_surface),
            text(fit(a, 420.0, 14.0).into_owned()).size(14),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        meta = meta.push(container(label).style(|_t| container::Style {
            text_color: Some(theme::t().on_surface),
            ..Default::default()
        }));
    }
    if let Some(y) = spec.year.filter(|y| *y > 0) {
        meta = meta
            .push(dot())
            .push(text(y.to_string()).size(14).color(theme::t().on_surface_variant));
    }
    if let Some(q) = spec.quality {
        meta = meta
            .push(dot())
            .push(text(q).size(14).color(theme::t().on_surface_variant));
    }
    if let Some(m) = &spec.meta_text {
        meta = meta.push(
            text(m.clone())
                .size(14)
                .font(theme::bold())
                .color(theme::t().on_surface),
        );
    }

    let chip_row = row![
        ui::badge(
            spec.chip,
            theme::t().secondary_container,
            theme::t().on_secondary_container,
        ),
        container(ui::divider()).width(Length::Fill).padding([0, 12]),
        text(crate::features::fmt_tracks(track_count))
            .size(13.0)
            .color(theme::t().primary),
    ]
    .align_y(Alignment::Center);
    let mut head_text = column![chip_row, title_el].spacing(10).width(Length::Fill);
    head_text = head_text.push(meta);

    let has_tracks = track_count > 0;
    let play = ui::play_button_filled(
        false,
        52.0,
        false,
        has_tracks.then(|| Message::PlayDetail(spec.ctx.clone(), None)),
    );
    let mut actions = row![
        play,
        ui::m3_tooltip(
            ui::icon_button_sized(
                "shuffle",
                22.0,
                40.0,
                false,
                None,
                has_tracks.then(|| Message::ShuffleDetail(spec.ctx.clone())),
            ),
            "Shuffle play",
            tooltip::Position::Bottom,
        ),
        ui::m3_tooltip(
            ui::icon_button_sized(
                "listmusic",
                22.0,
                40.0,
                false,
                None,
                has_tracks.then(|| Message::QueueDetail(spec.ctx.clone())),
            ),
            "Add to queue",
            tooltip::Position::Bottom,
        ),
    ]
    .spacing(12)
    .align_y(Alignment::Center);
    if let Some(extra) = spec.extra {
        actions = actions.push(extra);
    }

    let back_dim = theme::t().on_surface_variant;
    let back_hot = theme::t().on_surface;
    let back = motion::hover_scope(
        Duration::from_millis(200),
        button(motion::scale_on(
            motion::Trigger::Press,
            0.96,
            100,
            row![
                motion::hover_icon(
                    icons::handle("arrowleft"),
                    18.0,
                    back_dim,
                    back_hot,
                    150,
                    Vector::new(-3.0, 0.0)
                ),
                motion::hover_text_color(
                    back_dim,
                    back_hot,
                    150,
                    text(app.back_label()).size(14.0).font(theme::bold())
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ))
        .padding([7, 10])
        .style(move |_t, st| button::Style {
            background: Some(Background::Color(
                if matches!(st, button::Status::Hovered | button::Status::Pressed) {
                    theme::with_alpha(theme::t().on_surface, 0.08)
                } else {
                    Color::TRANSPARENT
                },
            )),
            border: theme::rounded(theme::t().radius.full),
            text_color: back_hot,
            ..Default::default()
        })
        .on_press(Message::Back),
    );

    // A dark cover's tint at full strength would swallow dark text on a light page.
    let header_tint = if theme::t().dark { 0.55 } else { 0.22 };
    let header = container(
        column![
            container(back).padding([10, 24]),
            container(row![cover, head_text].spacing(28).align_y(Alignment::Center))
                .padding([8, 32]),
            container(actions).padding([10, 32]),
        ]
        .spacing(6),
    )
    .width(Length::Fill)
    .style(move |_t| container::Style {
        background: Some(Background::Gradient(
            iced::gradient::Linear::new(Radians(std::f32::consts::PI))
                .add_stop(0.0, theme::with_alpha(tint, header_tint * tint_alpha))
                .add_stop(1.0, theme::t().surface_container_low)
                .into(),
        )),
        border: Border {
            radius: iced::border::top(theme::t().radius.large),
            ..Border::default()
        },
        ..Default::default()
    });

    let mut head_cols = row![
        space::horizontal().width(2),
        container(text("#").size(12.0).color(theme::t().on_surface_variant))
            .width(48)
            .align_x(Alignment::Center)
    ]
    .spacing(12)
    .align_y(Alignment::Center);
    if spec.show_cover_col {
        head_cols = head_cols.push(space::horizontal().width(42));
    }
    head_cols = head_cols
        .push(
            text("Track")
                .size(12.0)
                .color(theme::t().on_surface_variant)
                .width(Length::Fill),
        )
        .push(space::horizontal().width(64))
        .push(
            container(text("Duration").size(12.0).color(theme::t().on_surface_variant))
                .width(76)
                .align_x(Alignment::Center),
        );
    let columns = column![container(head_cols).padding([6, 0]), ui::divider()].spacing(4);

    let removable = match &spec.ctx {
        DetailCtx::Playlist(PlaylistView::Custom(id)) => Some(*id),
        _ => None,
    };
    // Only a virtualized list reads `detail_scroll_y` while it scrolls.
    let mut virtualized = false;
    let body: Element<'a, Message> = if let Some(body) = spec.body {
        body
    } else if track_count == 0 || detail_rows.indices.is_empty() {
        empty_state("Nothing found", "Add tracks to populate")
    } else {
        let multi_disc = detail_rows.multi_disc;
        let items = detail_rows.items;

        const ROW_STRIDE: f32 = super::TRACK_ROW_STRIDE;
        let virtualize = detail_rows.indices.len() > 80;
        virtualized = virtualize;
        let range = if virtualize {
            let list_scroll = (app.detail_scroll_y - 320.0).max(0.0);
            visible_row_range(
                list_scroll,
                (app.window_size.height - 160.0).max(240.0),
                ROW_STRIDE,
                items.len(),
                6,
            )
        } else {
            0..items.len()
        };
        let mut row_elements: Vec<Element<'a, Message>> = Vec::with_capacity(range.len());
        for item in &items[range.clone()] {
            match *item {
                DetailItem::Disc(d) => row_elements.push(disc_header(d)),
                DetailItem::Track(i) => {
                    let Some(&(aidx, tidx)) = detail_rows.indices.get(i) else {
                        continue;
                    };
                    let Some(track) = app.track_at(aidx, tidx) else {
                        continue;
                    };
                    let play = Message::PlayDetail(spec.ctx.clone(), Some(i));
                    row_elements.push(track_row(
                        app,
                        track,
                        i + 1,
                        spec.album_artist.as_deref(),
                        spec.album_year,
                        spec.show_cover_col,
                        removable,
                        play,
                        accent,
                    ));
                }
            }
        }
        let mut list_col = column![];
        if virtualize && range.start > 0 {
            list_col = list_col.push(space::vertical().height(range.start as f32 * ROW_STRIDE));
        }
        if !multi_disc && app.can_reorder(&spec.ctx) {
            let ghost = app
                .reorder_lift
                .as_ref()
                .filter(|(ctx, from, _)| *ctx == spec.ctx && *from < detail_rows.indices.len())
                .and_then(|(_, from, _)| {
                    let &(aidx, tidx) = detail_rows.indices.get(*from)?;
                    let track = app.track_at(aidx, tidx)?;
                    Some(track_row(
                        app,
                        track,
                        from + 1,
                        spec.album_artist.as_deref(),
                        spec.album_year,
                        spec.show_cover_col,
                        removable,
                        Message::Noop,
                        accent,
                    ))
                });
            let lift_ctx = spec.ctx.clone();
            list_col = list_col.push(crate::ui::reorder::list(
                row_elements,
                range.start,
                items.len(),
                ghost,
                accent,
                crate::ui::reorder::Callbacks {
                    on_lift: Box::new(move |i| Message::ReorderLift(lift_ctx.clone(), i)),
                    on_drop: Box::new(Message::ReorderDrop),
                    on_edge: Box::new(Message::ReorderEdge),
                },
            ));
        } else {
            list_col = list_col.push(column(row_elements).spacing(crate::ui::reorder::SPACING));
        }
        if virtualize && range.end < items.len() {
            list_col = list_col.push(
                space::vertical()
                    .height(((items.len() - range.end) as f32 * ROW_STRIDE - 2.0).max(0.0)),
            );
        }
        column![columns, list_col].spacing(8).into()
    };

    let scroll = scrollable(
        column![
            header,
            container(body).padding(Padding {
                top: 16.0,
                right: 32.0,
                bottom: 40.0,
                left: 32.0,
            }),
        ]
        .width(Length::Fill),
    )
    .style(theme::scroll_style)
    .id(app.detail_scroll_id.clone());

    container(motion::enter(
        "detail",
        motion::page_list(theme::t().surface_container_low),
        smooth_tracked(
            scroll,
            // A short list builds every row anyway: report only where the page came to rest.
            if virtualized {
                DETAIL_SCROLL_STEP
            } else {
                f32::MAX
            },
            Message::DetailScrolled,
        ),
    ))
    .width(Length::Fill)
    .height(Length::Fill)
    .style(|_t| container::Style {
        background: Some(Background::Color(theme::t().surface_container_low)),
        border: theme::outlined(theme::t().outline_subtle, theme::t().radius.large),
        ..Default::default()
    })
    .into()
}
