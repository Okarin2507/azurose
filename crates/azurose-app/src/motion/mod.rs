//! Hover, press, entrance, and state transitions, implemented inside widgets so moving values
//! only redraw the window without rebuilding `App::view`.

pub mod button;
mod drawn;
mod enter;
mod indicator;
mod leaf;
mod page;
mod scope;

pub use button::button;
pub use drawn::{card_play, hover_icon, under_image, zoom_cover};
pub use enter::{EnterSpec, Fade, enter};
pub use indicator::{Glyph, Marker, line_marker, tab_indicator};
pub use leaf::{Trigger, hover_text_color, scale_on, translate_y};
pub use page::page;
pub use scope::hover_scope;

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use iced::Color;

/// Official Material 3 duration tokens.
pub mod dur {
    use std::time::Duration;

    pub const SHORT_1: Duration = Duration::from_millis(100);
    pub const SHORT_2: Duration = Duration::from_millis(150);
    pub const SHORT_3: Duration = Duration::from_millis(200);
    pub const MEDIUM_1: Duration = Duration::from_millis(250);
    pub const MEDIUM_2: Duration = Duration::from_millis(300);
    pub const MEDIUM_4: Duration = Duration::from_millis(400);
    pub const LONG_1: Duration = Duration::from_millis(450);
}

/// Menus and anchored popovers unroll from their edge using M3 EmphasizedDecelerate.
pub const MENU_OPEN: EnterSpec =
    EnterSpec::new(200, Ease::EmphasizedDecelerate, -6.0, Fade::Reveal);

/// Player-bar floating popups (Queue, Sound, Playlist Add).
pub const fn popup_open(bg: Color) -> EnterSpec {
    EnterSpec::new(250, Ease::EmphasizedDecelerate, 14.0, Fade::Cover(bg))
}

/// Modal backdrop scrim fade.
pub const fn dialog_scrim(color: Color) -> EnterSpec {
    EnterSpec::new(250, Ease::StandardDecelerate, 0.0, Fade::Scrim(color))
}

/// Modal dialog card entrance.
pub const fn dialog_card(bg: Color) -> EnterSpec {
    EnterSpec::new(250, Ease::EmphasizedDecelerate, 14.0, Fade::Cover(bg))
}

/// List / grid entrance inside pages.
pub const fn page_list(bg: Color) -> EnterSpec {
    EnterSpec::new(300, Ease::EmphasizedDecelerate, 10.0, Fade::Cover(bg))
}

/// Long-running passive animations (playing wave, scan spinner, coverless mini disc) run at
/// 30 FPS to look smooth while keeping CPU negligible.
pub const FPS_PASSIVE: u32 = 30;
pub const FRAME_PASSIVE: Duration = Duration::from_micros(1_000_000 / FPS_PASSIVE as u64);
/// Extra time a hover scope keeps drawing after its hold, so its last frames land.
pub const HOLD_SLACK: Duration = Duration::from_millis(34);

static ENABLED: AtomicBool = AtomicBool::new(true);
/// Windows presented so far (counted from the raw `RedrawRequested` listener).
pub(super) static FRAME_SEQ: AtomicU64 = AtomicU64::new(0);

/// Follows the resolved animation state (Power Saver profile and manual Settings toggle): when off,
/// transitions jump to their end.
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Called once per presented frame of the main window.
pub fn frame_presented() {
    FRAME_SEQ.fetch_add(1, Ordering::Relaxed);
}

/// Official Material 3 easing curves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ease {
    Linear,
    /// M3 Standard: `(0.2, 0.0, 0.0, 1.0)`.
    Standard,
    /// M3 Standard Decelerate: `(0.0, 0.0, 0.0, 1.0)`.
    StandardDecelerate,
    /// M3 Emphasized Decelerate: `(0.05, 0.7, 0.1, 1.0)`.
    EmphasizedDecelerate,
    /// M3 Emphasized Accelerate: `(0.3, 0.0, 0.8, 0.15)`.
    EmphasizedAccelerate,
    /// M3 Expressive spatial spring-like curve: `(0.38, 1.21, 0.22, 1.0)`.
    ExpressiveSpatial,
}

