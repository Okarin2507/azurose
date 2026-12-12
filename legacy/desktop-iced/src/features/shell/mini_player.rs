use iced::widget::canvas::{self, Canvas};
use iced::widget::text::Wrapping;
use iced::widget::{column, container, mouse_area, row, space, text, tooltip};
use iced::{Alignment, Background, Color, Element, Length, Point, Rectangle, Renderer, Theme};

use crate::theme::bold;
use crate::media::covers::render_cover;
use crate::{App, Message, format_mm_ss, theme, ui};
use crate::features::library as pages;

struct MiniDiscCanvas {
    phase: f32,
    playing: bool,
    accent: Color,
}

impl<M> canvas::Program<M> for MiniDiscCanvas {
    type State = ();

    fn draw(
        &self,
        _s: &(),
        renderer: &Renderer,
        _t: &Theme,
        bounds: Rectangle,
        _c: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let t = theme::t();
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let c = Point::new(bounds.width * 0.5, bounds.height * 0.5);
        let r = bounds.width.min(bounds.height) * 0.45;
        frame.fill(
            &canvas::Path::circle(c, r),
            canvas::Fill::from(t.surface_container_high),
        );
        frame.stroke(
            &canvas::Path::circle(c, r),
            canvas::Stroke::default()
                .with_width(1.2)
                .with_color(t.outline_variant),
        );
        frame.stroke(
            &canvas::Path::circle(c, r * 0.68),
            canvas::Stroke::default()
                .with_width(0.8)
                .with_color(theme::with_alpha(t.on_surface, 0.10)),
        );
        frame.stroke(
            &canvas::Path::circle(c, r * 0.48),
            canvas::Stroke::default()
                .with_width(0.8)
                .with_color(theme::with_alpha(t.on_surface, 0.08)),
        );
        let angle = if self.playing { self.phase * 2.4 } else { 0.35 };
        let marker_end = Point::new(
            c.x + angle.cos() * (r * 0.84),
            c.y + angle.sin() * (r * 0.84),
        );
        let marker_start = Point::new(
            c.x + angle.cos() * (r * 0.42),
            c.y + angle.sin() * (r * 0.42),
        );
        frame.stroke(
            &canvas::Path::line(marker_start, marker_end),
            canvas::Stroke::default()
                .with_width(1.6)
                .with_color(theme::with_alpha(self.accent, 0.75)),
        );
        frame.fill(
            &canvas::Path::circle(c, r * 0.24),
            canvas::Fill::from(theme::with_alpha(self.accent, 0.85)),
        );
        frame.fill(
            &canvas::Path::circle(c, 3.0),
            canvas::Fill::from(t.surface),
        );
        vec![frame.into_geometry()]
    }
}

fn mini_marquee(s: &str, max_w: f32, font_px: f32, hovered: bool, phase: f32) -> String {
    let total_w: f32 = s.chars().map(|c| pages::char_width_px(c, font_px)).sum();
    if total_w <= max_w || !hovered {
        return pages::fit(s, max_w, font_px).into_owned();
    }
    let chars: Vec<char> = s.chars().collect();
    let mut suffix_w = 0.0;
    let mut suffix_start = chars.len();
    while suffix_start > 0 {
        let w = pages::char_width_px(chars[suffix_start - 1], font_px);
        if suffix_w + w > max_w {
            break;
        }
        suffix_w += w;
        suffix_start -= 1;
    }
    let overflow = suffix_start.max(1);
    let pause_s = 0.8_f32;
    let pan_s = (overflow as f32) * 0.22;
    let cycle = pause_s + pan_s + pause_s;
    let t = phase % cycle;
    let offset = if t < pause_s {
        0
    } else if t < pause_s + pan_s {
        (((t - pause_s) / pan_s) * overflow as f32).round() as usize
    } else {
        overflow
    };
    let mut acc = 0.0;
    chars
        .into_iter()
        .skip(offset.min(overflow))
        .take_while(|&ch| {
            let w = pages::char_width_px(ch, font_px);
            if acc + w <= max_w || acc == 0.0 {
                acc += w;
                true
            } else {
                false
            }
        })
        .collect()
}

