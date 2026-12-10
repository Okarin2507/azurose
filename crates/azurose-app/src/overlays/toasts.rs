//! Toasts and the scan progress card: a stack of at most five notes at the bottom right that
//! slide in from the right (250 ms) and out again (200 ms), and while a scan runs a card with its
//! phase and a progress bar. Toasts show their whole text wrapped; warnings and errors stay up
//! longer the longer they are (see [`toast_duration`]) and carry Copy and Dismiss buttons.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use iced::widget::text::Wrapping;
use iced::widget::{column, container, float, row, space, text, tooltip};
use iced::{Alignment, Background, Color, Element, Length, Padding, Task, Vector};

use crate::controller::NoticeKind;
use crate::media::lyrics_fetch::LyricsBatchState;
use crate::motion::{Ease, dur};
use crate::{App, Message, theme, ui};
use crate::ui::icons;

const MAX_TOASTS: usize = 5;

#[derive(Debug, Clone)]
struct Toast {
    id: u64,
    kind: NoticeKind,
    text: String,
    time_label: String,
    born: Instant,
    exiting_since: Option<Instant>,
}

/// Formats the current local time as `HH:MM:SS` without pulling in an external time crate.
#[cfg(unix)]
fn format_local_hms() -> String {
    let Ok(dur) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return String::new();
    };
    let secs = dur.as_secs() as libc::time_t;
    // SAFETY: `libc::tm` is a C POD struct zero-initialized and populated by `localtime_r`.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ptr = unsafe { libc::localtime_r(&raw const secs, &raw mut tm) };
    if ptr.is_null() {
        String::new()
    } else {
        format!("{:02}:{:02}:{:02}", tm.tm_hour, tm.tm_min, tm.tm_sec)
    }
}

#[cfg(not(unix))]
fn format_local_hms() -> String {
    String::new()
}

#[derive(Debug, Default)]
pub struct Toasts {
    items: Vec<Toast>,
    next_id: u64,
}

impl Toasts {
    /// Adds a toast and schedules its exit after [`toast_duration`].
    pub fn push(&mut self, kind: NoticeKind, text: String) -> Task<Message> {
        let wait = toast_duration(kind, &text);
        self.next_id += 1;
        let id = self.next_id;
        self.items.push(Toast {
            id,
            kind,
            text,
            time_label: format_local_hms(),
            born: Instant::now(),
            exiting_since: None,
        });
        while self.items.len() > MAX_TOASTS {
            self.items.remove(0);
        }
        Task::perform(tokio::time::sleep(wait), move |_| Message::ToastExpire(id))
    }

    /// The full text of a live toast (for Copy).
    pub fn text(&self, id: u64) -> Option<&str> {
        self.items
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.text.as_str())
    }

    /// Starts the slide-out; the toast leaves the list once it has played.
    pub fn expire(&mut self, id: u64) -> Task<Message> {
        // Power saver: no slide, the toast just goes.
        if !crate::motion::enabled() {
            self.remove(id);
            return Task::none();
        }
        let Some(t) = self.items.iter_mut().find(|t| t.id == id) else {
            return Task::none();
        };
        // Already leaving (Dismiss, then the timer): let the slide finish.
        if t.exiting_since.is_some() {
            return Task::none();
        }
        t.exiting_since = Some(Instant::now());
        Task::perform(tokio::time::sleep(dur::SHORT_3), move |_| {
            Message::ToastRemove(id)
        })
    }

    pub fn remove(&mut self, id: u64) {
        self.items.retain(|t| t.id != id);
    }

    pub fn finish_exiting(&mut self) {
        self.items.retain(|t| t.exiting_since.is_none());
    }

    /// True while a toast slides in or out (the window then redraws every frame).
    pub fn animating(&self) -> bool {
        if !crate::motion::enabled() {
            return false;
        }
        let now = Instant::now();
        self.items.iter().any(|t| {
            t.exiting_since.is_some()
                || now.saturating_duration_since(t.born) < dur::MEDIUM_1
        })
    }
}

/// How long a toast stays up: info and success 3 s; warnings and errors 6 s plus about one
/// second per 15 characters past the first 60 (reading time), capped at 20 s.
fn toast_duration(kind: NoticeKind, text: &str) -> Duration {
    match kind {
        NoticeKind::Info | NoticeKind::Success => Duration::from_secs(3),
        NoticeKind::Warn | NoticeKind::Error => {
            let extra = text.chars().count().saturating_sub(60) as u64 / 15;
            Duration::from_secs((6 + extra).min(20))
        }
    }
}

/// A scan in progress: the scanner's phase and its counts.
#[derive(Debug, Clone)]
pub struct ScanState {
    pub phase: &'static str,
    pub scanned: usize,
    pub total: usize,
    pub started: Instant,
}

