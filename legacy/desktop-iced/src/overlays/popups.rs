//! The popups of the player bar: the queue (current track, what plays next), quick add to a
//! playlist, and the sound popup (output, equalizer, ReplayGain, crossfade). They sit above the
//! bar at its right edge.

use iced::widget::{
    column, container, mouse_area, opaque, row, scrollable, space, stack, text, tooltip,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Vector};

use crate::app::ReplayGainChoice;
use crate::media::covers::render_cover;
use crate::motion::button;
use crate::features::library::{fit, fit_owned};
use crate::ui::smooth_scroll::smooth;
use crate::{App, Message, theme, ui};

const WIDTH: f32 = 320.0;
/// The sound popup's one width.
const SOUND_WIDTH: f32 = 380.0;
/// Upcoming queue rows built at most (popup and full screen): large playlists can hold many tracks.
pub const QUEUE_ROWS: usize = 50;

fn frame_style(_t: &iced::Theme) -> container::Style {
    let t = theme::t();
    container::Style {
        background: Some(Background::Color(t.surface_container_high)),
        border: theme::rounded(t.radius.large),
        shadow: Shadow {
            color: theme::with_alpha(t.shadow, 0.5),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        },
        ..Default::default()
    }
}

fn small_label<'a>(label: &'a str, color: Color) -> Element<'a, Message> {
    text(label)
        .size(12.0)
        .font(theme::bold())
        .color(color)
        .into()
}

