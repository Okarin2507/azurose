//! Play/Pause button: soft filled transport style (`play_button`) with no circular backdrop,
//! plus a filled circular primary CTA style (`play_button_filled`) for album/artist/playlist
//! detail headers.

use std::cell::Cell;
use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::svg::{Renderer as _, Svg};
use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{
    Background, Border, Element, Event, Length, Point, Radians, Rectangle, Renderer, Shadow, Size,
    Theme, Vector, mouse, touch, window,
};

use crate::motion::button::Ripple;
use crate::motion::{Ease, Tween, dur, enabled, lerp, lerp_color};
use crate::{theme};
use crate::ui::icons;

const MORPH_DUR: std::time::Duration = dur::MEDIUM_2;
const HOVER_DUR: std::time::Duration = dur::SHORT_2;
const PRESS_DUR: std::time::Duration = dur::SHORT_1;

/// Soft filled Play/Pause transport button (transparent at rest, no circular badge).
pub fn play_button<'a, Message: Clone + 'a>(
    playing: bool,
    size: f32,
    media: bool,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    Element::new(PlayButton {
        playing,
        size,
        media,
        filled: false,
        on_press,
    })
}

/// Filled circular primary Play/Pause CTA button (for detail page headers).
pub fn play_button_filled<'a, Message: Clone + 'a>(
    playing: bool,
    size: f32,
    media: bool,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    Element::new(PlayButton {
        playing,
        size,
        media,
        filled: true,
        on_press,
    })
}

struct PlayButton<Message> {
    playing: bool,
    size: f32,
    media: bool,
    filled: bool,
    on_press: Option<Message>,
}

#[derive(Default)]
struct State {
    is_pressed: bool,
    hovered: bool,
    morph: Cell<Option<Tween>>,
    hover: Cell<Option<Tween>>,
    press: Cell<Option<Tween>>,
    ripple: Option<Ripple>,
}

impl State {
    fn step_all(&self, playing: bool, enabled_ctrl: bool, now: Instant) -> bool {
        let m_target = if playing { 1.0 } else { 0.0 };
        let h_target = if enabled_ctrl && self.hovered { 1.0 } else { 0.0 };
        let p_target = if enabled_ctrl && self.is_pressed {
            1.0
        } else {
            0.0
        };
        let _ = Tween::step(
            &self.morph,
            1,
            m_target,
            now,
            MORPH_DUR,
            Ease::ExpressiveSpatial,
        );
        let _ = Tween::step(
            &self.hover,
            1,
            h_target,
            now,
            HOVER_DUR,
            Ease::StandardDecelerate,
        );
        let _ = Tween::step(&self.press, 1, p_target, now, PRESS_DUR, Ease::Standard);

        let morph_active = self.morph.get().is_some_and(|t| t.active(now, MORPH_DUR));
        let hover_active = self.hover.get().is_some_and(|t| t.active(now, HOVER_DUR));
        let press_active = self.press.get().is_some_and(|t| t.active(now, PRESS_DUR));
        morph_active || hover_active || press_active
    }
}