fn scan_title(s: &ScanState) -> String {
    match s.phase {
        "discovering" => "Discovering files…".to_owned(),
        "scanning" => format!("Scanning metadata ({}/{})", s.scanned, s.total),
        "covers" => format!("Extracting covers ({}/{})", s.scanned, s.total),
        "replaygain" => {
            if s.total > 0 {
                format!("Scanning ReplayGain ({}/{})", s.scanned, s.total)
            } else {
                "Scanning ReplayGain…".to_owned()
            }
        }
        _ => "Scanning…".to_owned(),
    }
}

fn kind_color(kind: NoticeKind) -> Color {
    match kind {
        NoticeKind::Warn => theme::t().tertiary,
        NoticeKind::Error => theme::t().error,
        NoticeKind::Info => theme::t().primary,
        NoticeKind::Success => theme::t().secondary,
    }
}

fn kind_icon(kind: NoticeKind) -> (&'static str, &'static str) {
    match kind {
        NoticeKind::Warn => ("Warning", "warning"),
        NoticeKind::Error => ("Error", "error"),
        NoticeKind::Info => ("Info", "info"),
        NoticeKind::Success => ("Success", "checkcircle"),
    }
}

/// Where a toast is in its slide: horizontal offset and opacity.
fn slide(t: &Toast, now: Instant) -> (f32, f32) {
    if !crate::motion::enabled() {
        return (0.0, 1.0);
    }
    if let Some(since) = t.exiting_since {
        let p = (now.saturating_duration_since(since).as_secs_f32()
            / dur::SHORT_3.as_secs_f32())
        .clamp(0.0, 1.0);
        let e = Ease::EmphasizedAccelerate.apply(p);
        return (420.0 * e, 1.0 - e);
    }
    let e = crate::motion::progress(t.born, now, dur::MEDIUM_1, Ease::EmphasizedDecelerate);
    (360.0 * (1.0 - e), e)
}

fn toast_card<'a>(t: &'a Toast, now: Instant) -> Element<'a, Message> {
    let (dx, a) = slide(t, now);
    let accent = kind_color(t.kind);
    let (label, icon_name) = kind_icon(t.kind);
    let icon = container(icons::icon(icon_name, 16.0, theme::with_alpha(accent, a)))
        .width(28)
        .height(28)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_t| container::Style {
            background: Some(Background::Color(theme::with_alpha(accent, 0.14 * a))),
            border: theme::rounded(theme::t().radius.full),
            ..Default::default()
        });
    let mut header = row![
        text(label)
            .size(12.0)
            .font(theme::bold())
            .color(theme::with_alpha(accent, a)),
        space::horizontal(),
        text(&t.time_label)
            .size(11.0)
            .color(theme::with_alpha(theme::t().on_surface_variant, a)),
    ]
    .spacing(4)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    // Warnings and errors can be long and are what people need to read or report: give them
    // Copy and Dismiss; hidden while the card slides out (the buttons do not fade with it).
    if matches!(t.kind, NoticeKind::Warn | NoticeKind::Error) && t.exiting_since.is_none() {
        header = header
            .push(ui::m3_tooltip(
                ui::icon_button_sized(
                    "copy",
                    14.0,
                    24.0,
                    false,
                    None,
                    Some(Message::ToastCopy(t.id)),
                ),
                "Copy message",
                tooltip::Position::Top,
            ))
            .push(ui::m3_tooltip(
                ui::icon_button_sized(
                    "x",
                    14.0,
                    24.0,
                    false,
                    None,
                    Some(Message::ToastExpire(t.id)),
                ),
                "Dismiss",
                tooltip::Position::Top,
            ));
    }
    let body = row![
        icon,
        column![
            header,
            text(&t.text)
                .size(12)
                .color(theme::with_alpha(theme::t().on_surface, a))
                .wrapping(Wrapping::WordOrGlyph)
                .width(Length::Fill),
        ]
        .spacing(2)
        .width(Length::Fill),
    ]
    .spacing(12)
    .align_y(Alignment::Start)
    .padding([12, 16]);
    let card = container(body).width(Length::Fill).style(move |_t| {
        let th = theme::t();
        container::Style {
            background: Some(Background::Color(theme::with_alpha(
                th.surface_container_high,
                0.97 * a,
            ))),
            border: theme::outlined(
                theme::with_alpha(th.outline_variant, a),
                th.radius.medium,
            ),
            shadow: iced::Shadow {
                color: theme::with_alpha(th.shadow, 0.35 * a),
                offset: Vector::new(0.0, 4.0),
                blur_radius: 14.0,
            },
            ..Default::default()
        }
    });
    if dx > 0.5 {
        float(card)
            .translate(move |_b, _v| Vector::new(dx, 0.0))
            .into()
    } else {
        card.into()
    }
}

