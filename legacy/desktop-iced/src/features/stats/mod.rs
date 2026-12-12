//! The Stats tab: listening statistics for a period (overview, rankings, history) and the
//! history data tools (import, export, clear). The "Stats" heading comes from the shared page
//! header (`views::library::view_header`).
//!
//! Everything shown is read from the coordinator's `RecapSummary` (`App::last_recap`); the view
//! only slices and formats it.

use azurose_core::listens::recap::{Persona, RankedAlbum, RankedArtist, RankedTrack};
use azurose_core::listens::time;
use azurose_core::listens::{Listen, ListenSource, RecapPeriod, RecapSummary};
use iced::font::Font;
use iced::widget::text::Wrapping;
use iced::widget::{column, container, row, scrollable, space, text, tooltip};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Vector};

use crate::features::library::fit_owned;
use crate::features::recap::RecapMsg;
use crate::media::covers::{render_artist_cover, render_cover};
use crate::motion::button;
use crate::ui::dropdown::dropdown;
use crate::ui::icons;
use crate::ui::smooth_scroll::smooth;
use crate::{App, Message, StatsPicker, StatsPickerKind, StatsSection, Tab, now_ms, theme, ui};

mod charts;
use charts::{Grain, Series, bar_chart};

/// Rows shown per "top" block on the Overview.
const TOP_N: usize = 5;
/// Width of the card of a top artist / album.
const CARD_W: f32 = 132.0;

// ---------------------------------------------------------------------------------------------
// Formatting
// ---------------------------------------------------------------------------------------------

/// `1234567` -> `1,234,567`.
fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Listening time: minutes, or hours from 600 minutes up.
fn duration(ms: u64) -> String {
    let min = ms / 60_000;
    if min >= 600 {
        format!("{} h", thousands(min / 60))
    } else {
        format!("{} min", thousands(min))
    }
}

fn plays_line(plays: u32, ms: u64) -> String {
    format!(
        "{} {} · {}",
        thousands(plays as u64),
        if plays == 1 { "play" } else { "plays" },
        duration(ms)
    )
}

/// `2 h ago` for recent listens, the date for older ones.
fn when(ts: i64, now: i64) -> String {
    let secs = (now - ts).max(0) / 1000;
    match secs {
        0..=59 => "just now".to_owned(),
        60..=3599 => format!("{} min ago", secs / 60),
        3600..=86_399 => format!("{} h ago", secs / 3600),
        86_400..=604_799 => format!("{} d ago", secs / 86_400),
        _ => {
            let at = time::to_local(ts);
            format!("{} {} {}", at.day, time::month_abbr(at.month), at.year)
        }
    }
}

fn persona_text(p: Persona) -> (&'static str, &'static str) {
    match p {
        Persona::NightOwl => ("Night owl", "Most of your listening happens after dark."),
        Persona::EarlyBird => ("Early bird", "You start the day with music."),
        Persona::Loyalist => ("Loyalist", "One artist dominates your rotation."),
        Persona::Explorer => ("Explorer", "You keep finding new artists."),
        Persona::Marathoner => ("Marathoner", "Long sessions and long streaks."),
        Persona::Eclectic => ("Eclectic", "A little of everything."),
    }
}

/// Color of the `i`-th source in the list, as a tint of M3 primary.
fn source_color(i: usize) -> Color {
    theme::with_alpha(
        theme::t().primary,
        [1.0, 0.72, 0.50, 0.34, 0.24, 0.16][i.min(5)],
    )
}

// ---------------------------------------------------------------------------------------------
// Small building blocks
// ---------------------------------------------------------------------------------------------

fn label_text<'a>(label: &str, size: f32, color: Color) -> Element<'a, Message> {
    text(label.to_owned()).size(size).color(color).into()
}

fn muted<'a>(s: impl text::IntoFragment<'a>, size: f32) -> Element<'a, Message> {
    text(s)
        .size(size)
        .color(theme::t().on_surface_variant)
        .into()
}

fn chip<'a>(label: String, active: bool, msg: Option<Message>) -> Element<'a, Message> {
    ui::filter_chip(label, active, msg)
}

fn arrow<'a>(icon_name: &'static str, msg: Option<Message>) -> Element<'a, Message> {
    ui::icon_button_sized(icon_name, 18.0, 32.0, false, None, msg)
}

fn action_button<'a>(label: &str, msg: Message, accent: bool) -> Element<'a, Message> {
    if accent {
        ui::filled_button(None, label, Some(msg))
    } else {
        ui::outlined_button(None, label, false, Some(msg))
    }
}

fn danger_button<'a>(label: &str, armed: bool, msg: Message) -> Element<'a, Message> {
    ui::danger_button(label, armed, Some(msg))
}

/// A row of a ranked list: transparent, tinted on hover.
fn list_row_style(hot: bool) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_t, st| {
        let t = theme::t();
        let hover = hot && matches!(st, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if hover {
                theme::with_alpha(t.on_surface, 0.08)
            } else {
                Color::TRANSPARENT
            })),
            text_color: t.on_surface,
            border: theme::rounded(t.radius.small),
            ..Default::default()
        }
    }
}

fn divider<'a>() -> Element<'a, Message> {
    ui::divider()
}

