//! Shared building blocks of the recap card and story: the slide clock, faded text, pictures and
//! number formatting. Everything here is cheap; nothing aggregates.

use azurose_core::listens::recap::Persona;
use azurose_core::listens::time;
use iced::widget::image::Handle;
use iced::widget::{container, image, row, space, text};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length};

use crate::motion::{self, Ease};
use crate::{Message, theme, ui};

/// Time since the shown slide (or card) started, and the size factor of the window.
#[derive(Clone, Copy)]
pub(super) struct Ctx {
    pub ms: f32,
    /// 1.0 at the default window size; text and pictures scale with it.
    pub s: f32,
    /// Window height in px.
    pub h: f32,
}

impl Ctx {
    /// Eased progress (0..1) of something that starts `delay` ms in and takes `dur` ms.
    pub fn p(&self, delay: f32, dur: f32) -> f32 {
        if !motion::enabled() {
            return 1.0;
        }
        Ease::EmphasizedDecelerate.apply((self.ms - delay) / dur)
    }

    /// Entrance of the `i`-th staggered element of a slide.
    pub fn line(&self, i: usize) -> f32 {
        self.p(90.0 + 110.0 * i as f32, 520.0)
    }

    /// A count-up value: 0 to `target` over ~900 ms after `delay`.
    pub fn count(&self, target: u64, delay: f32) -> u64 {
        (target as f64 * self.p(delay, 900.0) as f64).round() as u64
    }

    /// Hero picture size: 40% of the window height, at most 360 px.
    pub fn hero(&self) -> f32 {
        (self.h * 0.4).clamp(220.0, 360.0).round()
    }

    pub fn px(&self, v: f32) -> f32 {
        (v * self.s).round()
    }
}

pub(super) fn fade(c: Color, p: f32) -> Color {
    Color { a: c.a * p, ..c }
}

/// Rises into place while it fades in (`p` 0..1).
pub(super) fn rise<'a>(p: f32, e: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    motion::translate_y((1.0 - p) * 22.0, e)
}

/// One line of text that rises and fades in.
pub(super) fn txt<'a>(
    p: f32,
    s: impl Into<String>,
    size: f32,
    color: Color,
    bold: bool,
) -> Element<'a, Message> {
    let mut t = text(s.into())
        .size(size)
        .color(fade(color, p))
        .wrapping(text::Wrapping::None);
    if bold {
        t = t.font(theme::bold());
    }
    rise(p, t)
}

/// A label line that rises and fades in, in bold.
pub(super) fn kicker<'a>(p: f32, s: &str, color: Color) -> Element<'a, Message> {
    let t = theme::t();
    let bar = container(space::horizontal())
        .width(4)
        .height(16)
        .style(theme::fill_style(fade(color, p)));
    row![bar, txt(p, s, 14.0, t.on_media_soft, true)]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
}

/// Shortens `s` to at most `n` characters, ending in an ellipsis.
pub(super) fn trunc(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_owned();
    }
    let mut out: String = s.chars().take(n.saturating_sub(1)).collect();
    out.truncate(out.trim_end().len());
    out.push('…');
    out
}

/// A cover or artist picture, or a themed placeholder (accent wash and the initial) when none
/// is available yet. `media = true` uses the fixed dark story tokens (`media_surface_*`) so
/// yearly story placeholders stay dark regardless of light/dark app theme.
pub(super) fn pic<'a>(
    handle: Option<Handle>,
    size: f32,
    p: f32,
    initial: Option<&str>,
    round: bool,
    media: bool,
) -> Element<'a, Message> {
    let t = theme::t();
    let radius = if round { size / 2.0 } else { t.radius.medium };
    if let Some(h) = handle {
        return rise(
            p,
            image(h)
                .width(size)
                .height(size)
                .content_fit(ContentFit::Cover)
                .opacity(p)
                .border_radius(radius),
        );
    }
    let letter = initial
        .and_then(|s| s.chars().find(|c| c.is_alphanumeric()))
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default();
    let fg = if media {
        t.on_media_variant
    } else {
        t.on_surface_variant
    };
    rise(
        p,
        container(text(letter).size(size * 0.42).font(theme::bold()).color(fade(fg, p)))
            .width(size)
            .height(size)
            .center_x(size)
            .center_y(size)
            .style(move |_| {
                let t = theme::t();
                let (surf, accent_col, border_col) = if media {
                    (t.media_surface_container, t.media_primary, t.media_outline)
                } else {
                    (t.surface_container, t.primary, t.outline_variant)
                };
                container::Style {
                    background: Some(Background::Gradient(
                        iced::gradient::Linear::new(iced::Radians(2.4))
                            .add_stop(0.0, fade(motion::lerp_color(surf, accent_col, 0.35), p))
                            .add_stop(1.0, fade(surf, p))
                            .into(),
                    )),
                    border: Border {
                        color: fade(border_col, p),
                        width: 1.0,
                        radius: radius.into(),
                    },
                    ..Default::default()
                }
            }),
    )
}

