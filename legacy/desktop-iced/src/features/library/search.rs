use azurose_core::CoverPaths;
use iced::widget::{column, container, row, scrollable, space, text};
use iced::{Alignment, Background, Color, Element, Length, Padding};

use super::cards::{GridArea, artist_caption, artist_card, card_grid, empty_state, media_card};
use crate::playback::library_view::artist_key;
use crate::motion::button;
use crate::ui::smooth_scroll::smooth;
use crate::{AlbumKey, App, Message, PlaylistView, SearchTab, motion, theme, ui};
use crate::overlays::context_menu;

const SEARCH_CARDS: usize = 120;

fn tab_btn<'a>(label: &'a str, on: bool, msg: Message) -> Element<'a, Message> {
    button(text(label).size(13.0).font(theme::bold()))
        .padding([8, 12])
        .style(move |_t, st| {
            let t = theme::t();
            let hot = matches!(st, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(if hot {
                    theme::with_alpha(t.on_surface, 0.06)
                } else {
                    Color::TRANSPARENT
                })),
                text_color: if on { t.primary } else { t.on_surface_variant },
                border: theme::rounded(t.radius.small),
                ..Default::default()
            }
        })
        .on_press(msg)
        .into()
}

pub fn search_page<'a>(app: &'a App, accent: Color) -> Element<'a, Message> {
    let has_query = !app.search_query.trim().is_empty();
    let active_tab_idx = match app.search_tab {
        SearchTab::All => 0,
        SearchTab::Tracks => 1,
        SearchTab::Albums => 2,
        SearchTab::Artists => 3,
        SearchTab::Playlists => 4,
    };
    let tabs = motion::tab_indicator(
        Some(active_tab_idx),
        motion::Marker::Underline {
            color: theme::t().primary,
            height: 3.0,
            inset: 8.0,
            radius: 1.5,
        },
        row![
            tab_btn(
                "All",
                app.search_tab == SearchTab::All,
                Message::SetSearchTab(SearchTab::All)
            ),
            tab_btn(
                "Tracks",
                app.search_tab == SearchTab::Tracks,
                Message::SetSearchTab(SearchTab::Tracks)
            ),
            tab_btn(
                "Albums",
                app.search_tab == SearchTab::Albums,
                Message::SetSearchTab(SearchTab::Albums)
            ),
            tab_btn(
                "Artists",
                app.search_tab == SearchTab::Artists,
                Message::SetSearchTab(SearchTab::Artists)
            ),
            tab_btn(
                "Playlists",
                app.search_tab == SearchTab::Playlists,
                Message::SetSearchTab(SearchTab::Playlists)
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    );

    let mut sections: Vec<Element<'a, Message>> = Vec::new();
    let heading = |label: String| -> Element<'a, Message> {
        container(
            text(label)
                .size(14)
                .font(theme::bold())
                .color(theme::t().on_surface_variant),
        )
        .padding(Padding {
            top: 20.0,
            right: 0.0,
            bottom: 8.0,
            left: 0.0,
        })
        .width(Length::Fill)
        .into()
    };

    let want = |t: SearchTab| app.search_tab == SearchTab::All || app.search_tab == t;
    let (columns, card_w, card_h) = app.grid_layout(GridArea::Search);
    let more = |shown: usize, total: usize| -> Option<Element<'a, Message>> {
        (total > shown).then(|| {
            container(
                text(format!("Showing {shown} of {total} · refine the search"))
                    .size(12.0)
                    .color(theme::t().on_surface_variant),
            )
            .padding([12, 0])
            .width(Length::Fill)
            .align_x(Alignment::Center)
            .into()
        })
    };

    if !has_query {
        sections.push(empty_state("Search ready", "Type to search the library"));
    } else {
        if want(SearchTab::Tracks) && !app.search_tracks.is_empty() {
            let total = app.search_tracks.len();
            sections.push(heading(format!("Tracks ({total})")));
            let cards: Vec<Element<'a, Message>> = app
                .search_tracks
                .iter()
                .take(SEARCH_CARDS)
                .enumerate()
                .filter_map(|(i, &(aidx, tidx))| {
                    let a = app.albums.get(aidx)?;
                    let t = a.tracks.get(tidx)?;
                    let cover = app
                        .covers
                        .get_first(&[t.cover_thumb_path.as_deref(), t.cover_full_path.as_deref()]);
                    let card = media_card(
                        t.title.clone(),
                        t.artist.clone(),
                        cover,
                        &t.title,
                        card_w,
                        card_h,
                        accent,
                        Message::PlaySearchTrack(i),
                    );
                    let t_clone = t.clone();
                    let album_artist = a.artist.clone();
                    let album_year = a.year;
                    Some(context_menu::trigger(card, move |pos| {
                        Message::OpenTrackMenu {
                            track: t_clone.clone(),
                            album_artist: album_artist.clone(),
                            album_year,
                            removable_playlist: None,
                            pos,
                        }
                    }))
                })
                .collect();
            sections.push(card_grid(cards, columns));
            sections.extend(more(SEARCH_CARDS, total));
        }
        if want(SearchTab::Albums) && !app.search_albums.is_empty() {
            let total = app.search_albums.len();
            sections.push(heading(format!("Albums ({total})")));
            let cards: Vec<Element<'a, Message>> = app
                .search_albums
                .iter()
                .take(SEARCH_CARDS)
                .filter_map(|&i| app.albums.get(i))
                .map(|a| {
                    let key = AlbumKey::from_album(a);
                    let k_menu = key.clone();
                    let cover = app
                        .covers
                        .get_first(&[a.cover_thumb_path.as_deref(), a.cover_full_path.as_deref()]);
                    let card = media_card(
                        a.name.clone(),
                        a.artist.clone(),
                        cover,
                        &a.name,
                        card_w,
                        card_h,
                        accent,
                        Message::SelectAlbum(key),
                    );
                    context_menu::trigger(card, move |pos| {
                        Message::OpenAlbumMenu(k_menu.clone(), pos)
                    })
                })
                .collect();
            sections.push(card_grid(cards, columns));
            sections.extend(more(SEARCH_CARDS, total));
        }
        if want(SearchTab::Artists) && !app.search_artists.is_empty() {
            let total = app.search_artists.len();
            sections.push(heading(format!("Artists ({total})")));
            let cards: Vec<Element<'a, Message>> = app
                .search_artists
                .iter()
                .take(SEARCH_CARDS)
                .filter_map(|&i| app.artists.get(i))
                .map(|ar| {
                    let cover = super::cards::artist_cover(app, ar);
                    artist_card(
                        ar.name.clone(),
                        artist_caption(ar),
                        cover,
                        card_w,
                        card_h,
                        Message::OpenArtist(artist_key(&ar.name)),
                    )
                })
                .collect();
            sections.push(card_grid(cards, columns));
            sections.extend(more(SEARCH_CARDS, total));
        }
        if want(SearchTab::Playlists) && !app.search_playlists.is_empty() {
            sections.push(heading(format!(
                "Playlists ({})",
                app.search_playlists.len()
            )));
            let cards: Vec<Element<'a, Message>> = app
                .search_playlists
                .iter()
                .map(|(view, name, n)| {
                    let cover = if let PlaylistView::Custom(pid) = *view {
                        app.collections
                            .playlists
                            .iter()
                            .find(|p| p.id == pid)
                            .and_then(|p| {
                                CoverPaths::to_local_path(p.cover_art.as_deref())
                                    .and_then(|full| app.covers.get_playlist_cover(&full, false))
                                    .or_else(|| {
                                        p.track_ids
                                            .first()
                                            .and_then(|tid| app.lookup_track(tid))
                                            .and_then(|t| {
                                                app.covers.get_first(&[
                                                    t.cover_thumb_path.as_deref(),
                                                    t.cover_full_path.as_deref(),
                                                ])
                                            })
                                    })
                            })
                    } else {
                        None
                    };
                    let card = media_card(
                        name.clone(),
                        crate::features::fmt_tracks(*n),
                        cover,
                        name,
                        card_w,
                        card_h,
                        accent,
                        Message::OpenPlaylistPage(*view),
                    );
                    let target = *view;
                    context_menu::trigger(card, move |pos| Message::OpenPlaylistMenu(target, pos))
                })
                .collect();
            sections.push(card_grid(cards, columns));
        }
        if sections.is_empty() {
            sections.push(empty_state("Nothing found", "Nothing matches the search"));
        }
    }

    let query_info = if has_query {
        format!("Query · {}", app.search_query.trim())
    } else {
        "Search".to_owned()
    };
    let header_strip = container(
        row![
            tabs,
            space::horizontal(),
            text(query_info)
                .size(12.0)
                .color(theme::t().on_surface_variant),
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .padding([10, 24])
    .width(Length::Fill)
    .style(|_t| container::Style {
        background: Some(Background::Color(theme::t().surface)),
        ..Default::default()
    });

    column![
        motion::enter("search", motion::page_list(theme::t().surface), header_strip),
        ui::divider(),
        motion::enter(
            "search",
            motion::page_list(theme::t().surface),
            smooth(
                scrollable(
                    container(column(sections).width(Length::Fill)).padding(Padding {
                        top: 8.0,
                        right: 24.0,
                        bottom: 24.0,
                        left: 24.0,
                    }),
                )
                .height(Length::Fill)
                .style(theme::scroll_style),
            ),
        ),
    ]
    .spacing(0)
    .height(Length::Fill)
    .into()
}
