use iced::widget::{container, mouse_area, responsive, row, space, text, text_input, tooltip};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, mouse};

use crate::motion::button;
use crate::theme::bold;
use crate::ui::icons;
use crate::{App, LibraryMode, Message, Tab, motion, theme, ui};

/// Height of the top bar (the add-music menu opens right under it).
pub(crate) const TOPBAR_HEIGHT: f32 = 64.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fit {
    Full,
    IconButtons,
}

impl Fit {
    fn of(width: f32, ytm_visible: bool) -> Self {
        let threshold = if ytm_visible { 1140.0 } else { 1060.0 };
        if width < threshold {
            Fit::IconButtons
        } else {
            Fit::Full
        }
    }
}

/// Declarative top-level navigation entry. Centralizing tab metadata here keeps navigation
/// extensible for future features and plugins without hardcoding parallel index arrays.
struct NavTabSpec {
    label: &'static str,
    tooltip: &'static str,
    active: bool,
    msg: Message,
}

fn visible_nav_tabs(app: &App, shown: Tab) -> Vec<NavTabSpec> {
    let mut entries = vec![
        NavTabSpec {
            label: "Albums",
            tooltip: "Browse local albums",
            active: shown == Tab::Library && app.library_mode == LibraryMode::Albums,
            msg: Message::OpenLibraryMode(LibraryMode::Albums),
        },
        NavTabSpec {
            label: "Tracks",
            tooltip: "Browse all local tracks",
            active: shown == Tab::Library && app.library_mode == LibraryMode::Tracks,
            msg: Message::OpenLibraryMode(LibraryMode::Tracks),
        },
        NavTabSpec {
            label: "Artists",
            tooltip: "Browse local artists",
            active: shown == Tab::Library && app.library_mode == LibraryMode::Artists,
            msg: Message::OpenLibraryMode(LibraryMode::Artists),
        },
        NavTabSpec {
            label: "Playlists",
            tooltip: "Favorites, custom playlists, and smart playlists",
            active: shown == Tab::Playlists,
            msg: Message::OpenPlaylistsOverview,
        },
    ];
    if app.settings.listening_stats {
        entries.push(NavTabSpec {
            label: "Stats",
            tooltip: "Listening history, top charts, and recaps",
            active: shown == Tab::Stats,
            msg: Message::SelectTab(Tab::Stats),
        });
    }
    if cfg!(feature = "youtube-music") && app.settings.ytm_enabled {
        entries.push(NavTabSpec {
            label: "YouTube",
            tooltip: "Stream music & videos from YouTube Music",
            active: shown == Tab::YouTubeMusic,
            msg: Message::SelectTab(Tab::YouTubeMusic),
        });
    }
    entries
}

/// The app title: the Azurose mark and the app name. Opens the keyboard shortcuts manual.
fn brand<'a>() -> Element<'a, Message> {
    let t = theme::t();
    ui::m3_tooltip(
        button(
            row![
                icons::logo(26.0),
                text("Azurose")
                    .size(18)
                    .font(bold())
                    .color(t.on_surface),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding([8, 12])
        .style(|_t, st| {
            let t = theme::t();
            let hot = matches!(st, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(if hot {
                    theme::with_alpha(t.on_surface, 0.08)
                } else {
                    Color::TRANSPARENT
                })),
                text_color: t.on_surface,
                border: theme::rounded(t.radius.full),
                ..Default::default()
            }
        })
        .on_press(Message::ToggleShortcutsModal),
        "Keyboard shortcuts (?)",
        tooltip::Position::Bottom,
    )
}

fn nav_tab<'a>(spec: NavTabSpec) -> Element<'a, Message> {
    let active = spec.active;
    ui::m3_tooltip(
        button(
            container(text(spec.label).size(14).font(bold()))
                .height(Length::Fixed(38.0))
                .align_y(Alignment::Center),
        )
        .padding([0, 18])
        .style(move |_t, status| {
            let t = theme::t();
            let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(if active {
                    Color::TRANSPARENT
                } else if hot {
                    theme::with_alpha(t.on_surface, 0.08)
                } else {
                    Color::TRANSPARENT
                })),
                text_color: if active {
                    t.on_secondary_container
                } else if hot {
                    t.on_surface
                } else {
                    t.on_surface_variant
                },
                border: theme::rounded(t.radius.full),
                ..Default::default()
            }
        })
        .on_press(spec.msg),
        spec.tooltip,
        tooltip::Position::Bottom,
    )
}