/// Adds whichever popup is open over the window. A click outside closes it.
pub fn overlay<'a>(
    app: &'a App,
    base: Element<'a, Message>,
    accent: Color,
) -> Element<'a, Message> {
    if !(app.queue_open || app.audio_open || app.playlist_add_open) {
        return stack![base].width(Length::Fill).height(Length::Fill).into();
    }
    let bg = theme::t().surface_container_high;
    let (popup, close, right): (Element<'a, Message>, Message, f32) = if app.queue_open {
        (
            crate::motion::enter(
                "queue",
                crate::motion::popup_open(bg),
                queue_popup(app, accent),
            ),
            Message::ToggleQueuePanel,
            32.0,
        )
    } else if app.playlist_add_open {
        (
            crate::motion::enter(
                "playlist-add",
                crate::motion::popup_open(bg),
                playlist_add_popup(app, accent),
            ),
            Message::TogglePlaylistAddPanel,
            112.0,
        )
    } else {
        (
            crate::motion::enter(
                "audio",
                crate::motion::popup_open(bg),
                audio_popup(app, accent),
            ),
            Message::ToggleAudioPanel,
            16.0,
        )
    };
    let dismiss = opaque(
        mouse_area(space::horizontal().width(Length::Fill).height(Length::Fill)).on_press(close),
    );
    let fs_audio = app.audio_open && app.active_tab == crate::Tab::NowPlaying;
    // Above the player bar at the right (or top-right under the Full-Screen header audio icon).
    let placed = container(opaque(popup))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::End)
        .align_y(if fs_audio {
            Alignment::Start
        } else {
            Alignment::End
        })
        .padding(if fs_audio {
            Padding {
                top: 66.0,
                right: 40.0,
                bottom: 24.0,
                left: 16.0,
            }
        } else {
            Padding {
                top: 48.0,
                right,
                bottom: 112.0,
                left: 16.0,
            }
        });
    stack![base, dismiss, placed]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn playlist_add_popup<'a>(app: &'a App, _accent: Color) -> Element<'a, Message> {
    let local_id = app
        .current_track
        .as_ref()
        .and_then(azurose_core::PlayableTrack::local_id);
    let head = row![
        text("Add to playlist")
            .size(13)
            .font(theme::bold())
            .color(theme::t().on_surface),
    ]
    .push(space::horizontal())
    .push(ui::icon_button_sized(
        "x",
        16.0,
        30.0,
        false,
        None,
        Some(Message::TogglePlaylistAddPanel),
    ))
    .spacing(10)
    .align_y(Alignment::Center)
    .padding([10, 14]);

    let mut list = column![].spacing(2.0);
    if app.collections.playlists.is_empty() {
        list = list.push(
            container(
                text("No playlists yet")
                    .size(12.0)
                    .color(theme::t().on_surface_variant),
            )
            .padding(24)
            .width(Length::Fill)
            .align_x(Alignment::Center),
        );
    } else {
        for p in &app.collections.playlists {
            let has_track = local_id.is_some_and(|tid| p.track_ids.iter().any(|id| id == tid));
            let row_btn = button(
                row![
                    crate::ui::icons::icon(
                        if has_track { "checksquare" } else { "square" },
                        16.0,
                        if has_track {
                            theme::t().on_secondary_container
                        } else {
                            theme::t().on_surface_variant
                        },
                    ),
                    text(fit(&p.name, 190.0, 13.0).into_owned())
                        .size(13)
                        .font(if has_track {
                            theme::bold()
                        } else {
                            iced::Font::DEFAULT
                        })
                        .color(if has_track {
                            theme::t().on_secondary_container
                        } else {
                            theme::t().on_surface
                        })
                        .width(Length::Fill)
                        .wrapping(iced::widget::text::Wrapping::None),
                    text(format!("{}", p.track_ids.len()))
                        .size(12.0)
                        .color(if has_track {
                            theme::t().on_secondary_container
                        } else {
                            theme::t().on_surface_variant
                        }),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([9.0, 10.0])
            .style(ui::nav_item_style(has_track))
            .on_press_maybe(local_id.map(|id| Message::TogglePlaylistTracks {
                playlist_id: p.id,
                track_ids: vec![id.to_owned()],
            }));
            list = list.push(row_btn);
        }
    }

    let footer = button(
        row![
            crate::ui::icons::icon("plus", 16.0, theme::t().primary),
            text("New playlist")
                .size(13.0)
                .font(theme::bold())
                .color(theme::t().primary),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([10, 14])
    .style(|_t, st| {
        let t = theme::t();
        button::Style {
            background: Some(Background::Color(
                if matches!(st, button::Status::Hovered | button::Status::Pressed) {
                    theme::with_alpha(t.primary, 0.08)
                } else {
                    Color::TRANSPARENT
                },
            )),
            text_color: t.primary,
            // The foot of the rounded panel: its hover fill follows the corners
            border: Border {
                radius: iced::border::bottom(t.radius.large),
                ..Border::default()
            },
            ..Default::default()
        }
    })
    .on_press(Message::ToggleCreatePlaylist(true));

    let max_h = (app.window_size.height - 170.0)
        .min(app.window_size.height * 0.55)
        .clamp(200.0, 420.0);

    let mut content = column![head];
    if let Some(t) = &app.current_track {
        content = content.push(
            container(
                text(fit(t.title(), 260.0, 12.0).into_owned())
                    .size(12)
                    .color(theme::t().on_surface_variant)
                    .wrapping(iced::widget::text::Wrapping::None),
            )
            .padding(Padding {
                top: 0.0,
                right: 14.0,
                bottom: 8.0,
                left: 14.0,
            })
            .width(Length::Fill),
        );
    }
    content = content
        .push(ui::divider())
        .push(smooth(
            scrollable(container(list).padding(Padding {
                top: 6.0,
                right: 8.0,
                bottom: 6.0,
                left: 8.0,
            }))
            .height(Length::Shrink)
            .style(theme::scroll_style),
        ))
        .push(ui::divider())
        .push(footer);

    container(content)
        .width(300.0)
        .height(Length::Shrink)
        .max_height(max_h)
        .style(frame_style)
        .into()
}

fn queue_row<'a>(
    app: &'a App,
    i: usize,
    accent: Color,
    current: bool,
    by_hand: bool,
) -> Element<'a, Message> {
    let t = &app.queue_tracks[i];
    let cover = app.playable_cover(t);
    let mut body_row = row![].spacing(10).align_y(Alignment::Center);
    if !current {
        body_row = body_row.push(
            container(
                text(format!("{}", i + 1))
                    .size(11)
                    .color(theme::t().on_surface_variant),
            )
            .width(20)
            .align_x(Alignment::Center),
        );
    }
    let title_size = if current { 14 } else { 13 };
    let mut body = body_row
        .push(render_cover(
            cover,
            32.0,
            theme::t().radius.small,
            accent,
            t.title(),
        ))
        .push(
            column![
                text(fit(t.title(), 186.0, title_size as f32).into_owned())
                    .size(title_size)
                    .font(if current {
                        theme::bold()
                    } else {
                        iced::Font::DEFAULT
                    })
                    .color(if current {
                        theme::t().on_secondary_container
                    } else {
                        theme::t().on_surface
                    })
                    .wrapping(iced::widget::text::Wrapping::None),
                text(fit_owned(t.artist().to_owned(), 196.0, 12.0))
                    .size(12.0)
                    .color(if current {
                        theme::t().on_secondary_container
                    } else {
                        theme::t().on_surface_variant
                    })
                    .wrapping(iced::widget::text::Wrapping::None),
            ]
            .spacing(2)
            .width(Length::Fill),
        );
    if !current && by_hand {
        body = body.push(
            container(space::horizontal())
                .width(4)
                .height(18)
                .style(|_t| container::Style {
                    background: Some(Background::Color(theme::t().primary)),
                    border: theme::rounded(theme::t().radius.full),
                    ..Default::default()
                }),
        );
    }
    let main = button(body)
        .width(Length::Fill)
        .padding([8, 12])
        .style(ui::nav_item_style(current))
        .on_press(Message::JumpToQueueIndex(i));
    let row_el: Element<'a, Message> = if current {
        main.into()
    } else {
        row![
            main,
            ui::icon_button_sized(
                "x",
                14.0,
                28.0,
                false,
                None,
                Some(Message::RemoveQueueIndex(i)),
            ),
        ]
        .spacing(2)
        .align_y(Alignment::Center)
        .into()
    };
    if let Some(ytm) = t.ytm_track() {
        let ytm_menu = ytm.clone();
        crate::overlays::context_menu::trigger(row_el, move |pos| {
            Message::OpenYtmTrackMenu(ytm_menu.clone(), pos)
        })
    } else {
        row_el
    }
}

