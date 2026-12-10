use azurose_audio::{AudioPath, BitPerfectKind};
use iced::widget::{
    column, container, image, mouse_area, responsive, row, scrollable, space, stack, text,
    tooltip,
};
use iced::{
    Alignment, Background, Color, ContentFit, Element, Length, Padding, Shadow, Size, Vector,
};

use super::lyrics::{lyrics_body, thin_scroll_style};
use crate::motion::button;
use crate::ui::smooth_scroll::smooth;
use crate::{App, Message, format_mm_ss, motion, theme, ui};

/// Cover art over the artwork backdrop. The placeholder is drawn from media tokens so it stays
/// legible against the dark backdrop.
fn media_cover<'a>(
    handle: Option<&image::Handle>,
    size: f32,
    radius: f32,
    accent: Color,
    monogram: &str,
) -> Element<'a, Message> {
    if handle.is_some() {
        return crate::media::covers::render_cover(handle, size, radius, accent, monogram);
    }
    let ch: String = monogram
        .trim()
        .chars()
        .next()
        .unwrap_or('♪')
        .to_uppercase()
        .collect();
    container(
        text(ch)
            .size((size * 0.36).clamp(11.0, 46.0))
            .color(theme::with_alpha(accent, 0.72)),
    )
    .width(Length::Fixed(size))
    .height(Length::Fixed(size))
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .style(move |_t| container::Style {
        background: Some(Background::Color(theme::with_alpha(
            theme::t().on_media,
            0.10,
        ))),
        border: theme::rounded(radius),
        ..Default::default()
    })
    .into()
}

pub(super) fn content<'a>(app: &'a App, accent: Color) -> Element<'a, Message> {
    let fade = app.fs_blur_fade();
    let blur_layer = |h: &image::Handle, a: f32| -> Element<'a, Message> {
        image(h.clone())
            .content_fit(ContentFit::Cover)
            .width(Length::Fill)
            .height(Length::Fill)
            .opacity(a)
            .into()
    };
    let mut layers: Vec<Element<'a, Message>> = vec![
        container(space::horizontal())
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::fill_style(theme::t().media_surface))
            .into(),
    ];
    if fade < 1.0
        && let Some(prev) = &app.fs_blur_prev
    {
        let a = if app.fs_blur.is_some() {
            1.0
        } else {
            1.0 - fade
        };
        layers.push(blur_layer(prev, a));
    }
    if let Some((_, h)) = &app.fs_blur {
        layers.push(blur_layer(h, fade));
    }
    if app.fs_blur.is_some() || (fade < 1.0 && app.fs_blur_prev.is_some()) {
        let shade = if app.fs_blur.is_some() {
            1.0
        } else {
            1.0 - fade
        };
        layers.push(
            container(space::horizontal())
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::fill_style(theme::with_alpha(
                    theme::t().scrim,
                    0.56 * shade,
                )))
                .into(),
        );
    }
    let backdrop: Element<'a, Message> = stack(layers).into();

    let album_title = app
        .current_track
        .as_ref()
        .map(|t| t.album().to_owned())
        .unwrap_or_default();
    let header = responsive(move |size| {
        let title_budget = (size.width - 96.0 - HEADER_SIDE_W * 2.0).max(120.0);
        row![
            container(ui::m3_tooltip(
                ui::media_icon_button(
                    "chevrondown",
                    28.0,
                    40.0,
                    false,
                    Some(Message::SelectTab(app.previous_tab)),
                ),
                "Exit full-screen player (Esc / F)",
                tooltip::Position::Bottom,
            ))
            .width(Length::Fixed(HEADER_SIDE_W)),
            container(
                column![
                    text("Now playing")
                        .size(12)
                        .font(theme::bold())
                        .color(theme::with_alpha(theme::t().on_media, 0.65)),
                    text(crate::features::library::fit(&album_title, title_budget, 15.0).into_owned())
                        .size(15)
                        .font(theme::bold())
                        .color(theme::t().on_media)
                        .wrapping(iced::widget::text::Wrapping::None),
                ]
                .spacing(3)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .align_x(Alignment::Center),
            container(header_right_controls(app))
                .width(Length::Fixed(HEADER_SIDE_W))
                .align_x(Alignment::End),
        ]
        .align_y(Alignment::Center)
        .padding(Padding {
            top: 20.0,
            right: 48.0,
            bottom: 0.0,
            left: 48.0,
        })
        .into()
    })
    .height(Length::Fixed(72.0));

    let body = responsive(move |size| match video_mode_aspect(app) {
        Some(aspect) => video_body_view(
            app,
            accent,
            compute_fs_video_layout(size, aspect, !app.settings.ytm_video_panel_hidden),
        ),
        None => body_view(app, accent, compute_fs_layout(size)),
    });

    stack![
        backdrop,
        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding {
                top: 82.0,
                right: 40.0,
                bottom: 36.0,
                left: 40.0,
            }),
        header,
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct FsLayout {
    compact: bool,
    gap: f32,
    block_h: f32,
    right_w: f32,
    frame_offset: f32,
}

fn compute_fs_layout(size: Size) -> FsLayout {
    let compact = size.height < 540.0 || size.width < 940.0;
    let gap = if compact { 24.0 } else { 36.0 };
    let max_total_w = size.width.min(1160.0);
    let max_by_width = ((max_total_w - gap) * 0.48).max(200.0);
    let max_by_height = (size.height - 16.0).clamp(240.0, 560.0);
    let block_h = max_by_height.min(max_by_width).max(240.0);
    let right_w = (max_total_w - block_h - gap).clamp(260.0, 580.0);
    let frame_offset = if compact { 6.0 } else { 8.0 };
    FsLayout {
        compact,
        gap,
        block_h,
        right_w,
        frame_offset,
    }
}

fn glass_surface(glow: Color, alpha: f32) -> Color {
    let tinted = motion::lerp_color(theme::t().media_surface, glow, 0.30);
    Color { a: alpha, ..tinted }
}

fn glass_frame_style(glow: Color) -> impl Fn(&iced::Theme) -> container::Style {
    move |_t| container::Style {
        background: Some(Background::Color(glass_surface(glow, 0.38))),
        border: theme::rounded(theme::t().radius.large),
        shadow: Shadow {
            color: theme::with_alpha(theme::t().scrim, 0.32),
            offset: Vector::new(0.0, 10.0),
            blur_radius: 28.0,
        },
        ..Default::default()
    }
}

/// The `1001` binary mark UAPP uses for a bit-perfect path, as a plain 2x2 square glyph.
fn bit_perfect_mark<'a>(color: Color) -> Element<'a, Message> {
    let digit = |d: &'static str| {
        container(text(d).size(7).font(theme::bold()).color(color))
            .width(8)
            .height(8)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
    };
    column![row![digit("1"), digit("0")], row![digit("0"), digit("1")]].into()
}

