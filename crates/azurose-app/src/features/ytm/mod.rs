#![cfg(feature = "youtube-music")]

use std::sync::Arc;

use azurose_core::YtmTrack;
use azurose_linux::ytm::{
    YtmAlbumCard, YtmArtistCard, YtmArtistDetail, YtmCollectionDetail, YtmPlaylistCard,
    YtmSearchFilter, YtmShelf, YtmShelfItem,
};
use iced::widget::text::Wrapping;
use iced::widget::{
    column, container, grid, hover, row, scrollable, space, text, text_input, tooltip,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::app::YtmDetailPage;
use crate::features::library as pages;
use crate::media::covers::{render_artist_cover, render_cover};
use crate::motion::button;
use crate::overlays::context_menu;
use crate::theme::bold;
use crate::ui::icons;
use crate::ui::smooth_scroll::{smooth, smooth_lazy};
use crate::{App, Message, YtmMsg, YtmSubTab, format_mm_ss, theme, ui};

pub(crate) const YTM_DETAIL_SCROLL: &str = "ytm-detail-scroll";
const YTM_HOME_SCROLL: &str = "ytm-home-scroll";
const YTM_EXPLORE_SCROLL: &str = "ytm-explore-scroll";
const YTM_SEARCH_SCROLL: &str = "ytm-search-scroll";
const YTM_LIB_SCROLL: &str = "ytm-library-scroll";
const LAZY_LOAD_MARGIN_PX: f32 = 360.0;

fn lazy_load_footer<'a>(
    app: &'a App,
    loading: bool,
    has_more: bool,
    failed: bool,
    retry_msg: YtmMsg,
) -> Option<Element<'a, Message>> {
    if !loading && !(failed && has_more) {
        return None;
    }
    let t = theme::t();
    if loading {
        let turn = if app.animations_enabled() {
            (app.anim_phase * 1.4).fract() as f32
        } else {
            0.0
        };
        return Some(
            container(
                row![
                    ui::circular_progress(14.0, turn, t.primary),
                    text("Loading more…").size(12).color(t.on_surface_variant),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .center_x(Length::Fill)
            .padding([12, 0])
            .into(),
        );
    }
    Some(
        container(
            row![
                text("Could not load more items.")
                    .size(12)
                    .color(t.on_surface_variant),
                ui::outlined_button(None, "Retry", false, Some(Message::Ytm(retry_msg))),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .center_x(Length::Fill)
        .padding([12, 0])
        .into(),
    )
}

fn tool_banner(app: &App) -> Option<Element<'_, Message>> {
    let status = app.ytm_tool_status.as_ref()?;
    let msg = match (&status.0, &status.1) {
        (Some(_), Some(_)) => return None,
        (None, _) => {
            "yt-dlp was not found on PATH. Install yt-dlp (and deno or node) to stream YouTube Music."
        }
        (Some(_), None) => {
            "yt-dlp is installed, but no JS runtime (deno, node, or bun) was found on PATH. Stream extraction may fail."
        }
    };
    let t = theme::t();
    Some(
        container(
            row![
                text(msg)
                    .size(13)
                    .color(t.on_error_container)
                    .width(Length::Fill),
                ui::outlined_button(
                    None,
                    "Check again",
                    false,
                    Some(Message::Ytm(YtmMsg::ProbeTools)),
                ),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([10, 14])
        .style(|_t| {
            let t = theme::t();
            container::Style {
                background: Some(Background::Color(t.error_container)),
                border: theme::rounded(t.radius.medium),
                ..Default::default()
            }
        })
        .into(),
    )
}

fn error_banner<'a>(msg: &str) -> Element<'a, Message> {
    let t = theme::t();
    container(text(msg.to_owned()).size(13).color(t.on_error_container))
        .width(Length::Fill)
        .padding([10, 14])
        .style(|_t| {
            let t = theme::t();
            container::Style {
                background: Some(Background::Color(t.error_container)),
                border: theme::rounded(t.radius.small),
                ..Default::default()
            }
        })
        .into()
}

fn section_title<'a>(label: impl Into<String>) -> Element<'a, Message> {
    container(
        text(label.into())
            .size(14)
            .font(bold())
            .color(theme::t().on_surface_variant),
    )
    .padding(Padding {
        top: 12.0,
        right: 0.0,
        bottom: 6.0,
        left: 0.0,
    })
    .into()
}

/// Guest-mode invitation to sign in with the detected browser; closable for good.
fn connect_banner(app: &App) -> Option<Element<'_, Message>> {
    if app.ytm_auth.signed_in
        || app.ytm_auth.needs_reauth.is_some()
        || app.settings.ytm_connect_banner_dismissed
    {
        return None;
    }
    let source = app.ytm_connect_browser()?;
    let t = theme::t();
    Some(
        container(
            row![
                text("Connect your YouTube Music account for a personalized Home, your Library, Likes and Premium audio quality.")
                    .size(13)
                    .color(t.on_secondary_container)
                    .width(Length::Fill),
                ui::m3_tooltip(
                    ui::filled_button(
                        Some("user"),
                        format!("Connect with {}", source.label()),
                        (!app.ytm_auth_importing)
                            .then(|| Message::ImportYtmCookiesBrowser(source.clone())),
                    ),
                    "Reads your music.youtube.com session from this browser via yt-dlp. Other browsers and manual options are in Settings → Online → YouTube Music.",
                    tooltip::Position::Bottom,
                ),
                ui::outlined_button(
                    None,
                    "Not now",
                    false,
                    Some(Message::DismissYtmConnectBanner),
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([10, 14])
        .style(|_t| {
            let t = theme::t();
            container::Style {
                background: Some(Background::Color(t.secondary_container)),
                border: theme::rounded(t.radius.medium),
                ..Default::default()
            }
        })
        .into(),
    )
}

fn reauth_banner(app: &App) -> Option<Element<'_, Message>> {
    let reason = app.ytm_auth.needs_reauth.as_deref()?;
    let t = theme::t();
    let renew: Element<'_, Message> = match app.ytm_connect_browser() {
        Some(source) => ui::m3_tooltip(
            ui::outlined_button(
                None,
                format!("Reconnect with {}", source.label()),
                app.ytm_auth_importing,
                (!app.ytm_auth_importing).then(|| Message::ImportYtmCookiesBrowser(source.clone())),
            ),
            "Reads a fresh music.youtube.com session from this browser via yt-dlp. Other browsers and manual options are in Settings → Online → YouTube Music.",
            tooltip::Position::Bottom,
        ),
        None => ui::m3_tooltip(
            ui::outlined_button(
                None,
                "Import cookies",
                app.ytm_auth_importing,
                (!app.ytm_auth_importing).then_some(Message::PickYtmCookiesFile),
            ),
            "Pick a fresh Netscape cookies.txt exported from music.youtube.com to renew your session. More options are in Settings → Online → YouTube Music.",
            tooltip::Position::Bottom,
        ),
    };
    Some(
        container(
            row![
                text(format!(
                    "YouTube Music session expired ({reason}). Continuing in Guest mode."
                ))
                .size(13)
                .color(t.on_error_container)
                .width(Length::Fill),
                renew,
                ui::outlined_button(
                    None,
                    "Dismiss",
                    false,
                    Some(Message::DismissYtmReauthNotice),
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([10, 14])
        .style(|_t| {
            let t = theme::t();
            container::Style {
                background: Some(Background::Color(t.error_container)),
                border: theme::rounded(t.radius.medium),
                ..Default::default()
            }
        })
        .into(),
    )
}

pub(crate) const YTM_SEARCH_INPUT: &str = "ytm-search";

pub(crate) fn ytm_header(app: &App) -> Element<'_, Message> {
    let left: Element<'_, Message> = if let Some(detail) = app.ytm.detail_stack.last() {
        let detail_title = match detail {
            YtmDetailPage::Collection { detail, .. } => detail.title.as_str(),
            YtmDetailPage::Artist { detail, .. } => detail.name.as_str(),
        };
        row![
            ui::m3_tooltip(
                ui::outlined_button(
                    Some("arrowleft"),
                    "Back",
                    false,
                    Some(Message::Ytm(YtmMsg::PopDetail)),
                ),
                "Back to the previous YouTube Music page",
                tooltip::Position::Bottom,
            ),
            text(pages::fit(detail_title, 240.0, 15.0).into_owned())
                .size(15)
                .font(bold())
                .color(theme::t().on_surface)
                .wrapping(Wrapping::None),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    } else {
        crate::features::shell::widgets::title_block("YouTube Music")
    };

    row![
        left,
        space::horizontal(),
        container(search_bar(app))
            .width(Length::Fill)
            .max_width(420.0),
    ]
    .spacing(14)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .height(40.0)
    .into()
}

/// Underline tabs (Home / Explore / Library) with the spinner and refresh button on the right.
fn ytm_tabs(app: &App) -> Element<'_, Message> {
    let mut tabs = vec![YtmSubTab::Home, YtmSubTab::Explore];
    if app.ytm_auth.signed_in {
        tabs.push(YtmSubTab::Library);
    }
    let in_detail = !app.ytm.detail_stack.is_empty();
    let active = (!in_detail)
        .then(|| tabs.iter().position(|&t| t == app.ytm.sub_tab))
        .flatten();
    let items = tabs
        .iter()
        .map(|&tab| {
            (
                tab.label().to_owned(),
                Message::Ytm(YtmMsg::SelectSubTab(tab)),
            )
        })
        .collect();

    let mut trailing = row![].spacing(10).align_y(Alignment::Center);
    if app.ytm_spinner_active() {
        let turn = if app.animations_enabled() {
            (app.anim_phase * 1.4).fract() as f32
        } else {
            0.0
        };
        trailing = trailing.push(ui::circular_progress(16.0, turn, theme::t().primary));
    }
    if in_detail {
        if app.ytm.detail_loading {
            trailing = trailing.push(
                text("Loading…")
                    .size(12)
                    .color(theme::t().on_surface_variant),
            );
        }
    } else {
        let refresh = |loading: bool, msg: YtmMsg| {
            ui::m3_tooltip(
                ui::outlined_button(
                    None,
                    if loading { "Refreshing…" } else { "Refresh" },
                    false,
                    (!loading).then_some(Message::Ytm(msg)),
                ),
                "Reload this tab",
                tooltip::Position::Bottom,
            )
        };
        match app.ytm.sub_tab {
            YtmSubTab::Home => {
                trailing = trailing.push(refresh(
                    app.ytm.home_loading,
                    YtmMsg::LoadHome { refresh: true },
                ));
            }
            YtmSubTab::Explore => {
                trailing = trailing.push(refresh(
                    app.ytm.explore_loading,
                    YtmMsg::LoadExplore { refresh: true },
                ));
            }
            YtmSubTab::Library => {
                trailing = trailing.push(refresh(
                    app.ytm.library_loading,
                    YtmMsg::LoadLibrary { refresh: true },
                ));
            }
            YtmSubTab::Search => {}
        }
    }
    crate::features::shell::widgets::underline_tabs(items, active, Some(trailing.into()))
}

/// Always-visible search field in the page header. Enter submits; a pasted music.youtube.com
/// link goes through the same submit path.
fn search_bar(app: &App) -> Element<'_, Message> {
    let t = theme::t();
    let mut input_row = row![
        icons::icon("search", 18.0, t.on_surface_variant),
        text_input("Search YouTube Music or paste a link…", &app.ytm.query)
            .id(iced::widget::Id::new(YTM_SEARCH_INPUT))
            .on_input(|s| Message::Ytm(YtmMsg::QueryChanged(s)))
            .on_submit(Message::Ytm(YtmMsg::SubmitQuery))
            .size(14)
            .padding([6, 4])
            .width(Length::Fill)
            .style(|_t, _s| {
                let t = theme::t();
                text_input::Style {
                    background: Background::Color(Color::TRANSPARENT),
                    border: Border::default(),
                    icon: t.on_surface_variant,
                    placeholder: t.on_surface_muted,
                    value: t.on_surface,
                    selection: theme::with_alpha(t.primary, 0.28),
                }
            }),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    if app.ytm.loading {
        let turn = if app.animations_enabled() {
            (app.anim_phase * 1.4).fract() as f32
        } else {
            0.0
        };
        input_row = input_row.push(ui::circular_progress(14.0, turn, t.primary));
    }
    if !app.ytm.query.is_empty() {
        input_row = input_row.push(ui::m3_tooltip(
            ui::icon_button_sized(
                "x",
                15.0,
                28.0,
                false,
                None,
                Some(Message::Ytm(YtmMsg::ClearQuery)),
            ),
            "Clear search",
            tooltip::Position::Bottom,
        ));
    }

    container(input_row)
        .padding([0, 12])
        .width(Length::Fill)
        .style(|_t| {
            let t = theme::t();
            container::Style {
                background: Some(Background::Color(t.surface_container_high)),
                border: theme::rounded(t.radius.full),
                ..Default::default()
            }
        })
        .into()
}

fn filter_chips(app: &App) -> Element<'_, Message> {
    let mut chips = row![].spacing(8).align_y(Alignment::Center);
    for &f in &YtmSearchFilter::ALL {
        let tip = match f {
            YtmSearchFilter::Songs => "Show song results only",
            YtmSearchFilter::Albums => "Show album results only",
            YtmSearchFilter::Artists => "Show artist results only",
            YtmSearchFilter::Playlists => "Show playlist results only",
        };
        chips = chips.push(ui::m3_tooltip(
            ui::filter_chip(
                f.label(),
                app.ytm.search_filter == f,
                Some(Message::Ytm(YtmMsg::SetSearchFilter(f))),
            ),
            tip,
            tooltip::Position::Top,
        ));
    }
    chips.into()
}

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

fn track_list_header<'a>() -> Element<'a, Message> {
    let t = theme::t();
    column![
        container(
            row![
                container(text("#").size(12).color(t.on_surface_variant))
                    .width(32)
                    .align_x(Alignment::Center),
                space::horizontal().width(42),
                text("Track")
                    .size(12)
                    .color(t.on_surface_variant)
                    .width(Length::Fill),
                space::horizontal().width(134),
                container(text("Duration").size(12).color(t.on_surface_variant))
                    .width(52)
                    .align_x(Alignment::End),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .padding(Padding {
            top: 4.0,
            right: 12.0,
            bottom: 4.0,
            left: 12.0,
        }),
        ui::divider(),
    ]
    .spacing(4)
    .width(Length::Fill)
    .into()
}

fn track_action_strip<'a>(track: &YtmTrack, btn_size: f32) -> Element<'a, Message> {
    let more_track = track.clone();
    let icon_sz = if btn_size <= 28.0 { 15.0 } else { 16.0 };
    row![
        ui::m3_tooltip(
            ui::icon_button_sized(
                "playnext",
                icon_sz,
                btn_size,
                false,
                None,
                Some(Message::Ytm(YtmMsg::PlayNext(track.clone()))),
            ),
            "Play next",
            tooltip::Position::Top,
        ),
        ui::m3_tooltip(
            ui::icon_button_sized(
                "listplus",
                icon_sz,
                btn_size,
                false,
                None,
                Some(Message::Ytm(YtmMsg::Enqueue(track.clone()))),
            ),
            "Add to queue",
            tooltip::Position::Top,
        ),
        ui::m3_tooltip(
            ui::icon_button_sized(
                "music",
                icon_sz,
                btn_size,
                false,
                None,
                Some(Message::Ytm(YtmMsg::StartRadio(track.clone()))),
            ),
            "Start radio",
            tooltip::Position::Top,
        ),
        context_menu::left_trigger(
            ui::m3_tooltip(
                ui::icon_button_sized("more", icon_sz, btn_size, false, None, Some(Message::Noop)),
                "More actions",
                tooltip::Position::Top,
            ),
            move |pos| Message::OpenYtmTrackMenu(more_track.clone(), pos),
        ),
    ]
    .spacing(2)
    .align_y(Alignment::Center)
    .into()
}

fn track_subtitle(track: &YtmTrack) -> String {
    if track.album.is_empty() {
        track.artist.clone()
    } else if track.artist.is_empty() {
        track.album.clone()
    } else {
        format!("{} · {}", track.artist, track.album)
    }
}

fn track_row<'a>(
    app: &'a App,
    index: usize,
    track: &YtmTrack,
    all_tracks: &Arc<[YtmTrack]>,
    current_key: Option<&str>,
    accent: Color,
) -> Element<'a, Message> {
    let t = theme::t();
    let is_current = current_key == Some(&*track.key);
    let play_msg = Message::Ytm(YtmMsg::PlayTracks(Arc::clone(all_tracks), index));
    let subtitle = track_subtitle(track);
    let dur_str = if track.duration > 0.0 {
        format_mm_ss(track.duration)
    } else {
        "—".to_owned()
    };

    let number_cell: Element<'a, Message> = if is_current {
        mini_eq_glyph(accent)
    } else {
        text(format!("{:02}", index + 1))
            .size(13)
            .color(t.on_surface_variant)
            .into()
    };
    let muted = if is_current {
        t.on_secondary_container
    } else {
        t.on_surface_variant
    };
    let text_budget = (app.window_size.width - 360.0).clamp(240.0, 960.0);
    let cover = app.ytm_art.get(&track.video_id);

    let body = row![
        container(number_cell).width(32).align_x(Alignment::Center),
        render_cover(cover, 42.0, t.radius.small, accent, &track.title),
        column![
            text(pages::fit(&track.title, text_budget, 14.0).into_owned())
                .size(14)
                .font(bold())
                .color(if is_current {
                    t.on_secondary_container
                } else {
                    t.on_surface
                })
                .wrapping(Wrapping::None),
            text(pages::fit(&subtitle, text_budget, 12.0).into_owned())
                .size(12)
                .color(muted)
                .wrapping(Wrapping::None),
        ]
        .spacing(2)
        .width(Length::Fill),
        space::horizontal().width(134),
        container(text(dur_str).size(12).color(muted).wrapping(Wrapping::None))
            .width(52)
            .align_x(Alignment::End),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let base_btn = button(container(body).padding([8, 12]))
        .width(Length::Fill)
        .padding(0)
        .style(ui::nav_item_style(is_current))
        .on_press(play_msg);

    let hover_controls = container(track_action_strip(track, 30.0))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::End)
        .align_y(Alignment::Center)
        .padding(Padding::ZERO.right(76.0));

    let row_hovered = hover(base_btn, hover_controls);
    let ctx_track = track.clone();
    context_menu::trigger(row_hovered, move |pos| {
        Message::OpenYtmTrackMenu(ctx_track.clone(), pos)
    })
}

fn shelf_track_tile<'a>(
    app: &'a App,
    index: usize,
    track: &YtmTrack,
    all_tracks: &Arc<[YtmTrack]>,
    current_key: Option<&str>,
    accent: Color,
    cols: usize,
) -> Element<'a, Message> {
    let t = theme::t();
    let is_current = current_key == Some(&*track.key);
    let play_msg = Message::Ytm(YtmMsg::PlayTracks(Arc::clone(all_tracks), index));
    let subtitle = track_subtitle(track);
    let dur_str = if track.duration > 0.0 {
        format_mm_ss(track.duration)
    } else {
        "—".to_owned()
    };

    let muted = if is_current {
        t.on_secondary_container
    } else {
        t.on_surface_variant
    };
    let text_budget =
        ((app.window_size.width - 88.0) / cols.max(1) as f32 - 150.0).clamp(110.0, 480.0);
    let cover = app.ytm_art.get(&track.video_id);
    let right_meta: Element<'a, Message> = if is_current {
        row![
            mini_eq_glyph(accent),
            text(dur_str).size(12).color(muted).wrapping(Wrapping::None),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    } else {
        text(dur_str)
            .size(12)
            .color(muted)
            .wrapping(Wrapping::None)
            .into()
    };

    let body = row![
        render_cover(cover, 42.0, t.radius.small, accent, &track.title),
        column![
            text(pages::fit(&track.title, text_budget, 14.0).into_owned())
                .size(14)
                .font(bold())
                .color(if is_current {
                    t.on_secondary_container
                } else {
                    t.on_surface
                })
                .wrapping(Wrapping::None),
            text(pages::fit(&subtitle, text_budget, 12.0).into_owned())
                .size(12)
                .color(muted)
                .wrapping(Wrapping::None),
        ]
        .spacing(2)
        .width(Length::Fill),
        right_meta,
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let base_btn = button(container(body).padding([8, 10]))
        .width(Length::Fill)
        .height(Length::Fixed(58.0))
        .padding(0)
        .style(ui::nav_item_style(is_current))
        .on_press(play_msg);

    let hover_pill = container(track_action_strip(track, 28.0))
        .padding([2, 4])
        .style(move |_t| {
            let t = theme::t();
            container::Style {
                background: Some(Background::Color(if is_current {
                    t.secondary_container
                } else {
                    t.surface_container_high
                })),
                border: theme::rounded(t.radius.small),
                ..Default::default()
            }
        });
    let hover_controls = container(hover_pill)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::End)
        .align_y(Alignment::Center)
        .padding(Padding::ZERO.right(8.0));

    let row_hovered = hover(base_btn, hover_controls);
    let ctx_track = track.clone();
    context_menu::trigger(row_hovered, move |pos| {
        Message::OpenYtmTrackMenu(ctx_track.clone(), pos)
    })
}

fn album_card_widget<'a>(
    app: &'a App,
    card: &YtmAlbumCard,
    card_w: f32,
    card_h: f32,
    accent: Color,
) -> Element<'a, Message> {
    let caption = match &card.year {
        Some(y) if !y.is_empty() && !card.artist.is_empty() => format!("{} · {y}", card.artist),
        Some(y) if !y.is_empty() => y.clone(),
        _ => card.artist.clone(),
    };
    pages::media_card(
        card.title.clone(),
        caption,
        app.ytm_art.get(&card.browse_id),
        &card.title,
        card_w,
        card_h,
        accent,
        Message::Ytm(YtmMsg::OpenCollection {
            browse_id: card.browse_id.clone(),
            title_hint: card.title.clone(),
        }),
    )
}