fn queue_popup<'a>(app: &'a App, accent: Color) -> Element<'a, Message> {
    let has_tracks = !app.queue_tracks.is_empty();
    let head = row![
        text("Queue")
            .size(13)
            .font(theme::bold())
            .color(theme::t().on_surface),
    ]
    .push(space::horizontal())
    .push(ui::text_button(
        "Clear all",
        None,
        has_tracks.then_some(Message::ClearQueue),
    ))
    .push(ui::icon_button_sized(
        "x",
        16.0,
        30.0,
        false,
        None,
        Some(Message::ToggleQueuePanel),
    ))
    .spacing(8)
    .align_y(Alignment::Center)
    .padding([8, 14]);

    let mut list = column![].spacing(2.0);
    if app.queue_tracks.is_empty() {
        list = list.push(
            container(
                text("The queue is empty")
                    .size(12)
                    .font(iced::Font {
                        style: iced::font::Style::Italic,
                        ..iced::Font::DEFAULT
                    })
                    .color(theme::t().on_surface_variant),
            )
            .padding(32)
            .width(Length::Fill)
            .align_x(Alignment::Center),
        );
    } else {
        if let Some(cur) = app.queue_index.filter(|&i| i < app.queue_tracks.len()) {
            list = list.push(section_band("Now playing", theme::t().primary));
            list = list.push(queue_row(app, cur, accent, true, false));
        }
        list = list.push(section_band("Up next", theme::t().on_surface_variant));
        let from = app
            .queue_index
            .map_or(0, |i| i + 1)
            .min(app.queue_tracks.len());
        // Only the next rows are built: large playlists can hold many tracks
        let to = (from + QUEUE_ROWS).min(app.queue_tracks.len());
        for i in from..to {
            list = list.push(queue_row(
                app,
                i,
                accent,
                false,
                i - from < app.queue_hand_len,
            ));
        }
        let rest = app.queue_tracks.len() - to;
        let end = if rest > 0 {
            format!("+{rest} more")
        } else {
            "End of queue".to_owned()
        };
        list = list.push(
            container(text(end).size(12.0).color(theme::t().on_surface_variant))
                .padding(16)
                .width(Length::Fill)
                .align_x(Alignment::Center),
        );
    }

    // As tall as its rows, fitting cleanly inside the available window height.
    let max_h = (app.window_size.height - 170.0)
        .min(app.window_size.height * 0.6)
        .clamp(220.0, 520.0);
    container(column![
        head,
        ui::divider(),
        smooth(
            scrollable(container(list).padding(Padding {
                top: 4.0,
                right: 8.0,
                bottom: 4.0,
                left: 8.0,
            }))
            .height(Length::Shrink)
            .style(theme::scroll_style)
        ),
    ])
    .width(WIDTH + 2.0)
    .height(Length::Shrink)
    .max_height(max_h)
    .style(frame_style)
    .into()
}