/// A KPI tile: label, big value, optional delta line.
fn tile<'a>(label: &str, value: String, sub: Option<(String, Color)>) -> Element<'a, Message> {
    let t = theme::t();
    let mut col = column![
        label_text(label, 12.0, t.on_surface_variant),
        text(value).size(26).font(theme::bold()).color(t.on_surface),
    ]
    .spacing(4);
    col = col.push(match sub {
        Some((s, c)) => text(s).size(12).color(c),
        None => text(" ").size(12),
    });
    container(col.width(Length::Fill))
        .padding([12, 14])
        .width(Length::Fill)
        .style(|_t| container::Style {
            background: Some(Background::Color(theme::t().surface_container)),
            border: theme::rounded(theme::t().radius.medium),
            ..Default::default()
        })
        .into()
}

fn delta(total: u64, prev: Option<u64>) -> Option<(String, Color)> {
    let prev = prev.filter(|&p| p > 0)?;
    let pct = (total as f64 - prev as f64) / prev as f64 * 100.0;
    let t = theme::t();
    let up = pct >= 0.0;
    Some((
        format!(
            "{} {:.0}% vs previous",
            if up { "▲" } else { "▼" },
            pct.abs()
        ),
        if up { t.primary } else { t.error },
    ))
}

/// A panel with a "See all" button below its content.
fn see_all<'a>(section: StatsSection) -> Element<'a, Message> {
    row![
        space::horizontal(),
        ui::text_button(
            "See all",
            Some("chevronright"),
            Some(Message::StatsSetSection(section)),
        ),
    ]
    .into()
}

/// A section of the page: a panel with a title.
fn panel<'a>(title: &str, body: Element<'a, Message>) -> Element<'a, Message> {
    ui::section_card(title, body)
}

// ---------------------------------------------------------------------------------------------
// Period bar and section tabs
// ---------------------------------------------------------------------------------------------

fn period_bar(app: &App, can_recap: bool) -> Element<'_, Message> {
    let sel = app.stats_period;
    let now = time::to_local(now_ms());
    let cur_month = (now.year, now.month);

    // Month stepper: shows the selected month, or the current one when another period is shown.
    let (my, mm) = match sel {
        RecapPeriod::Month { year, month } => (year, month),
        _ => cur_month,
    };
    let month_label = format!("{} {my}", time::month_abbr(mm));
    let prev_month = if mm == 1 { (my - 1, 12) } else { (my, mm - 1) };
    let next_month = if mm == 12 { (my + 1, 1) } else { (my, mm + 1) };
    let month =
        |(year, month): (i32, u32)| Message::StatsSetPeriod(RecapPeriod::Month { year, month });
    let month_open = matches!(app.stats_picker, Some(StatsPicker::Month { .. }));
    let month_stepper = row![
        ui::m3_tooltip(
            arrow(
                "chevronleft",
                (prev_month.0 >= StatsPicker::FIRST_YEAR).then(|| month(prev_month))
            ),
            "Previous month",
            tooltip::Position::Bottom,
        ),
        dropdown(
            picker_chip(
                month_label,
                matches!(sel, RecapPeriod::Month { .. }),
                month_open,
                StatsPickerKind::Month,
            ),
            app.stats_picker
                .filter(|_| month_open)
                .map(|p| picker_popup(p, sel, now.year, cur_month)),
            Message::StatsPickerClose,
        ),
        ui::m3_tooltip(
            arrow(
                "chevronright",
                (next_month <= cur_month).then(|| month(next_month))
            ),
            "Next month",
            tooltip::Position::Bottom,
        ),
    ]
    .spacing(2)
    .align_y(Alignment::Center);

    let year = match sel {
        RecapPeriod::Year(y) => y,
        _ => now.year,
    };
    let year_msg = |y: i32| Message::StatsSetPeriod(RecapPeriod::Year(y));
    let year_open = matches!(app.stats_picker, Some(StatsPicker::Year { .. }));
    let year_stepper = row![
        ui::m3_tooltip(
            arrow(
                "chevronleft",
                (year > StatsPicker::FIRST_YEAR).then(|| year_msg(year - 1))
            ),
            "Previous year",
            tooltip::Position::Bottom,
        ),
        dropdown(
            picker_chip(
                year.to_string(),
                matches!(sel, RecapPeriod::Year(_)),
                year_open,
                StatsPickerKind::Year,
            ),
            app.stats_picker
                .filter(|_| year_open)
                .map(|p| picker_popup(p, sel, now.year, cur_month)),
            Message::StatsPickerClose,
        ),
        ui::m3_tooltip(
            arrow(
                "chevronright",
                (year < now.year).then(|| year_msg(year + 1))
            ),
            "Next year",
            tooltip::Position::Bottom,
        ),
    ]
    .spacing(2)
    .align_y(Alignment::Center);

    let fixed = |label: &str, p: RecapPeriod| {
        chip(label.to_owned(), sel == p, Some(Message::StatsSetPeriod(p)))
    };

    let controls = row![
        fixed("This week", RecapPeriod::ThisWeek),
        fixed("4 weeks", RecapPeriod::Last4Weeks),
        fixed("6 months", RecapPeriod::Last6Months),
        fixed("Lifetime", RecapPeriod::Lifetime),
        container(space::horizontal()).width(8),
        month_stepper,
        year_stepper,
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .wrap();

    let mut trailing = row![].spacing(8).align_y(Alignment::Center);
    let updating = app
        .last_recap
        .as_ref()
        .is_none_or(|r| r.0 != app.stats_request);
    if updating && app.listens_count > 0 {
        trailing = trailing.push(label_text("Updating…", 12.0, theme::t().on_surface_variant));
    }
    if can_recap {
        trailing = trailing.push(ui::m3_tooltip(
            action_button("Open recap", Message::Recap(RecapMsg::Open(sel)), true),
            "Open your listening recap for this period",
            tooltip::Position::Top,
        ));
    }
    row![container(controls).width(Length::Fill), trailing]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}

