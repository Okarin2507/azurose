//! Bar charts for the Stats tab (activity over time, listening clock, weekdays), drawn on a canvas.
//!
//! Bars are rounded and drawn in the accent color. Hovering a bar shows a small tooltip.

use azurose_core::listens::recap::{Bucket, RecapPeriod};
use azurose_core::listens::time;
use iced::widget::canvas::{self, Canvas, Frame, Path, Stroke, Text as CanvasText};
use iced::{Element, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, mouse};

use crate::{Message, theme};

const AXIS_H: f32 = 18.0;
const TEXT: f32 = 10.0;
/// Cap column width so charts with few buckets (e.g. a single Lifetime year or 7 days) never
/// stretch into huge solid blocks.
const MAX_BAR_W: f32 = 36.0;

fn compute_bar_width(slot: f32) -> f32 {
    let ratio = if slot > 14.0 { 0.62 } else { 0.74 };
    (slot * ratio).clamp(1.0, MAX_BAR_W)
}

/// What the bars show.
pub enum Series<'a> {
    /// The summary's time buckets at the granularity its period dictates.
    Buckets(&'a [Bucket], Grain),
    /// 24 listening-clock bars (ms per hour of day).
    Hours(&'a [u64; 24]),
    /// 7 weekday bars, Monday first.
    Weekdays(&'a [u64; 7]),
}

/// Bucket granularity of an activity chart, fixed by the period (never guessed from the data).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Grain {
    Week,
    Day,
    Month,
    Year,
}

impl Grain {
    pub fn of(period: Option<RecapPeriod>) -> Self {
        match period {
            Some(RecapPeriod::ThisWeek) => Self::Week,
            Some(RecapPeriod::Year(_) | RecapPeriod::Last6Months) => Self::Month,
            Some(RecapPeriod::Lifetime) => Self::Year,
            _ => Self::Day,
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Self::Week | Self::Day => "day",
            Self::Month => "month",
            Self::Year => "year",
        }
    }
}

pub struct BarChart<'a> {
    series: Series<'a>,
}

#[derive(Default)]
pub struct ChartState {
    hover: Option<usize>,
}

/// A chart of `series`, `height` px tall and as wide as its container.
pub fn bar_chart<'a>(series: Series<'a>, height: f32) -> Element<'a, Message> {
    Canvas::new(BarChart { series })
        .width(Length::Fill)
        .height(Length::Fixed(height))
        .into()
}

const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

fn minutes_label(ms: u64) -> String {
    let min = ms / 60_000;
    if min >= 600 {
        format!("{} h", min / 60)
    } else {
        format!("{min} min")
    }
}

impl BarChart<'_> {
    fn len(&self) -> usize {
        match &self.series {
            Series::Buckets(b, _) => b.len(),
            Series::Hours(_) => 24,
            Series::Weekdays(_) => 7,
        }
    }

    fn value(&self, i: usize) -> u64 {
        match &self.series {
            Series::Buckets(b, _) => b[i].ms,
            Series::Hours(h) => h[i],
            Series::Weekdays(w) => w[i],
        }
    }

    fn grain(&self) -> Grain {
        match &self.series {
            Series::Buckets(_, g) => *g,
            _ => Grain::Day,
        }
    }

    /// Tick label under bar `i` (empty = none) given the label step.
    fn tick(&self, i: usize, step: usize) -> String {
        match &self.series {
            Series::Hours(_) => {
                if i.is_multiple_of(3) {
                    format!("{i:02}")
                } else {
                    String::new()
                }
            }
            Series::Weekdays(_) => WEEKDAYS[i].to_owned(),
            Series::Buckets(b, _) => {
                let grain = self.grain();
                let at = time::to_local(b[i].start_ms);
                // Day charts: show the month abbreviation on the 1st, day numbers elsewhere.
                match grain {
                    Grain::Week => {
                        if !i.is_multiple_of(step) {
                            String::new()
                        } else {
                            let wd = WEEKDAYS.get(at.weekday as usize).copied().unwrap_or("");
                            format!("{wd} {}", at.day)
                        }
                    }
                    Grain::Day => {
                        if !i.is_multiple_of(step) {
                            String::new()
                        } else if at.day == 1 || i == 0 {
                            format!("{} {}", at.day, time::month_abbr(at.month))
                        } else {
                            at.day.to_string()
                        }
                    }
                    Grain::Month => {
                        if i.is_multiple_of(step) {
                            time::month_abbr(at.month).to_owned()
                        } else {
                            String::new()
                        }
                    }
                    Grain::Year => {
                        if i.is_multiple_of(step) {
                            at.year.to_string()
                        } else {
                            String::new()
                        }
                    }
                }
            }
        }
    }

    fn tip(&self, i: usize) -> String {
        let ms = self.value(i);
        match &self.series {
            Series::Hours(_) => format!("{i:02}:00 · {}", minutes_label(ms)),
            Series::Weekdays(_) => format!("{} · {}", WEEKDAYS[i], minutes_label(ms)),
            Series::Buckets(b, _) => {
                let at = time::to_local(b[i].start_ms);
                let when = match self.grain() {
                    Grain::Week => {
                        let wd = WEEKDAYS.get(at.weekday as usize).copied().unwrap_or("");
                        format!("{wd} {} {} {}", at.day, time::month_abbr(at.month), at.year)
                    }
                    Grain::Day => format!("{} {} {}", at.day, time::month_abbr(at.month), at.year),
                    Grain::Month => format!("{} {}", time::month_abbr(at.month), at.year),
                    Grain::Year => at.year.to_string(),
                };
                format!("{when} · {} · {} plays", minutes_label(ms), b[i].plays)
            }
        }
    }

    fn slot_at(&self, bounds: Rectangle, cursor: mouse::Cursor) -> Option<usize> {
        let p = cursor.position_in(bounds)?;
        let n = self.len();
        if n == 0 || p.y > bounds.height - AXIS_H + 4.0 {
            return None;
        }
        Some(((p.x / bounds.width * n as f32) as usize).min(n - 1))
    }
}