/// A queue section title on its own band.
fn section_band<'a>(label: &'a str, color: Color) -> Element<'a, Message> {
    container(small_label(label, color))
        .padding([8.0, 8.0])
        .width(Length::Fill)
        .into()
}

// ---------- Sound popup (the player bar's sound button flyout) ----------

/// Crossfade choices in seconds.
pub const CROSSFADE_CHOICES: [i32; 7] = [0, 2, 4, 6, 8, 10, 12];

fn effective_eq_enabled(saved: bool, direct_active: bool) -> bool {
    saved && !direct_active
}

/// ReplayGain is only locked off on a direct DAC without a hardware volume control; otherwise
/// direct mode applies it on the DAC's own control and the samples stay untouched.
fn effective_replay_gain(saved: ReplayGainChoice, locked: bool) -> ReplayGainChoice {
    if locked { ReplayGainChoice::Off } else { saved }
}

fn effective_crossfade_seconds(saved: i32, direct_active: bool) -> i32 {
    if direct_active { 0 } else { saved }
}

fn override_badge<'a>() -> Element<'a, Message> {
    ui::badge(
        "Bit-perfect override",
        theme::t().tertiary_container,
        theme::t().on_tertiary_container,
    )
}

/// A preset / compact cell: filled with M3 `secondary_container` when selected.
fn gain_style(
    selected: bool,
    disabled: bool,
) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_t, status| {
        let t = theme::t();
        let hovered =
            !disabled && matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if disabled {
                if selected {
                    t.disabled_container()
                } else {
                    Color::TRANSPARENT
                }
            } else if selected {
                if hovered {
                    t.state_layer(t.secondary_container, t.on_secondary_container, 0.08)
                } else {
                    t.secondary_container
                }
            } else if hovered {
                theme::with_alpha(t.on_surface, 0.08)
            } else {
                Color::TRANSPARENT
            })),
            text_color: if disabled {
                t.disabled_content()
            } else if selected {
                t.on_secondary_container
            } else {
                t.on_surface
            },
            border: theme::rounded(t.radius.small),
            ..Default::default()
        }
    }
}

fn gain_cell_owned<'a>(
    label: String,
    selected: bool,
    msg: Option<Message>,
) -> Element<'a, Message> {
    button(
        container(
            text(crate::features::settings::equalizer::profile_display_name(&label))
                .size(12.0)
                .font(if selected {
                    theme::bold()
                } else {
                    iced::Font::DEFAULT
                })
                .wrapping(text::Wrapping::None),
        )
        .width(Length::Fill)
        .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([9, 4])
    .style(gain_style(selected, msg.is_none()))
    .on_press_maybe(msg)
    .into()
}

/// A section title on its band, with dividers above and below.
fn header<'a>(label: &'a str, right: Option<Element<'a, Message>>) -> Element<'a, Message> {
    let right = right.unwrap_or_else(|| space::horizontal().width(Length::Shrink).into());
    column![
        ui::divider(),
        row![
            text(label)
                .size(12.0)
                .font(theme::bold())
                .color(theme::t().primary),
            space::horizontal(),
            right
        ]
        .align_y(Alignment::Center)
        .padding([8, 12]),
        ui::divider(),
    ]
    .into()
}

fn hint<'a>(
    s: impl Into<std::borrow::Cow<'a, str>>,
    color: Color,
    top: f32,
    bottom: f32,
) -> Element<'a, Message> {
    container(
        text(s.into())
            .size(12.0)
            .color(color)
            .wrapping(text::Wrapping::Word),
    )
    .padding(Padding {
        top,
        right: 12.0,
        bottom,
        left: 12.0,
    })
    .width(Length::Fill)
    .into()
}

fn ytm_quality_section<'a>(app: &'a App) -> Element<'a, Message> {
    let mut col = column![header("Stream quality", None)];
    let segments = azurose_core::YtmQuality::ALL
        .iter()
        .map(|&q| {
            (
                q.label().to_owned(),
                app.settings.ytm_quality == q,
                Some(Message::SetYtmQuality(q)),
            )
        })
        .collect();
    col = col.push(container(ui::segmented_buttons_compact(segments, true)).padding([10, 12]));
    col = col.push(
        container(
            text(app.settings.ytm_quality.description())
                .size(11.0)
                .color(theme::t().on_surface_variant),
        )
        .padding(Padding {
            top: 0.0,
            right: 12.0,
            bottom: 10.0,
            left: 12.0,
        }),
    );
    col.into()
}