/// The month / year chip of the period bar: opens its picker.
fn picker_chip<'a>(
    label: String,
    active: bool,
    open: bool,
    kind: StatsPickerKind,
) -> Element<'a, Message> {
    let t = theme::t();
    let on = active || open;
    let fg = if on {
        t.on_secondary_container
    } else {
        t.on_surface_variant
    };
    let btn: Element<'a, Message> = button(
        container(
            row![
                text(label).size(12.0).font(theme::bold()).color(fg),
                icons::icon("chevrondown", 14.0, fg),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .height(Length::Fixed(ui::dim::CHIP_H))
        .align_y(Alignment::Center),
    )
    .padding([0, 12])
    .style(move |_t, status| {
        let t = theme::t();
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if on {
                if hot {
                    t.state_layer(t.secondary_container, t.on_secondary_container, 0.08)
                } else {
                    t.secondary_container
                }
            } else if hot {
                t.state_layer(t.surface_container_high, t.on_surface, 0.08)
            } else {
                t.surface_container_high
            })),
            text_color: fg,
            border: theme::rounded(t.radius.full),
            ..Default::default()
        }
    })
    .on_press(Message::StatsPickerToggle(kind))
    .into();
    let tip = match kind {
        StatsPickerKind::Month => "Choose a month",
        StatsPickerKind::Year => "Choose a year",
    };
    ui::m3_tooltip(btn, tip, tooltip::Position::Bottom)
}

/// Width of the month / year picker.
const PICKER_W: f32 = 280.0;

/// The calendar under the month or year chip: a page of twelve months (of one year) or twelve
/// years; picking one shows that period. Months and years in the future are disabled.
fn picker_popup<'a>(
    picker: StatsPicker,
    sel: RecapPeriod,
    cur_year: i32,
    cur_month: (i32, u32),
) -> Element<'a, Message> {
    let t = theme::t();
    let title = match picker {
        StatsPicker::Month { year } => year.to_string(),
        StatsPicker::Year { last } => format!(
            "{} – {last}",
            (last - StatsPicker::YEARS_PER_PAGE + 1).max(StatsPicker::FIRST_YEAR)
        ),
    };
    let nav = |delta: i32| {
        picker
            .can_shift(delta, cur_year)
            .then_some(Message::StatsPickerShift(delta))
    };
    let header = row![
        ui::m3_tooltip(
            arrow("chevronleft", nav(-1)),
            "Previous page",
            tooltip::Position::Top,
        ),
        container(
            text(title)
                .size(15.0)
                .font(theme::bold())
                .color(t.on_surface)
        )
        .width(Length::Fill)
        .align_x(Alignment::Center),
        ui::m3_tooltip(
            arrow("chevronright", nav(1)),
            "Next page",
            tooltip::Position::Top,
        ),
    ]
    .align_y(Alignment::Center);

    // (label, selected, is the current one, message when selectable)
    let cells: Vec<(String, bool, bool, Option<Message>)> = match picker {
        StatsPicker::Month { year } => (1..=12)
            .map(|month| {
                let p = RecapPeriod::Month { year, month };
                (
                    time::month_abbr(month).to_owned(),
                    sel == p,
                    (year, month) == cur_month,
                    ((year, month) <= cur_month).then_some(Message::StatsSetPeriod(p)),
                )
            })
            .collect(),
        StatsPicker::Year { last } => (last - StatsPicker::YEARS_PER_PAGE + 1..=last)
            .map(|y| {
                let p = RecapPeriod::Year(y);
                (
                    y.to_string(),
                    sel == p,
                    y == cur_year,
                    (StatsPicker::FIRST_YEAR..=cur_year)
                        .contains(&y)
                        .then_some(Message::StatsSetPeriod(p)),
                )
            })
            .collect(),
    };
    let mut grid = column![].spacing(6);
    let mut cells = cells.into_iter().peekable();
    while cells.peek().is_some() {
        let line: Vec<Element<'a, Message>> = cells
            .by_ref()
            .take(4)
            .map(|(label, selected, current, msg)| picker_cell(label, selected, current, msg))
            .collect();
        grid = grid.push(row(line).spacing(6));
    }

    let (jump_label, jump) = match picker {
        StatsPicker::Month { .. } => (
            "This month",
            RecapPeriod::Month {
                year: cur_month.0,
                month: cur_month.1,
            },
        ),
        StatsPicker::Year { .. } => ("This year", RecapPeriod::Year(cur_year)),
    };
    let footer = row![
        space::horizontal(),
        ui::text_button(
            jump_label,
            None,
            (sel != jump).then_some(Message::StatsSetPeriod(jump)),
        ),
    ];

    container(column![header, grid, footer].spacing(12))
        .padding(12)
        .width(PICKER_W)
        .style(|_t| {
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
        })
        .into()
}