fn scan_card<'a>(s: &ScanState) -> Element<'a, Message> {
    let turn = if crate::motion::enabled() {
        s.started.elapsed().as_secs_f32().fract()
    } else {
        0.0
    };
    let mut header = row![
        ui::circular_progress(18.0, turn, theme::t().primary),
        text(scan_title(s))
            .size(12)
            .font(theme::bold())
            .color(theme::t().on_surface),
    ]
    .spacing(12)
    .align_y(Alignment::Center);
    if s.phase == "replaygain" {
        header = header.push(space::horizontal()).push(ui::m3_tooltip(
            ui::icon_button_sized("x", 14.0, 28.0, false, None, Some(Message::CancelReplayGain)),
            "Cancel ReplayGain scan",
            tooltip::Position::Left,
        ));
    }
    let mut col = column![header].spacing(12);
    if s.total > 0 {
        let frac = (s.scanned as f32 / s.total as f32).clamp(0.0, 1.0);
        col = col.push(ui::linear_progress(frac, Some(theme::t().primary)));
    }
    container(col).padding(16).width(320).style(|_t| {
        let th = theme::t();
        container::Style {
            background: Some(Background::Color(theme::with_alpha(
                th.surface_container_high,
                0.97,
            ))),
            border: theme::outlined(th.outline_variant, th.radius.medium),
            shadow: iced::Shadow {
                color: theme::with_alpha(th.shadow, 0.35),
                offset: Vector::new(0.0, 4.0),
                blur_radius: 14.0,
            },
            ..Default::default()
        }
    })
    .into()
}

fn lyrics_batch_card<'a>(b: &LyricsBatchState) -> Element<'a, Message> {
    let turn = if crate::motion::enabled() {
        b.started.elapsed().as_secs_f32().fract()
    } else {
        0.0
    };
    let title = if b.phase == "discovering" {
        "Discovering lyrics…".to_owned()
    } else if b.discovered_total > 0 {
        format!("Fetching lyrics ({}/{})", b.processed, b.discovered_total)
    } else {
        "Fetching lyrics…".to_owned()
    };
    let header = row![
        ui::circular_progress(18.0, turn, theme::t().primary),
        text(title)
            .size(12)
            .font(theme::bold())
            .color(theme::t().on_surface),
        space::horizontal(),
        ui::m3_tooltip(
            ui::icon_button_sized(
                "maximize2",
                14.0,
                28.0,
                false,
                None,
                Some(Message::RestoreLyricsBatchModal),
            ),
            "Open batch lyrics window",
            tooltip::Position::Left,
        ),
        ui::m3_tooltip(
            ui::icon_button_sized("x", 14.0, 28.0, false, None, Some(Message::LyricsBatchCancel)),
            "Cancel batch lyrics fetch",
            tooltip::Position::Left,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut col = column![header].spacing(8);
    if !b.current_track.is_empty() {
        col = col.push(
            text(crate::features::library::fit(&b.current_track, 286.0, 12.0).into_owned())
                .size(12)
                .color(theme::t().on_surface_variant)
                .wrapping(Wrapping::None),
        );
    }
    if b.discovered_total > 0 {
        let frac = (b.processed as f32 / b.discovered_total as f32).clamp(0.0, 1.0);
        col = col.push(ui::linear_progress(frac, Some(theme::t().primary)));
    }
    container(col).padding(16).width(320).style(|_t| {
        let th = theme::t();
        container::Style {
            background: Some(Background::Color(theme::with_alpha(
                th.surface_container_high,
                0.97,
            ))),
            border: theme::outlined(th.outline_variant, th.radius.medium),
            shadow: iced::Shadow {
                color: theme::with_alpha(th.shadow, 0.35),
                offset: Vector::new(0.0, 4.0),
                blur_radius: 14.0,
            },
            ..Default::default()
        }
    })
    .into()
}

/// The toasts, scan card, and minimized batch-lyrics progress card over the bottom right of the window.
pub fn layer(app: &App) -> Option<Element<'_, Message>> {
    let minimized_lyrics = app
        .lyrics_batch
        .as_ref()
        .filter(|b| b.running && b.minimized);
    if app.toasts.items.is_empty() && app.scan.is_none() && minimized_lyrics.is_none() {
        return None;
    }
    let now = Instant::now();
    let mut col = column![].spacing(8).align_x(Alignment::End);
    if !app.toasts.items.is_empty() {
        let cards: Vec<Element<'_, Message>> = app
            .toasts
            .items
            .iter()
            .map(|t| toast_card(t, now))
            .collect();
        col = col.push(container(column(cards).spacing(8)).width(360));
    }
    let popup_spec = crate::motion::popup_open(theme::t().surface_container_high);
    if let Some(b) = minimized_lyrics {
        col = col.push(crate::motion::enter(
            "lyricscard",
            popup_spec,
            lyrics_batch_card(b),
        ));
    }
    if let Some(s) = &app.scan {
        col = col.push(crate::motion::enter(
            "scancard",
            popup_spec,
            scan_card(s),
        ));
    }
    let right = if app.queue_open || app.audio_open {
        364.0
    } else {
        24.0
    };
    Some(
        container(col)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::End)
            .align_y(Alignment::End)
            .padding(Padding {
                top: 0.0,
                right,
                bottom: 112.0,
                left: 0.0,
            })
            .into(),
    )
}