fn artist_card_widget<'a>(
    app: &'a App,
    card: &YtmArtistCard,
    card_w: f32,
    card_h: f32,
) -> Element<'a, Message> {
    let caption = if card.subtitle.is_empty() {
        "Artist".to_owned()
    } else {
        card.subtitle.clone()
    };
    pages::artist_card(
        card.name.clone(),
        caption,
        app.ytm_art.get(&card.browse_id),
        card_w,
        card_h,
        Message::Ytm(YtmMsg::OpenArtist {
            browse_id: card.browse_id.clone(),
            name_hint: card.name.clone(),
        }),
    )
}

fn playlist_card_widget<'a>(
    app: &'a App,
    card: &YtmPlaylistCard,
    card_w: f32,
    card_h: f32,
    accent: Color,
) -> Element<'a, Message> {
    pages::media_card(
        card.title.clone(),
        card.subtitle.clone(),
        app.ytm_art.get(&card.browse_id),
        &card.title,
        card_w,
        card_h,
        accent,
        Message::Ytm(YtmMsg::OpenCollection {
            browse_id: card.browse_id.clone(),
            title_hint: card.title.clone(),
        }),
    )
}

fn render_shelves<'a>(
    app: &'a App,
    shelves: &'a [YtmShelf],
    cur_key: Option<&'a str>,
    accent: Color,
) -> Element<'a, Message> {
    let (columns, card_w, card_h) = app.grid_layout(pages::GridArea::Library);
    let track_cols = if app.window_size.width >= 1440.0 {
        3
    } else if app.window_size.width >= 960.0 {
        2
    } else {
        1
    };
    let mut out = column![].spacing(12).width(Length::Fill);

    for shelf in shelves {
        let mut tracks: Vec<YtmTrack> = Vec::new();
        let mut cards: Vec<Element<'a, Message>> = Vec::new();
        for item in &shelf.items {
            match item {
                YtmShelfItem::Track(tr) => tracks.push(tr.clone()),
                YtmShelfItem::Album(al) => {
                    cards.push(album_card_widget(app, al, card_w, card_h, accent));
                }
                YtmShelfItem::Artist(ar) => {
                    cards.push(artist_card_widget(app, ar, card_w, card_h));
                }
                YtmShelfItem::Playlist(pl) => {
                    cards.push(playlist_card_widget(app, pl, card_w, card_h, accent));
                }
            }
        }
        if tracks.is_empty() && cards.is_empty() {
            continue;
        }
        let heading = if shelf.title.is_empty() {
            "Featured".to_owned()
        } else {
            shelf.title.clone()
        };
        out = out.push(section_title(heading));
        if !tracks.is_empty() {
            let tracks_arc: Arc<[YtmTrack]> = Arc::from(tracks);
            if track_cols >= 2 {
                let tiles: Vec<Element<'a, Message>> = tracks_arc
                    .iter()
                    .enumerate()
                    .map(|(i, tr)| {
                        shelf_track_tile(app, i, tr, &tracks_arc, cur_key, accent, track_cols)
                    })
                    .collect();
                out = out.push(
                    grid(tiles)
                        .spacing(8)
                        .columns(track_cols)
                        .height(Length::Shrink),
                );
            } else {
                let mut tr_col = column![].spacing(4).width(Length::Fill);
                for (i, tr) in tracks_arc.iter().enumerate() {
                    tr_col = tr_col.push(track_row(app, i, tr, &tracks_arc, cur_key, accent));
                }
                out = out.push(tr_col);
            }
        }
        if !cards.is_empty() {
            out = out.push(pages::card_grid(cards, columns));
        }
    }

    out.into()
}

