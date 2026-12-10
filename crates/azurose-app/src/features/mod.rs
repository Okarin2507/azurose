//! Modular user-facing features and top-level application shell rendering.

pub mod fullscreen;
pub mod library;
pub mod recap;
pub mod settings;
pub mod shell;
pub mod stats;
#[cfg(feature = "youtube-music")]
pub mod ytm;

pub use settings::SETTINGS_SCROLL;
pub(crate) use shell::{fmt_albums, fmt_audio_rate, fmt_tracks};
pub use shell::render_mini_player;

use iced::widget::{column, container, mouse_area, opaque, space, stack, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::motion::button;
use crate::overlays::{
    context_menu, cover_picker, dialogs, lyric_picker, lyrics_batch, popups, shortcuts_modal,
    smart_modal, tag_editor, toasts,
};
use crate::{App, Message, Tab, theme, ui};

pub(crate) use crate::theme::bold;

/// A flyout menu: a column of menu entries `(label, selected, message)` on an M3 surface card.
pub(crate) fn flyout_menu<'a>(
    items: Vec<(&'a str, bool, Message)>,
    width: f32,
) -> Element<'a, Message> {
    let t = theme::t();
    let entries: Vec<Element<'a, Message>> = items
        .into_iter()
        .map(|(label, selected, msg)| {
            button(
                text(label).size(13.0).color(if selected {
                    t.on_secondary_container
                } else {
                    t.on_surface
                }),
            )
            .width(Length::Fill)
            .padding([9, 12])
            .style(ui::nav_item_style(selected))
            .on_press(msg)
            .into()
        })
        .collect();
    crate::motion::enter(
        "flyout",
        crate::motion::MENU_OPEN,
        opaque(
            container(column(entries).spacing(2))
                .padding(6)
                .width(width)
                .style(|_t| {
                    let t = theme::t();
                    container::Style {
                        background: Some(Background::Color(t.surface_container_high)),
                        border: theme::rounded(t.radius.medium),
                        shadow: iced::Shadow {
                            color: theme::with_alpha(t.shadow, 0.35),
                            offset: iced::Vector::new(0.0, 6.0),
                            blur_radius: 20.0,
                        },
                        ..Default::default()
                    }
                }),
        ),
    )
}