/// Material 3 Search Bar (`height 40px`, `surface_container_high`, `radius.full`).
fn search_box(app: &App, width: f32) -> Element<'_, Message> {
    let t = theme::t();
    let shown = app.shown_tab();
    let search_active = shown == Tab::Search || !app.search_query.trim().is_empty();
    let placeholder = if width < 220.0 {
        "Search…"
    } else {
        "Search library… (Ctrl+F)"
    };
    let mut search_row = row![
        icons::icon(
            "search",
            18.0,
            if search_active {
                t.primary
            } else {
                t.on_surface_variant
            },
        ),
        text_input(placeholder, &app.search_query)
            .id(app.search_input_id.clone())
            .on_input(Message::SearchChanged)
            .size(14)
            .padding([6, 2])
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
    .spacing(8)
    .align_y(Alignment::Center);

    if !app.search_query.is_empty() {
        search_row = search_row.push(ui::m3_tooltip(
            ui::icon_button_sized(
                "x",
                15.0,
                26.0,
                false,
                None,
                Some(Message::ClearSearch),
            ),
            "Clear search",
            tooltip::Position::Bottom,
        ));
    }

    container(search_row)
        .padding([0, 14])
        .width(width)
        .height(Length::Fixed(40.0))
        .align_y(Alignment::Center)
        .style(move |_t| {
            let t = theme::t();
            container::Style {
                background: Some(Background::Color(t.surface_container_high)),
                border: Border {
                    color: if search_active {
                        t.primary
                    } else {
                        Color::TRANSPARENT
                    },
                    width: if search_active { 1.5 } else { 0.0 },
                    radius: t.radius.full.into(),
                },
                ..Default::default()
            }
        })
        .into()
}

pub(crate) fn view_topbar(app: &App) -> Element<'_, Message> {
    let t = theme::t();
    let shown = app.shown_tab();
    let ytm_visible = cfg!(feature = "youtube-music") && app.settings.ytm_enabled;
    let fit = Fit::of(app.window_size.width, ytm_visible);

    let nav_specs = visible_nav_tabs(app, shown);
    let active_tab = nav_specs.iter().position(|s| s.active);
    let marker = motion::Marker::Pill {
        color: t.secondary_container,
        radius: t.radius.full,
    };
    let tabs = row(nav_specs.into_iter().map(nav_tab))
        .spacing(4)
        .height(Length::Fill)
        .align_y(Alignment::Center);

    let left_nav = row![
        brand(),
        space::horizontal().width(8),
        motion::tab_indicator(active_tab, marker, tabs),
    ]
    .height(Length::Fill)
    .align_y(Alignment::Center);

    let add_music_btn: Element<'_, Message> = ui::m3_tooltip(
        if fit == Fit::IconButtons {
            ui::icon_button_sized(
                "folderplus",
                ui::dim::ICON_MD,
                ui::dim::BTN_H,
                app.add_music_menu_open,
                None,
                Some(Message::ToggleAddMusicMenu),
            )
        } else {
            ui::surface_button(
                Some("folderplus"),
                "Add music",
                app.add_music_menu_open,
                Some(Message::ToggleAddMusicMenu),
            )
        },
        "Scan local music folders or audio files",
        tooltip::Position::Bottom,
    );

    let settings_on = shown == Tab::Settings;
    let settings_btn: Element<'_, Message> = ui::m3_tooltip(
        if fit == Fit::IconButtons {
            ui::icon_button_sized(
                "settings",
                ui::dim::ICON_MD,
                ui::dim::BTN_H,
                settings_on,
                None,
                Some(Message::SelectTab(Tab::Settings)),
            )
        } else {
            ui::surface_button(
                Some("settings"),
                "Settings",
                settings_on,
                Some(Message::SelectTab(Tab::Settings)),
            )
        },
        "Settings, Equalizer & Keyboard shortcuts",
        tooltip::Position::Bottom,
    );

    let right_controls = row![add_music_btn, settings_btn]
        .spacing(8)
        .align_y(Alignment::Center);

    let drag = !app.settings.show_titlebar;
    let middle = responsive(move |size| {
        const GAP: f32 = 20.0;
        let field = (size.width - GAP).clamp(0.0, 290.0);
        let spacer = space::horizontal().width(Length::Fill).height(Length::Fill);
        let spacer: Element<'_, Message> = if drag {
            mouse_area(spacer)
                .interaction(mouse::Interaction::Grab)
                .on_press(Message::DragMainWindow)
                .into()
        } else {
            spacer.into()
        };
        row![spacer, search_box(app, field)]
            .height(Length::Fill)
            .align_y(Alignment::Center)
            .into()
    })
    .width(Length::Fill)
    .height(Length::Fill);

    container(
        row![left_nav, middle, right_controls]
            .spacing(12)
            .padding(Padding {
                top: 0.0,
                right: 20.0,
                bottom: 0.0,
                left: 16.0,
            })
            .height(Length::Fill)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(TOPBAR_HEIGHT)
    .style(|_t| container::Style {
        background: Some(Background::Color(theme::t().surface)),
        ..Default::default()
    })
    .into()
}