/// One month or year of the picker.
fn picker_cell<'a>(
    label: String,
    selected: bool,
    current: bool,
    msg: Option<Message>,
) -> Element<'a, Message> {
    let t = theme::t();
    let enabled = msg.is_some();
    let color = if !enabled {
        t.disabled_content()
    } else if selected {
        t.on_secondary_container
    } else if current {
        t.primary
    } else {
        t.on_surface
    };
    button(
        container(text(label).size(13.0).font(theme::bold()).color(color))
            .width(Length::Fill)
            .align_x(Alignment::Center),
    )
    .padding([8, 0])
    .width(Length::Fill)
    .style(move |_th, st| {
        let t = theme::t();
        let hot = enabled && matches!(st, button::Status::Hovered | button::Status::Pressed);
        let bg = if selected {
            if hot {
                t.state_layer(t.secondary_container, t.on_secondary_container, 0.08)
            } else {
                t.secondary_container
            }
        } else if hot {
            theme::with_alpha(t.on_surface, 0.08)
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: color,
            border: Border {
                color: if current && !selected {
                    t.primary
                } else {
                    Color::TRANSPARENT
                },
                width: if current && !selected { 2.0 } else { 0.0 },
                radius: t.radius.small.into(),
            },
            ..Default::default()
        }
    })
    .on_press_maybe(msg)
    .into()
}

fn section_tabs(app: &App) -> Element<'_, Message> {
    let sections = [
        (StatsSection::Overview, "Overview"),
        (StatsSection::Tracks, "Tracks"),
        (StatsSection::Artists, "Artists"),
        (StatsSection::Albums, "Albums"),
        (StatsSection::History, "History"),
    ];
    let active_idx = sections
        .iter()
        .position(|(s, _)| *s == app.stats_section)
        .unwrap_or(0);
    crate::features::shell::widgets::underline_tabs(
        sections
            .iter()
            .map(|&(section, label)| (label.to_owned(), Message::StatsSetSection(section)))
            .collect(),
        Some(active_idx),
        None,
    )
}

// ---------------------------------------------------------------------------------------------
// Ranked rows
// ---------------------------------------------------------------------------------------------

fn rank_cell<'a>(i: usize) -> Element<'a, Message> {
    container(
        text(format!("{:02}", i + 1))
            .size(18)
            .font(Font::MONOSPACE)
            .color(theme::t().on_surface_variant),
    )
    .width(40)
    .align_x(Alignment::Center)
    .into()
}

fn stat_cell<'a>(plays: u32, ms: u64) -> Element<'a, Message> {
    column![
        text(format!(
            "{} {}",
            thousands(plays as u64),
            if plays == 1 { "play" } else { "plays" }
        ))
        .size(13)
        .color(theme::t().on_surface),
        text(duration(ms))
            .size(12)
            .color(theme::t().on_surface_variant),
    ]
    .spacing(2)
    .align_x(Alignment::End)
    .width(Length::Fixed(96.0))
    .into()
}

/// The pixel budget of a row's title column.
fn title_budget(app: &App) -> f32 {
    (app.window_size.width - 120.0 - 40.0 - 52.0 - 96.0 - 72.0 - 32.0).max(160.0)
}

fn row_shell<'a>(
    content: impl Into<Element<'a, Message>>,
    msg: Option<Message>,
) -> Element<'a, Message> {
    let hot = msg.is_some();
    button(content)
        .padding([6, 8])
        .width(Length::Fill)
        .style(list_row_style(hot))
        .on_press_maybe(msg)
        .into()
}

fn track_rank_row<'a>(
    app: &'a App,
    i: usize,
    tr: &'a RankedTrack,
    budget: f32,
) -> Element<'a, Message> {
    let accent = theme::t().primary;
    let cover = app.listen_cover(tr.id.as_deref(), &tr.artist, &tr.album, &tr.title);
    let msg = tr
        .id
        .as_deref()
        .and_then(|id| app.lookup_track(id))
        .map(|track| Message::PlayTrackFromList(vec![track.clone()], 0));
    let sub = if tr.album.is_empty() {
        tr.artist.clone()
    } else {
        format!("{} · {}", tr.artist, tr.album)
    };
    row_shell(
        row![
            rank_cell(i),
            render_cover(
                cover.as_ref(),
                44.0,
                theme::t().radius.small,
                accent,
                &tr.title
            ),
            column![
                text(fit_owned(tr.title.clone(), budget, 14.0))
                    .size(14)
                    .font(theme::bold())
                    .color(theme::t().on_surface)
                    .wrapping(Wrapping::None),
                text(fit_owned(sub, budget, 12.0))
                    .size(12)
                    .color(theme::t().on_surface_variant)
                    .wrapping(Wrapping::None),
            ]
            .spacing(3)
            .width(Length::Fill),
            stat_cell(tr.plays, tr.ms),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
        msg,
    )
}

