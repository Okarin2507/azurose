//! The slides of the yearly story. Each is built from the summary in `view` with no work beyond
//! formatting; the slide clock in [`Ctx`] staggers and counts up what it shows.

use azurose_core::listens::time;
use azurose_core::listens::{
    RecapSummary, recap::RankedAlbum, recap::RankedArtist, recap::RankedTrack,
};
use iced::widget::{column, container, row, space, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use super::RecapMsg;
use super::parts::{
    Ctx, action, block, delta, fade, fmt_date, fmt_int, kicker, minutes, persona_text, pic, rise,
    strip, trunc, txt,
};
use crate::{App, Message, theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Intro,
    Empty,
    Minutes,
    First,
    Artist,
    Tracks,
    Albums,
    Months,
    Clock,
    Habits,
    Summary,
}

/// The slides worth showing for `s`, in order (those without data are skipped).
pub(super) fn slides(s: &RecapSummary) -> Vec<Kind> {
    if s.listens == 0 {
        return vec![Kind::Empty];
    }
    let mut v = vec![Kind::Intro, Kind::Minutes];
    if s.first_listen.is_some() {
        v.push(Kind::First);
    }
    if !s.top_artists.is_empty() {
        v.push(Kind::Artist);
    }
    if !s.top_tracks.is_empty() {
        v.push(Kind::Tracks);
    }
    if !s.top_albums.is_empty() {
        v.push(Kind::Albums);
    }
    if s.buckets.len() >= 2 && s.buckets.iter().any(|b| b.ms > 0) {
        v.push(Kind::Months);
    }
    if s.hours.iter().any(|h| *h > 0) {
        v.push(Kind::Clock);
    }
    if !habit_tiles(s).is_empty() {
        v.push(Kind::Habits);
    }
    v.push(Kind::Summary);
    v
}

pub(super) fn view<'a>(
    app: &'a App,
    s: &'a RecapSummary,
    kind: Kind,
    year: i32,
    hue: Color,
    ctx: Ctx,
) -> Element<'a, Message> {
    match kind {
        Kind::Intro => intro(s, year, hue, ctx),
        Kind::Empty => empty(year, ctx),
        Kind::Minutes => minutes_slide(s, year, hue, ctx),
        Kind::First => first(app, s, year, hue, ctx),
        Kind::Artist => top_artist(app, s, hue, ctx),
        Kind::Tracks => top_tracks(app, s, hue, ctx),
        Kind::Albums => top_albums(app, s, hue, ctx),
        Kind::Months => months(s, hue, ctx),
        Kind::Clock => clock(s, hue, ctx),
        Kind::Habits => habits(s, hue, ctx),
        Kind::Summary => summary(app, s, year, hue, ctx),
    }
}

fn on() -> Color {
    theme::t().on_media
}
fn soft() -> Color {
    theme::t().on_media_soft
}
fn dim() -> Color {
    theme::t().on_media_variant
}

/// The shared slide layout: kicker on top, `body` below, vertically centered under the top bar.
fn frame<'a>(
    ctx: Ctx,
    hue: Color,
    label: &str,
    body: Element<'a, Message>,
) -> Element<'a, Message> {
    centered(
        ctx,
        column![kicker(ctx.line(0), label, hue), body]
            .spacing(ctx.px(26.0))
            .width(Length::Fill)
            .into(),
    )
}

fn centered<'a>(ctx: Ctx, body: Element<'a, Message>) -> Element<'a, Message> {
    // A poster: the block is capped in width and centered both ways.
    container(
        container(body)
            .width(Length::Fill)
            .max_width(ctx.px(1100.0)),
    )
    .padding(Padding {
        top: 64.0,
        right: ctx.px(56.0),
        bottom: 28.0,
        left: ctx.px(56.0),
    })
    .width(Length::Fill)
    .height(Length::Fill)
    .center_x(Length::Fill)
    .center_y(Length::Fill)
    .into()
}