#[derive(Debug, Clone, PartialEq)]
struct QualityInfo {
    spec: String,
    status_label: &'static str,
    status_color: Color,
    is_perfect: bool,
    tooltip: String,
}

fn build_quality_info(
    track: Option<&azurose_core::PlayableTrack>,
    stream_info: Option<&(std::sync::Arc<str>, String, i32, i32)>,
    audio_path: &AudioPath,
    bit_perfect_kind: BitPerfectKind,
    direct_active: bool,
    bit_perfect_status: &str,
) -> Option<QualityInfo> {
    let track = track?;
    let matched_stream = stream_info.filter(|(k, ..)| &**k == track.runtime_key());
    let rate = audio_path
        .output
        .as_ref()
        .map(|f| f.rate)
        .filter(|&r| r > 0)
        .or_else(|| {
            track
                .local_track()
                .and_then(|t| (t.sample_rate > 0).then_some(t.sample_rate))
        })
        .or_else(|| matched_stream.and_then(|(_, _, _, sr)| (*sr > 0).then_some(*sr)))
        .or_else(|| audio_path.input.as_ref().map(|f| f.rate).filter(|&r| r > 0));
    let bits = if let Some(local) = track.local_track()
        && local.bits_per_sample > 0
    {
        local.bits_per_sample
    } else {
        audio_path
            .input
            .as_ref()
            .map(|f| f.integer_bits())
            .unwrap_or(0)
    };

    let mut fields = Vec::new();
    match track {
        azurose_core::PlayableTrack::Local(local) => {
            let codec = azurose_core::normalize_codec(&local.codec, &local.file_path);
            if !codec.is_empty() && codec != "AUDIO" {
                fields.push(codec);
            }
            if let Some(r) = rate {
                fields.push(crate::features::fmt_audio_rate(r));
            }
            if bits > 0 {
                fields.push(format!("{bits}-bit"));
            }
            if local.bitrate_kbps > 0 {
                fields.push(format!("{} kbps", local.bitrate_kbps));
            }
        }
        azurose_core::PlayableTrack::YouTubeMusic(_) => {
            if let Some((_, codec, bitrate_kbps, _)) = matched_stream {
                let norm = azurose_core::normalize_codec(codec, "");
                if !norm.is_empty() && norm != "AUDIO" {
                    fields.push(norm);
                } else if !codec.is_empty() {
                    fields.push(codec.to_ascii_uppercase());
                }
                if let Some(r) = rate {
                    fields.push(crate::features::fmt_audio_rate(r));
                }
                if *bitrate_kbps > 0 {
                    fields.push(format!("{bitrate_kbps} kbps"));
                }
            } else if let Some(r) = rate {
                fields.push(crate::features::fmt_audio_rate(r));
            }
        }
    }
    if fields.is_empty() && audio_path.output.is_none() {
        return None;
    }
    let spec = fields.join(" · ");

    let (status_label, status_color, is_perfect) = match bit_perfect_kind {
        BitPerfectKind::Perfect => ("Bit-perfect", theme::t().media_primary, true),
        BitPerfectKind::NotPerfect => ("Not bit-perfect", theme::t().media_tertiary, false),
        BitPerfectKind::Direct => ("Direct output", theme::t().media_tertiary, false),
        BitPerfectKind::Unknown | BitPerfectKind::Inactive => {
            if track.is_ytm() {
                ("YouTube Music", theme::t().media_primary, false)
            } else if direct_active {
                ("Direct output", theme::t().media_tertiary, false)
            } else {
                (
                    "Shared output",
                    theme::with_alpha(theme::t().on_media, 0.85),
                    false,
                )
            }
        }
    };

    let output = if !bit_perfect_status.is_empty() {
        bit_perfect_status.to_owned()
    } else if direct_active {
        "Direct output — exclusive ALSA DAC access. EQ, ReplayGain, and crossfade are bypassed."
            .to_owned()
    } else {
        "Shared output — audio passes through the system mixer (PipeWire/PulseAudio). EQ, ReplayGain, and crossfade are available."
            .to_owned()
    };
    // The pill says "YouTube Music", so the tooltip leads with the stream, then the output.
    let tooltip = if track.is_ytm() {
        let stream = if spec.is_empty() {
            "Streamed from YouTube Music (lossy).".to_owned()
        } else {
            format!("Streamed from YouTube Music · {spec} (lossy).")
        };
        let output = if direct_active || !bit_perfect_status.is_empty() {
            output
        } else {
            "Played through the system mixer (PipeWire/PulseAudio); EQ and ReplayGain apply."
                .to_owned()
        };
        format!("{stream}\n{output}")
    } else {
        output
    };

    Some(QualityInfo {
        spec,
        status_label,
        status_color,
        is_perfect,
        tooltip,
    })
}