fn artist_rank_row<'a>(
    app: &'a App,
    i: usize,
    ar: &'a RankedArtist,
    budget: f32,
) -> Element<'a, Message> {
    let pic = app.listen_artist_picture(&ar.name);
    let key = crate::playback::library_view::artist_key(&ar.name);
    let msg = app.find_artist(&key).map(|_| Message::OpenArtist(key));
    row_shell(
        row![
            rank_cell(i),
            render_artist_cover(pic.as_ref(), 44.0, theme::t().radius.small),
            container(
                text(fit_owned(ar.name.clone(), budget, 14.0))
                    .size(14)
                    .font(theme::bold())
                    .color(theme::t().on_surface)
                    .wrapping(Wrapping::None)
            )
            .width(Length::Fill),
            stat_cell(ar.plays, ar.ms),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
        msg,
    )
}

fn album_rank_row<'a>(
    app: &'a App,
    i: usize,
    al: &'a RankedAlbum,
    budget: f32,
) -> Element<'a, Message> {
    let accent = theme::t().primary;
    let cover = app.listen_cover(al.id.as_deref(), &al.artist, &al.title, "");
    row_shell(
        row![
            rank_cell(i),
            render_cover(
                cover.as_ref(),
                44.0,
                theme::t().radius.small,
                accent,
                &al.title
            ),
            column![
                text(fit_owned(al.title.clone(), budget, 14.0))
                    .size(14)
                    .font(theme::bold())
                    .color(theme::t().on_surface)
                    .wrapping(Wrapping::None),
                text(fit_owned(al.artist.clone(), budget, 12.0))
                    .size(12)
                    .color(theme::t().on_surface_variant)
                    .wrapping(Wrapping::None),
            ]
            .spacing(3)
            .width(Length::Fill),
            stat_cell(al.plays, al.ms),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
        None,
    )
}

fn list_body<'a>(rows: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    if rows.is_empty() {
        return muted("Nothing played in this period.", 12.0);
    }
    column(rows).spacing(2).width(Length::Fill).into()
}

// ---------------------------------------------------------------------------------------------
// Overview
// ---------------------------------------------------------------------------------------------

fn kpis<'a>(app: &'a App, s: &'a RecapSummary) -> Element<'a, Message> {
    let t = theme::t();
    let tiles = vec![
        tile(
            "Listening time",
            duration(s.total_ms),
            delta(s.total_ms, s.prev_total_ms),
        ),
        tile("Plays", thousands(s.listens as u64), None),
        tile("Tracks", thousands(s.distinct_tracks as u64), None),
        tile("Artists", thousands(s.distinct_artists as u64), None),
        tile("Albums", thousands(s.distinct_albums as u64), None),
        tile(
            "Active days",
            thousands(s.active_days as u64),
            (s.longest_streak_days > 1).then(|| {
                (
                    format!("{}-day best streak", s.longest_streak_days),
                    t.on_surface_variant,
                )
            }),
        ),
    ];
    let mut tiles = tiles.into_iter();
    if app.window_size.width >= 1000.0 {
        row(tiles).spacing(10).into()
    } else {
        let first: Vec<_> = tiles.by_ref().take(3).collect();
        column![row(first).spacing(10), row(tiles).spacing(10)]
            .spacing(10)
            .into()
    }
}

fn persona_panel(s: &RecapSummary) -> Element<'_, Message> {
    let t = theme::t();
    let (name, blurb) = persona_text(s.persona);
    let badge = container(
        text(name)
            .size(14.0)
            .font(theme::bold())
            .color(t.on_secondary_container),
    )
    .padding([6, 14])
    .style(|_t| {
        let t = theme::t();
        container::Style {
            background: Some(Background::Color(t.secondary_container)),
            border: theme::rounded(t.radius.small),
            ..Default::default()
        }
    });
    let mut extra = column![].spacing(4);
    if let Some(day) = &s.busiest_day {
        let at = time::to_local(day.start_ms);
        extra = extra.push(muted(
            format!(
                "Busiest day: {} {} · {}",
                at.day,
                time::month_abbr(at.month),
                duration(day.ms)
            ),
            12.0,
        ));
    }
    if s.new_artists > 0 {
        extra = extra.push(muted(
            format!("{} new artists discovered", thousands(s.new_artists as u64)),
            12.0,
        ));
    }
    panel(
        "Listener type",
        column![badge, text(blurb).size(13).color(t.on_surface), extra,]
            .spacing(10)
            .align_x(Alignment::Start)
            .into(),
    )
}

fn sources_panel(s: &RecapSummary) -> Element<'_, Message> {
    let t = theme::t();
    let total: u64 = s.sources.iter().map(|&(_, n)| n as u64).sum::<u64>().max(1);
    let segs: Vec<Element<'_, Message>> = s
        .sources
        .iter()
        .enumerate()
        .map(|(i, &(_, n))| {
            container(space::horizontal())
                .width(Length::FillPortion(
                    ((n as u64 * 1000 / total) as u16).max(1),
                ))
                .height(8)
                .style(theme::fill_style(source_color(i)))
                .into()
        })
        .collect();
    let bar: Element<'_, Message> = container(row(segs).spacing(2)).width(Length::Fill).into();
    let legend: Vec<Element<'_, Message>> = s
        .sources
        .iter()
        .enumerate()
        .map(|(i, &(src, n))| {
            row![
                container(space::horizontal())
                    .width(8)
                    .height(8)
                    .style(theme::fill_style(source_color(i))),
                text(format!(
                    "{} · {} ({}%)",
                    src.label(),
                    thousands(n as u64),
                    (n as u64 * 100 + total / 2) / total
                ))
                .size(12)
                .color(t.on_surface),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
        })
        .collect();
    panel(
        "Sources",
        column![bar, row(legend).spacing(16).wrap().vertical_spacing(6)]
            .spacing(12)
            .into(),
    )
}