fn intro<'a>(s: &RecapSummary, year: i32, hue: Color, ctx: Ctx) -> Element<'a, Message> {
    let title = format!("Your {year} recap");
    let p = ctx.line(1);
    let hero = rise(
        p,
        text(title)
            .size(ctx.px(88.0))
            .font(theme::bold())
            .color(fade(on(), p))
            .wrapping(text::Wrapping::None),
    );
    let sub = format!(
        "{} plays across {} artists. Here is how your year sounded.",
        fmt_int(s.listens as u64),
        fmt_int(s.distinct_artists as u64)
    );
    centered(
        ctx,
        column![
            strip(ctx.p(60.0, 700.0), ctx.px(420.0), 4.0, true),
            hero,
            txt(ctx.line(2), sub, ctx.px(20.0), soft(), false),
            container(txt(
                ctx.line(4),
                "Click or press → to begin",
                12.0,
                hue,
                true
            ))
            .padding(Padding {
                top: ctx.px(22.0),
                ..Padding::ZERO
            }),
        ]
        .spacing(ctx.px(20.0))
        .into(),
    )
}

fn empty<'a>(year: i32, ctx: Ctx) -> Element<'a, Message> {
    centered(
        ctx,
        column![
            txt(ctx.line(0), format!("{year}"), ctx.px(96.0), on(), true),
            txt(
                ctx.line(1),
                "There is almost no listening to recap yet.",
                ctx.px(22.0),
                soft(),
                false
            ),
            container(action("Close", true, Message::Recap(RecapMsg::Close))).padding(Padding {
                top: 14.0,
                ..Padding::ZERO
            }),
        ]
        .spacing(ctx.px(14.0))
        .into(),
    )
}

fn minutes_slide<'a>(s: &RecapSummary, year: i32, hue: Color, ctx: Ctx) -> Element<'a, Message> {
    let t = theme::t();
    let shown = ctx.count(minutes(s.total_ms), 160.0);
    let p = ctx.line(1);
    let hero = row![
        rise(
            p,
            text(fmt_int(shown))
                .size(ctx.px(136.0))
                .font(theme::bold())
                .color(fade(on(), p))
                .wrapping(text::Wrapping::None),
        ),
        container(txt(p, "Minutes", ctx.px(26.0), hue, true)).padding(Padding {
            bottom: ctx.px(26.0),
            ..Padding::ZERO
        }),
    ]
    .spacing(ctx.px(18.0))
    .align_y(Alignment::End);
    let days = s.total_ms as f64 / 86_400_000.0;
    let eq = if days >= 1.0 {
        format!("that's {days:.1} days of music")
    } else {
        format!("that's {:.1} hours of music", days * 24.0)
    };
    let mut col =
        column![hero, txt(ctx.line(3), eq, ctx.px(30.0), soft(), true)].spacing(ctx.px(14.0));
    if let Some((up, pct)) = delta(s.total_ms, s.prev_total_ms) {
        col = col.push(txt(
            ctx.line(4),
            format!("{pct} vs {}", year - 1),
            ctx.px(22.0),
            if up {
                t.media_primary
            } else {
                t.media_tertiary
            },
            true,
        ));
    }
    col = col.push(txt(
        ctx.line(5),
        format!(
            "{} plays · {} different tracks",
            fmt_int(s.listens as u64),
            fmt_int(s.distinct_tracks as u64)
        ),
        ctx.px(17.0),
        dim(),
        false,
    ));
    frame(ctx, hue, "Total listening", col.into())
}

fn first<'a>(
    app: &'a App,
    s: &'a RecapSummary,
    year: i32,
    hue: Color,
    ctx: Ctx,
) -> Element<'a, Message> {
    let Some(f) = s.first_listen.as_ref() else {
        return space::vertical().into();
    };
    let cover = app.listen_cover(f.id.as_deref(), &f.artist, &f.album, &f.title);
    let when = fmt_date(s.first_listen_ts.unwrap_or(s.from_ms), true);
    let body = row![
        pic(cover, ctx.px(280.0), ctx.line(1), Some(&f.title), false, true),
        column![
            txt(
                ctx.line(2),
                format!("You started {year} with"),
                ctx.px(20.0),
                dim(),
                false
            ),
            txt(ctx.line(3), trunc(&f.title, 26), ctx.px(50.0), on(), true),
            txt(
                ctx.line(4),
                trunc(&f.artist, 34),
                ctx.px(28.0),
                soft(),
                false
            ),
            txt(ctx.line(5), when, ctx.px(18.0), hue, true),
        ]
        .spacing(ctx.px(10.0)),
    ]
    .spacing(ctx.px(40.0))
    .align_y(Alignment::Center);
    frame(ctx, hue, "First play of the year", body.into())
}