impl canvas::Program<Message> for BarChart<'_> {
    type State = ChartState;

    fn update(
        &self,
        state: &mut ChartState,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        if let iced::Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft) =
            event
        {
            let hover = self.slot_at(bounds, cursor);
            if hover != state.hover {
                state.hover = hover;
                return Some(canvas::Action::request_redraw());
            }
        }
        None
    }

    fn mouse_interaction(
        &self,
        _state: &ChartState,
        _bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        mouse::Interaction::None
    }

    fn draw(
        &self,
        state: &ChartState,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let t = theme::t();
        let mut frame = Frame::new(renderer, bounds.size());
        let n = self.len();
        let plot_h = (bounds.height - AXIS_H).max(1.0);
        let font = theme::canvas_font(iced::font::Weight::Normal);

        // Grid: baseline and quarter lines.
        for q in 0..4 {
            let y = (plot_h * (1.0 - q as f32 / 4.0)).round() - 0.5;
            frame.stroke(
                &Path::line(Point::new(0.0, y), Point::new(bounds.width, y)),
                Stroke::default()
                    .with_color(theme::with_alpha(
                        t.outline_variant,
                        if q == 0 { 1.0 } else { 0.45 },
                    ))
                    .with_width(1.0),
            );
        }
        if n == 0 {
            return vec![frame.into_geometry()];
        }

        let max = (0..n).map(|i| self.value(i)).max().unwrap_or(0).max(1) as f32;
        let slot = bounds.width / n as f32;
        let bar_w = compute_bar_width(slot);
        // Labels need ~34 px each (a bit more for "12 NOV").
        let step = ((38.0 / slot).ceil() as usize).max(1);
        let radius = (bar_w * 0.5).min(5.0);

        for i in 0..n {
            let v = self.value(i);
            let x = i as f32 * slot + (slot - bar_w) * 0.5;
            let hot = state.hover == Some(i);
            let h = if v == 0 {
                0.0
            } else {
                (v as f32 / max * (plot_h - 6.0)).max(2.0)
            };
            if h > 0.0 {
                let color = theme::with_alpha(t.primary, if hot { 1.0 } else { 0.80 });
                let origin = Point::new(x, plot_h - h);
                let size = Size::new(bar_w, h);
                frame.fill(&Path::rounded_rectangle(origin, size, radius.into()), color);
            } else if hot {
                frame.fill_rectangle(
                    Point::new(x, plot_h - 2.0),
                    Size::new(bar_w, 2.0),
                    t.outline,
                );
            }
            let label = self.tick(i, step);
            if !label.is_empty() {
                frame.fill_text(CanvasText {
                    content: label,
                    position: Point::new(i as f32 * slot + slot * 0.5, plot_h + 5.0),
                    color: if hot {
                        t.on_surface
                    } else {
                        t.on_surface_variant
                    },
                    size: Pixels(TEXT),
                    align_x: iced::alignment::Horizontal::Center.into(),
                    align_y: iced::alignment::Vertical::Top,
                    font,
                    ..CanvasText::default()
                });
            }
        }

        if let Some(i) = state.hover.filter(|&i| i < n) {
            let tip = self.tip(i);
            let w = tip.chars().count() as f32 * 6.4 + 18.0;
            let h = 24.0;
            let cx = i as f32 * slot + slot * 0.5;
            let x = (cx - w * 0.5).clamp(0.0, (bounds.width - w).max(0.0));
            let y = 2.0;
            let boxp = Path::rounded_rectangle(
                Point::new(x, y),
                Size::new(w, h),
                t.radius.extra_small.into(),
            );
            frame.fill(&boxp, t.inverse_surface);
            frame.fill_text(CanvasText {
                content: tip,
                position: Point::new(x + w * 0.5, y + h * 0.5),
                color: t.inverse_on_surface,
                size: Pixels(11.0),
                align_x: iced::alignment::Horizontal::Center.into(),
                align_y: iced::alignment::Vertical::Center,
                font,
                ..CanvasText::default()
            });
        }
        vec![frame.into_geometry()]
    }
}