/// The sound popup: one fixed width for everything (output, equalizer, ReplayGain, crossfade), so
/// nothing jumps between sections. The full equalizer editor lives in Settings.
fn audio_popup<'a>(app: &'a App, _accent: Color) -> Element<'a, Message> {
    let is_ytm = cfg!(feature = "youtube-music")
        && app
            .current_track
            .as_ref()
            .is_some_and(azurose_core::PlayableTrack::is_ytm);
    let mut body = column![
        output_section(app),
        eq_quick_section(app),
        replaygain_section(app),
    ]
    .padding(Padding::ZERO.top(6.0));
    if is_ytm {
        body = body.push(ytm_quality_section(app));
    }
    body = body.push(crossfade_section(app));
    let max_h = (app.window_size.height - 150.0).clamp(320.0, 700.0);
    container(smooth(
        scrollable(body)
            .height(Length::Shrink)
            .style(theme::scroll_style),
    ))
    .width(SOUND_WIDTH)
    .height(Length::Shrink)
    .max_height(max_h)
    .style(frame_style)
    .into()
}

/// The equalizer at a glance: on/off, the profile and its curve, the built-in presets, and the way
/// to the full editor.
fn eq_quick_section<'a>(app: &'a App) -> Element<'a, Message> {
    let saved_on = app.settings.eq_enabled;
    let on = effective_eq_enabled(saved_on, app.direct_active);
    let locked = app.direct_active;
    let profile = &app.settings.peq_profile;
    let switch = ui::switch_compact(on, (!locked).then_some(Message::SetEqEnabled(!saved_on)));
    let state_right: Element<'a, Message> = if locked {
        row![override_badge(), switch]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
    } else {
        switch
    };
    let mut col = column![header("Equalizer", Some(state_right))];
    if locked {
        let banner = if saved_on {
            format!(
                "Bypassed by bit-perfect (saved: on · {}).",
                crate::features::settings::equalizer::profile_display_name(&profile.name)
            )
        } else {
            "Bypassed: direct output plays the file as it is.".to_owned()
        };
        col = col.push(hint(banner, theme::t().tertiary, 8.0, 0.0));
    }

    let summary = text(format!(
        "{} filters · preamp {:+.1} dB",
        profile.bands.iter().filter(|b| b.enabled).count(),
        profile.effective_preamp_db()
    ))
    .size(12.0)
    .color(theme::t().on_surface_variant);
    let edit = ui::m3_tooltip(
        ui::surface_button(Some("sliders"), "Edit", false, Some(Message::OpenEqualizer)),
        "Open the full 32-band Parametric EQ editor in Settings",
        tooltip::Position::Top,
    );
    col = col.push(
        container(
            row![
                column![
                    text(crate::features::settings::equalizer::profile_display_name(&profile.name))
                        .size(14)
                        .font(theme::bold())
                        .color(if on {
                            theme::t().on_surface
                        } else {
                            theme::t().on_surface_variant
                        })
                        .wrapping(text::Wrapping::None),
                    summary,
                ]
                .spacing(2)
                .width(Length::Fill),
                edit,
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding(Padding {
            top: 10.0,
            right: 12.0,
            bottom: 6.0,
            left: 12.0,
        }),
    );
    col = col.push(
        container(crate::features::settings::equalizer::mini_graph(app, on))
            .padding([2, 12])
            .width(Length::Fill),
    );
    let presets = azurose_core::PeqProfile::builtin_presets();
    let mut grid = column![].spacing(4);
    for chunk in presets.chunks(3) {
        grid = grid.push(
            row(chunk.iter().map(|p| {
                let active = profile.name.eq_ignore_ascii_case(&p.name);
                gain_cell_owned(
                    crate::features::settings::equalizer::profile_display_name(&p.name),
                    active,
                    (!locked).then(|| Message::SelectPeqProfile(p.name.clone())),
                )
            }))
            .spacing(4),
        );
    }
    col = col.push(container(grid).padding(Padding {
        top: 6.0,
        right: 12.0,
        bottom: 10.0,
        left: 12.0,
    }));
    col.into()
}

fn crossfade_section<'a>(app: &'a App) -> Element<'a, Message> {
    let mut col = column![];
    let saved_cf = app.settings.crossfade_seconds;
    let cf = effective_crossfade_seconds(saved_cf, app.direct_active);
    col = col.push(header("Crossfade", app.direct_active.then(override_badge)));

    let segments = CROSSFADE_CHOICES
        .iter()
        .map(|&s| {
            let label = if s == 0 {
                "Off".to_owned()
            } else {
                format!("{s}s")
            };
            let msg = (!app.direct_active).then_some(Message::SetCrossfadeSeconds(s));
            (label, cf == s, msg)
        })
        .collect();
    col = col.push(
        container(ui::segmented_buttons_compact(segments, true)).padding([10, 12]),
    );

    let (cf_hint, cf_hint_color) = if app.direct_active {
        if saved_cf > 0 {
            (
                format!(
                    "Overridden by bit-perfect (saved: {saved_cf} s). Restored on a shared output."
                ),
                theme::t().tertiary,
            )
        } else {
            (
                "Locked off while direct output (bit-perfect) is active.".to_owned(),
                theme::t().on_surface_variant,
            )
        }
    } else if cf == 0 {
        (
            "Off: tracks follow each other without a gap.".to_owned(),
            theme::t().on_surface_variant,
        )
    } else {
        (
            format!("Tracks overlap for {cf} s. An album played in order stays gapless."),
            theme::t().on_surface_variant,
        )
    };
    col = col.push(hint(cf_hint, cf_hint_color, 2.0, 10.0));
    col.into()
}