fn rank_row<'a>(
    p: f32,
    ctx: Ctx,
    rank: usize,
    picture: Element<'a, Message>,
    name: String,
    sub: String,
    right: String,
) -> Element<'a, Message> {
    row![
        container(txt(p, rank.to_string(), ctx.px(20.0), dim(), true)).width(ctx.px(26.0)),
        picture,
        column![
            txt(p, name, ctx.px(19.0), on(), true),
            txt(p, sub, ctx.px(13.0), dim(), false),
        ]
        .spacing(2)
        .width(Length::Fill),
        txt(p, right, ctx.px(15.0), soft(), false),
    ]
    .spacing(ctx.px(14.0))
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

fn artist_row<'a>(app: &'a App, ctx: Ctx, i: usize, a: &'a RankedArtist) -> Element<'a, Message> {
    let p = ctx.line(3 + i);
    rank_row(
        p,
        ctx,
        i + 2,
        pic(
            app.listen_artist_picture(&a.name),
            ctx.px(46.0),
            p,
            Some(&a.name),
            true,
            true,
        ),
        trunc(&a.name, 24),
        format!("{} plays", a.plays),
        format!("{} min", fmt_int(minutes(a.ms))),
    )
}

/// Hero picture next to a header and the #2-#5 list, vertically centered on each other (the hero
/// is sized to the list's height).
fn hero_row<'a>(
    ctx: Ctx,
    hero: Element<'a, Message>,
    header: iced::widget::Column<'a, Message>,
    list: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let list = column(list).spacing(ctx.px(10.0));
    let right: Element<'a, Message> = column![
        header,
        container(list).padding(Padding {
            top: ctx.px(16.0),
            ..Padding::ZERO
        })
    ]
    .width(Length::Fill)
    .max_width(ctx.px(660.0))
    .into();
    row![hero, right]
        .spacing(ctx.px(40.0))
        .align_y(Alignment::Center)
        .into()
}

fn top_artist<'a>(app: &'a App, s: &'a RecapSummary, hue: Color, ctx: Ctx) -> Element<'a, Message> {
    let a = &s.top_artists[0];
    let big = ctx.hero().max(ctx.px(340.0));
    let right = column![
        txt(
            ctx.line(1),
            "Your most played artist",
            ctx.px(18.0),
            dim(),
            false
        ),
        txt(ctx.line(2), trunc(&a.name, 16), ctx.px(58.0), on(), true),
        txt(
            ctx.line(2),
            format!(
                "{} minutes · {} plays",
                fmt_int(minutes(a.ms)),
                fmt_int(a.plays as u64)
            ),
            ctx.px(22.0),
            hue,
            true
        ),
    ]
    .spacing(ctx.px(8.0));
    let rest: Vec<Element<'a, Message>> = s
        .top_artists
        .iter()
        .skip(1)
        .take(4)
        .enumerate()
        .map(|(i, a)| artist_row(app, ctx, i, a))
        .collect();
    let body = hero_row(
        ctx,
        pic(
            app.listen_artist_picture(&a.name),
            big,
            ctx.line(1),
            Some(&a.name),
            true,
            true,
        ),
        right,
        rest,
    );
    frame(ctx, hue, "Top artist", body)
}

fn track_row<'a>(app: &'a App, ctx: Ctx, i: usize, t: &'a RankedTrack) -> Element<'a, Message> {
    let p = ctx.line(3 + i);
    let cover = app.listen_cover(t.id.as_deref(), &t.artist, &t.album, &t.title);
    rank_row(
        p,
        ctx,
        i + 2,
        pic(cover, ctx.px(46.0), p, Some(&t.title), false, true),
        trunc(&t.title, 26),
        trunc(&t.artist, 28),
        format!("{} plays", t.plays),
    )
}