/// Format, sample rate, bit depth, bitrate and the bit-perfect/shared output pill.
fn quality_badges<'a>(app: &App) -> Option<Element<'a, Message>> {
    let cur_key = app
        .current_track
        .as_ref()
        .map(azurose_core::PlayableTrack::runtime_key);
    let resolving = app.ytm_resolving_key.as_deref() == cur_key && cur_key.is_some();
    if resolving || (app.current_track.as_ref().is_some_and(azurose_core::PlayableTrack::is_ytm) && app.is_buffering) {
        let label = if resolving {
            "Resolving stream…"
        } else {
            "Buffering stream…"
        };
        let pill = container(
            text(label)
                .size(11.0)
                .font(theme::bold())
                .color(theme::t().media_primary),
        )
        .padding([3, 8])
        .style(|_t| container::Style {
            background: Some(Background::Color(theme::with_alpha(
                theme::t().media_primary,
                0.18,
            ))),
            border: theme::rounded(theme::t().radius.extra_small),
            ..Default::default()
        });
        return Some(row![pill].align_y(Alignment::Center).into());
    }

    let info = build_quality_info(
        app.current_track.as_ref(),
        app.stream_info.as_ref(),
        &app.audio_path,
        app.bit_perfect_kind,
        app.direct_active,
        &app.bit_perfect_status,
    )?;

    let status_inner: Element<'a, Message> = if info.is_perfect {
        row![
            bit_perfect_mark(info.status_color),
            text(info.status_label)
                .size(11.0)
                .font(theme::bold())
                .color(info.status_color),
        ]
        .spacing(5)
        .align_y(Alignment::Center)
        .into()
    } else {
        text(info.status_label)
            .size(11.0)
            .font(theme::bold())
            .color(info.status_color)
            .into()
    };

    let pill_bg = if info.status_label == "Shared output" {
        theme::with_alpha(theme::t().on_media, 0.12)
    } else {
        theme::with_alpha(info.status_color, 0.18)
    };
    let pill = container(status_inner)
        .padding([3, 8])
        .style(move |_t| container::Style {
            background: Some(Background::Color(pill_bg)),
            border: theme::rounded(theme::t().radius.extra_small),
            ..Default::default()
        });

    let badge_row: Element<'a, Message> = if info.spec.is_empty() {
        row![pill].align_y(Alignment::Center).into()
    } else {
        row![
            text(info.spec)
                .size(12.0)
                .font(theme::bold())
                .color(theme::with_alpha(theme::t().on_media, 0.72)),
            pill,
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    };

    Some(ui::m3_tooltip(
        badge_row,
        info.tooltip,
        tooltip::Position::Top,
    ))
}

/// Fixed-height quality slot directly under Artist so nothing shifts when playback starts or stops.
fn quality_row<'a>(app: &App) -> Element<'a, Message> {
    let content: Element<'a, Message> = match quality_badges(app) {
        Some(badges) => badges,
        None => space::horizontal().width(0).height(0).into(),
    };
    container(content)
        .width(Length::Fill)
        .height(Length::Fixed(24.0))
        .align_x(Alignment::Start)
        .align_y(Alignment::Center)
        .into()
}

