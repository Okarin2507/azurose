//! Animated Material 3 Switch: sliding thumb with expressive size growth, hover halo, and
//! embedded checkmark icon when on.

use std::cell::Cell;
use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::svg::{Renderer as _, Svg};
use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{
    Background, Border, Element, Event, Length, Radians, Rectangle, Renderer, Size, Theme, mouse,
    touch, window,
};

use crate::motion::{Ease, Tween, dur, lerp, lerp_color};
use crate::{theme};
use crate::ui::icons;

const SLIDE_DUR: std::time::Duration = dur::MEDIUM_1;
const HOVER_DUR: std::time::Duration = dur::SHORT_2;
const PRESS_DUR: std::time::Duration = dur::SHORT_1;

pub fn switch<'a, Message: Clone + 'a>(
    on: bool,
    on_toggle: Option<Message>,
) -> Element<'a, Message> {
    Element::new(M3Switch {
        on,
        width: 48.0,
        height: 28.0,
        on_toggle,
    })
}

pub fn switch_compact<'a, Message: Clone + 'a>(
    on: bool,
    on_toggle: Option<Message>,
) -> Element<'a, Message> {
    Element::new(M3Switch {
        on,
        width: 40.0,
        height: 24.0,
        on_toggle,
    })
}

struct M3Switch<Message> {
    on: bool,
    width: f32,
    height: f32,
    on_toggle: Option<Message>,
}

#[derive(Default)]
struct State {
    is_pressed: bool,
    hovered: bool,
    pos: Cell<Option<Tween>>,
    hover: Cell<Option<Tween>>,
    press: Cell<Option<Tween>>,
}

impl State {
    fn step_all(&self, on: bool, enabled_ctrl: bool, now: Instant) -> bool {
        let _ = Tween::step(
            &self.pos,
            1,
            if on { 1.0 } else { 0.0 },
            now,
            SLIDE_DUR,
            Ease::ExpressiveSpatial,
        );
        let _ = Tween::step(
            &self.hover,
            1,
            if enabled_ctrl && self.hovered { 1.0 } else { 0.0 },
            now,
            HOVER_DUR,
            Ease::StandardDecelerate,
        );
        let _ = Tween::step(
            &self.press,
            1,
            if enabled_ctrl && self.is_pressed { 1.0 } else { 0.0 },
            now,
            PRESS_DUR,
            Ease::Standard,
        );

        self.pos.get().is_some_and(|t| t.active(now, SLIDE_DUR))
            || self.hover.get().is_some_and(|t| t.active(now, HOVER_DUR))
            || self.press.get().is_some_and(|t| t.active(now, PRESS_DUR))
    }
}