fn art_card<'a>(
    pic: Element<'a, Message>,
    name: String,
    sub: String,
    msg: Option<Message>,
) -> Element<'a, Message> {
    let body = column![
        pic,
        text(fit_owned(name, CARD_W - 4.0, 13.0))
            .size(13)
            .font(theme::bold())
            .color(theme::t().on_surface)
            .wrapping(Wrapping::None),
        text(fit_owned(sub, CARD_W - 4.0, 12.0))
            .size(12)
            .color(theme::t().on_surface_variant)
            .wrapping(Wrapping::None),
    ]
    .spacing(4)
    .width(Length::Fixed(CARD_W));
    button(body)
        .padding(4)
        .style(list_row_style(msg.is_some()))
        .on_press_maybe(msg)
        .into()
}

fn overview<'a>(app: &'a App, s: &'a RecapSummary) -> Element<'a, Message> {
    let t = theme::t();
    let accent = t.primary;
    let budget = title_budget(app);

    let chart = panel(
        "Activity",
        column![
            bar_chart(Series::Buckets(&s.buckets, Grain::of(s.period)), 150.0),
            muted(
                format!("Listening time per {}", Grain::of(s.period).unit()),
                12.0
            ),
        ]
        .spacing(8)
        .into(),
    );

    let clock = panel("Listening clock", bar_chart(Series::Hours(&s.hours), 110.0));
    let weekdays = panel("Weekdays", bar_chart(Series::Weekdays(&s.weekdays), 110.0));

    let artist_cards: Vec<Element<'a, Message>> = s
        .top_artists
        .iter()
        .take(TOP_N)
        .map(|ar| {
            let pic = app.listen_artist_picture(&ar.name);
            let key = crate::playback::library_view::artist_key(&ar.name);
            let msg = app.find_artist(&key).map(|_| Message::OpenArtist(key));
            art_card(
                render_artist_cover(pic.as_ref(), CARD_W - 8.0, t.radius.medium),
                ar.name.clone(),
                plays_line(ar.plays, ar.ms),
                msg,
            )
        })
        .collect();
    let top_artists = panel(
        "Top artists",
        column![cards_row(artist_cards), see_all(StatsSection::Artists)]
            .spacing(10)
            .into(),
    );

    let track_rows: Vec<_> = s
        .top_tracks
        .iter()
        .take(TOP_N)
        .enumerate()
        .map(|(i, tr)| track_rank_row(app, i, tr, budget))
        .collect();
    let top_tracks = panel(
        "Top tracks",
        column![list_body(track_rows), see_all(StatsSection::Tracks)]
            .spacing(10)
            .into(),
    );

    let album_cards: Vec<Element<'a, Message>> = s
        .top_albums
        .iter()
        .take(TOP_N)
        .map(|al| {
            let cover = app.listen_cover(al.id.as_deref(), &al.artist, &al.title, "");
            art_card(
                render_cover(
                    cover.as_ref(),
                    CARD_W - 8.0,
                    t.radius.medium,
                    accent,
                    &al.title,
                ),
                al.title.clone(),
                al.artist.clone(),
                None,
            )
        })
        .collect();
    let top_albums = panel(
        "Top albums",
        column![cards_row(album_cards), see_all(StatsSection::Albums)]
            .spacing(10)
            .into(),
    );

    column![
        kpis(app, s),
        chart,
        row![
            container(clock).width(Length::FillPortion(3)),
            container(weekdays).width(Length::FillPortion(2)),
        ]
        .spacing(16),
        row![
            container(persona_panel(s)).width(Length::FillPortion(2)),
            container(sources_panel(s)).width(Length::FillPortion(3)),
        ]
        .spacing(16),
        top_artists,
        top_tracks,
        top_albums,
    ]
    .spacing(16)
    .into()
}

fn cards_row<'a>(cards: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    if cards.is_empty() {
        return muted("Nothing played in this period.", 12.0);
    }
    row(cards).spacing(12).wrap().vertical_spacing(12).into()
}

// ---------------------------------------------------------------------------------------------
// Ranked sections and history
// ---------------------------------------------------------------------------------------------

fn tracks_section<'a>(app: &'a App, s: &'a RecapSummary) -> Element<'a, Message> {
    let budget = title_budget(app);
    let rows = s
        .top_tracks
        .iter()
        .enumerate()
        .map(|(i, tr)| track_rank_row(app, i, tr, budget))
        .collect();
    panel("Top tracks", list_body(rows))
}

fn artists_section<'a>(app: &'a App, s: &'a RecapSummary) -> Element<'a, Message> {
    let budget = title_budget(app);
    let rows = s
        .top_artists
        .iter()
        .enumerate()
        .map(|(i, ar)| artist_rank_row(app, i, ar, budget))
        .collect();
    panel("Top artists", list_body(rows))
}

