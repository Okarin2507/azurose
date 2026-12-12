//! Continuous straight rounded-track slider with a circular thumb.

use std::cell::Cell;
use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{
    Background, Border, Element, Event, Length, Rectangle, Renderer, Shadow, Size, Theme, Vector,
    mouse, touch, window,
};

use crate::motion::{Ease, Tween, dur, lerp};
use crate::theme;

const TRACK_H_REST: f32 = 4.0;
const TRACK_H_HOT: f32 = 5.0;
const THUMB_PAD_MIN: f32 = 6.0;

pub fn seek_bar<'a, Message: Clone + 'a>(
    pos: f64,
    max_dur: f64,
    media: bool,
    height: f32,
    thumb_d: f32,
    on_change: impl Fn(f64) -> Message + 'a,
    on_release: Option<Message>,
) -> Element<'a, Message> {
    let frac = if max_dur > 0.0 {
        ((pos / max_dur).clamp(0.0, 1.0)) as f32
    } else {
        0.0
    };
    Element::new(M3Slider {
        frac,
        max_value: max_dur.max(0.0),
        media,
        muted: false,
        height,
        thumb_d,
        on_change: Box::new(on_change),
        on_release,
    })
}

pub fn volume_slider<'a, Message: Clone + 'a>(
    volume: f64,
    muted: bool,
    on_change: impl Fn(f64) -> Message + 'a,
    on_release: Option<Message>,
) -> Element<'a, Message> {
    Element::new(M3Slider {
        frac: volume.clamp(0.0, 1.0) as f32,
        max_value: 1.0,
        media: false,
        muted,
        height: 24.0,
        thumb_d: 11.0,
        on_change: Box::new(on_change),
        on_release,
    })
}

struct M3Slider<'a, Message> {
    frac: f32,
    max_value: f64,
    media: bool,
    muted: bool,
    height: f32,
    thumb_d: f32,
    on_change: Box<dyn Fn(f64) -> Message + 'a>,
    on_release: Option<Message>,
}

#[derive(Default)]
struct State {
    dragging: bool,
    hovered: bool,
    focus: Cell<Option<Tween>>,
}

impl State {
    fn step_focus(&self, now: Instant) -> bool {
        let f_target = if self.dragging {
            1.0
        } else if self.hovered {
            0.5
        } else {
            0.0
        };
        let _ = Tween::step(&self.focus, 1, f_target, now, dur::SHORT_2, Ease::Standard);
        self.focus.get().is_some_and(|t| t.active(now, dur::SHORT_2))
    }
}

pub(crate) fn thumb_pad(thumb_d: f32) -> f32 {
    (thumb_d * 0.5).max(THUMB_PAD_MIN)
}

/// Computes slider value from pointer position inside `bounds`.
pub(crate) fn value_from_cursor(
    bounds: Rectangle,
    cursor_x: f32,
    max_value: f64,
    thumb_d: f32,
) -> f64 {
    let pad = thumb_pad(thumb_d);
    let usable = (bounds.width - pad * 2.0).max(1.0);
    let frac = ((cursor_x - (bounds.x + pad)) / usable).clamp(0.0, 1.0) as f64;
    frac * max_value.max(0.0)
}

/// Geometry of the continuous rounded-track slider and circular thumb.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SliderGeometry {
    pub thumb_cx: f32,
    pub active_end: f32,
    pub track_width: f32,
}

pub(crate) fn slider_geometry(width: f32, frac: f32, thumb_d: f32) -> SliderGeometry {
    let frac = frac.clamp(0.0, 1.0);
    let pad = thumb_pad(thumb_d);
    let usable = (width - pad * 2.0).max(1.0);
    let cx = pad + usable * frac;
    SliderGeometry {
        thumb_cx: cx,
        active_end: cx,
        track_width: width,
    }
}

