use iced::widget::{column, container, mouse_area, row, scrollable, space, stack, text, tooltip};
use iced::{Alignment, Color, Element, Length, Padding};

use crate::features::flyout_menu;
use crate::features::shell::widgets::title_block;
use crate::playback::library_view::{SortField, SortOrder};
use crate::ui::smooth_scroll::smooth_tracked;
use crate::{AlbumKey, App, LibraryMode, Message, Tab, motion, theme, ui};
use crate::overlays::context_menu;
use crate::features::library as pages;

/// The page header's row height.
const HEADER_HEIGHT: f32 = 40.0;

pub(crate) fn view_header(app: &App) -> Element<'_, Message> {
    let tab = app.shown_tab();
    match tab {
        Tab::Library | Tab::NowPlaying => {
            let has_tracks = !app.library_tracks.is_empty();
            let asc = app.library_sort.order() == SortOrder::Asc;
            let order_icon = if asc { "arrowup" } else { "arrowdown" };
            let order_tip = if asc {
                "Order: ascending — click for descending"
            } else {
                "Order: descending — click for ascending"
            };

            let play_all = ui::m3_tooltip(
                ui::filled_button(
                    Some("play"),
                    "Play all",
                    has_tracks.then_some(Message::PlayAllLibrary),
                ),
                "Play your entire local library in order",
                tooltip::Position::Bottom,
            );

            let shuffle_btn = ui::m3_tooltip(
                ui::tonal_button(
                    Some("shuffle"),
                    "Shuffle",
                    has_tracks.then_some(Message::ShufflePlayLibrary),
                ),
                "Shuffle and play all local tracks",
                tooltip::Position::Bottom,
            );

            let sort_btn = ui::m3_tooltip(
                ui::surface_button(
                    Some("filter"),
                    format!("Sort: {}", app.library_sort.field().label()),
                    app.sort_menu_open,
                    Some(Message::ToggleSortMenu),
                ),
                "Choose how your library is sorted",
                tooltip::Position::Bottom,
            );

            let order_btn = ui::m3_tooltip(
                ui::surface_button(
                    Some(order_icon),
                    app.library_sort.order().label(),
                    false,
                    Some(Message::ToggleSortOrder),
                ),
                order_tip,
                tooltip::Position::Bottom,
            );

            row![
                play_all,
                shuffle_btn,
                space::horizontal(),
                sort_btn,
                order_btn
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .height(HEADER_HEIGHT)
            .into()
        }
        Tab::Playlists => {
            let custom_n = app.collections.playlists.len();
            let smart_n = app.collections.smart.as_deref().map_or(0, |s| s.len());
            let new_btn = ui::m3_tooltip(
                ui::filled_button(
                    Some("plus"),
                    "New playlist",
                    Some(Message::ToggleCreatePlaylist(true)),
                ),
                "Create a new custom playlist",
                tooltip::Position::Bottom,
            );

            let smart_btn = ui::m3_tooltip(
                ui::tonal_button(
                    Some("plus"),
                    "New smart playlist",
                    Some(Message::NewSmartPlaylist),
                ),
                "Create a rule-based smart playlist that updates automatically",
                tooltip::Position::Bottom,
            );

            let import_btn = ui::m3_tooltip(
                ui::outlined_button(
                    Some("download"),
                    "Import playlist",
                    false,
                    Some(Message::ImportPlaylistPick),
                ),
                "Import a local .m3u / .m3u8 playlist or an Azurose .zip collections backup (playlists, favorites, smart playlists, and covers).",
                tooltip::Position::Bottom,
            );

            let remote_import_btn = ui::m3_tooltip(
                ui::outlined_button(
                    Some("music"),
                    "Spotify / YT Music",
                    false,
                    Some(Message::OpenRemotePlaylistImport),
                ),
                "Import a public Spotify or YouTube Music playlist and match tracks against your local library.",
                tooltip::Position::Bottom,
            );

            row![
                new_btn,
                smart_btn,
                import_btn,
                remote_import_btn,
                space::horizontal(),
                text(format!("{custom_n} custom · {smart_n} smart"))
                    .size(12)
                    .color(theme::t().on_surface_variant),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .height(HEADER_HEIGHT)
            .into()
        }
        Tab::Stats => row![title_block("Stats")]
            .align_y(Alignment::Center)
            .height(HEADER_HEIGHT)
            .into(),
        Tab::YouTubeMusic => {
            #[cfg(feature = "youtube-music")]
            {
                crate::features::ytm::ytm_header(app)
            }
            #[cfg(not(feature = "youtube-music"))]
            {
                row![title_block("YouTube Music")]
                    .align_y(Alignment::Center)
                    .height(HEADER_HEIGHT)
                    .into()
            }
        }
        Tab::Search => row![title_block("Search")]
            .align_y(Alignment::Center)
            .height(HEADER_HEIGHT)
            .into(),
        Tab::Settings => {
            let section_switch = ui::segmented_buttons(
                crate::SettingsSection::ALL
                    .iter()
                    .map(|&sec| {
                        (
                            sec.label().to_owned(),
                            app.settings_section == sec,
                            Some(Message::SetSettingsSection(sec)),
                        )
                    })
                    .collect(),
                false,
            );
            row![title_block("Settings"), space::horizontal(), section_switch]
                .spacing(10)
                .align_y(Alignment::Center)
                .height(HEADER_HEIGHT)
                .into()
        }
    }
}

pub(crate) fn view_library(app: &App, accent: Color) -> Element<'_, Message> {
    let on_browse = !(app.library_mode == LibraryMode::Albums && app.album_detail_open
        || app.library_mode == LibraryMode::Artists && app.artist_detail_open);
    let mut layers = stack![view_library_page(app, accent)]
        .width(Length::Fill)
        .height(Length::Fill);
    if app.sort_menu_open && on_browse {
        let active_field = app.library_sort.field();
        let items = SortField::ALL
            .iter()
            .map(|&f| (f.label(), f == active_field, Message::SelectSortField(f)))
            .collect();
        layers = layers
            .push(iced::widget::opaque(
                mouse_area(space::horizontal().width(Length::Fill).height(Length::Fill))
                    .on_press(Message::ToggleSortMenu),
            ))
            .push(
                container(flyout_menu(items, 188.0))
                    .width(Length::Fill)
                    .align_x(Alignment::End)
                    .padding(Padding::ZERO.right(100.0)),
            );
    }
    layers.into()
}