fn body_view<'a>(app: &'a App, accent: Color, layout: FsLayout) -> Element<'a, Message> {
    let glow = theme::t().glow;
    let title = app.current_track.as_ref().map_or("", |t| t.title());
    let cover_handle = fs_cover_handle(app);

    let offset = layout.frame_offset;
    let inner = layout.block_h;
    let cover_radius = theme::t().radius.large;
    let cover_inner = media_cover(cover_handle, inner, cover_radius, accent, title);
    let picture = container(cover_inner).width(inner).height(inner);
    let framed = container(picture)
        .padding(Padding {
            top: offset,
            left: 0.0,
            right: 0.0,
            bottom: 0.0,
        })
        .width(layout.block_h)
        .height(layout.block_h + offset);

    let head = head_block(app, layout.compact, layout.right_w * 1.8, layout.right_w * 0.96);

    let right = column![head, panel(app, accent, glow, layout.right_w)]
        .spacing(if layout.compact { 12 } else { 16 })
        .width(Length::Fixed(layout.right_w))
        .height(Length::Fixed(layout.block_h + offset));

    container(
        row![framed, right]
            .spacing(layout.gap)
            .align_y(Alignment::Start),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .into()
}

/// Title, artist, quality badges, seek bar and transport controls.
fn head_block<'a>(
    app: &'a App,
    compact: bool,
    title_w: f32,
    artist_w: f32,
) -> Element<'a, Message> {
    let (title, artist) = app
        .current_track
        .as_ref()
        .map(|t| (t.title(), t.artist()))
        .unwrap_or(("", ""));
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
    let seek = ui::seek_bar(
        pos,
        max_dur,
        true,
        24.0,
        14.0,
        Message::SeekDragging,
        has_track.then_some(Message::SeekCommit),
    );

    let mode_btn_sz = if compact { 40.0 } else { 44.0 };
    let skip_btn_sz = if compact { 46.0 } else { 50.0 };
    let mode_icon_sz = if compact { 22.0 } else { 24.0 };
    let skip_icon_sz = if compact { 32.0 } else { 36.0 };
    let play_sz = if compact { 58.0 } else { 66.0 };
    let ctrl_gap = if compact { 12 } else { 16 };
    let repeat_tip = match app.repeat_mode {
        crate::playback::RepeatMode::Off => "Repeat: Off (Ctrl+R)",
        crate::playback::RepeatMode::All => "Repeat: Queue (Ctrl+R)",
        crate::playback::RepeatMode::One => "Repeat: Current track (Ctrl+R)",
    };
    let controls = row![
        ui::m3_tooltip(
            ui::media_icon_button(
                "shuffle",
                mode_icon_sz,
                mode_btn_sz,
                app.shuffle,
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
            ui::media_icon_button(
                "skipback",
                skip_icon_sz,
                skip_btn_sz,
                false,
                Some(Message::Previous),
            ),
            "Previous track (←)",
            tooltip::Position::Top,
        ),
        ui::m3_tooltip(
            ui::play_button(app.is_playing, play_sz, true, Some(Message::TogglePlayPause)),
            if app.is_playing {
                "Pause (Space)"
            } else {
                "Play (Space)"
            },
            tooltip::Position::Top,
        ),
        ui::m3_tooltip(
            ui::media_icon_button(
                "skipforward",
                skip_icon_sz,
                skip_btn_sz,
                false,
                Some(Message::Next),
            ),
            "Next track (→)",
            tooltip::Position::Top,
        ),
        ui::m3_tooltip(
            ui::media_icon_button(
                app.repeat_mode.icon_name(),
                mode_icon_sz,
                mode_btn_sz,
                app.repeat_mode.is_active(),
                Some(Message::CycleRepeat),
            ),
            repeat_tip,
            tooltip::Position::Top,
        ),
    ]
    .spacing(ctrl_gap)
    .align_y(Alignment::Center);

    let title_size = if compact { 24.0 } else { 30.0 };
    let artist_size = if compact { 14.0 } else { 16.0 };
    let time_color = theme::with_alpha(theme::t().on_media, 0.72);

    let is_ytm = app
        .current_track
        .as_ref()
        .is_some_and(azurose_core::PlayableTrack::is_ytm);
    let local_id = app
        .current_track
        .as_ref()
        .and_then(|tr| tr.local_id().map(str::to_owned));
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
            (app.ytm.is_liked(&vid), Some(Message::Ytm(crate::YtmMsg::ToggleLike(vid))))
        } else {
            (false, None)
        }
    } else {
        let local_liked = local_id
            .as_ref()
            .is_some_and(|id| app.liked_set.contains(id));
        (local_liked, local_id.map(Message::ToggleLike))
    };

    let mut title_row = row![
        text(crate::features::library::fit(title, title_w, title_size).into_owned())
            .size(title_size)
            .font(theme::bold())
            .color(theme::t().on_media)
            .width(Length::Fill),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    if !is_ytm || can_like_ytm {
        title_row = title_row.push(ui::m3_tooltip(
            ui::media_icon_button(
                if liked { "heartfilled" } else { "heart" },
                20.0,
                36.0,
                liked,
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
        ));
    }

    let artist_el: Element<'a, Message> = if has_track && !artist.is_empty() {
        let artist_color = theme::with_alpha(theme::t().on_media, 0.78);
        ui::m3_tooltip(
            button(
                text(crate::features::library::fit(artist, artist_w, artist_size).into_owned())
                    .size(artist_size)
                    .wrapping(iced::widget::text::Wrapping::None),
            )
            .padding(0)
            .style(move |_t, st| button::Style {
                background: None,
                text_color: if matches!(st, button::Status::Hovered | button::Status::Pressed) {
                    theme::t().media_primary
                } else {
                    artist_color
                },
                border: iced::Border::default(),
                ..Default::default()
            })
            .on_press(Message::OpenCurrentArtist),
            format!("View artist: {artist}"),
            tooltip::Position::Top,
        )
    } else {
        text(crate::features::library::fit(artist, artist_w, artist_size).into_owned())
            .size(artist_size)
            .color(theme::with_alpha(theme::t().on_media, 0.78))
            .wrapping(iced::widget::text::Wrapping::None)
            .into()
    };

    column![
        title_row,
        artist_el,
        quality_row(app),
        space::vertical().height(if compact { 2.0 } else { 6.0 }),
        column![
            seek,
            row![
                text(format_mm_ss(pos)).size(12.0).color(time_color),
                space::horizontal(),
                text(format_mm_ss(app.duration_s))
                    .size(12.0)
                    .color(time_color),
            ],
        ]
        .spacing(2),
        container(controls)
            .width(Length::Fill)
            .align_x(Alignment::Center),
    ]
    .spacing(if compact { 4 } else { 6 })
    .into()
}