/// Evaluates a 1D cubic Bézier curve `y(x)` where `x ∈ [0, 1]` using Newton-Raphson with
/// bisection fallback so every point converges tightly.
fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let sample_x = |u: f32| {
        let inv = 1.0 - u;
        3.0 * inv * inv * u * x1 + 3.0 * inv * u * u * x2 + u * u * u
    };
    let sample_dx = |u: f32| {
        let inv = 1.0 - u;
        3.0 * inv * inv * x1 + 6.0 * inv * u * (x2 - x1) + 3.0 * u * u * (1.0 - x2)
    };
    let sample_y = |u: f32| {
        let inv = 1.0 - u;
        3.0 * inv * inv * u * y1 + 3.0 * inv * u * u * y2 + u * u * u
    };

    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    let mut u = x;
    for _ in 0..8 {
        let err = sample_x(u) - x;
        if err.abs() < 1e-5 {
            return sample_y(u);
        }
        if err < 0.0 {
            lo = u;
        } else {
            hi = u;
        }
        let d = sample_dx(u);
        if d.abs() > 1e-5 {
            let next = u - err / d;
            if next > lo && next < hi {
                u = next;
                continue;
            }
        }
        u = 0.5 * (lo + hi);
    }
    for _ in 0..10 {
        let err = sample_x(u) - x;
        if err.abs() < 1e-5 {
            break;
        }
        if err < 0.0 {
            lo = u;
        } else {
            hi = u;
        }
        u = 0.5 * (lo + hi);
    }
    sample_y(u)
}

impl Ease {
    pub fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Ease::Linear => t,
            Ease::Standard => cubic_bezier(0.2, 0.0, 0.0, 1.0, t),
            Ease::StandardDecelerate => cubic_bezier(0.0, 0.0, 0.0, 1.0, t),
            Ease::EmphasizedDecelerate => cubic_bezier(0.05, 0.7, 0.1, 1.0, t),
            Ease::EmphasizedAccelerate => cubic_bezier(0.3, 0.0, 0.8, 0.15, t),
            Ease::ExpressiveSpatial => cubic_bezier(0.38, 1.21, 0.22, 1.0, t),
        }
    }
}

/// Progress (0..1, eased; `ExpressiveSpatial` can briefly overshoot past 1.0) of a one-shot
/// animation started at `start`.
pub fn progress(start: Instant, now: Instant, dur: Duration, ease: Ease) -> f32 {
    if !enabled() || dur.is_zero() {
        return 1.0;
    }
    ease.apply(now.saturating_duration_since(start).as_secs_f32() / dur.as_secs_f32())
}

/// A stable key for a leaf's tween (e.g. the album a card shows).
pub fn key_of(v: &impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: lerp(a.r, b.r, t),
        g: lerp(a.g, b.g, t),
        b: lerp(a.b, b.b, t),
        a: lerp(a.a, b.a, t),
    }
}

/// A transition toward a target that can change midway.
#[derive(Debug, Clone, Copy)]
pub struct Tween {
    key: u64,
    from: f32,
    to: f32,
    start: Instant,
}

impl Tween {
    pub fn at(&self, now: Instant, dur: Duration, ease: Ease) -> f32 {
        lerp(self.from, self.to, progress(self.start, now, dur, ease))
    }

    pub fn active(&self, now: Instant, dur: Duration) -> bool {
        enabled() && now.saturating_duration_since(self.start) < dur
    }

    /// Returns the value at `now`, retargeting first. A new `key` starts settled at `target`.
    pub fn step(
        cell: &Cell<Option<Tween>>,
        key: u64,
        target: f32,
        now: Instant,
        dur: Duration,
        ease: Ease,
    ) -> f32 {
        let t = match cell.get() {
            Some(t) if t.key == key && enabled() => {
                if t.to == target {
                    t
                } else {
                    Tween {
                        key,
                        from: t.at(now, dur, ease),
                        to: target,
                        start: now,
                    }
                }
            }
            _ => Tween {
                key,
                from: target,
                to: target,
                start: now,
            },
        };
        cell.set(Some(t));
        t.at(now, dur, ease)
    }
}

