use iced::widget::text::Wrapping;
use iced::widget::{column, container, responsive, row, space, text, tooltip};
use iced::{Alignment, Background, Color, Element, Length};

use crate::theme::bold;
use crate::media::covers::render_cover;
use crate::motion::button;
use crate::{App, Message, Tab, format_mm_ss, theme, ui};
use crate::features::library as pages;

pub(crate) fn view_transport(app: &App, accent: Color) -> Element<'_, Message> {
    let t = theme::t();
    let body = container(responsive(move |size| {
        build_transport_row(app, accent, size.width)
    }))
    .width(Length::Fill)
    .height(Length::Fixed(94.0));

    container(column![
        container(space::horizontal())
            .width(Length::Fill)
            .height(1)
            .style(theme::fill_style(t.outline_subtle)),
        body,
    ])
    .width(Length::Fill)
    .style(|_t| container::Style {
        background: Some(Background::Color(theme::t().surface_container)),
        ..Default::default()
    })
    .into()
}

fn build_transport_row(app: &App, accent: Color, width: f32) -> Element<'_, Message> {
    let t = theme::t();
    let compact = width < 1100.0;
    let wide = width >= 1280.0;

    let (
        pad_h,
        bar_gap,
        btn_sz,
        icon_sz,
        play_sz,
        skip_icon_sz,
        skip_btn_sz,
        mode_icon_sz,
        mode_btn_sz,
        ctrl_gap,
        vol_w,
        right_gap,
        left_gap,
        cover_sz,
        ts_w,
    ) = if wide {
        (
            20,
            16,
            ui::dim::ICON_BTN,
            ui::dim::ICON_MD,
            48.0,
            30.0,
            42.0,
            22.0,
            38.0,
            10,
            104.0,
            4,
            12,
            52.0,
            42.0,
        )
    } else if compact {
        (
            12,
            10,
            ui::dim::ICON_BTN_SM,
            ui::dim::ICON_SM,
            44.0,
            26.0,
            38.0,
            20.0,
            34.0,
            6,
            64.0,
            2,
            8,
            46.0,
            34.0,
        )
    } else {
        (
            20, 14, 34.0, 17.0, 46.0, 28.0, 40.0, 21.0, 36.0, 8, 72.0, 3, 10, 50.0, 40.0,
        )
    };

    let usable = (width - pad_h as f32 * 2.0 - bar_gap as f32 * 2.0).max(400.0);
    // Keep the center transport column compact and dead-center while letting the left track info
    // expand into the full half-side width instead of leaving dead space.
    let center_w = if compact {
        (usable * 0.34).clamp(260.0, 360.0)
    } else {
        (usable * 0.38).clamp(360.0, 540.0)
    };
    let side_w = ((usable - center_w) * 0.5).max(160.0);
    let fit_w = (side_w - cover_sz - btn_sz - left_gap as f32 * 2.0 - 8.0).clamp(80.0, 560.0);

    let (title, artist, cover_path, liked_id, is_ytm) = match &app.current_track {
        Some(tr) => (
            tr.title().to_owned(),
            tr.artist().to_owned(),
            app.playable_cover(tr),
            tr.local_id().map(str::to_owned),
            tr.is_ytm(),
        ),
        None => (
            "No track loaded".to_owned(),
            "Select an album to begin".to_owned(),
            None,
            None,
            false,
        ),
    };

    let has_track = app.current_track.is_some();
    let max_dur = if has_track {
        app.duration_s.max(1.0)
    } else {
        0.0
    };
    let pos = if has_track {
        app.seeking_pos
            .unwrap_or(app.position_s)
            .clamp(0.0, max_dur)
    } else {
        0.0
    };

    let ytm_vid = app
        .current_track
        .as_ref()
        .and_then(|tr| tr.ytm_track())
        .map(|y| y.video_id.clone());
    let can_like_ytm = cfg!(feature = "youtube-music")
        && app.ytm_auth.signed_in
        && app.ytm_auth.needs_reauth.is_none()
        && ytm_vid.is_some();

    let (liked, like_msg) = if is_ytm {
        if can_like_ytm && let Some(vid) = ytm_vid {
            let ytm_liked = app.ytm.is_liked(&vid);
            (ytm_liked, Some(Message::Ytm(crate::YtmMsg::ToggleLike(vid))))
        } else {
            (false, None)
        }
    } else {
        let local_liked = liked_id
            .as_ref()
            .is_some_and(|id| app.liked_set.contains(id));
        (local_liked, liked_id.clone().map(Message::ToggleLike))
    };
    let heart_btn = ui::m3_tooltip(
        ui::icon_button_sized(
            if liked { "heartfilled" } else { "heart" },
            icon_sz,
            btn_sz,
            liked,
            liked.then_some(t.tertiary),
            like_msg,
        ),
        if liked {
            if is_ytm {
                "Remove from YouTube Music likes"
            } else {
                "Remove from favorites"
            }
        } else if is_ytm {
            "Like on YouTube Music"
        } else {
            "Add to favorites"
        },
        tooltip::Position::Top,
    );

    let cover_btn = ui::m3_tooltip(
        button(render_cover(
            cover_path,
            cover_sz,
            t.radius.small,
            accent,
            &title,
        ))
        .padding(0)
        .style(|_t, st| {
            let hovered = matches!(st, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: hovered.then(|| {
                    iced::Background::Color(theme::with_alpha(theme::t().on_surface, 0.08))
                }),
                text_color: theme::t().on_surface,
                border: theme::rounded(theme::t().radius.small),
                ..Default::default()
            }
        })
        .on_press(Message::SelectTab(if app.active_tab == Tab::NowPlaying {
            app.previous_tab
        } else {
            Tab::NowPlaying
        })),
        if app.active_tab == Tab::NowPlaying {
            "Close full-screen player (F)"
        } else {
            "Open full-screen player (F)"
        },
        tooltip::Position::Top,
    );

    let left = {
        let cur_key = app
            .current_track
            .as_ref()
            .map(azurose_core::PlayableTrack::runtime_key);
        let ytm_status: Option<String> = if is_ytm {
            if app.ytm_resolving_key.as_deref() == cur_key && cur_key.is_some() {
                Some("YTM · Resolving…".to_owned())
            } else if app.is_buffering {
                Some("YTM · Buffering…".to_owned())
            } else if let Some((_, codec, abr, _)) = app
                .stream_info
                .as_ref()
                .filter(|(k, ..)| Some(&**k) == cur_key)
            {
                let c = codec.to_ascii_uppercase();
                if *abr > 0 {
                    Some(format!("YTM · {c} {abr}k"))
                } else {
                    Some(format!("YTM · {c}"))
                }
            } else {
                Some("YTM".to_owned())
            }
        } else {
            None
        };

        let artist_line: Element<'_, Message> = {
            let artist_btn: Element<'_, Message> = {
                let raw = button(
                    text(
                        pages::fit(
                            &artist,
                            if is_ytm {
                                (fit_w - 110.0).max(60.0)
                            } else {
                                fit_w
                            },
                            12.0,
                        )
                        .into_owned(),
                    )
                    .size(12)
                    .wrapping(Wrapping::None),
                )
                .padding(0)
                .style(ui::link_style(t.on_surface_variant))
                .on_press_maybe(
                    app.current_track
                        .as_ref()
                        .map(|_| Message::OpenCurrentArtist),
                );
                if app.current_track.is_some() {
                    ui::m3_tooltip(raw, format!("View artist: {artist}"), tooltip::Position::Top)
                } else {
                    raw.into()
                }
            };
            if let Some(status) = ytm_status {
                row![
                    artist_btn,
                    container(
                        text(status)
                            .size(10)
                            .font(bold())
                            .color(t.on_secondary_container)
                            .wrapping(Wrapping::None),
                    )
                    .padding([1, 6])
                    .style(|_t| {
                        let t = theme::t();
                        container::Style {
                            background: Some(Background::Color(t.secondary_container)),
                            border: theme::rounded(t.radius.extra_small),
                            ..Default::default()
                        }
                    }),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .into()
            } else {
                artist_btn
            }
        };

        let mut r = row![
            cover_btn,
            container(
                column![
                    text(pages::fit(&title, fit_w * 0.94, 14.0).into_owned())
                        .size(14)
                        .font(bold())
                        .color(t.on_surface)
                        .wrapping(Wrapping::None),
                    artist_line,
                ]
                .spacing(3)
                .width(Length::Shrink),
            )
            .max_width(fit_w)
            .clip(true),
        ]
        .spacing(left_gap)
        .align_y(Alignment::Center)
        .width(Length::Fill);

        if !is_ytm || can_like_ytm {
            r = r.push(heart_btn);
        }
        r
    };

    let play_btn = ui::m3_tooltip(
        ui::play_button(
            app.is_playing,
            play_sz,
            false,
            Some(Message::TogglePlayPause),
        ),
        if app.is_playing {
            "Pause (Space)"
        } else {
            "Play (Space)"
        },
        tooltip::Position::Top,
    );
    let repeat_tip = match app.repeat_mode {
        crate::playback::RepeatMode::Off => "Repeat: Off (Ctrl+R)",
        crate::playback::RepeatMode::All => "Repeat: Queue (Ctrl+R)",
        crate::playback::RepeatMode::One => "Repeat: Current track (Ctrl+R)",
    };
    let controls_row = row![
        ui::m3_tooltip(
            ui::icon_button_sized(
                "shuffle",
                mode_icon_sz,
                mode_btn_sz,
                app.shuffle,
                None,
                Some(Message::ToggleShuffle),
            ),
            if app.shuffle {
                "Shuffle: On (Ctrl+S)"
            } else {
                "Shuffle: Off (Ctrl+S)"
            },
            tooltip::Position::Top,
        ),
        ui::m3_tooltip(
            ui::icon_button_sized(
                "skipback",
                skip_icon_sz,
                skip_btn_sz,
                false,
                None,
                Some(Message::Previous),
            ),
            "Previous track (←)",
            tooltip::Position::Top,
        ),
        play_btn,
        ui::m3_tooltip(
            ui::icon_button_sized(
                "skipforward",
                skip_icon_sz,
                skip_btn_sz,
                false,
                None,
                Some(Message::Next),
            ),
            "Next track (→)",
            tooltip::Position::Top,
        ),
        ui::m3_tooltip(
            ui::icon_button_sized(
                app.repeat_mode.icon_name(),
                mode_icon_sz,
                mode_btn_sz,
                app.repeat_mode.is_active(),
                None,
                Some(Message::CycleRepeat),
            ),
            repeat_tip,
            tooltip::Position::Top,
        ),
    ]
    .spacing(ctrl_gap)
    .align_y(Alignment::Center);

    let seek_row = row![
        container(
            text(format_mm_ss(pos))
                .size(12)
                .color(t.on_surface_variant),
        )
        .width(Length::Fixed(ts_w))
        .align_x(Alignment::End),
        ui::seek_bar(
            pos,
            max_dur,
            false,
            20.0,
            12.0,
            Message::SeekDragging,
            has_track.then_some(Message::SeekCommit),
        ),
        container(
            text(format_mm_ss(app.duration_s))
                .size(12)
                .color(t.on_surface_variant),
        )
        .width(Length::Fixed(ts_w))
        .align_x(Alignment::Start),
    ]
    .spacing(if compact { 6 } else { 10 })
    .width(Length::Fill)
    .align_y(Alignment::Center);

    let center = container(
        column![controls_row, seek_row]
            .spacing(2)
            .align_x(Alignment::Center)
            .width(Length::Fill),
    )
    .width(Length::Fixed(center_w))
    .align_x(Alignment::Center);

    let mixerless_direct = app.direct_active && app.direct_mixer_control.is_none();
    let vol_label = volume_tooltip_label(app.volume, app.muted, mixerless_direct);
    let vol_icon = if app.muted || app.volume <= 0.001 {
        "volumex"
    } else if app.volume < 0.5 {
        "volume1"
    } else {
        "volume2"
    };
    let vol_slider = ui::m3_tooltip(
        container(ui::volume_slider(
            app.volume,
            app.muted,
            Message::VolumeDragging,
            Some(Message::VolumeCommit),
        ))
        .width(Length::Fixed(vol_w))
        .height(Length::Fixed(24.0))
        .align_y(Alignment::Center),
        vol_label,
        tooltip::Position::Top,
    );

    let add_to_pl: Element<'_, Message> = if is_ytm {
        ui::m3_tooltip(
            ui::icon_button_sized("listplus", icon_sz, btn_sz, false, None, None),
            "Local playlists only support local library tracks",
            tooltip::Position::Top,
        )
    } else {
        match &liked_id {
            Some(id) => {
                let in_playlist = app.in_any_playlist(id);
                let active = app.playlist_add_open || in_playlist;
                let active_col = (!app.playlist_add_open && in_playlist).then_some(t.primary);
                ui::m3_tooltip(
                    ui::icon_button_sized(
                        "listplus",
                        icon_sz,
                        btn_sz,
                        active,
                        active_col,
                        Some(Message::TogglePlaylistAddPanel),
                    ),
                    "Add to playlist",
                    tooltip::Position::Top,
                )
            }
            None => ui::m3_tooltip(
                ui::icon_button_sized("listplus", icon_sz, btn_sz, false, None, None),
                "Play a local track to add it to a playlist",
                tooltip::Position::Top,
            ),
        }
    };

    let toggle_tab = |tab: Tab| {
        Message::SelectTab(if app.active_tab == tab {
            app.previous_tab
        } else {
            tab
        })
    };

    let right = row![
        space::horizontal(),
        ui::m3_tooltip(
            ui::icon_button_sized(
                vol_icon,
                icon_sz,
                btn_sz,
                false,
                None,
                Some(Message::ToggleMute),
            ),
            if app.muted { "Unmute (M)" } else { "Mute (M)" },
            tooltip::Position::Top,
        ),
        vol_slider,
        container(space::horizontal())
            .width(1)
            .height(22)
            .style(theme::fill_style(t.outline_subtle)),
        add_to_pl,
        ui::m3_tooltip(
            ui::icon_button_sized(
                "listmusic",
                icon_sz,
                btn_sz,
                app.queue_open,
                None,
                Some(Message::ToggleQueuePanel),
            ),
            "Play queue",
            tooltip::Position::Top,
        ),
        ui::m3_tooltip(
            ui::icon_button_sized(
                "sliders",
                icon_sz,
                btn_sz,
                app.audio_open,
                None,
                Some(Message::ToggleAudioPanel),
            ),
            "Audio output, EQ & crossfade",
            tooltip::Position::Top,
        ),
        ui::m3_tooltip(
            ui::icon_button_sized(
                "miniplayer",
                icon_sz,
                btn_sz,
                false,
                None,
                Some(Message::ToggleMiniPlayer),
            ),
            "Mini player (Ctrl+M)",
            tooltip::Position::Top,
        ),
        ui::m3_tooltip(
            ui::icon_button_sized(
                "maximize2",
                icon_sz,
                btn_sz,
                app.active_tab == Tab::NowPlaying,
                None,
                Some(toggle_tab(Tab::NowPlaying)),
            ),
            "Full-screen player (F)",
            tooltip::Position::Top,
        ),
    ]
    .spacing(right_gap)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    row![left, center, right]
        .spacing(bar_gap)
        .padding([8, pad_h])
        .align_y(Alignment::Center)
        .into()
}

fn volume_tooltip_label(volume: f64, muted: bool, mixerless_direct: bool) -> String {
    if mixerless_direct {
        return if muted {
            "Muted".to_owned()
        } else {
            "100% · DAC".to_owned()
        };
    }
    let clamped = volume.clamp(0.0, 1.0);
    let pct = (clamped * 100.0).round() as u8;
    if muted {
        format!("Muted · {pct}%")
    } else {
        format!("{pct}%")
    }
}