impl<Message: Clone> Widget<Message, Theme, Renderer> for PlayButton<Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size), Length::Fixed(self.size))
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, Length::Fixed(self.size), Length::Fixed(self.size))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let bounds = layout.bounds();
        let active = self.on_press.is_some();

        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let over = active && cursor.is_over(bounds);
                if over != state.hovered {
                    state.hovered = over;
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if state.hovered {
                    state.hovered = false;
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                if active && cursor.is_over(bounds) {
                    state.is_pressed = true;
                    state.hovered = true;
                    if enabled() {
                        state.ripple = Some(Ripple::new(
                            cursor
                                .position_in(bounds)
                                .unwrap_or(Point::new(bounds.width * 0.5, bounds.height * 0.5)),
                        ));
                    }
                    shell.request_redraw();
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. }) => {
                if let Some(r) = &mut state.ripple
                    && r.released.is_none()
                {
                    r.released = Some(Instant::now());
                    shell.request_redraw();
                }
                if state.is_pressed {
                    state.is_pressed = false;
                    if let Some(msg) = &self.on_press
                        && cursor.is_over(bounds)
                    {
                        shell.publish(msg.clone());
                    }
                    shell.request_redraw();
                    shell.capture_event();
                }
            }
            Event::Touch(touch::Event::FingerLost { .. })
            | Event::Window(window::Event::Unfocused) => {
                if let Some(r) = &mut state.ripple
                    && r.released.is_none()
                {
                    r.released = Some(Instant::now());
                }
                if state.is_pressed || state.hovered {
                    state.is_pressed = false;
                    state.hovered = false;
                    shell.request_redraw();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                state.hovered = active && cursor.is_over(bounds);
                let mut need_redraw = state.step_all(self.playing, active, *now);
                if let Some(ripple) = state.ripple {
                    if ripple.finished(*now) {
                        state.ripple = None;
                    } else if !ripple.resting(*now) {
                        need_redraw = true;
                    }
                }
                if need_redraw {
                    shell.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if self.on_press.is_some() && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let now = Instant::now();
        let m = state.morph.get().map_or(
            if self.playing { 1.0 } else { 0.0 },
            |tw| tw.at(now, MORPH_DUR, Ease::ExpressiveSpatial),
        );
        let h = state.hover.get().map_or(
            if state.hovered { 1.0 } else { 0.0 },
            |tw| tw.at(now, HOVER_DUR, Ease::StandardDecelerate),
        );
        let p = state.press.get().map_or(
            if state.is_pressed { 1.0 } else { 0.0 },
            |tw| tw.at(now, PRESS_DUR, Ease::Standard),
        );

        let bounds = layout.bounds();
        let t = theme::t();
        let m_clamped = m.clamp(0.0, 1.0);

        let (rect, ink, glyph_base, play_icon, pause_icon, play_nudge) = if self.filled {
            let scale = lerp(1.0, 0.93, p);
            let side = bounds.width.min(bounds.height) * scale;
            let rect = Rectangle {
                x: bounds.center_x() - side * 0.5,
                y: bounds.center_y() - side * 0.5,
                width: side,
                height: side,
            };
            let base_r = lerp(0.50, 0.30, m) - 0.05 * p;
            let radius = (side * base_r.clamp(0.20, 0.50)).max(2.0);
            let (rest_bg, ink) = if self.on_press.is_none() {
                (t.disabled_container(), t.disabled_content())
            } else if self.media {
                (t.media_primary, t.on_media_primary)
            } else {
                (t.primary, t.on_primary)
            };
            let fill = if self.on_press.is_none() {
                rest_bg
            } else {
                t.state_layer(rest_bg, ink, (0.08 * h + 0.04 * p).clamp(0.0, 0.14))
            };
            let shadow_alpha = if self.on_press.is_some() {
                (0.26 + 0.10 * h) * (1.0 - 0.4 * p)
            } else {
                0.0
            };
            renderer.fill_quad(
                Quad {
                    bounds: rect,
                    border: Border {
                        radius: radius.into(),
                        ..Default::default()
                    },
                    shadow: Shadow {
                        color: theme::with_alpha(
                            if self.media { t.scrim } else { t.shadow },
                            shadow_alpha,
                        ),
                        offset: Vector::new(0.0, 2.0 + 1.5 * h),
                        blur_radius: 10.0 + 4.0 * h,
                    },
                    ..Quad::default()
                },
                Background::Color(fill),
            );
            if let Some(ripple) = state.ripple {
                ripple.draw(renderer, rect, radius.into(), ink, viewport);
            }
            (rect, ink, side * 0.52, "play", "pause", 0.04)
        } else {
            let scale = lerp(1.0, 0.92, p);
            let side = bounds.width.min(bounds.height);
            let rect = Rectangle {
                x: bounds.center_x() - side * 0.5,
                y: bounds.center_y() - side * 0.5,
                width: side,
                height: side,
            };
            let radius = side * 0.5;
            let (base_ink, accent_ink) = if self.on_press.is_none() {
                (t.disabled_content(), t.disabled_content())
            } else if self.media {
                (t.on_media, t.media_primary)
            } else {
                (t.on_surface, t.primary)
            };
            let ink = if self.on_press.is_none() {
                base_ink
            } else {
                lerp_color(base_ink, accent_ink, (0.70 * h + 0.30 * p).clamp(0.0, 1.0))
            };
            let state_alpha = if self.on_press.is_some() {
                (0.08 * h + 0.06 * p).clamp(0.0, 0.14)
            } else {
                0.0
            };
            if state_alpha > 0.004 {
                renderer.fill_quad(
                    Quad {
                        bounds: rect,
                        border: Border {
                            radius: radius.into(),
                            ..Default::default()
                        },
                        ..Quad::default()
                    },
                    Background::Color(theme::with_alpha(accent_ink, state_alpha)),
                );
            }
            if let Some(ripple) = state.ripple {
                ripple.draw(renderer, rect, radius.into(), accent_ink, viewport);
            }
            // Soft filled `play` glyph sits slightly left of center optically without a container.
            (
                rect,
                ink,
                side * 0.78 * scale,
                "play",
                "pause",
                0.025,
            )
        };

        // Cross-fade & scale Play <-> Pause glyph around midpoint 0.5.
        if let Some(clip) = rect.intersection(viewport) {
            if m_clamped < 0.5 {
                let k = (1.0 - m_clamped * 2.0).clamp(0.0, 1.0);
                let sz = glyph_base * lerp(0.76, 1.0, k);
                let nudge = sz * play_nudge;
                let icon_rect = Rectangle {
                    x: rect.center_x() - sz * 0.5 + nudge,
                    y: rect.center_y() - sz * 0.5,
                    width: sz,
                    height: sz,
                };
                renderer.draw_svg(
                    Svg {
                        handle: icons::handle(play_icon),
                        color: Some(ink),
                        rotation: Radians(0.0),
                        opacity: k,
                    },
                    icon_rect,
                    clip,
                );
            } else {
                let k = ((m_clamped - 0.5) * 2.0).clamp(0.0, 1.0);
                let sz = glyph_base * lerp(0.76, 1.0, k);
                let icon_rect = Rectangle {
                    x: rect.center_x() - sz * 0.5,
                    y: rect.center_y() - sz * 0.5,
                    width: sz,
                    height: sz,
                };
                renderer.draw_svg(
                    Svg {
                        handle: icons::handle(pause_icon),
                        color: Some(ink),
                        rotation: Radians(0.0),
                        opacity: k,
                    },
                    icon_rect,
                    clip,
                );
            }
        }
    }
}