fn device_row<'a>(d: &'a crate::controller::DeviceOption, selected: bool) -> Element<'a, Message> {
    let indicator: Element<'a, Message> = if selected {
        container(crate::ui::icons::icon(
            "check",
            14.0,
            theme::t().on_secondary_container,
        ))
        .width(18)
        .height(18)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
    } else {
        container(space::horizontal())
            .width(16)
            .height(16)
            .style(|_t| container::Style {
                border: Border {
                    color: theme::t().outline,
                    width: 1.5,
                    radius: 8.0.into(),
                },
                ..Default::default()
            })
            .into()
    };
    column![
        container(
            button(
                row![
                    container(indicator).width(20).align_x(Alignment::Center),
                    text(fit(&d.label, 234.0, 13.0))
                        .size(13)
                        .font(if selected {
                            theme::bold()
                        } else {
                            iced::Font {
                                weight: iced::font::Weight::Medium,
                                ..iced::Font::DEFAULT
                            }
                        })
                        .color(if selected {
                            theme::t().on_secondary_container
                        } else {
                            theme::t().on_surface
                        })
                        .wrapping(text::Wrapping::None),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([10, 12])
            .style(ui::nav_item_style(selected))
            .on_press(Message::SelectDevice(d.clone())),
        )
        .padding([2, 8]),
        ui::divider(),
    ]
    .into()
}

fn output_section<'a>(app: &'a App) -> Element<'a, Message> {
    let current = app.audio_device.as_str();
    let mut col = column![header("Shared output", None)];

    let shared: Vec<_> = app.devices.iter().filter(|d| !d.is_direct).collect();
    if shared.is_empty() {
        col = col.push(
            container(
                text("No devices found")
                    .size(12)
                    .font(iced::Font {
                        style: iced::font::Style::Italic,
                        ..iced::Font::DEFAULT
                    })
                    .color(theme::t().on_surface_variant),
            )
            .padding([8, 12]),
        );
    } else {
        // At most 240 px of shared devices, the rest scrolls.
        let list = column(shared.into_iter().map(|d| device_row(d, d.id == current)));
        col =
            col.push(container(smooth(scrollable(list).height(Length::Shrink))).max_height(240.0));
    }

    let direct: Vec<_> = app.devices.iter().filter(|d| d.is_direct).collect();
    if !direct.is_empty() {
        col = col.push(header("Direct output · Bit-perfect", None));
        let mut rows = column![];
        for d in direct {
            rows = rows.push(device_row(d, d.id == current));
        }
        if app.bit_perfect_status.is_empty() && !app.direct_active {
            col = col.push(rows);
        } else {
            // The status and the explanatory lines stay hidden until the direct rows are hovered.
            let mut info = app.bit_perfect_status.clone();
            if app.direct_active {
                if !info.is_empty() {
                    info.push_str("\n\n");
                }
                info.push_str(
                    "The card is taken from PipeWire while selected. EQ, ReplayGain and crossfade are off.",
                );
                if !app.direct_volume_hint.is_empty() {
                    info.push_str("\n\n");
                    info.push_str(&app.direct_volume_hint);
                }
            }
            // Sample formats and mixer control names: shown as the hardware spells them.
            col = col.push(ui::m3_tooltip(rows, info, tooltip::Position::Top));
        }
    }

    col.into()
}