fn collection_detail_view<'a>(
    app: &'a App,
    col: &'a YtmCollectionDetail,
    tracks: &'a Arc<[YtmTrack]>,
    loading_more: bool,
    more_failed: bool,
    cur_key: Option<&'a str>,
    accent: Color,
) -> Element<'a, Message> {
    let t = theme::t();
    let cover = app.ytm_art.get(&col.browse_id).or_else(|| {
        col.tracks
            .first()
            .and_then(|tr| app.ytm_art.get(&tr.video_id))
    });
    let total_dur: f64 = col.tracks.iter().map(|tr| tr.duration.max(0.0)).sum();
    let count_line = if total_dur > 0.0 {
        format!(
            "{} · {}",
            crate::features::fmt_tracks(col.tracks.len()),
            format_mm_ss(total_dur)
        )
    } else {
        crate::features::fmt_tracks(col.tracks.len())
    };
    let kind_label = if col.is_album { "Album" } else { "Playlist" };
    let can_play = !col.tracks.is_empty();

    let mut info = column![
        ui::badge(kind_label, t.secondary_container, t.on_secondary_container),
        text(&col.title).size(24).font(bold()).color(t.on_surface),
    ]
    .spacing(6);

    if !col.subtitle.is_empty() {
        info = info.push(text(&col.subtitle).size(13).color(t.on_surface_variant));
    }
    if !col.description.is_empty() {
        info = info.push(
            container(
                text(&col.description)
                    .size(12)
                    .color(t.on_surface_muted)
                    .wrapping(Wrapping::Word),
            )
            .width(Length::Fill)
            .max_height(56.0)
            .clip(true),
        );
    }
    info = info.push(text(count_line).size(12).color(t.on_surface_muted));

    let actions = row![
        ui::m3_tooltip(
            ui::filled_button(
                Some("play"),
                "Play All",
                can_play.then_some(Message::Ytm(YtmMsg::PlayTracks(Arc::clone(tracks), 0))),
            ),
            "Play all tracks in order",
            tooltip::Position::Top,
        ),
        ui::m3_tooltip(
            ui::tonal_button(
                Some("shuffle"),
                "Shuffle",
                can_play.then_some(Message::Ytm(YtmMsg::ShuffleTracks(Arc::clone(tracks)))),
            ),
            "Play all tracks in random order",
            tooltip::Position::Top,
        ),
        ui::m3_tooltip(
            ui::outlined_button(
                Some("playnext"),
                "Play next",
                false,
                can_play.then_some(Message::Ytm(YtmMsg::PlayNextTracks(Arc::clone(tracks)))),
            ),
            "Add all tracks to play next, after the current track",
            tooltip::Position::Top,
        ),
        ui::m3_tooltip(
            ui::outlined_button(
                Some("listplus"),
                "Add to queue",
                false,
                can_play.then_some(Message::Ytm(YtmMsg::EnqueueTracks(Arc::clone(tracks)))),
            ),
            "Add all tracks to the queue",
            tooltip::Position::Top,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let header_card = container(
        row![
            render_cover(cover, 184.0, t.radius.large, accent, &col.title),
            column![info, actions].spacing(12).width(Length::Fill),
        ]
        .spacing(20)
        .align_y(Alignment::Center),
    )
    .padding(16)
    .width(Length::Fill)
    .style(|_t| {
        let t = theme::t();
        container::Style {
            background: Some(Background::Color(t.surface_container_low)),
            border: theme::rounded(t.radius.large),
            ..Default::default()
        }
    });

    let mut body = column![header_card].spacing(10).width(Length::Fill);
    if !col.tracks.is_empty() {
        body = body.push(track_list_header());
    }
    for (i, tr) in col.tracks.iter().enumerate() {
        body = body.push(track_row(app, i, tr, tracks, cur_key, accent));
    }
    let has_more = col.continuation.is_some();
    if let Some(footer) = lazy_load_footer(
        app,
        loading_more,
        has_more,
        more_failed,
        YtmMsg::LoadMoreCollection,
    ) {
        body = body.push(footer);
    }

    smooth_lazy(
        scrollable(container(body).padding(Padding::ZERO.right(12.0)))
            .id(iced::widget::Id::new(YTM_DETAIL_SCROLL))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::scroll_style),
        LAZY_LOAD_MARGIN_PX,
        (has_more && !loading_more && !more_failed)
            .then_some(Message::Ytm(YtmMsg::LoadMoreCollection)),
    )
}