fn top_tracks<'a>(app: &'a App, s: &'a RecapSummary, hue: Color, ctx: Ctx) -> Element<'a, Message> {
    let t1 = &s.top_tracks[0];
    let cover = app.listen_cover(t1.id.as_deref(), &t1.artist, &t1.album, &t1.title);
    let right = column![
        txt(
            ctx.line(1),
            "Your most played track",
            ctx.px(18.0),
            dim(),
            false
        ),
        txt(ctx.line(2), trunc(&t1.title, 20), ctx.px(46.0), on(), true),
        txt(
            ctx.line(2),
            trunc(&t1.artist, 34),
            ctx.px(24.0),
            soft(),
            false
        ),
        txt(
            ctx.line(2),
            format!(
                "{} plays · {} min",
                fmt_int(t1.plays as u64),
                fmt_int(minutes(t1.ms))
            ),
            ctx.px(20.0),
            hue,
            true
        ),
    ]
    .spacing(ctx.px(8.0));
    let rest: Vec<Element<'a, Message>> = s
        .top_tracks
        .iter()
        .skip(1)
        .take(4)
        .enumerate()
        .map(|(i, t)| track_row(app, ctx, i, t))
        .collect();
    let big = ctx.hero().max(ctx.px(340.0));
    let body = hero_row(
        ctx,
        pic(cover, big, ctx.line(1), Some(&t1.title), false, true),
        right,
        rest,
    );
    frame(ctx, hue, "Top tracks", body)
}

fn album_tile<'a>(
    app: &'a App,
    ctx: Ctx,
    a: &'a RankedAlbum,
    size: f32,
    p: f32,
    big: bool,
) -> Element<'a, Message> {
    let cover = app.listen_cover(a.id.as_deref(), &a.artist, &a.title, &a.title);
    let n = if big { 26 } else { 17 };
    column![
        pic(cover, size, p, Some(&a.title), false, true),
        txt(
            p,
            trunc(&a.title, n),
            ctx.px(if big { 22.0 } else { 14.0 }),
            on(),
            true
        ),
        txt(
            p,
            if big {
                format!("{} · {} plays", trunc(&a.artist, 22), a.plays)
            } else {
                format!("{} plays", a.plays)
            },
            ctx.px(if big { 15.0 } else { 12.0 }),
            dim(),
            false
        ),
    ]
    .spacing(ctx.px(4.0))
    .into()
}

fn top_albums<'a>(app: &'a App, s: &'a RecapSummary, hue: Color, ctx: Ctx) -> Element<'a, Message> {
    let first = album_tile(app, ctx, &s.top_albums[0], ctx.px(270.0), ctx.line(1), true);
    let tiles: Vec<Element<'a, Message>> = s
        .top_albums
        .iter()
        .skip(1)
        .take(4)
        .enumerate()
        .map(|(i, a)| album_tile(app, ctx, a, ctx.px(138.0), ctx.line(2 + i), false))
        .collect();
    let mut grid = column![].spacing(ctx.px(14.0));
    let mut it = tiles.into_iter();
    while let Some(a) = it.next() {
        let r = row![a].spacing(ctx.px(18.0));
        grid = grid.push(match it.next() {
            Some(b) => r.push(b),
            None => r,
        });
    }
    let body = row![first, grid]
        .spacing(ctx.px(48.0))
        .align_y(Alignment::Start);
    frame(ctx, hue, "Top albums", body.into())
}