impl<Message: Clone> Widget<Message, Theme, Renderer> for M3Slider<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(self.height))
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fixed(self.height))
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
        let interactive = self.max_value > 0.0;

        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let over = interactive && cursor.is_over(bounds);
                if over != state.hovered {
                    state.hovered = over;
                    shell.request_redraw();
                }
                if interactive
                    && state.dragging
                    && let Some(p) = cursor.position()
                {
                    let v = value_from_cursor(bounds, p.x, self.max_value, self.thumb_d);
                    shell.publish((self.on_change)(v));
                    shell.capture_event();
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
                if interactive
                    && cursor.is_over(bounds)
                    && let Some(p) = cursor.position()
                {
                    state.dragging = true;
                    state.hovered = true;
                    let v = value_from_cursor(bounds, p.x, self.max_value, self.thumb_d);
                    shell.publish((self.on_change)(v));
                    shell.request_redraw();
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. }) => {
                if state.dragging {
                    state.dragging = false;
                    if let Some(msg) = &self.on_release {
                        shell.publish(msg.clone());
                    }
                    shell.request_redraw();
                    shell.capture_event();
                }
            }
            Event::Touch(touch::Event::FingerLost { .. })
            | Event::Window(window::Event::Unfocused) => {
                if state.dragging {
                    if let Some(msg) = &self.on_release {
                        shell.publish(msg.clone());
                    }
                    state.dragging = false;
                    state.hovered = false;
                    shell.request_redraw();
                } else if state.hovered {
                    state.hovered = false;
                    shell.request_redraw();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                state.hovered = interactive && cursor.is_over(bounds);
                if state.step_focus(*now) {
                    shell.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if self.max_value > 0.0
            && (tree.state.downcast_ref::<State>().dragging || cursor.is_over(layout.bounds()))
        {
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
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let now = Instant::now();
        let focus = state.focus.get().map_or(
            if state.dragging {
                1.0
            } else if state.hovered {
                0.5
            } else {
                0.0
            },
            |tw| tw.at(now, dur::SHORT_2, Ease::Standard),
        );

        let bounds = layout.bounds();
        let interactive = self.max_value > 0.0;
        let drag_k = ((focus - 0.5) * 2.0).clamp(0.0, 1.0);
        let hover_k = if interactive {
            (focus * 2.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let track_h = lerp(TRACK_H_REST, TRACK_H_HOT, hover_k);
        let geom = slider_geometry(bounds.width, self.frac, self.thumb_d);
        let cy = bounds.center_y();

        let t = theme::t();
        let (active_col, inactive_col) = if self.media {
            if interactive {
                (t.media_primary, theme::with_alpha(t.on_media, 0.24))
            } else {
                (
                    theme::with_alpha(t.on_media, 0.38),
                    theme::with_alpha(t.on_media, 0.14),
                )
            }
        } else if !interactive || self.muted {
            (t.outline, t.surface_container_highest)
        } else {
            (t.primary, t.secondary_container)
        };

        // 1. Continuous full-width rounded inactive track (no cutouts, no stop dot)
        renderer.fill_quad(
            Quad {
                bounds: Rectangle {
                    x: bounds.x,
                    y: cy - track_h * 0.5,
                    width: geom.track_width.max(track_h),
                    height: track_h,
                },
                border: Border {
                    radius: (track_h * 0.5).into(),
                    ..Default::default()
                },
                ..Quad::default()
            },
            Background::Color(inactive_col),
        );

        // 2. Continuous active track from `bounds.x` to `bounds.x + geom.active_end`
        if self.frac > 0.001 {
            renderer.fill_quad(
                Quad {
                    bounds: Rectangle {
                        x: bounds.x,
                        y: cy - track_h * 0.5,
                        width: geom.active_end.max(track_h),
                        height: track_h,
                    },
                    border: Border {
                        radius: (track_h * 0.5).into(),
                        ..Default::default()
                    },
                    ..Quad::default()
                },
                Background::Color(active_col),
            );
        }

        // 3 & 4. Interactive circular thumb + hover halo (none drawn when idle / `!interactive`)
        if interactive {
            let thumb_d_now =
                (self.thumb_d + 1.5 * hover_k + 1.0 * drag_k).min(bounds.height - 2.0);
            if hover_k > 0.01 {
                let halo_d = (thumb_d_now + 10.0).min(bounds.height);
                renderer.fill_quad(
                    Quad {
                        bounds: Rectangle {
                            x: bounds.x + geom.thumb_cx - halo_d * 0.5,
                            y: cy - halo_d * 0.5,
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
                        active_col,
                        0.14 * hover_k + 0.06 * drag_k,
                    )),
                );
            }

            renderer.fill_quad(
                Quad {
                    bounds: Rectangle {
                        x: bounds.x + geom.thumb_cx - thumb_d_now * 0.5,
                        y: cy - thumb_d_now * 0.5,
                        width: thumb_d_now,
                        height: thumb_d_now,
                    },
                    border: Border {
                        radius: (thumb_d_now * 0.5).into(),
                        ..Default::default()
                    },
                    shadow: Shadow {
                        color: theme::with_alpha(if self.media { t.scrim } else { t.shadow }, 0.28),
                        offset: Vector::new(0.0, 1.0),
                        blur_radius: 3.0,
                    },
                    ..Quad::default()
                },
                Background::Color(active_col),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use iced::Point;

    use super::*;

    #[test]
    fn slider_geometry_places_continuous_track_and_circular_thumb() {
        let mid = slider_geometry(200.0, 0.5, 12.0);
        assert!((mid.thumb_cx - 100.0).abs() < 0.01);
        assert!((mid.active_end - 100.0).abs() < 0.01);
        assert_eq!(mid.track_width, 200.0);

        let start = slider_geometry(200.0, 0.0, 12.0);
        assert!((start.thumb_cx - 6.0).abs() < 0.01);
        assert!((start.active_end - 6.0).abs() < 0.01);

        let end = slider_geometry(200.0, 1.0, 12.0);
        assert!((end.thumb_cx - 194.0).abs() < 0.01);
        assert!((end.active_end - 194.0).abs() < 0.01);
    }

    #[test]
    fn value_from_cursor_clamps_to_bounds() {
        let b = Rectangle::new(Point::new(100.0, 0.0), Size::new(200.0, 20.0));
        assert_eq!(value_from_cursor(b, 0.0, 180.0, 12.0), 0.0);
        assert_eq!(value_from_cursor(b, 400.0, 180.0, 12.0), 180.0);
        assert!((value_from_cursor(b, 200.0, 180.0, 12.0) - 90.0).abs() < 0.01);
        assert_eq!(value_from_cursor(b, 200.0, 0.0, 12.0), 0.0);
    }
}