fn artist_detail_view<'a>(
    app: &'a App,
    ar: &'a YtmArtistDetail,
    top_songs: &'a Arc<[YtmTrack]>,
    cur_key: Option<&'a str>,
    accent: Color,
) -> Element<'a, Message> {
    let t = theme::t();
    let cover = app.ytm_art.get(&ar.browse_id);
    let can_play = !ar.top_songs.is_empty();

    let mut info = column![
        ui::badge("Artist", t.secondary_container, t.on_secondary_container),
        text(&ar.name).size(26).font(bold()).color(t.on_surface),
    ]
    .spacing(6);

    if let Some(subs) = &ar.subscribers
        && !subs.is_empty()
    {
        info = info.push(text(subs).size(13).color(t.on_surface_variant));
    }
    if !ar.description.is_empty() {
        info = info.push(
            container(
                text(&ar.description)
                    .size(12)
                    .color(t.on_surface_muted)
                    .wrapping(Wrapping::Word),
            )
            .width(Length::Fill)
            .max_height(56.0)
            .clip(true),
        );
    }

    let actions = row![
        ui::m3_tooltip(
            ui::filled_button(
                Some("play"),
                "Play Top Songs",
                can_play.then_some(Message::Ytm(YtmMsg::PlayTracks(Arc::clone(top_songs), 0))),
            ),
            "Play the top songs in order",
            tooltip::Position::Top,
        ),
        ui::m3_tooltip(
            ui::tonal_button(
                Some("shuffle"),
                "Shuffle",
                can_play.then_some(Message::Ytm(YtmMsg::ShuffleTracks(Arc::clone(top_songs)))),
            ),
            "Play the top songs in random order",
            tooltip::Position::Top,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let header_card = container(
        row![
            render_artist_cover(cover, 160.0, t.radius.full),
            column![info, actions].spacing(12).width(Length::Fill),
        ]
        .spacing(20)
        .align_y(Alignment::Center),
    )
    .padding(16)
    .width(Length::Fill)
    .style(|_t| {
        let t = theme::t();
        container::Style {
            background: Some(Background::Color(t.surface_container_low)),
            border: theme::rounded(t.radius.large),
            ..Default::default()
        }
    });

    let mut body = column![header_card].spacing(10).width(Length::Fill);
    if !ar.top_songs.is_empty() {
        body = body.push(section_title("Top Songs"));
        if app.window_size.width >= 1280.0 {
            let tiles: Vec<Element<'a, Message>> = ar
                .top_songs
                .iter()
                .enumerate()
                .map(|(i, tr)| shelf_track_tile(app, i, tr, top_songs, cur_key, accent, 2))
                .collect();
            body = body.push(grid(tiles).spacing(8).columns(2).height(Length::Shrink));
        } else {
            let mut songs = column![].spacing(4).width(Length::Fill);
            for (i, tr) in ar.top_songs.iter().enumerate() {
                songs = songs.push(track_row(app, i, tr, top_songs, cur_key, accent));
            }
            body = body.push(songs);
        }
    }

    let (columns, card_w, card_h) = app.grid_layout(pages::GridArea::Library);
    if !ar.albums.is_empty() {
        body = body.push(section_title(format!("Albums ({})", ar.albums.len())));
        let cards = ar
            .albums
            .iter()
            .map(|al| album_card_widget(app, al, card_w, card_h, accent))
            .collect();
        body = body.push(pages::card_grid(cards, columns));
    }
    if !ar.singles.is_empty() {
        body = body.push(section_title(format!(
            "Singles & EPs ({})",
            ar.singles.len()
        )));
        let cards = ar
            .singles
            .iter()
            .map(|sg| album_card_widget(app, sg, card_w, card_h, accent))
            .collect();
        body = body.push(pages::card_grid(cards, columns));
    }

    smooth(
        scrollable(container(body).padding(Padding::ZERO.right(12.0)))
            .id(iced::widget::Id::new(YTM_DETAIL_SCROLL))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::scroll_style),
    )
}