/// Generates standard single-child delegation methods (`size`, `size_hint`, `children`, `diff`,
/// `layout`, `operate`, `overlay`) inside a `Widget` impl that holds `self.content`.
macro_rules! delegate_single_child_core {
    () => {
        fn size(&self) -> iced::Size<iced::Length> {
            self.content.as_widget().size()
        }

        fn size_hint(&self) -> iced::Size<iced::Length> {
            self.content.as_widget().size_hint()
        }

        fn children(&self) -> Vec<iced::advanced::widget::Tree> {
            vec![iced::advanced::widget::Tree::new(&self.content)]
        }

        fn diff(&self, tree: &mut iced::advanced::widget::Tree) {
            tree.diff_children(std::slice::from_ref(&self.content));
        }

        fn layout(
            &mut self,
            tree: &mut iced::advanced::widget::Tree,
            renderer: &iced::Renderer,
            limits: &iced::advanced::layout::Limits,
        ) -> iced::advanced::layout::Node {
            self.content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, limits)
        }

        fn operate(
            &mut self,
            tree: &mut iced::advanced::widget::Tree,
            layout: iced::advanced::layout::Layout<'_>,
            renderer: &iced::Renderer,
            operation: &mut dyn iced::advanced::widget::Operation,
        ) {
            self.content.as_widget_mut().operate(
                &mut tree.children[0],
                layout,
                renderer,
                operation,
            );
        }

        fn overlay<'b>(
            &'b mut self,
            tree: &'b mut iced::advanced::widget::Tree,
            layout: iced::advanced::layout::Layout<'b>,
            renderer: &iced::Renderer,
            viewport: &iced::Rectangle,
            translation: iced::Vector,
        ) -> Option<iced::advanced::overlay::Element<'b, Message, iced::Theme, iced::Renderer>> {
            self.content.as_widget_mut().overlay(
                &mut tree.children[0],
                layout,
                renderer,
                viewport,
                translation,
            )
        }
    };
}

pub(super) use delegate_single_child_core;