/// Width of the header's side slots; equal on both sides so the title stays centred.
/// Sized to fit the Cover | Video toggle (~156 px), Lyrics & Queue button (36 px), Mute (36 px),
/// Audio & EQ (36 px), and 6 px gaps without overflowing.
const HEADER_SIDE_W: f32 = 288.0;

/// Right side of the Fullscreen header: Cover | Video switch (when a music video exists),
/// Lyrics & Queue panel toggle (when in Video mode), plus quick Audio & Mute controls.
fn header_right_controls<'a>(app: &App) -> Element<'a, Message> {
    let mut controls = row![].spacing(6).align_y(Alignment::Center);

    if let Some(video) = app.current_ytm_video() {
        let on_video = video.shown || video.loading;
        if on_video {
            let panel_shown = !app.settings.ytm_video_panel_hidden;
            controls = controls.push(ui::m3_tooltip(
                ui::media_icon_button(
                    "listmusic",
                    18.0,
                    36.0,
                    panel_shown,
                    Some(Message::ToggleFsVideoPanel),
                ),
                if panel_shown {
                    "Hide lyrics & queue panel (T or double-click video)"
                } else {
                    "Show lyrics & queue panel (T or double-click video)"
                },
                tooltip::Position::Bottom,
            ));
        }
        controls = controls.push(ui::m3_tooltip(
            ui::media_segmented_buttons(vec![
                (
                    "Cover".to_owned(),
                    !on_video,
                    Some(Message::SetYtmVideoActive(false)),
                ),
                (
                    "Video".to_owned(),
                    on_video,
                    Some(Message::SetYtmVideoActive(true)),
                ),
            ]),
            "Switch between album cover and official music video",
            tooltip::Position::Bottom,
        ));
    }

    let vol_icon = if app.muted || app.volume <= 0.001 {
        "volumex"
    } else if app.volume < 0.5 {
        "volume1"
    } else {
        "volume2"
    };
    controls = controls.push(ui::m3_tooltip(
        ui::media_icon_button(
            vol_icon,
            18.0,
            36.0,
            app.muted,
            Some(Message::ToggleMute),
        ),
        if app.muted {
            "Unmute (M)"
        } else {
            "Mute (M)"
        },
        tooltip::Position::Bottom,
    ));
    controls = controls.push(ui::m3_tooltip(
        ui::media_icon_button(
            "sliders",
            18.0,
            36.0,
            app.audio_open,
            Some(Message::ToggleAudioPanel),
        ),
        "Audio output, EQ & crossfade",
        tooltip::Position::Bottom,
    ));

    controls.into()
}

fn fs_cover_handle(app: &App) -> Option<&image::Handle> {
    app.current_track.as_ref().and_then(|t| {
        app.fs_cover
            .as_ref()
            .filter(|(id, _)| id == t.runtime_key())
            .map(|(_, h)| h)
            .or_else(|| app.playable_cover(t))
    })
}

/// Picture aspect used while no stream or frame reported one.
const DEFAULT_VIDEO_ASPECT: f32 = 16.0 / 9.0;

/// When the music video is selected (shown or loading): the aspect ratio to lay it out at,
/// from mpv's picture size once known, else from the resolved stream, else 16:9.
fn video_mode_aspect(app: &App) -> Option<f32> {
    let video = app.current_ytm_video()?;
    let showing = video.loading || (video.shown && video.surface.is_some());
    showing.then(|| {
        video
            .surface
            .as_ref()
            .and_then(|s| s.aspect())
            .or(video.aspect)
            .unwrap_or(DEFAULT_VIDEO_ASPECT)
    })
}