impl<Message: Clone> Widget<Message, Theme, Renderer> for M3Switch<Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.width), Length::Fixed(self.height))
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, Length::Fixed(self.width), Length::Fixed(self.height))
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
        let active = self.on_toggle.is_some();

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
                    shell.request_redraw();
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. }) => {
                if state.is_pressed {
                    state.is_pressed = false;
                    if let Some(msg) = &self.on_toggle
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
                if state.is_pressed || state.hovered {
                    state.is_pressed = false;
                    state.hovered = false;
                    shell.request_redraw();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                state.hovered = active && cursor.is_over(bounds);
                if state.step_all(self.on, active, *now) {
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
        if self.on_toggle.is_some() && cursor.is_over(layout.bounds()) {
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
        let pos = state
            .pos
            .get()
            .map_or(if self.on { 1.0 } else { 0.0 }, |tw| {
                tw.at(now, SLIDE_DUR, Ease::ExpressiveSpatial)
            });
        let hover = state
            .hover
            .get()
            .map_or(if state.hovered { 1.0 } else { 0.0 }, |tw| {
                tw.at(now, HOVER_DUR, Ease::StandardDecelerate)
            });
        let press = state
            .press
            .get()
            .map_or(if state.is_pressed { 1.0 } else { 0.0 }, |tw| {
                tw.at(now, PRESS_DUR, Ease::Standard)
            });

        let bounds = layout.bounds();
        let pos_clamped = pos.clamp(0.0, 1.0);
        let t = theme::t();
        let enabled_ctrl = self.on_toggle.is_some();

        let (track_bg, border_w, border_col, thumb_col, check_col) = if !enabled_ctrl {
            (
                if self.on {
                    t.disabled_container()
                } else {
                    theme::with_alpha(t.surface_container_highest, 0.12)
                },
                if self.on { 0.0 } else { 1.5 },
                theme::with_alpha(t.on_surface, 0.12),
                if self.on {
                    t.surface
                } else {
                    t.disabled_content()
                },
                t.disabled_content(),
            )
        } else {
            let bg = lerp_color(t.surface_container_highest, t.primary, pos_clamped);
            let bw = lerp(2.0, 0.0, pos_clamped);
            let bc = lerp_color(t.outline, t.primary, pos_clamped);
            let tc = lerp_color(t.outline, t.on_primary, pos_clamped);
            (bg, bw, bc, tc, t.primary)
        };

        renderer.fill_quad(
            Quad {
                bounds,
                border: Border {
                    color: border_col,
                    width: border_w,
                    radius: (bounds.height * 0.5).into(),
                },
                ..Quad::default()
            },
            Background::Color(track_bg),
        );

        let min_d = bounds.height * 0.50;
        let max_d = bounds.height * 0.78;
        let thumb_d = (lerp(min_d, max_d, pos_clamped) + 2.5 * press).min(bounds.height - 2.0);
        let pad_off = (bounds.height - min_d) * 0.5;
        let left_cx = bounds.x + pad_off + min_d * 0.5;
        let right_cx = bounds.x + bounds.width - (bounds.height - max_d) * 0.5 - max_d * 0.5;
        let thumb_cx = lerp(left_cx, right_cx, pos);
        let thumb_cy = bounds.center_y();

        if hover > 0.01 && enabled_ctrl {
            let halo_d = bounds.height + 6.0;
            renderer.fill_quad(
                Quad {
                    bounds: Rectangle {
                        x: thumb_cx - halo_d * 0.5,
                        y: thumb_cy - halo_d * 0.5,
                        width: halo_d,
                        height: halo_d,
                    },
                    border: Border {
                        radius: (halo_d * 0.5).into(),
                        ..Default::default()
                    },
                    ..Quad::default()
                },
                Background::Color(theme::with_alpha(
                    if pos_clamped > 0.5 {
                        t.primary
                    } else {
                        t.on_surface
                    },
                    0.10 * hover + 0.06 * press,
                )),
            );
        }

        let thumb_rect = Rectangle {
            x: thumb_cx - thumb_d * 0.5,
            y: thumb_cy - thumb_d * 0.5,
            width: thumb_d,
            height: thumb_d,
        };
        renderer.fill_quad(
            Quad {
                bounds: thumb_rect,
                border: Border {
                    radius: (thumb_d * 0.5).into(),
                    ..Default::default()
                },
                ..Quad::default()
            },
            Background::Color(thumb_col),
        );

        let check_alpha = ((pos_clamped - 0.45) / 0.55).clamp(0.0, 1.0);
        if check_alpha > 0.02
            && let Some(clip) = thumb_rect.intersection(viewport)
        {
            let icon_sz = thumb_d * 0.62;
            renderer.draw_svg(
                Svg {
                    handle: icons::handle("check"),
                    color: Some(check_col),
                    rotation: Radians(0.0),
                    opacity: check_alpha,
                },
                Rectangle {
                    x: thumb_cx - icon_sz * 0.5,
                    y: thumb_cy - icon_sz * 0.5,
                    width: icon_sz,
                    height: icon_sz,
                },
                clip,
            );
        }
    }
}