fn months<'a>(s: &'a RecapSummary, hue: Color, ctx: Ctx) -> Element<'a, Message> {
    let max = s.buckets.iter().map(|b| b.ms).max().unwrap_or(1).max(1);
    let peak = s
        .buckets
        .iter()
        .enumerate()
        .max_by_key(|(_, b)| b.ms)
        .map_or(0, |(i, _)| i);
    let chart_h = ctx.px(210.0);
    let cols: Vec<Element<'a, Message>> = s
        .buckets
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let m = time::to_local(b.start_ms).month;
            let is_peak = i == peak;
            let p = ctx.p(260.0 + 55.0 * i as f32, 650.0);
            let h = (chart_h * (b.ms as f32 / max as f32) * p).max(3.0);
            let color = if is_peak { hue } else { fade(soft(), 0.5) };
            let top = s
                .monthly_top
                .iter()
                .find(|(mm, _)| *mm == m)
                .map(|(_, tr)| trunc(&tr.title, 11))
                .unwrap_or_default();
            let value: Element<'a, Message> = if is_peak {
                txt(
                    ctx.p(900.0, 400.0),
                    format!("{} min", fmt_int(minutes(b.ms))),
                    ctx.px(13.0),
                    hue,
                    true,
                )
            } else {
                space::vertical().height(ctx.px(16.0)).into()
            };
            let bar_area = container(
                column![value, block(Length::Fill, h, color)]
                    .spacing(4)
                    .align_x(Alignment::Center),
            )
            .height(chart_h + ctx.px(24.0))
            .width(Length::Fill)
            .align_y(Alignment::End);
            column![
                bar_area,
                container(txt(
                    ctx.line(2),
                    time::month_abbr(m).to_string(),
                    ctx.px(14.0),
                    if is_peak { on() } else { soft() },
                    true
                ))
                .center_x(Length::Fill),
                container(txt(
                    ctx.p(500.0 + 40.0 * i as f32, 500.0),
                    top,
                    10.0,
                    dim(),
                    false
                ))
                .center_x(Length::Fill),
            ]
            .spacing(6)
            .width(Length::FillPortion(1))
            .into()
        })
        .collect();
    let peak_name = s
        .buckets
        .get(peak)
        .map(|b| time::month_name(time::to_local(b.start_ms).month))
        .unwrap_or("");
    let body = column![
        txt(
            ctx.line(1),
            format!("{peak_name} was your biggest month"),
            ctx.px(34.0),
            on(),
            true
        ),
        row(cols).spacing(ctx.px(8.0)).width(Length::Fill),
    ]
    .spacing(ctx.px(22.0));
    frame(ctx, hue, "Month by month", body.into())
}

fn clock<'a>(s: &'a RecapSummary, hue: Color, ctx: Ctx) -> Element<'a, Message> {
    let max = s.hours.iter().copied().max().unwrap_or(1).max(1);
    let peak = s
        .hours
        .iter()
        .enumerate()
        .max_by_key(|(_, h)| **h)
        .map_or(0, |(i, _)| i);
    let chart_h = ctx.px(120.0);
    let cols: Vec<Element<'a, Message>> = s
        .hours
        .iter()
        .enumerate()
        .map(|(h, ms)| {
            let p = ctx.p(200.0 + 28.0 * h as f32, 600.0);
            let bar_h = (chart_h * (*ms as f32 / max as f32) * p).max(3.0);
            let color = if h == peak { hue } else { fade(soft(), 0.45) };
            let label = if h % 3 == 0 {
                format!("{h:02}")
            } else {
                String::new()
            };
            column![
                container(block(Length::Fill, bar_h, color))
                    .height(chart_h)
                    .width(Length::Fill)
                    .align_y(Alignment::End),
                container(txt(ctx.line(2), label, ctx.px(12.0), dim(), false))
                    .center_x(Length::Fill),
            ]
            .spacing(6)
            .width(Length::FillPortion(1))
            .into()
        })
        .collect();
    let (name, desc) = persona_text(s.persona);
    let pp = ctx.p(1150.0, 650.0);
    let reveal = column![
        txt(pp, "You are", ctx.px(14.0), dim(), true),
        rise(
            pp,
            text(name.to_owned())
                .size(ctx.px(84.0))
                .font(theme::bold())
                .color(fade(hue, pp))
                .wrapping(text::Wrapping::None)
        ),
        txt(ctx.p(1450.0, 600.0), desc, ctx.px(21.0), soft(), false),
    ]
    .spacing(ctx.px(6.0));
    let body = column![
        txt(
            ctx.line(1),
            format!("You listen most around {:02}:00", peak),
            ctx.px(30.0),
            on(),
            true
        ),
        row(cols).spacing(3).width(Length::Fill),
        container(reveal).padding(Padding {
            top: ctx.px(14.0),
            ..Padding::ZERO
        }),
    ]
    .spacing(ctx.px(18.0));
    frame(ctx, hue, "Listening clock", body.into())
}