fn home_view<'a>(app: &'a App, cur_key: Option<&'a str>, accent: Color) -> Element<'a, Message> {
    let t = theme::t();
    let mut body = column![].spacing(12).width(Length::Fill);

    if let Some(err) = &app.ytm.home_error {
        body = body.push(error_banner(err));
    }

    let mut has_more = false;
    if app.ytm.home_shelves.is_empty() {
        let msg = if app.ytm.home_loading {
            "Loading YouTube Music Home recommendations…"
        } else {
            "No Home recommendations loaded yet. Click Refresh to try again."
        };
        body =
            body.push(container(text(msg).size(14).color(t.on_surface_variant)).padding([24, 4]));
    } else {
        body = body.push(render_shelves(app, &app.ytm.home_shelves, cur_key, accent));
        has_more = app.ytm.home_continuation.is_some();
        if let Some(footer) = lazy_load_footer(
            app,
            app.ytm.home_loading,
            has_more,
            app.ytm.home_more_failed,
            YtmMsg::LoadMoreHome,
        ) {
            body = body.push(footer);
        }
    }

    smooth_lazy(
        scrollable(container(body).padding(Padding::ZERO.right(12.0)))
            .id(iced::widget::Id::new(YTM_HOME_SCROLL))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::scroll_style),
        LAZY_LOAD_MARGIN_PX,
        (has_more && !app.ytm.home_loading && !app.ytm.home_more_failed)
            .then_some(Message::Ytm(YtmMsg::LoadMoreHome)),
    )
}