/// Developer hooks: a fake pointer for `AZUROSE_SHOT`, and `AZUROSE_MOTION_LOG=<file>`.
pub mod dev {
    use std::io::Write;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, OnceLock};
    use std::time::Instant;

    use iced::Point;

    static ACTIVE: AtomicBool = AtomicBool::new(false);
    static CURSOR: Mutex<Option<Point>> = Mutex::new(None);

    /// Sets (or clears) the fake pointer, in window coordinates.
    pub fn set_cursor(p: Option<Point>) {
        if let Ok(mut c) = CURSOR.lock() {
            *c = p;
            ACTIVE.store(p.is_some(), Ordering::Relaxed);
        }
    }

    pub(super) fn cursor() -> Option<Point> {
        if !ACTIVE.load(Ordering::Relaxed) {
            return None;
        }
        CURSOR.lock().ok().and_then(|c| *c)
    }

    pub(crate) fn log_frame(now: Instant) {
        static FILE: OnceLock<Option<(Instant, Mutex<std::fs::File>)>> = OnceLock::new();
        let file = FILE.get_or_init(|| {
            let path = std::env::var_os("AZUROSE_MOTION_LOG")?;
            let f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .ok()?;
            Some((Instant::now(), Mutex::new(f)))
        });
        if let Some((t0, f)) = file
            && let Ok(mut f) = f.lock()
        {
            let _ = writeln!(
                f,
                "{:.1}",
                now.saturating_duration_since(*t0).as_secs_f32() * 1000.0
            );
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::Mutex;

    pub static ENABLED_TEST_LOCK: Mutex<()> = Mutex::new(());

    pub struct EnabledGuard(bool);

    impl Drop for EnabledGuard {
        fn drop(&mut self) {
            set_enabled(self.0);
        }
    }

    pub fn with_enabled(on: bool) -> EnabledGuard {
        let prev = enabled();
        set_enabled(on);
        EnabledGuard(prev)
    }

    #[test]
    fn eases_hit_their_ends_and_respect_curves() {
        for e in [
            Ease::Linear,
            Ease::Standard,
            Ease::StandardDecelerate,
            Ease::EmphasizedDecelerate,
            Ease::EmphasizedAccelerate,
            Ease::ExpressiveSpatial,
        ] {
            assert_eq!(e.apply(0.0), 0.0);
            assert_eq!(e.apply(1.0), 1.0);
        }
        // Standard and EmphasizedDecelerate curves are monotonic and faster early on.
        for e in [
            Ease::Standard,
            Ease::StandardDecelerate,
            Ease::EmphasizedDecelerate,
        ] {
            let mut prev = 0.0;
            for step in 1..=20 {
                let y = e.apply(step as f32 / 20.0);
                assert!(y >= prev, "{e:?} step {step}: {y} < {prev}");
                assert!((0.0..=1.0).contains(&y));
                prev = y;
            }
            assert!(e.apply(0.5) > 0.5, "{e:?} should be fast-out");
        }
        assert!(Ease::EmphasizedAccelerate.apply(0.5) < 0.5);
        // Expressive spatial gently overshoots 1.0 before settling at 1.0.
        let peak = (1..=40)
            .map(|i| Ease::ExpressiveSpatial.apply(i as f32 / 40.0))
            .fold(0.0_f32, f32::max);
        assert!(peak > 1.01 && peak < 1.15, "unexpected spatial peak {peak}");
    }

    #[test]
    fn tween_retargets_from_current_value_and_resets_on_new_key() {
        let _lock = ENABLED_TEST_LOCK.lock().unwrap();
        let _guard = with_enabled(true);
        let cell = Cell::new(None);
        let t0 = Instant::now();
        let dur = Duration::from_millis(100);
        assert_eq!(Tween::step(&cell, 1, 0.0, t0, dur, Ease::Linear), 0.0);
        assert_eq!(Tween::step(&cell, 1, 1.0, t0, dur, Ease::Linear), 0.0);
        let mid = Tween::step(
            &cell,
            1,
            1.0,
            t0 + Duration::from_millis(50),
            dur,
            Ease::Linear,
        );
        assert!((mid - 0.5).abs() < 1e-3);
        let back = Tween::step(
            &cell,
            1,
            0.0,
            t0 + Duration::from_millis(50),
            dur,
            Ease::Linear,
        );
        assert!((back - 0.5).abs() < 1e-3);
        let later = Tween::step(
            &cell,
            1,
            0.0,
            t0 + Duration::from_millis(100),
            dur,
            Ease::Linear,
        );
        assert!((later - 0.25).abs() < 1e-3);
        assert_eq!(
            Tween::step(
                &cell,
                2,
                1.0,
                t0 + Duration::from_millis(100),
                dur,
                Ease::Linear
            ),
            1.0
        );
    }

    #[test]
    fn disabled_animations_jump_straight_to_target() {
        let _lock = ENABLED_TEST_LOCK.lock().unwrap();
        let _guard = with_enabled(false);
        let t0 = Instant::now();
        let dur = Duration::from_millis(200);
        assert_eq!(progress(t0, t0, dur, Ease::EmphasizedDecelerate), 1.0);
        let cell = Cell::new(None);
        assert_eq!(Tween::step(&cell, 1, 0.0, t0, dur, Ease::Linear), 0.0);
        assert_eq!(Tween::step(&cell, 1, 1.0, t0, dur, Ease::Linear), 1.0);
        assert_eq!(Tween::step(&cell, 1, 0.0, t0, dur, Ease::Linear), 0.0);
    }
}