fn tile<'a>(p: f32, ctx: Ctx, value: String, label: String, hue: Color) -> Element<'a, Message> {
    let inner = column![
        txt(p, value, ctx.px(54.0), hue, true),
        txt(p, label, ctx.px(17.0), soft(), false),
    ]
    .spacing(ctx.px(6.0));
    container(inner)
        .padding(ctx.px(22.0))
        .width(Length::FillPortion(1))
        .style(move |_| {
            let t = theme::t();
            container::Style {
                background: Some(Background::Color(fade(
                    theme::with_alpha(t.on_media, 0.06),
                    p,
                ))),
                border: Border {
                    color: fade(theme::with_alpha(t.on_media, 0.14), p),
                    width: 1.0,
                    radius: t.radius.large.into(),
                },
                ..Default::default()
            }
        })
        .into()
}

/// The habit tiles with a non-zero value as (value, label).
fn habit_tiles(s: &RecapSummary) -> Vec<(String, String)> {
    let mut v = Vec::new();
    if let Some(d) = s.busiest_day.filter(|d| d.ms > 0) {
        let l = time::to_local(d.start_ms);
        v.push((
            format!("{} {}", time::month_abbr(l.month), l.day),
            format!("busiest day · {} min", fmt_int(minutes(d.ms))),
        ));
    }
    if s.longest_streak_days > 0 {
        v.push((
            format!("{} days", s.longest_streak_days),
            "longest streak in a row".to_owned(),
        ));
    }
    if s.active_days > 0 {
        v.push((fmt_int(s.active_days as u64), "days with music".to_owned()));
    }
    if s.new_artists > 0 {
        v.push((
            fmt_int(s.new_artists as u64),
            "new artists discovered".to_owned(),
        ));
    }
    v
}

fn habits<'a>(s: &'a RecapSummary, hue: Color, ctx: Ctx) -> Element<'a, Message> {
    let mut body = column![txt(
        ctx.line(1),
        "How you listened",
        ctx.px(34.0),
        on(),
        true
    )]
    .spacing(ctx.px(18.0));
    let mut tiles = habit_tiles(s).into_iter().enumerate().peekable();
    while let Some((i, (v, l))) = tiles.next() {
        let mut r = row![tile(ctx.line(1 + i), ctx, v, l, hue)].spacing(ctx.px(18.0));
        match tiles.next() {
            Some((j, (v, l))) => r = r.push(tile(ctx.line(1 + j), ctx, v, l, hue)),
            // A lone last tile keeps half the width instead of stretching.
            None => r = r.push(space::horizontal().width(Length::FillPortion(1))),
        }
        body = body.push(r);
    }
    frame(ctx, hue, "Habits", body.into())
}

fn list_col<'a>(
    ctx: Ctx,
    title: &str,
    hue: Color,
    start: usize,
    rows: Vec<(String, String)>,
) -> Element<'a, Message> {
    let mut col =
        column![txt(ctx.line(start), title, ctx.px(13.0), hue, true)].spacing(ctx.px(9.0));
    for (i, (name, sub)) in rows.into_iter().enumerate() {
        let p = ctx.line(start + 1 + i);
        col = col.push(
            row![
                container(txt(p, (i + 1).to_string(), ctx.px(16.0), dim(), true))
                    .width(ctx.px(18.0)),
                column![
                    txt(p, name, ctx.px(16.0), on(), true),
                    txt(p, sub, ctx.px(12.0), dim(), false),
                ]
                .spacing(1),
            ]
            .spacing(ctx.px(10.0)),
        );
    }
    col.width(Length::FillPortion(1)).into()
}

