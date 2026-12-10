use std::cell::Cell;
use std::time::{Duration, Instant};

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::svg::{Renderer as _, Svg};
use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::widget::svg;
use iced::{
    Background, Color, ContentFit, Element, Event, Length, Radians, Rectangle, Shadow, Size,
    Vector, mouse, window,
};

use super::{Ease, Tween, dur, lerp, lerp_color, scope::scope};

enum Drawing<Message> {
    ZoomCover {
        handle: iced::widget::image::Handle,
    },
    Icon {
        handle: svg::Handle,
        from: Color,
        to: Color,
        color_ms: u64,
        shift: Vector,
    },
    CardPlay {
        glyph: svg::Handle,
        on_press: Message,
        clip_below: f32,
    },
    UnderImage {
        handle: iced::widget::image::Handle,
        radius: f32,
    },
}

struct Drawn<Message> {
    key: u64,
    width: Length,
    height: Length,
    dur: Duration,
    ease: Ease,
    drawing: Drawing<Message>,
}

#[derive(Default)]
struct DrawnState {
    tween: Cell<Option<Tween>>,
    tween2: Cell<Option<Tween>>,
    /// Tracks press state and last rendered visibility for `CardPlay`.
    card_play_pressed: bool,
    card_play_visible: Cell<bool>,
}

impl<Message: Clone> Widget<Message, iced::Theme, iced::Renderer> for Drawn<Message> {
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<DrawnState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(DrawnState::default())
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, self.width, self.height)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let Drawing::CardPlay { on_press, .. } = &self.drawing else {
            return;
        };
        let state = tree.state.downcast_mut::<DrawnState>();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if state.card_play_visible.get() && cursor.is_over(layout.bounds()) =>
            {
                state.card_play_pressed = true;
                shell.request_redraw();
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if state.card_play_pressed =>
            {
                state.card_play_pressed = false;
                shell.request_redraw();
                if cursor.is_over(layout.bounds()) {
                    shell.publish(on_press.clone());
                }
                shell.capture_event();
            }
            Event::Window(window::Event::Unfocused) => {
                state.card_play_pressed = false;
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
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<DrawnState>();
        if matches!(self.drawing, Drawing::CardPlay { .. })
            && (state.card_play_pressed || state.card_play_visible.get())
            && cursor.is_over(layout.bounds())
        {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &iced::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<DrawnState>();
        let ctx = scope();
        let now = ctx.map_or_else(Instant::now, |c| c.now);
        let target = if ctx.is_some_and(|c| c.hovered) {
            1.0
        } else {
            0.0
        };
        let v = Tween::step(&state.tween, self.key, target, now, self.dur, self.ease);
        let bounds = layout.bounds();
        let t = crate::theme::t();
        match &self.drawing {
            Drawing::ZoomCover { handle } => {
                iced::widget::image::draw(
                    renderer,
                    layout,
                    handle,
                    None,
                    t.radius.small.into(),
                    ContentFit::Cover,
                    iced::widget::image::FilterMethod::Linear,
                    iced::Rotation::default(),
                    1.0,
                    lerp(1.0, 1.05, v),
                );
            }
            Drawing::Icon {
                handle,
                from,
                to,
                color_ms,
                shift,
            } => {
                let c = Tween::step(
                    &state.tween2,
                    self.key,
                    target,
                    now,
                    Duration::from_millis(*color_ms),
                    Ease::StandardDecelerate,
                );
                let at = Rectangle {
                    x: bounds.x + shift.x * v,
                    y: bounds.y + shift.y * v,
                    ..bounds
                };
                renderer.draw_svg(
                    Svg {
                        handle: handle.clone(),
                        color: Some(lerp_color(*from, *to, c)),
                        rotation: Radians(0.0),
                        opacity: 1.0,
                    },
                    at,
                    at,
                );
            }
            Drawing::CardPlay {
                glyph, clip_below, ..
            } => {
                let v_clamped = v.clamp(0.0, 1.0);
                state.card_play_visible.set(v_clamped >= 0.1);
                if v_clamped > 0.001 {
                    let press = Tween::step(
                        &state.tween2,
                        self.key,
                        if state.card_play_pressed { 1.0 } else { 0.0 },
                        now,
                        dur::SHORT_1,
                        Ease::Standard,
                    );
                    let scale = lerp(1.0, 0.94, press);
                    let dy = 24.0 * (1.0 - v_clamped);
                    let base = Rectangle {
                        y: bounds.y + dy,
                        ..bounds
                    };
                    let at = Rectangle {
                        x: base.center_x() - base.width * scale * 0.5,
                        y: base.center_y() - base.height * scale * 0.5,
                        width: base.width * scale,
                        height: base.height * scale,
                    };
                    let Some(clip) = Rectangle {
                        x: bounds.x - 12.0,
                        y: bounds.y - 12.0,
                        width: bounds.width + 24.0,
                        height: bounds.height + clip_below + 16.0,
                    }
                    .intersection(viewport) else {
                        return;
                    };
                    let own_hover = cursor.is_over(bounds);
                    let fill = if state.card_play_pressed {
                        t.primary_pressed()
                    } else if own_hover {
                        t.primary_hover()
                    } else {
                        t.primary
                    };
                    let radius = lerp(t.radius.medium, t.radius.small, press);
                    renderer.with_layer(clip, |r| {
                        r.fill_quad(
                            Quad {
                                bounds: at,
                                border: iced::Border {
                                    radius: radius.into(),
                                    ..Default::default()
                                },
                                shadow: Shadow {
                                    color: crate::theme::with_alpha(t.shadow, 0.35 * v_clamped),
                                    offset: Vector::new(0.0, 3.0),
                                    blur_radius: 10.0,
                                },
                                ..Quad::default()
                            },
                            Background::Color(Color {
                                a: fill.a * v_clamped,
                                ..fill
                            }),
                        );
                        let icon_sz = at.width * 0.52;
                        let icon = Rectangle {
                            x: at.center_x() - icon_sz * 0.5,
                            y: at.center_y() - icon_sz * 0.5,
                            width: icon_sz,
                            height: icon_sz,
                        };
                        r.draw_svg(
                            Svg {
                                handle: glyph.clone(),
                                color: Some(t.on_primary),
                                rotation: Radians(0.0),
                                opacity: v_clamped,
                            },
                            icon,
                            clip,
                        );
                    });
                }
            }
            Drawing::UnderImage { handle, radius } => {
                let cover = (1.0 - v).clamp(0.0, 1.0);
                if cover > 0.001
                    && let Some(clip) = bounds.intersection(viewport)
                {
                    renderer.with_layer(clip, |r| {
                        iced::widget::image::draw(
                            r,
                            layout,
                            handle,
                            None,
                            (*radius).into(),
                            ContentFit::Cover,
                            iced::widget::image::FilterMethod::Linear,
                            iced::Rotation::default(),
                            cover,
                            1.0,
                        );
                    });
                }
            }
        }
    }
}

fn drawn<'a, Message: Clone + 'a>(
    key: u64,
    width: Length,
    height: Length,
    dur: Duration,
    ease: Ease,
    drawing: Drawing<Message>,
) -> Element<'a, Message> {
    Element::new(Drawn {
        key,
        width,
        height,
        dur,
        ease,
        drawing,
    })
}

