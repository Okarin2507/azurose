//! The small monthly recap card: a centered card over a scrim.

use azurose_core::listens::time;
use azurose_core::listens::{RecapPeriod, RecapSummary};
use iced::widget::{column, container, mouse_area, opaque, row, space, stack, text};
use iced::{Alignment, Element, Length, Padding};

use super::parts::{
    Ctx, action, delta, fmt_int, minutes, persona_tag, pic, strip, trunc, txt,
};
use super::{RecapMsg, RecapOverlay};
use crate::motion;
use crate::{App, Message, theme, ui};

const CARD_W: f32 = 420.0;
const INNER_W: f32 = CARD_W - 48.0;

/// The kicker: `November 2026 recap`.
fn title(period: RecapPeriod) -> String {
    match period {
        RecapPeriod::Month { year, month } => {
            format!("{} {year} recap", time::month_name(month))
        }
        other => format!("{} recap", other.label()),
    }
}

/// Name of the period before `period` for the `vs` comparison.
fn previous_label(period: RecapPeriod) -> String {
    match period.previous() {
        Some(RecapPeriod::Month { month, .. }) => time::month_name(month).to_owned(),
        Some(RecapPeriod::Year(y)) => y.to_string(),
        _ => "before".to_owned(),
    }
}

pub(super) fn view<'a>(app: &'a App, o: &'a RecapOverlay, ctx: Ctx) -> Element<'a, Message> {
    let t = theme::t();
    let head = row![
        container(space::horizontal())
            .width(4)
            .height(16)
            .style(theme::fill_style(t.primary)),
        text(title(o.period))
            .size(15.0)
            .font(theme::bold())
            .color(t.on_surface_variant),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut body = column![head, strip(1.0, INNER_W, 4.0, false)]
        .spacing(16)
        .width(INNER_W);

    match o.summary.as_deref() {
        None => {
            body = body.push(txt(1.0, "Loading recap", 13.0, t.on_surface_variant, true));
        }
        Some(s) if s.listens == 0 => {
            body = body
                .push(txt(
                    1.0,
                    "Almost no listening this period.",
                    16.0,
                    t.on_surface,
                    true,
                ))
                .push(txt(
                    1.0,
                    "Play some music and your recap fills in.",
                    13.0,
                    t.on_surface_variant,
                    false,
                ));
        }
        Some(s) => body = filled(app, o, s, ctx, body),
    }

    let loaded = o.summary.as_deref().is_some_and(|s| s.listens > 0);
    let mut buttons = row![].spacing(10);
    if loaded {
        buttons = buttons.push(action(
            "View in stats",
            true,
            Message::Recap(RecapMsg::ViewInStats),
        ));
    }
    buttons = buttons.push(action("Close", !loaded, Message::Recap(RecapMsg::Close)));
    body = body.push(buttons);

    let card = container(body)
        .padding(24)
        .width(CARD_W)
        .style(theme::modal_style);

    let scrim = motion::enter(
        "recap-scrim",
        motion::dialog_scrim(theme::with_alpha(t.scrim, 0.56)),
        mouse_area(space::horizontal().width(Length::Fill).height(Length::Fill))
            .on_press(Message::Recap(RecapMsg::Close)),
    );
    let card = motion::enter(
        "recap-card",
        motion::dialog_card(t.surface_container_high),
        opaque(card),
    );
    let centered = container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .padding(Padding::from(16.0));
    opaque(
        stack![opaque(scrim), centered]
            .width(Length::Fill)
            .height(Length::Fill),
    )
}

fn filled<'a>(
    app: &'a App,
    o: &'a RecapOverlay,
    s: &'a RecapSummary,
    ctx: Ctx,
    body: iced::widget::Column<'a, Message>,
) -> iced::widget::Column<'a, Message> {
    let t = theme::t();
    // Big minutes count up with the card.
    let mins = ctx.count(minutes(s.total_ms), 120.0);
    let big = row![
        text(fmt_int(mins))
            .size(64)
            .font(theme::bold())
            .color(t.on_surface)
            .wrapping(text::Wrapping::None),
        container(txt(1.0, "Minutes", 13.0, t.primary, true)).padding(Padding {
            bottom: 12.0,
            ..Padding::ZERO
        }),
    ]
    .spacing(10)
    .align_y(Alignment::End);

    let mut stats = row![txt(
        1.0,
        format!(
            "{} plays · {} artists",
            fmt_int(s.listens as u64),
            fmt_int(s.distinct_artists as u64)
        ),
        13.0,
        t.on_surface_variant,
        false
    )]
    .spacing(6);
    if let Some((up, pct)) = delta(s.total_ms, s.prev_total_ms) {
        stats = stats
            .push(txt(1.0, "·", 13.0, t.on_surface_variant, false))
            .push(txt(
                1.0,
                format!("{pct} vs {}", previous_label(o.period)),
                13.0,
                if up { t.primary } else { t.error },
                true,
            ));
    }

    let mut body = body.push(big).push(stats);

    if let Some(a) = s.top_artists.first() {
        let pic_h = app.listen_artist_picture(&a.name);
        body = body.push(item_row(
            pic(pic_h, 52.0, 1.0, Some(&a.name), true, false),
            "Top artist",
            trunc(&a.name, 28),
            format!("{} min · {} plays", fmt_int(minutes(a.ms)), a.plays),
        ));
    }
    if let Some(tr) = s.top_tracks.first() {
        let cover = app.listen_cover(tr.id.as_deref(), &tr.artist, &tr.album, &tr.title);
        body = body.push(item_row(
            pic(cover, 52.0, 1.0, Some(&tr.title), false, false),
            "Top track",
            trunc(&tr.title, 28),
            format!("{} · {} plays", trunc(&tr.artist, 22), tr.plays),
        ));
    }

    let tag = ui::badge(
        persona_tag(s.persona),
        t.secondary_container,
        t.on_secondary_container,
    );
    body.push(tag)
}

fn item_row<'a>(
    picture: Element<'a, Message>,
    label: &str,
    name: String,
    detail: String,
) -> Element<'a, Message> {
    let t = theme::t();
    row![
        picture,
        column![
            txt(1.0, label, 12.0, t.on_surface_variant, true),
            txt(1.0, name, 16.0, t.on_surface, true),
            txt(1.0, detail, 12.0, t.on_surface_variant, false),
        ]
        .spacing(2),
    ]
    .spacing(14)
    .align_y(Alignment::Center)
    .into()
}