fn explore_view<'a>(app: &'a App, cur_key: Option<&'a str>, accent: Color) -> Element<'a, Message> {
    let t = theme::t();
    let mut body = column![].spacing(12).width(Length::Fill);

    if let Some(err) = &app.ytm.explore_error {
        body = body.push(error_banner(err));
    }

    let mut has_more = false;
    if app.ytm.explore_shelves.is_empty() {
        let msg = if app.ytm.explore_loading {
            "Loading YouTube Music Explore feed…"
        } else {
            "No Explore shelves loaded yet. Click Refresh to load Charts, New Releases, and Moods."
        };
        body =
            body.push(container(text(msg).size(14).color(t.on_surface_variant)).padding([24, 4]));
    } else {
        body = body.push(render_shelves(
            app,
            &app.ytm.explore_shelves,
            cur_key,
            accent,
        ));
        has_more = app.ytm.explore_continuation.is_some();
        if let Some(footer) = lazy_load_footer(
            app,
            app.ytm.explore_loading,
            has_more,
            app.ytm.explore_more_failed,
            YtmMsg::LoadMoreExplore,
        ) {
            body = body.push(footer);
        }
    }

    smooth_lazy(
        scrollable(container(body).padding(Padding::ZERO.right(12.0)))
            .id(iced::widget::Id::new(YTM_EXPLORE_SCROLL))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::scroll_style),
        LAZY_LOAD_MARGIN_PX,
        (has_more && !app.ytm.explore_loading && !app.ytm.explore_more_failed)
            .then_some(Message::Ytm(YtmMsg::LoadMoreExplore)),
    )
}