fn view_drop_overlay<'a>(accent: Color) -> Element<'a, Message> {
    let t = theme::t();
    let overlay = container(
        container(
            column![
                text("Drop music to import")
                    .size(20)
                    .font(bold())
                    .color(accent),
                text("Folders are added & scanned; single tracks are scanned directly.")
                    .size(13)
                    .color(t.on_surface_variant),
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        )
        .padding(32)
        .style(theme::modal_style),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .style(|_t| container::Style {
        background: Some(Background::Color(theme::with_alpha(theme::t().scrim, 0.52))),
        ..Default::default()
    });
    opaque(overlay)
}

/// The place of the shown page in the top navigation, left to right (page switches slide by it).
fn nav_order(app: &App, shown: Tab) -> i32 {
    match shown {
        Tab::Library | Tab::NowPlaying => match app.library_mode {
            crate::LibraryMode::Albums => 0,
            crate::LibraryMode::Tracks => 1,
            crate::LibraryMode::Artists => 2,
        },
        Tab::Playlists => 3,
        Tab::Stats => 4,
        Tab::YouTubeMusic => 5,
        Tab::Search => 6,
        Tab::Settings => match app.settings_section {
            crate::SettingsSection::General => 7,
            crate::SettingsSection::Library => 8,
            crate::SettingsSection::Online => 9,
            crate::SettingsSection::Equalizer => 10,
            crate::SettingsSection::Shortcuts => 11,
        },
    }
}

#[cfg(feature = "youtube-music")]
fn view_ytm_tab(app: &App, accent: Color) -> Element<'_, Message> {
    ytm::ytm_page(app, accent)
}

#[cfg(not(feature = "youtube-music"))]
fn view_ytm_tab(_app: &App, _accent: Color) -> Element<'_, Message> {
    container(
        text("Built without YouTube Music support")
            .size(16)
            .color(theme::t().on_surface_variant),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .into()
}

pub fn render_app(app: &App) -> Element<'_, Message> {
    let t = theme::t();
    let accent = t.primary;
    let shown = app.shown_tab();
    let order = nav_order(app, shown);
    let header_order = match shown {
        Tab::Library | Tab::NowPlaying => 0,
        Tab::Settings => 7,
        _ => order,
    };
    let body = match shown {
        Tab::Library | Tab::NowPlaying => library::view_library(app, accent),
        Tab::Playlists => {
            if app.playlist_detail_open {
                crate::features::library::playlist_page(app, accent)
            } else {
                crate::features::library::playlists_overview(app, accent)
            }
        }
        Tab::Stats => stats::stats_page(app),
        Tab::YouTubeMusic => view_ytm_tab(app, accent),
        Tab::Search => crate::features::library::search_page(app, accent),
        Tab::Settings => settings::view_settings(app),
    };
    let body = crate::motion::page("page", order as u64, order, t.surface, body);

    let full_bleed = match shown {
        Tab::Library => {
            (app.library_mode == crate::LibraryMode::Albums && app.album_detail_open)
                || (app.library_mode == crate::LibraryMode::Artists && app.artist_detail_open)
        }
        Tab::Playlists => app.playlist_detail_open,
        _ => false,
    };
    let content = column![
        space::vertical().height(2),
        if full_bleed || shown == Tab::Search {
            Element::from(
                container(body)
                    .padding(if full_bleed {
                        Padding::ZERO
                    } else {
                        Padding {
                            top: 0.0,
                            right: 16.0,
                            bottom: 0.0,
                            left: 16.0,
                        }
                    })
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
        } else {
            column![
                crate::motion::page(
                    "page-header",
                    header_order as u64,
                    header_order,
                    t.surface,
                    container(library::view_header(app)).padding(Padding {
                        top: 12.0,
                        right: 16.0,
                        bottom: 0.0,
                        left: 16.0,
                    }),
                ),
                container(body)
                    .padding(Padding {
                        top: 0.0,
                        right: 16.0,
                        bottom: 14.0,
                        left: 16.0,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill),
            ]
            .spacing(12)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        },
    ]
    .width(Length::Fill)
    .height(Length::Fill);

    let main_col: Element<'_, Message> = container(content)
        .padding(Padding {
            top: 0.0,
            right: 12.0,
            bottom: 0.0,
            left: 12.0,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into();

    let mut workspace_rows: Vec<Element<'_, Message>> = Vec::with_capacity(4);
    if app.settings.show_titlebar {
        workspace_rows.push(shell::titlebar::title_strip());
    }
    workspace_rows.push(shell::topbar::view_topbar(app));
    workspace_rows.push(main_col);
    workspace_rows.push(shell::player_bar::view_transport(app, accent));

    let workspace = container(
        column(workspace_rows)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(|_t| {
        let t = theme::t();
        container::Style {
            background: Some(Background::Color(t.surface)),
            border: Border {
                color: t.outline_variant,
                width: 1.0,
                radius: 0.0.into(),
            },
            text_color: Some(t.on_surface),
            ..Default::default()
        }
    });

    let workspace: Element<'_, Message> =
        fullscreen::view(app, workspace.into(), t.media_primary);
    let workspace = popups::overlay(app, workspace, accent);
    let mut layers: Vec<Element<'_, Message>> = vec![
        workspace,
        shell::titlebar::resize_handles(app.settings.show_titlebar),
    ];
    if app.add_music_menu_open {
        let menu = flyout_menu(
            vec![
                ("Scan folder", false, Message::PickFolders),
                ("Scan files", false, Message::PickFiles),
            ],
            190.0,
        );
        layers.push(opaque(
            mouse_area(space::horizontal().width(Length::Fill).height(Length::Fill))
                .on_press(Message::ToggleAddMusicMenu),
        ));
        layers.push(
            container(menu)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::End)
                .padding(Padding {
                    top: shell::topbar::TOPBAR_HEIGHT
                        + if app.settings.show_titlebar {
                            shell::titlebar::TITLEBAR_HEIGHT
                        } else {
                            0.0
                        },
                    right: 142.0,
                    bottom: 0.0,
                    left: 0.0,
                })
                .into(),
        );
    }
    if app.show_shortcuts_modal {
        layers.push(shortcuts_modal::view_shortcuts_modal());
    }
    if app.create_playlist_open {
        layers.push(dialogs::create_playlist_modal(app));
    }
    if let Some(remote) = &app.remote_import {
        layers.push(dialogs::remote_import_modal(remote));
    }
    if let Some(draft) = &app.smart_draft {
        layers.push(smart_modal::smart_editor_modal(app.window_size, draft));
    }
    if let Some(draft) = &app.tag_draft {
        match (&app.cover_picker, &app.lyric_picker) {
            (Some(picker), _) => layers.push(cover_picker::cover_picker_modal(app, picker)),
            (None, Some(picker)) => layers.push(lyric_picker::lyric_picker_modal(app, picker)),
            (None, None) => layers.push(tag_editor::tag_editor_modal(app, draft)),
        }
    }
    if let Some(batch) = &app.lyrics_batch
        && !batch.minimized
    {
        layers.push(lyrics_batch::lyrics_batch_modal(app, batch));
    }
    if let Some(d) = &app.confirm {
        layers.push(dialogs::confirm_view(d));
    }
    if app.bg_prompt {
        layers.push(dialogs::background_prompt(app.bg_remember));
    }
    if app.deleting_albums {
        let turn = if app.animations_enabled() {
            (app.anim_phase * 1.4).fract() as f32
        } else {
            0.0
        };
        layers.push(dialogs::deleting_overlay(turn));
    }
    if let Some(menu) = &app.context_menu {
        layers.push(context_menu::view(app, menu));
    }
    if app.hovered_files > 0 {
        layers.push(view_drop_overlay(accent));
    }
    if let Some(t) = toasts::layer(app) {
        layers.push(t);
    }
    if let Some(recap) = app.recap_overlay_view() {
        layers.push(recap);
    }
    stack(layers)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
