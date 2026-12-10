//! The yearly recap story: a full-window takeover with a segmented progress bar, a close button
//! and tap zones (left third back, right two thirds forward). No auto-advance.

use azurose_core::listens::{RecapPeriod, time};
use iced::widget::{column, container, mouse_area, opaque, row, space, stack};
use iced::{Alignment, Background, Color, Element, Length, Padding};

use super::parts::{Ctx, fade, txt};
use super::slides::{self, Kind};
use super::{RecapMsg, RecapOverlay};
use crate::motion::{self, Ease, EnterSpec, Fade, dur};
use crate::{App, Message, theme, ui};

/// One entrance channel per slide, so every change of slide fades in from the backdrop.
const SLIDE_CH: [&str; 12] = [
    "recap-s0",
    "recap-s1",
    "recap-s2",
    "recap-s3",
    "recap-s4",
    "recap-s5",
    "recap-s6",
    "recap-s7",
    "recap-s8",
    "recap-s9",
    "recap-s10",
    "recap-s11",
];

/// Height of the progress/close band the content stays clear of.
const TOP_BAR: f32 = 56.0;

/// The slide's backdrop: a wash of `hue` fading into the dark media base.
fn backdrop(hue: Color) -> impl Fn(&iced::Theme) -> container::Style {
    move |_| {
        let t = theme::t();
        let top = motion::lerp_color(t.media_surface, hue, 0.30);
        let mid = motion::lerp_color(t.media_surface, hue, 0.07);
        container::Style {
            background: Some(Background::Gradient(
                iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI))
                    .add_stop(0.0, top)
                    .add_stop(0.55, mid)
                    .add_stop(1.0, t.media_surface)
                    .into(),
            )),
            text_color: Some(t.on_media),
            ..Default::default()
        }
    }
}

fn close_button<'a>() -> Element<'a, Message> {
    ui::media_icon_button("x", 20.0, 38.0, false, Some(Message::Recap(RecapMsg::Close)))
}

/// One segment per slide: past ones filled, the current one fills in, the rest empty.
fn progress<'a>(count: usize, idx: usize, hue: Color, ctx: Ctx) -> Element<'a, Message> {
    let t = theme::t();
    let segs: Vec<Element<'a, Message>> = (0..count)
        .map(|i| {
            let track = |c: Color| {
                container(space::horizontal())
                    .width(Length::Fill)
                    .height(4)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(c)),
                        border: iced::Border {
                            radius: 2.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    })
            };
            if i < idx {
                track(fade(t.on_media, 0.78)).into()
            } else if i > idx {
                track(theme::with_alpha(t.on_media, 0.2)).into()
            } else {
                let p = ctx.p(0.0, 450.0);
                let fill = ((p * 100.0).round() as u16).clamp(1, 100);
                let filled = container(space::horizontal())
                    .width(Length::FillPortion(fill))
                    .height(4)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(hue)),
                        border: iced::Border {
                            radius: 2.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    });
                let rest: Element<'a, Message> = if fill < 100 {
                    space::horizontal()
                        .width(Length::FillPortion(100 - fill))
                        .into()
                } else {
                    space::horizontal().width(0).into()
                };
                container(row![filled, rest])
                    .width(Length::Fill)
                    .height(4)
                    .style(|_| container::Style {
                        background: Some(Background::Color(theme::with_alpha(
                            theme::t().on_media,
                            0.2,
                        ))),
                        border: iced::Border {
                            radius: 2.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    })
                    .into()
            }
        })
        .collect();
    row(segs).spacing(6).width(Length::Fill).into()
}

fn year_of(o: &RecapOverlay, from_ms: i64) -> i32 {
    match o.period {
        RecapPeriod::Year(y) => y,
        _ => time::to_local(from_ms).year,
    }
}

pub(super) fn view<'a>(app: &'a App, o: &'a RecapOverlay, ctx: Ctx) -> Element<'a, Message> {
    let t = theme::t();
    let hues = [t.media_primary, t.media_secondary, t.media_tertiary];

    let Some(summary) = o.summary.as_deref() else {
        let body = container(txt(1.0, "Loading recap", 14.0, t.on_media_variant, true))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(backdrop(hues[0]));
        let bar = container(row![space::horizontal(), close_button()].width(Length::Fill))
            .padding([12, 24]);
        return opaque(stack![body, bar].width(Length::Fill).height(Length::Fill));
    };

    let list = slides::slides(summary);
    let idx = o.slide.min(list.len().saturating_sub(1));
    let kind = list[idx];
    let hue = hues[idx % 3];
    let year = year_of(o, summary.from_ms);

    let content = slides::view(app, summary, kind, year, hue, ctx);
    let slide = motion::enter(
        SLIDE_CH[idx % SLIDE_CH.len()],
        EnterSpec::new(
            dur::MEDIUM_4.as_millis() as u64,
            Ease::EmphasizedDecelerate,
            0.0,
            Fade::Cover(t.media_surface),
        ),
        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(backdrop(hue)),
    );

    let top = container(
        row![progress(list.len(), idx, hue, ctx), close_button()]
            .spacing(16)
            .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: 14.0,
        right: 20.0,
        bottom: 0.0,
        left: 28.0,
    })
    .width(Length::Fill)
    .height(TOP_BAR);

    let mut layers: Vec<Element<'a, Message>> = vec![slide];
    if kind != Kind::Summary && kind != Kind::Empty {
        let zones = row![
            mouse_area(
                space::horizontal()
                    .width(Length::FillPortion(1))
                    .height(Length::Fill)
            )
            .on_press(Message::Recap(RecapMsg::Prev)),
            mouse_area(
                space::horizontal()
                    .width(Length::FillPortion(2))
                    .height(Length::Fill)
            )
            .on_press(Message::Recap(RecapMsg::Next)),
        ]
        .width(Length::Fill)
        .height(Length::Fill);
        layers.push(
            column![space::vertical().height(TOP_BAR), zones]
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        );
    }
    layers.push(top.into());
    opaque(stack(layers).width(Length::Fill).height(Length::Fill))
}