fn search_view<'a>(app: &'a App, cur_key: Option<&'a str>, accent: Color) -> Element<'a, Message> {
    let t = theme::t();
    let mut col = column![filter_chips(app)].spacing(12).width(Length::Fill);

    if let Some(err) = &app.ytm.error {
        col = col.push(error_banner(err));
    }

    let res = &app.ytm.search_results;
    let (columns, card_w, card_h) = app.grid_layout(pages::GridArea::Library);
    let empty_for_filter = match app.ytm.search_filter {
        YtmSearchFilter::Songs => res.tracks.is_empty(),
        YtmSearchFilter::Albums => res.albums.is_empty(),
        YtmSearchFilter::Artists => res.artists.is_empty(),
        YtmSearchFilter::Playlists => res.playlists.is_empty(),
    };

    if empty_for_filter {
        let hint = if app.ytm.loading {
            "Searching YouTube Music…"
        } else if app.ytm.query.trim().is_empty() {
            "Search for songs, albums, artists, or playlists, or paste a music.youtube.com link."
        } else {
            "No results found for this filter."
        };
        col = col.push(
            container(
                column![
                    text(hint).size(14).color(t.on_surface_variant),
                    text(format!(
                        "Stream quality: {} ({})",
                        app.settings.ytm_quality.label(),
                        app.settings.ytm_quality.description()
                    ))
                    .size(12)
                    .color(t.on_surface_muted),
                ]
                .spacing(6),
            )
            .padding([16, 4]),
        );
    } else {
        let content: Element<'a, Message> = match app.ytm.search_filter {
            YtmSearchFilter::Songs => {
                let mut list = column![track_list_header()].spacing(4).width(Length::Fill);
                for (i, tr) in res.tracks.iter().enumerate() {
                    list = list.push(track_row(
                        app,
                        i,
                        tr,
                        &app.ytm.search_tracks,
                        cur_key,
                        accent,
                    ));
                }
                list.into()
            }
            YtmSearchFilter::Albums => {
                let cards = res
                    .albums
                    .iter()
                    .map(|al| album_card_widget(app, al, card_w, card_h, accent))
                    .collect();
                pages::card_grid(cards, columns)
            }
            YtmSearchFilter::Artists => {
                let cards = res
                    .artists
                    .iter()
                    .map(|ar| artist_card_widget(app, ar, card_w, card_h))
                    .collect();
                pages::card_grid(cards, columns)
            }
            YtmSearchFilter::Playlists => {
                let cards = res
                    .playlists
                    .iter()
                    .map(|pl| playlist_card_widget(app, pl, card_w, card_h, accent))
                    .collect();
                pages::card_grid(cards, columns)
            }
        };
        let mut results_col = column![content].spacing(12).width(Length::Fill);
        let has_more = res.continuation.is_some();
        if let Some(footer) = lazy_load_footer(
            app,
            app.ytm.search_loading_more,
            has_more,
            app.ytm.search_more_failed,
            YtmMsg::LoadMoreSearch,
        ) {
            results_col = results_col.push(footer);
        }
        col = col.push(smooth_lazy(
            scrollable(container(results_col).padding(Padding::ZERO.right(12.0)))
                .id(iced::widget::Id::new(YTM_SEARCH_SCROLL))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::scroll_style),
            LAZY_LOAD_MARGIN_PX,
            (has_more
                && !app.ytm.loading
                && !app.ytm.search_loading_more
                && !app.ytm.search_more_failed)
                .then_some(Message::Ytm(YtmMsg::LoadMoreSearch)),
        ));
    }

    col.height(Length::Fill).into()
}