fn summary<'a>(
    _app: &'a App,
    s: &'a RecapSummary,
    year: i32,
    hue: Color,
    ctx: Ctx,
) -> Element<'a, Message> {
    let (persona, _) = persona_text(s.persona);
    let left = column![
        strip(ctx.p(80.0, 700.0), ctx.px(190.0), 4.0, true),
        txt(
            ctx.line(1),
            fmt_int(ctx.count(minutes(s.total_ms), 150.0)),
            ctx.px(76.0),
            on(),
            true
        ),
        txt(ctx.line(1), "Minutes listened", ctx.px(13.0), hue, true),
        txt(
            ctx.line(2),
            format!(
                "{} plays · {} artists",
                fmt_int(s.listens as u64),
                fmt_int(s.distinct_artists as u64)
            ),
            ctx.px(14.0),
            soft(),
            false
        ),
        container(txt(ctx.line(3), persona, ctx.px(24.0), hue, true)).padding(Padding {
            top: ctx.px(10.0),
            ..Padding::ZERO
        }),
    ]
    .spacing(ctx.px(6.0))
    .width(Length::FillPortion(1));
    let artists = list_col(
        ctx,
        "Top artists",
        hue,
        1,
        s.top_artists
            .iter()
            .take(5)
            .map(|a| {
                (
                    trunc(&a.name, 22),
                    format!("{} min", fmt_int(minutes(a.ms))),
                )
            })
            .collect(),
    );
    let tracks = list_col(
        ctx,
        "Top tracks",
        hue,
        1,
        s.top_tracks
            .iter()
            .take(5)
            .map(|x| (trunc(&x.title, 24), trunc(&x.artist, 28)))
            .collect(),
    );
    let title = format!("{year} in review");
    let poster = container(row![left, artists, tracks].spacing(ctx.px(34.0)))
        .padding(ctx.px(28.0))
        .width(Length::Fill)
        .style(move |_| {
            let t = theme::t();
            container::Style {
                background: Some(Background::Color(theme::with_alpha(t.media_surface, 0.62))),
                border: Border {
                    color: theme::with_alpha(t.on_media, 0.16),
                    width: 1.0,
                    radius: t.radius.large.into(),
                },
                ..Default::default()
            }
        });
    let buttons = row![
        action("Open stats", true, Message::Recap(RecapMsg::ViewInStats)),
        action("Done", false, Message::Recap(RecapMsg::Close)),
    ]
    .spacing(12);
    frame(
        ctx,
        hue,
        &title,
        column![poster, buttons].spacing(ctx.px(22.0)).into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use azurose_core::listens::recap::{Bucket, RankedAlbum, RankedArtist, RankedTrack};

    #[test]
    fn empty_year_is_one_empty_slide() {
        assert_eq!(slides(&RecapSummary::default()), vec![Kind::Empty]);
    }

    #[test]
    fn slides_without_data_are_skipped() {
        let mut s = RecapSummary {
            listens: 40,
            total_ms: 3_600_000,
            ..Default::default()
        };
        assert_eq!(slides(&s), vec![Kind::Intro, Kind::Minutes, Kind::Summary]);
        s.top_artists.push(RankedArtist::default());
        s.top_tracks.push(RankedTrack::default());
        s.top_albums.push(RankedAlbum::default());
        s.first_listen = Some(RankedTrack::default());
        s.buckets = vec![
            Bucket {
                start_ms: 0,
                ms: 5,
                plays: 1,
            },
            Bucket {
                start_ms: 1,
                ms: 9,
                plays: 2,
            },
        ];
        s.hours[3] = 10;
        s.active_days = 3;
        assert_eq!(
            slides(&s),
            vec![
                Kind::Intro,
                Kind::Minutes,
                Kind::First,
                Kind::Artist,
                Kind::Tracks,
                Kind::Albums,
                Kind::Months,
                Kind::Clock,
                Kind::Habits,
                Kind::Summary,
            ]
        );
    }
}