/// A card cover that zooms to 1.05 while its card is hovered (M3 Long1 EmphasizedDecelerate).
pub fn zoom_cover<'a, Message: Clone + 'a>(
    key: u64,
    handle: iced::widget::image::Handle,
    side: f32,
) -> Element<'a, Message> {
    drawn(
        key,
        Length::Fixed(side),
        Length::Fixed(side),
        dur::LONG_1,
        Ease::EmphasizedDecelerate,
        Drawing::ZoomCover { handle },
    )
}

/// An icon that changes tint over `color_ms` and moves by `shift` on hover.
pub fn hover_icon<'a, Message: Clone + 'a>(
    handle: svg::Handle,
    size: f32,
    from: Color,
    to: Color,
    color_ms: u64,
    shift: Vector,
) -> Element<'a, Message> {
    drawn(
        0,
        Length::Fixed(size),
        Length::Fixed(size),
        dur::SHORT_3,
        Ease::Standard,
        Drawing::Icon {
            handle,
            from,
            to,
            color_ms,
            shift,
        },
    )
}

/// The 44 px M3 small-FAB play button of a media card (`250 ms` EmphasizedDecelerate rise & fade).
pub fn card_play<'a, Message: Clone + 'a>(
    key: u64,
    on_press: Message,
    clip_below: f32,
) -> Element<'a, Message> {
    drawn(
        key,
        Length::Fixed(44.0),
        Length::Fixed(44.0),
        dur::MEDIUM_1,
        Ease::EmphasizedDecelerate,
        Drawing::CardPlay {
            glyph: crate::ui::icons::handle("play"),
            on_press,
            clip_below,
        },
    )
}

/// Covers an overlay that should fade in on hover with its underlying image.
pub fn under_image<'a, Message: Clone + 'a>(
    handle: iced::widget::image::Handle,
    side: f32,
    radius: f32,
) -> Element<'a, Message> {
    drawn(
        0,
        Length::Fixed(side),
        Length::Fixed(side),
        dur::SHORT_3,
        Ease::StandardDecelerate,
        Drawing::UnderImage { handle, radius },
    )
}