fn replaygain_section<'a>(app: &'a App) -> Element<'a, Message> {
    let mut col = column![];
    let saved_rg = ReplayGainChoice::parse(&app.settings.replay_gain);
    let rg_locked = app.direct_active && app.direct_mixer_control.is_none();
    let rg = effective_replay_gain(saved_rg, rg_locked);
    col = col.push(header("ReplayGain", rg_locked.then(override_badge)));
    let rg_row = container(ui::segmented_buttons(
        vec![
            (
                "Off".to_owned(),
                rg == ReplayGainChoice::Off,
                (!rg_locked).then_some(Message::SelectReplayGain(ReplayGainChoice::Off)),
            ),
            (
                "Track".to_owned(),
                rg == ReplayGainChoice::Track,
                (!rg_locked).then_some(Message::SelectReplayGain(ReplayGainChoice::Track)),
            ),
            (
                "Album".to_owned(),
                rg == ReplayGainChoice::Album,
                (!rg_locked).then_some(Message::SelectReplayGain(ReplayGainChoice::Album)),
            ),
        ],
        true,
    ))
    .padding([10, 12]);
    let rg_hint = if rg_locked {
        if saved_rg != ReplayGainChoice::Off {
            format!(
                "Overridden by bit-perfect (saved: {}). Restored when switching back to a shared output.",
                saved_rg.as_str()
            )
        } else {
            "Locked off: this direct DAC has no hardware volume control to apply it on.".to_owned()
        }
    } else if app.direct_active && rg != ReplayGainChoice::Off {
        format!(
            "{}: applied on the DAC's hardware volume, so the output stays bit-perfect. Gain changes at a gapless track boundary can land a moment early.",
            rg.as_str()
        )
    } else {
        match rg {
            ReplayGainChoice::Track => {
                "Track: every song at the same loudness. Best for shuffle.".to_owned()
            }
            ReplayGainChoice::Album => {
                "Album: each album at the same loudness, its own dynamics kept.".to_owned()
            }
            ReplayGainChoice::Off => {
                "Off: files play as mastered. Track / album even out loudness using ReplayGain tags."
                    .to_owned()
            }
        }
    };
    col = col.push(ui::m3_tooltip(rg_row, rg_hint, tooltip::Position::Top));
    if rg_locked {
        if saved_rg != ReplayGainChoice::Off {
            col = col.push(hint(
                format!("Overridden by bit-perfect (saved: {}).", saved_rg.as_str()),
                theme::t().tertiary,
                2.0,
                8.0,
            ));
        } else {
            col = col.push(hint(
                "Locked off: this direct DAC has no hardware volume control.",
                theme::t().on_surface_variant,
                2.0,
                8.0,
            ));
        }
    }
    col.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_dsp_state_overrides_to_off_only_while_direct_is_active() {
        // `effective_replay_gain`'s flag means "direct DAC without a hardware control".
        assert!(effective_eq_enabled(true, false));
        assert!(!effective_eq_enabled(false, false));
        assert!(!effective_eq_enabled(true, true));
        assert!(!effective_eq_enabled(false, true));

        assert_eq!(
            effective_replay_gain(ReplayGainChoice::Track, false),
            ReplayGainChoice::Track
        );
        assert_eq!(
            effective_replay_gain(ReplayGainChoice::Album, false),
            ReplayGainChoice::Album
        );
        assert_eq!(
            effective_replay_gain(ReplayGainChoice::Track, true),
            ReplayGainChoice::Off
        );
        assert_eq!(
            effective_replay_gain(ReplayGainChoice::Album, true),
            ReplayGainChoice::Off
        );

        assert_eq!(effective_crossfade_seconds(6, false), 6);
        assert_eq!(effective_crossfade_seconds(6, true), 0);
        assert_eq!(effective_crossfade_seconds(0, true), 0);
    }
}