pub fn render_mini_player(app: &App) -> Element<'_, Message> {
    let t = theme::t();
    let accent = t.primary;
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

    let (title, artist, cover_path, is_liked, is_ytm) = match &app.current_track {
        Some(tr) => (
            tr.title().to_owned(),
            tr.artist().to_owned(),
            app.playable_cover(tr),
            tr.local_id().map(str::to_owned),
            tr.is_ytm(),
        ),
        None => (
            "No track loaded".to_owned(),
            "Azurose Mini".to_owned(),
            None,
            None,
            false,
        ),
    };

    let liked = is_liked
        .as_ref()
        .is_some_and(|tid| app.liked_set.contains(tid));

    let cover_inner: Element<'_, Message> = if cover_path.is_some() {
        render_cover(cover_path, 82.0, t.radius.small, accent, &title)
    } else {
        Canvas::new(MiniDiscCanvas {
            phase: app.anim_phase as f32,
            playing: app.is_playing && app.animations_enabled(),
            accent,
        })
        .width(82)
        .height(82)
        .into()
    };
    let cover_el = container(cover_inner)
        .width(86)
        .height(86)
        .padding(2)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(|_t| {
            let t = theme::t();
            container::Style {
                background: Some(Background::Color(t.surface_container_high)),
                border: theme::rounded(t.radius.small),
                ..Default::default()
            }
        });

    let ytm_vid = app
        .current_track
        .as_ref()
        .and_then(|tr| tr.ytm_track())
        .map(|y| y.video_id.clone());
    let can_like_ytm = cfg!(feature = "youtube-music")
        && app.ytm_auth.signed_in
        && app.ytm_auth.needs_reauth.is_none()
        && ytm_vid.is_some();

    let marquee_on = app.mini_hovered && app.animations_enabled();
    let mut mini_right_btns = row![].spacing(2);
    if !is_ytm {
        mini_right_btns = mini_right_btns.push(ui::m3_tooltip(
            ui::icon_button_sized(
                if liked { "heartfilled" } else { "heart" },
                15.0,
                28.0,
                liked,
                liked.then_some(t.tertiary),
                is_liked.map(Message::ToggleLike),
            ),
            if liked {
                "Remove from favorites"
            } else {
                "Add to favorites"
            },
            tooltip::Position::Top,
        ));
    } else if can_like_ytm && let Some(vid) = ytm_vid {
        let ytm_liked = app.ytm.is_liked(&vid);
        mini_right_btns = mini_right_btns.push(ui::m3_tooltip(
            ui::icon_button_sized(
                if ytm_liked { "heartfilled" } else { "heart" },
                15.0,
                28.0,
                ytm_liked,
                ytm_liked.then_some(t.tertiary),
                Some(Message::Ytm(crate::YtmMsg::ToggleLike(vid))),
            ),
            if ytm_liked {
                "Remove from YouTube Music likes"
            } else {
                "Like on YouTube Music"
            },
            tooltip::Position::Top,
        ));
    }
    mini_right_btns = mini_right_btns.push(ui::m3_tooltip(
        ui::icon_button_sized(
            "maximize2",
            14.0,
            28.0,
            false,
            None,
            Some(Message::CloseMiniPlayerToMain),
        ),
        "Return to main window (Ctrl+M)",
        tooltip::Position::Top,
    ));

    let top_row = row![
        column![
            text(mini_marquee(
                &title,
                186.0,
                13.0,
                marquee_on,
                app.mini_marquee_phase
            ))
            .size(13)
            .font(bold())
            .color(t.on_surface)
            .wrapping(Wrapping::None),
            text(mini_marquee(
                &artist,
                186.0,
                11.0,
                marquee_on,
                app.mini_marquee_phase
            ))
            .size(11)
            .color(t.on_surface_variant)
            .wrapping(Wrapping::None),
        ]
        .spacing(2)
        .width(Length::Fill),
        mini_right_btns,
    ]
    .spacing(8)
    .align_y(Alignment::Start);

    let controls_row = row![
        space::horizontal(),
        ui::m3_tooltip(
            ui::icon_button_sized(
                "shuffle",
                17.0,
                ui::dim::ICON_BTN_SM,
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
                21.0,
                ui::dim::ICON_BTN_SM,
                false,
                None,
                Some(Message::Previous),
            ),
            "Previous (←)",
            tooltip::Position::Top,
        ),
        ui::m3_tooltip(
            ui::play_button(app.is_playing, 38.0, false, Some(Message::TogglePlayPause)),
            if app.is_playing {
                "Pause (Space)"
            } else {
                "Play (Space)"
            },
            tooltip::Position::Top,
        ),
        ui::m3_tooltip(
            ui::icon_button_sized(
                "skipforward",
                21.0,
                ui::dim::ICON_BTN_SM,
                false,
                None,
                Some(Message::Next),
            ),
            "Next (→)",
            tooltip::Position::Top,
        ),
        ui::m3_tooltip(
            ui::icon_button_sized(
                app.repeat_mode.icon_name(),
                17.0,
                ui::dim::ICON_BTN_SM,
                app.repeat_mode.is_active(),
                None,
                Some(Message::CycleRepeat),
            ),
            match app.repeat_mode {
                crate::playback::RepeatMode::Off => "Repeat: Off (Ctrl+R)",
                crate::playback::RepeatMode::All => "Repeat: Queue (Ctrl+R)",
                crate::playback::RepeatMode::One => "Repeat: Track (Ctrl+R)",
            },
            tooltip::Position::Top,
        ),
        space::horizontal(),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let seek_row = row![
        container(text(format_mm_ss(pos)).size(11).color(t.on_surface_variant)).width(36),
        ui::seek_bar(
            pos,
            max_dur,
            false,
            16.0,
            10.0,
            Message::SeekDragging,
            has_track.then_some(Message::SeekCommit),
        ),
        container(
            text(format_mm_ss(app.duration_s))
                .size(11)
                .color(t.on_surface_variant)
        )
        .width(36)
        .align_x(Alignment::End),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let card = container(
        row![
            cover_el,
            column![
                top_row,
                space::vertical(),
                controls_row,
                seek_row
            ]
            .spacing(2)
            .width(Length::Fill)
            .height(Length::Fill),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding(12)
    .width(Length::Fill)
    .height(Length::Fill)
    .style(|_t| {
        let t = theme::t();
        container::Style {
            background: Some(Background::Color(t.surface_container)),
            border: theme::rounded(0.0),
            text_color: Some(t.on_surface),
            ..Default::default()
        }
    });

    mouse_area(card)
        .on_press(Message::DragMiniWindow)
        .on_enter(Message::MiniHover(true))
        .on_exit(Message::MiniHover(false))
        .into()
}