fn library_view<'a>(app: &'a App, cur_key: Option<&'a str>, accent: Color) -> Element<'a, Message> {
    let t = theme::t();
    let mut body = column![].spacing(12).width(Length::Fill);

    if let Some(err) = &app.ytm.library_error {
        body = body.push(error_banner(err));
    }

    let mut has_more = false;
    if app.ytm.liked_songs.is_empty() && app.ytm.library_playlists.is_empty() {
        let msg = if app.ytm.library_loading {
            "Loading your YouTube Music Library…"
        } else {
            "No liked songs or playlists found in your YouTube Music Library."
        };
        body =
            body.push(container(text(msg).size(14).color(t.on_surface_variant)).padding([24, 4]));
    } else {
        if !app.ytm.library_playlists.is_empty() {
            let (columns, card_w, card_h) = app.grid_layout(pages::GridArea::Library);
            body = body.push(section_title(format!(
                "Playlists ({})",
                app.ytm.library_playlists.len()
            )));
            let cards = app
                .ytm
                .library_playlists
                .iter()
                .map(|pl| playlist_card_widget(app, pl, card_w, card_h, accent))
                .collect();
            body = body.push(pages::card_grid(cards, columns));
        }

        if !app.ytm.liked_songs.is_empty() {
            let can_play = !app.ytm.liked_songs.is_empty();
            body = body.push(
                row![
                    section_title(format!("Liked Songs ({})", app.ytm.liked_songs.len())),
                    space::horizontal(),
                    ui::m3_tooltip(
                        ui::filled_button(
                            Some("play"),
                            "Play All",
                            can_play.then_some(Message::Ytm(YtmMsg::PlayTracks(
                                Arc::clone(&app.ytm.liked_songs),
                                0
                            ))),
                        ),
                        "Play all liked songs in order",
                        tooltip::Position::Top,
                    ),
                    ui::m3_tooltip(
                        ui::tonal_button(
                            Some("shuffle"),
                            "Shuffle",
                            can_play.then_some(Message::Ytm(YtmMsg::ShuffleTracks(Arc::clone(
                                &app.ytm.liked_songs
                            )))),
                        ),
                        "Play all liked songs in random order",
                        tooltip::Position::Top,
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            );
            let mut songs = column![track_list_header()].spacing(4).width(Length::Fill);
            for (i, tr) in app.ytm.liked_songs.iter().enumerate() {
                songs = songs.push(track_row(app, i, tr, &app.ytm.liked_songs, cur_key, accent));
            }
            body = body.push(songs);
        }

        has_more = app.ytm.liked_continuation.is_some();
        if let Some(footer) = lazy_load_footer(
            app,
            app.ytm.liked_loading_more,
            has_more,
            app.ytm.liked_more_failed,
            YtmMsg::LoadMoreLikedSongs,
        ) {
            body = body.push(footer);
        }
    }

    smooth_lazy(
        scrollable(container(body).padding(Padding::ZERO.right(12.0)))
            .id(iced::widget::Id::new(YTM_LIB_SCROLL))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::scroll_style),
        LAZY_LOAD_MARGIN_PX,
        (has_more
            && !app.ytm.library_loading
            && !app.ytm.liked_loading_more
            && !app.ytm.liked_more_failed)
            .then_some(Message::Ytm(YtmMsg::LoadMoreLikedSongs)),
    )
}

pub(crate) fn ytm_page<'a>(app: &'a App, accent: Color) -> Element<'a, Message> {
    let mut col = column![ytm_tabs(app)]
        .spacing(12)
        .width(Length::Fill)
        .height(Length::Fill);

    if let Some(banner) = tool_banner(app) {
        col = col.push(banner);
    }

    if let Some(banner) = reauth_banner(app) {
        col = col.push(banner);
    }

    if let Some(banner) = connect_banner(app) {
        col = col.push(banner);
    }

    if let Some(err) = &app.ytm.detail_error {
        col = col.push(error_banner(err));
    }

    if app.ytm.detail_loading {
        let label = app
            .ytm
            .detail_loading_title
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map_or_else(|| "Loading…".to_owned(), |t| format!("Opening {t}…"));
        let turn = if app.animations_enabled() {
            (app.anim_phase * 1.4).fract() as f32
        } else {
            0.0
        };
        let t = theme::t();
        col = col.push(
            container(
                row![
                    ui::circular_progress(14.0, turn, t.primary),
                    text(label).size(12).color(t.on_surface_variant),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([6, 12])
            .style(|_t| {
                let t = theme::t();
                container::Style {
                    background: Some(Background::Color(t.surface_container_low)),
                    border: theme::rounded(t.radius.small),
                    ..Default::default()
                }
            }),
        );
    }

    let cur_key = app
        .current_track
        .as_ref()
        .map(azurose_core::PlayableTrack::runtime_key);

    let main_body: Element<'a, Message> = match app.ytm.detail_stack.last() {
        Some(YtmDetailPage::Collection {
            detail,
            tracks,
            loading_more,
            more_failed,
        }) => collection_detail_view(
            app,
            detail,
            tracks,
            *loading_more,
            *more_failed,
            cur_key,
            accent,
        ),
        Some(YtmDetailPage::Artist { detail, top_songs }) => {
            artist_detail_view(app, detail, top_songs, cur_key, accent)
        }
        None => match app.ytm.sub_tab {
            YtmSubTab::Home => home_view(app, cur_key, accent),
            YtmSubTab::Explore => explore_view(app, cur_key, accent),
            YtmSubTab::Search => search_view(app, cur_key, accent),
            YtmSubTab::Library if app.ytm_auth.signed_in => library_view(app, cur_key, accent),
            YtmSubTab::Library => container(
                text("Sign in via Settings → Online → YouTube Music to view your Library.")
                    .size(14)
                    .color(theme::t().on_surface_variant),
            )
            .padding([24, 4])
            .into(),
        },
    };

    col = col.push(main_body);

    container(col)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