/// Music-video mode: the video at its own aspect ratio (so no letterbox bars), with the track
/// info and transport under it, and the queue/lyrics panel beside it on wide windows or under
/// it on narrow ones.
#[derive(Debug, Clone, Copy, PartialEq)]
struct FsVideoLayout {
    compact: bool,
    side_panel: bool,
    gap: f32,
    video_w: f32,
    video_h: f32,
    /// Width of the column holding the video, info and transport.
    column_w: f32,
    panel_w: f32,
    panel_h: f32,
}

/// Height of the title / seek / transport block under the video.
const VIDEO_HEAD_H: f32 = 200.0;
const VIDEO_HEAD_H_COMPACT: f32 = 172.0;
/// Below this the panel is left out in the stacked layout.
const MIN_STACKED_PANEL_H: f32 = 150.0;

/// `with_panel`: room for the lyrics / queue panel (beside or under the video); without it
/// the video takes all the space the info block leaves.
fn compute_fs_video_layout(size: Size, aspect: f32, with_panel: bool) -> FsVideoLayout {
    let aspect = if aspect.is_finite() && aspect > 0.0 {
        aspect.clamp(0.5, 3.0)
    } else {
        DEFAULT_VIDEO_ASPECT
    };
    let compact = size.height < 540.0 || size.width < 940.0;
    let gap = if compact { 20.0 } else { 32.0 };
    let head_h = if compact { VIDEO_HEAD_H_COMPACT } else { VIDEO_HEAD_H };
    let side_panel = with_panel && size.width >= 1100.0 && size.height >= 460.0;
    let panel_w = if side_panel {
        (size.width * 0.28).clamp(300.0, 420.0)
    } else {
        0.0
    };
    let avail_w = if side_panel {
        size.width - panel_w - gap
    } else {
        size.width
    };
    // Stacked: keep some room for the queue/lyrics strip under the transport.
    let reserve = if side_panel || !with_panel {
        0.0
    } else {
        (size.height * 0.26).min(240.0)
    };
    let max_h = (size.height - head_h - gap * 0.5 - reserve).max(90.0);
    // Fit inside both limits; never grow past `max_h` (portrait videos on short windows).
    let video_h = (avail_w.max(1.0) / aspect).min(max_h);
    let video_w = video_h * aspect;
    let column_w = video_w.max(360.0_f32.min(avail_w));
    let panel_h = if side_panel {
        video_h + gap * 0.5 + head_h
    } else if with_panel {
        (size.height - video_h - head_h - gap).max(0.0)
    } else {
        0.0
    };
    FsVideoLayout {
        compact,
        side_panel,
        gap,
        video_w,
        video_h,
        column_w,
        panel_w,
        panel_h,
    }
}

fn video_body_view<'a>(app: &'a App, accent: Color, layout: FsVideoLayout) -> Element<'a, Message> {
    let glow = theme::t().glow;
    let radius = theme::t().radius.large;
    // Double-click (or T) hides / shows the lyrics & queue panel for a larger video.
    let stage = mouse_area(video_stage(app, accent, layout.video_w, layout.video_h, radius))
        .on_double_click(Message::ToggleFsVideoPanel);
    let stage = container(stage)
        .width(Length::Fill)
        .align_x(Alignment::Center);
    let head = head_block(
        app,
        layout.compact,
        layout.column_w * 1.8,
        layout.column_w * 0.96,
    );
    let mut left = column![stage, head]
        .spacing(layout.gap * 0.5)
        .width(Length::Fixed(layout.column_w));
    if layout.side_panel {
        let right = container(panel(app, accent, glow, layout.panel_w))
            .width(Length::Fixed(layout.panel_w))
            .height(Length::Fixed(layout.panel_h));
        return container(row![left, right].spacing(layout.gap).align_y(Alignment::Start))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into();
    }
    if layout.panel_h >= MIN_STACKED_PANEL_H {
        left = left.push(
            container(panel(app, accent, glow, layout.column_w))
                .width(Length::Fixed(layout.column_w))
                .height(Length::Fixed(layout.panel_h)),
        );
    }
    container(left)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
}

/// The music video at `w` x `h`, or while it loads (or before its first frame) the cover on a
/// glass stage with a spinner.
fn video_stage<'a>(app: &'a App, accent: Color, w: f32, h: f32, radius: f32) -> Element<'a, Message> {
    let video = app.current_ytm_video();
    let surface = video
        .filter(|v| v.shown)
        .and_then(|v| v.surface.clone());
    let mut layers: Vec<Element<'a, Message>> = Vec::new();
    let waiting = match surface {
        Some(slot) => {
            let first_frame_pending = !slot.ready_to_show();
            layers.push(crate::ui::video_surface::video_surface(slot, w, h, radius));
            first_frame_pending
        }
        None => true,
    };
    if waiting {
        layers.push(video_placeholder(app, accent, w, h, radius));
    }
    stack(layers)
        .width(Length::Fixed(w))
        .height(Length::Fixed(h))
        .into()
}