fn view_library_page(app: &App, accent: Color) -> Element<'_, Message> {
    match app.library_mode {
        LibraryMode::Albums => {
            if app.album_detail_open {
                if let Some(page) = pages::album_detail(app, accent) {
                    return page;
                }
                if app.library_view_swap {
                    return pages::detail_unavailable();
                }
            }
            albums_grid(app, accent)
        }
        LibraryMode::Tracks => tracks_list(app, accent),
        LibraryMode::Artists => {
            if app.artist_detail_open {
                if let Some(page) = pages::artist_detail(app, accent) {
                    return page;
                }
                if app.library_view_swap {
                    return pages::detail_unavailable();
                }
            }
            pages::artists_grid(app)
        }
    }
}

fn empty_hint(app: &App) -> &'static str {
    if app.graphics_report.effective_display.starts_with("Wayland") {
        "Use Add music to scan a folder"
    } else {
        "Use Add music or drop folders and files anywhere in the window"
    }
}

fn tracks_list(app: &App, accent: Color) -> Element<'_, Message> {
    let total = app.library_tracks.len();
    if total == 0 {
        return pages::empty_library_box(empty_hint(app));
    }

    const ROW_STRIDE: f32 = pages::TRACK_ROW_STRIDE;
    let viewport_h = (app.window_size.height - 220.0).max(200.0);
    let range = pages::visible_row_range(app.lib_scroll_y, viewport_h, ROW_STRIDE, total, 6);

    let head_cols = container(
        row![
            space::horizontal().width(2),
            container(text("#").size(12).color(theme::t().on_surface_variant))
                .width(48)
                .align_x(Alignment::Center),
            space::horizontal().width(42),
            text("Track")
                .size(12)
                .color(theme::t().on_surface_variant)
                .width(Length::Fill),
            space::horizontal().width(64),
            container(text("Duration").size(12).color(theme::t().on_surface_variant))
                .width(76)
                .align_x(Alignment::Center),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: 6.0,
        right: 14.0,
        bottom: 6.0,
        left: 0.0,
    });

    let mut row_elements: Vec<Element<'_, Message>> = Vec::with_capacity(range.len());
    for pos in range.clone() {
        let Some(&(aidx, tidx)) = app.library_tracks.get(pos) else {
            continue;
        };
        let Some(album) = app.albums.get(aidx as usize) else {
            continue;
        };
        let Some(track) = album.tracks.get(tidx as usize) else {
            continue;
        };
        row_elements.push(pages::track_row(
            app,
            track,
            pos + 1,
            Some(&album.artist),
            album.year,
            true,
            None,
            Message::PlayLibraryTrack(pos),
            accent,
        ));
    }

    let mut list_col = column![];
    if range.start > 0 {
        list_col = list_col.push(space::vertical().height(range.start as f32 * ROW_STRIDE));
    }
    list_col = list_col.push(column(row_elements).spacing(crate::ui::reorder::SPACING));
    if range.end < total {
        list_col = list_col.push(
            space::vertical().height(((total - range.end) as f32 * ROW_STRIDE - 2.0).max(0.0)),
        );
    }

    let list_scroll = motion::enter(
        "library",
        motion::page_list(theme::t().surface),
        smooth_tracked(
            scrollable(container(list_col).padding(Padding::ZERO.right(14.0)))
                .style(theme::scroll_style)
                .id(app.lib_scroll_id.clone())
                .height(Length::Fill),
            crate::features::library::LIB_SCROLL_STEP,
            Message::LibScrolled,
        ),
    );

    column![head_cols, ui::divider(), list_scroll]
        .spacing(6)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn albums_grid(app: &App, accent: Color) -> Element<'_, Message> {
    let total = app.library_albums.len();
    if total == 0 {
        return pages::empty_library_box(empty_hint(app));
    }
    let (columns, card_w, card_h) = app.grid_layout(pages::GridArea::Library);
    pages::virtual_card_grid(
        app.lib_scroll_id.clone(),
        app.lib_scroll_y,
        app.window_size.height,
        columns,
        card_h,
        total,
        |pos| {
            let idx = *app.library_albums.get(pos)?;
            let a = app.albums.get(idx)?;
            let key = AlbumKey::from_album(a);
            let cover = app
                .covers
                .get_first(&[a.cover_thumb_path.as_deref(), a.cover_full_path.as_deref()]);
            let card = pages::media_card_opts(
                a.name.clone(),
                a.artist.clone(),
                cover,
                &a.name,
                card_w,
                card_h,
                accent,
                Message::SelectAlbum(key.clone()),
                Some(pages::CardMotion {
                    key: motion::key_of(&key),
                    play: Some(Message::PlayAlbum(key)),
                }),
            );
            // Built only when the menu opens, not for every card on every rebuild.
            Some(context_menu::trigger(card, move |pos| {
                Message::OpenAlbumMenu(AlbumKey::from_album(a), pos)
            }))
        },
    )
}