fn albums_section<'a>(app: &'a App, s: &'a RecapSummary) -> Element<'a, Message> {
    let budget = title_budget(app);
    let rows = s
        .top_albums
        .iter()
        .enumerate()
        .map(|(i, al)| album_rank_row(app, i, al, budget))
        .collect();
    panel("Top albums", list_body(rows))
}

fn history_row<'a>(l: &'a Listen, now: i64, budget: f32) -> Element<'a, Message> {
    let t = theme::t();
    let label = l.src.label().to_owned();
    let src_color = source_color(
        [
            ListenSource::Local,
            ListenSource::Spotify,
            ListenSource::AppleMusic,
            ListenSource::LastFm,
            ListenSource::ListenBrainz,
            ListenSource::YouTubeMusic,
        ]
        .iter()
        .position(|&s| s == l.src)
        .unwrap_or(0),
    );
    container(
        row![
            container(text(when(l.ts, now)).size(12).color(t.on_surface_variant),).width(110),
            text(fit_owned(l.title.clone(), budget * 0.55, 14.0))
                .size(14)
                .font(theme::bold())
                .color(t.on_surface)
                .wrapping(Wrapping::None)
                .width(Length::FillPortion(3)),
            text(fit_owned(l.artist.clone(), budget * 0.4, 13.0))
                .size(13)
                .color(t.on_surface_variant)
                .wrapping(Wrapping::None)
                .width(Length::FillPortion(2)),
            container(ui::badge(
                label,
                theme::with_alpha(src_color, 0.14),
                src_color
            ))
            .width(Length::Fixed(110.0)),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding([8, 8])
    .into()
}

fn history_section<'a>(app: &'a App, s: &'a RecapSummary) -> Element<'a, Message> {
    let now = now_ms();
    let budget = title_budget(app) + 200.0;
    let rows: Vec<_> = s
        .recent
        .iter()
        .flat_map(|l| [history_row(l, now, budget), divider()])
        .collect();
    let body = if rows.is_empty() {
        muted("No listens yet.", 12.0)
    } else {
        column(rows).width(Length::Fill).into()
    };
    panel("Recent listens", body)
}

// ---------------------------------------------------------------------------------------------
// Data panel, empty and off states
// ---------------------------------------------------------------------------------------------

const SOURCES_HELP: &str = "Spotify (extended or account-data JSON) · Apple Music (CSV) · Last.fm (CSV) · \
ListenBrainz (JSON / JSONL) · YouTube Music (Takeout JSON). Extract ZIP downloads first and pick the files inside.";

fn import_report(r: &crate::app::ListenImportReport) -> Element<'_, Message> {
    let t = theme::t();
    let mut col = column![label_text("Last import", 12.0, t.on_surface_variant)].spacing(6);
    for f in &r.files {
        let detail = match (&f.error, &f.format) {
            (Some(err), _) => text(format!("{} · {err}", f.name)).size(12).color(t.error),
            (None, fmt) => text(format!(
                "{} · {} · {} listens · {} skipped",
                f.name,
                fmt.as_deref().unwrap_or("unknown format"),
                thousands(f.listens as u64),
                thousands(f.skipped as u64)
            ))
            .size(12)
            .color(t.on_surface_variant),
        };
        col = col.push(detail.wrapping(Wrapping::WordOrGlyph));
    }
    col = col.push(
        text(format!(
            "{} added · {} duplicates · {} linked to library tracks",
            thousands(r.added as u64),
            thousands(r.duplicates as u64),
            thousands(r.matched as u64)
        ))
        .size(12)
        .font(theme::bold())
        .color(t.on_surface),
    );
    col.into()
}