fn video_placeholder<'a>(app: &'a App, accent: Color, w: f32, h: f32, radius: f32) -> Element<'a, Message> {
    let title = app.current_track.as_ref().map_or("", |t| t.title());
    let cover_size = (h * 0.62).min(w * 0.62).max(48.0);
    let cover_radius = theme::t().radius.medium;
    let spinner = container(ui::circular_progress(
        40.0,
        spinner_turn(app),
        theme::t().media_primary,
    ))
    .width(Length::Fixed(cover_size))
    .height(Length::Fixed(cover_size))
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .style(move |_t| container::Style {
        background: Some(Background::Color(theme::with_alpha(theme::t().scrim, 0.45))),
        border: theme::rounded(cover_radius),
        ..Default::default()
    });
    container(stack![
        media_cover(fs_cover_handle(app), cover_size, cover_radius, accent, title),
        spinner,
    ])
    .width(Length::Fixed(w))
    .height(Length::Fixed(h))
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .style(move |_t| container::Style {
        background: Some(Background::Color(theme::with_alpha(theme::t().on_media, 0.08))),
        border: theme::rounded(radius),
        ..Default::default()
    })
    .into()
}

/// Spinner angle from a wall clock, so it keeps turning whatever else animates (the view is
/// rebuilt every animation tick while the video loads; see `App::ytm_video_waiting`).
fn spinner_turn(app: &App) -> f32 {
    static EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    if !app.animations_enabled() {
        return 0.0;
    }
    let t = EPOCH.get_or_init(std::time::Instant::now).elapsed().as_secs_f32();
    (t * 1.1).fract()
}

fn tab_btn<'a>(label: &'static str, on: bool, msg: Message) -> Element<'a, Message> {
    button(
        container(text(label).size(13.0).font(theme::bold()))
            .padding([11, 10]),
    )
    .padding(0)
    .style(move |_t, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: None,
            text_color: if on {
                theme::t().on_media
            } else if hovered {
                theme::with_alpha(theme::t().on_media, 0.85)
            } else {
                theme::with_alpha(theme::t().on_media, 0.52)
            },
            ..Default::default()
        }
    })
    .on_press(msg)
    .into()
}

fn queue_row_style(_t: &iced::Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: hovered
            .then(|| Background::Color(theme::with_alpha(theme::t().on_media, 0.08))),
        text_color: theme::t().on_media,
        border: theme::rounded(theme::t().radius.small),
        ..Default::default()
    }
}