/// A rounded accent bar, `w` px wide.
pub(super) fn strip<'a>(p: f32, w: f32, h: f32, media: bool) -> Element<'a, Message> {
    container(space::horizontal())
        .width((w * p).max(1.0))
        .height(h)
        .style(move |_| {
            let t = theme::t();
            let col = if media { t.media_primary } else { t.primary };
            container::Style {
                background: Some(Background::Color(col)),
                border: Border {
                    radius: (h / 2.0).into(),
                    ..Border::default()
                },
                ..Default::default()
            }
        })
        .into()
}

/// A solid rectangle (bars of the charts).
pub(super) fn block<'a>(w: Length, h: f32, color: Color) -> Element<'a, Message> {
    container(space::horizontal())
        .width(w)
        .height(h)
        .style(move |_| container::Style {
            background: Some(Background::Color(color)),
            border: Border {
                radius: theme::t().radius.extra_small.min(3.0).into(),
                ..Border::default()
            },
            ..Default::default()
        })
        .into()
}

/// A text button of the overlays: `main` is the filled call to action.
pub(super) fn action<'a>(label: &'a str, main: bool, msg: Message) -> Element<'a, Message> {
    if main {
        ui::filled_button(None, label, Some(msg))
    } else {
        ui::outlined_button(None, label, false, Some(msg))
    }
}

/// `1284` -> `1,284`.
pub(super) fn fmt_int(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Whole minutes of a duration, rounded.
pub(super) fn minutes(ms: u64) -> u64 {
    (ms + 30_000) / 60_000
}

/// `Saturday, March 14` style date of a timestamp.
pub(super) fn fmt_date(ms: i64, with_year: bool) -> String {
    const DAYS: [&str; 7] = [
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
    ];
    let d = time::to_local(ms);
    let wd = DAYS[(d.weekday % 7) as usize];
    if with_year {
        format!("{wd}, {} {}, {}", time::month_name(d.month), d.day, d.year)
    } else {
        format!("{wd}, {} {}", time::month_name(d.month), d.day)
    }
}

/// `▲ 12%` / `▼ 8%` against `prev`, `None` when there is nothing to compare with.
pub(super) fn delta(total: u64, prev: Option<u64>) -> Option<(bool, String)> {
    let prev = prev.filter(|p| *p > 0)?;
    let pct = ((total as f64 - prev as f64) / prev as f64 * 100.0).round() as i64;
    let up = pct >= 0;
    Some((
        up,
        format!("{} {}%", if up { "▲" } else { "▼" }, pct.unsigned_abs()),
    ))
}

/// Name and one-line description of a listening persona.
pub(super) fn persona_text(p: Persona) -> (&'static str, &'static str) {
    match p {
        Persona::NightOwl => ("Night owl", "Most of your music plays after dark."),
        Persona::EarlyBird => (
            "Early bird",
            "You start the day with music already playing.",
        ),
        Persona::Loyalist => (
            "The loyalist",
            "You know what you love and you keep coming back to it.",
        ),
        Persona::Explorer => (
            "The explorer",
            "Always digging for something you haven't heard.",
        ),
        Persona::Marathoner => ("The marathoner", "Long sessions, barely a pause."),
        Persona::Eclectic => ("The eclectic", "No single sound holds you for long."),
    }
}

/// Short persona tag for the monthly card.
pub(super) fn persona_tag(p: Persona) -> &'static str {
    persona_text(p).0
}