fn data_panel<'a>(app: &'a App, s: Option<&'a RecapSummary>) -> Element<'a, Message> {
    let t = theme::t();
    let armed = app.stats_clear_armed;

    let mut actions = row![
        ui::m3_tooltip(
            action_button("Import history", Message::ImportListensPick, true),
            "Import listening history files from Spotify (JSON), Apple Music (CSV), Last.fm (CSV), ListenBrainz (JSON / JSONL), or YouTube Music Takeout (JSON). Duplicates are skipped without altering your play counts.",
            tooltip::Position::Top,
        ),
        ui::m3_tooltip(
            action_button(
                "Export JSONL",
                Message::ExportListensPick { csv: false },
                false
            ),
            "Export your listening log as newline-delimited JSON for backup or re-importing into Azurose.",
            tooltip::Position::Top,
        ),
        ui::m3_tooltip(
            action_button(
                "Export CSV",
                Message::ExportListensPick { csv: true },
                false
            ),
            "Export your listening log as a CSV file for spreadsheets or external analysis.",
            tooltip::Position::Top,
        ),
    ]
    .spacing(8);
    let cancel = || action_button("Cancel", Message::StatsSetSection(app.stats_section), false);
    if app.listens_count > 0 {
        actions = match armed {
            Some(None) => actions
                .push(ui::m3_tooltip(
                    danger_button("Confirm: clear all", true, Message::ClearListens(None)),
                    "Permanently deletes your entire listening history. This cannot be undone.",
                    tooltip::Position::Top,
                ))
                .push(cancel()),
            _ => actions.push(ui::m3_tooltip(
                danger_button("Clear history…", false, Message::ClearListens(None)),
                "Permanently deletes your entire listening history. This cannot be undone.",
                tooltip::Position::Top,
            )),
        };
    }

    let mut col = column![
        text("Your history is stored locally in the Azurose data folder. Importing adds listens from other services without touching your play counts; duplicates are skipped.")
            .size(13)
            .color(t.on_surface_variant),
        actions.wrap().vertical_spacing(8),
    ]
    .spacing(12);

    // Clear only the imported listens of one service.
    let imported: Vec<ListenSource> = s
        .map(|s| {
            s.sources
                .iter()
                .map(|&(src, _)| src)
                .filter(|&src| src != ListenSource::Local)
                .collect()
        })
        .unwrap_or_default();
    if !imported.is_empty() {
        let mut clear_row = row![label_text("Clear imported:", 12.0, t.on_surface_variant)]
            .spacing(8)
            .align_y(Alignment::Center);
        for src in imported {
            let is_armed = armed == Some(Some(src));
            clear_row = clear_row.push(ui::m3_tooltip(
                danger_button(
                    &if is_armed {
                        format!("Confirm: {}", src.label())
                    } else {
                        src.label().to_owned()
                    },
                    is_armed,
                    Message::ClearListens(Some(src)),
                ),
                "Permanently deletes listens imported from this service. This cannot be undone.",
                tooltip::Position::Top,
            ));
        }
        col = col.push(clear_row.wrap().vertical_spacing(8));
    }

    col = col
        .push(label_text("Supported sources", 12.0, t.on_surface_variant))
        .push(text(SOURCES_HELP).size(12).color(t.on_surface_variant));
    if let Some(r) = &app.listen_import {
        col = col.push(import_report(r));
    }
    col = col.push(
        text("Azurose can export your history (JSONL or CSV), but no service accepts an import back: exporting into Spotify is not possible.")
            .size(12)
            .color(t.on_surface_variant),
    );
    panel("Data & import", col.into())
}

fn empty_card<'a>() -> Element<'a, Message> {
    let t = theme::t();
    container(
        column![
            text("No listens yet")
                .size(20)
                .font(theme::bold())
                .color(t.on_surface),
            text("Your listening history starts now: every track you play in Azurose is logged here and the charts fill in as you listen. Already have years of history elsewhere? Import it below.")
                .size(13)
                .color(t.on_surface_variant),
        ]
        .spacing(8)
        .max_width(640),
    )
    .padding(20)
    .width(Length::Fill)
    .style(|_t| container::Style {
        background: Some(Background::Color(theme::t().surface_container)),
        border: theme::rounded(theme::t().radius.medium),
        ..Default::default()
    })
    .into()
}

fn off_banner<'a>() -> Element<'a, Message> {
    let t = theme::t();
    container(
        row![
            column![
                text("History logging is off")
                    .size(13)
                    .font(theme::bold())
                    .color(t.on_tertiary_container),
                text("New plays are not recorded. Existing history is kept and still shown here.")
                    .size(12)
                    .color(t.on_tertiary_container),
            ]
            .spacing(3)
            .width(Length::Fill),
            ui::m3_tooltip(
                action_button("Open settings", Message::SelectTab(Tab::Settings), false),
                "Turn listening history on under Settings → Library → Listening stats & recap.",
                tooltip::Position::Bottom,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding([12, 16])
    .width(Length::Fill)
    .style(|_t| container::Style {
        background: Some(Background::Color(theme::t().tertiary_container)),
        border: theme::rounded(theme::t().radius.medium),
        ..Default::default()
    })
    .into()
}

// ---------------------------------------------------------------------------------------------
// Page
// ---------------------------------------------------------------------------------------------

/// The Stats tab body.
pub fn stats_page(app: &App) -> Element<'_, Message> {
    let summary = app.last_recap.as_ref();
    let mut page = column![].spacing(16);

    if !app.settings.listening_stats {
        page = page.push(off_banner());
    }

    if app.listens_count == 0 {
        page = page.push(empty_card()).push(data_panel(app, None));
        return page_scroll(page);
    }

    let can_recap = matches!(
        app.stats_period,
        RecapPeriod::Month { .. } | RecapPeriod::Year(_)
    );
    page = page
        .push(period_bar(app, can_recap))
        .push(section_tabs(app));

    let Some((_, _, s)) = summary else {
        page = page.push(muted("Loading listening stats…", 13.0));
        return page_scroll(page);
    };
    let s = &**s;

    if s.listens == 0 && app.stats_section != StatsSection::History {
        page = page
            .push(panel(
                "Nothing here",
                muted(
                    "No listens in this period. Pick another period above.",
                    13.0,
                ),
            ))
            .push(data_panel(app, Some(s)));
        return page_scroll(page);
    }

    page = match app.stats_section {
        StatsSection::Overview => page.push(overview(app, s)).push(data_panel(app, Some(s))),
        StatsSection::Tracks => page.push(tracks_section(app, s)),
        StatsSection::Artists => page.push(artists_section(app, s)),
        StatsSection::Albums => page.push(albums_section(app, s)),
        StatsSection::History => page.push(history_section(app, s)),
    };
    page_scroll(page)
}

fn page_scroll<'a>(page: iced::widget::Column<'a, Message>) -> Element<'a, Message> {
    smooth(
        scrollable(page.padding(Padding::ZERO.right(10.0)).width(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::scroll_style),
    )
}