fn panel<'a>(app: &'a App, accent: Color, glow: Color, pane_w: f32) -> Element<'a, Message> {
    let upcoming_from = app
        .queue_index
        .map_or(0, |i| i + 1)
        .min(app.queue_tracks.len());
    let upcoming_total = app.queue_tracks.len() - upcoming_from;
    let shown_to = (upcoming_from + crate::overlays::popups::QUEUE_ROWS).min(app.queue_tracks.len());

    let right_meta: Element<'a, Message> = if app.fs_lyrics_tab {
        if let Some(doc) = &app.lyrics {
            let (src_label, src_col, src_tip) = match doc.source {
                "LRC" => (
                    "LRC",
                    theme::t().media_primary,
                    "Loaded from sidecar .lrc file",
                ),
                "TAG" => (
                    "Metadata",
                    theme::t().media_secondary,
                    "Loaded from embedded audio metadata",
                ),
                other => (
                    other,
                    theme::with_alpha(theme::t().on_media, 0.78),
                    "Lyrics source",
                ),
            };
            ui::m3_tooltip(
                ui::badge(src_label, theme::with_alpha(src_col, 0.18), src_col),
                src_tip,
                tooltip::Position::Top,
            )
        } else {
            space::horizontal().width(0).into()
        }
    } else {
        text(crate::features::fmt_tracks(upcoming_total))
            .size(12.0)
            .color(theme::with_alpha(theme::t().on_media, 0.52))
            .into()
    };

    let tabs_row = motion::tab_indicator(
        Some(usize::from(app.fs_lyrics_tab)),
        motion::Marker::Underline {
            color: accent,
            height: 3.0,
            inset: 8.0,
            radius: 3.0,
        },
        row![
            tab_btn(
                "Next in queue",
                !app.fs_lyrics_tab,
                Message::SetFsLyricsTab(false),
            ),
            tab_btn(
                "Lyrics",
                app.fs_lyrics_tab,
                Message::SetFsLyricsTab(true),
            ),
        ]
        .spacing(8),
    );
    let head = container(
        row![tabs_row, space::horizontal(), right_meta].align_y(Alignment::Center),
    )
    .padding([0, 14])
    .width(Length::Fill);
    let divider = container(space::horizontal())
        .width(Length::Fill)
        .height(1)
        .style(theme::fill_style(theme::with_alpha(
            theme::t().on_media,
            0.10,
        )));

    let body: Element<'a, Message> = if app.fs_lyrics_tab {
        lyrics_body(app, accent, pane_w)
    } else if upcoming_from >= shown_to {
        container(
            text("End of queue")
                .size(12)
                .font(iced::Font {
                    style: iced::font::Style::Italic,
                    ..iced::Font::DEFAULT
                })
                .color(theme::with_alpha(theme::t().on_media, 0.50)),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
    } else {
        let text_max_w = (pane_w - 132.0).max(120.0);
        let rows: Vec<Element<'a, Message>> = app.queue_tracks[upcoming_from..shown_to]
            .iter()
            .enumerate()
            .map(|(rel, t)| {
                let qi = upcoming_from + rel;
                let cover = app.playable_cover(t);
                row![
                    button(
                        row![
                            container(
                                text(format!("{}", rel + 1))
                                    .size(11)
                                    .color(theme::with_alpha(theme::t().on_media, 0.45))
                            )
                            .width(20)
                            .align_x(Alignment::Center),
                            media_cover(cover, 34.0, theme::t().radius.small, accent, t.title()),
                            column![
                                text(crate::features::library::fit(t.title(), text_max_w, 13.0).into_owned())
                                    .size(13)
                                    .color(theme::t().on_media),
                                text(crate::features::library::fit(t.artist(), text_max_w, 11.0).into_owned())
                                    .size(11)
                                    .color(theme::with_alpha(theme::t().on_media, 0.60)),
                            ]
                            .spacing(2),
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([6, 8])
                    .style(queue_row_style)
                    .on_press(Message::JumpToQueueIndex(qi)),
                    ui::media_icon_button("x", 14.0, 32.0, false, Some(Message::RemoveQueueIndex(qi))),
                ]
                .align_y(Alignment::Center)
                .into()
            })
            .collect();
        let mut list = column(rows).spacing(2).padding(Padding::ZERO.right(10.0));
        if upcoming_total > crate::overlays::popups::QUEUE_ROWS {
            list = list.push(
                container(
                    text(format!(
                        "+{} more",
                        upcoming_total - crate::overlays::popups::QUEUE_ROWS
                    ))
                    .size(12.0)
                    .color(theme::with_alpha(theme::t().on_media, 0.50)),
                )
                .width(Length::Fill)
                .align_x(Alignment::Center)
                .padding(8),
            );
        }
        smooth(
            scrollable(list)
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new()
                        .width(4)
                        .scroller_width(4)
                        .margin(2),
                ))
                .style(thin_scroll_style)
                .height(Length::Fill),
        )
    };

    container(
        column![
            head,
            divider,
            container(body).padding(8).height(Length::Fill),
        ]
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(glass_frame_style(glow))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_track() -> azurose_core::PlayableTrack {
        azurose_core::PlayableTrack::Local(azurose_core::Track {
            id: "/music/test.flac".to_owned(),
            title: "Test Track".to_owned(),
            artist: "Test Artist".to_owned(),
            album: "Test Album".to_owned(),
            duration: 210.0,
            file_path: "/music/test.flac".to_owned(),
            track_number: 1,
            disc_number: 1,
            codec: "FLAC".to_owned(),
            sample_rate: 96_000,
            bits_per_sample: 24,
            channels: 2,
            bitrate_kbps: 2816,
            cover_thumb_path: None,
            cover_full_path: None,
        })
    }

    #[test]
    fn quality_info_falls_back_to_track_metadata_at_cold_start() {
        let track = sample_track();
        let path = AudioPath {
            input: None,
            output: None,
        };
        let info = build_quality_info(
            Some(&track),
            None,
            &path,
            BitPerfectKind::Unknown,
            false,
            "",
        )
        .expect("cold-start track should produce quality info");
        assert_eq!(info.spec, "FLAC · 96 kHz · 24-bit · 2816 kbps");
        assert_eq!(info.status_label, "Shared output");
        assert!(!info.is_perfect);
        assert!(info.tooltip.contains("Shared output"));
    }

    #[test]
    fn quality_info_for_youtube_music_describes_the_stream() {
        let ytm = azurose_core::YtmTrack::new(
            "lYBUbBu4W08",
            "Never Gonna Give You Up",
            "Rick Astley",
            "",
            214.0,
            None,
            None,
            None,
            None,
        );
        let key = std::sync::Arc::clone(&ytm.key);
        let track = azurose_core::PlayableTrack::YouTubeMusic(ytm);
        let path = AudioPath {
            input: None,
            output: None,
        };
        let stream = (key, "mp4a.40.2".to_owned(), 130, 44_100);
        let info = build_quality_info(
            Some(&track),
            Some(&stream),
            &path,
            BitPerfectKind::Unknown,
            false,
            "",
        )
        .unwrap();
        assert_eq!(info.spec, "AAC · 44.1 kHz · 130 kbps");
        assert_eq!(info.status_label, "YouTube Music");
        assert!(info.tooltip.starts_with("Streamed from YouTube Music"), "{}", info.tooltip);
        assert!(!info.tooltip.contains("Shared output"), "{}", info.tooltip);
    }
}
