//! Material 3 Linear and Circular progress indicators.

use std::cell::RefCell;

use iced::advanced::image::{Allocation, FilterMethod, Image, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{Background, Border, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, mouse};

use crate::theme;

const BAR_H: f32 = 4.0;
const BAR_GAP: f32 = 4.0;
const STOP_DOT_D: f32 = 4.0;
const RASTER_SCALE: f32 = 2.0;

/// Material 3 linear progress indicator (`4px` rounded track, gap, and stop indicator dot).
pub fn linear_progress<'a, Message: 'a>(
    fraction: f32,
    active_color: Option<Color>,
) -> Element<'a, Message> {
    Element::new(LinearProgress {
        fraction: fraction.clamp(0.0, 1.0),
        active_color,
    })
}

struct LinearProgress {
    fraction: f32,
    active_color: Option<Color>,
}

impl<Message> Widget<Message, Theme, Renderer> for LinearProgress {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(BAR_H))
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fixed(BAR_H))
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let t = theme::t();
        let active = self.active_color.unwrap_or(t.primary);
        let track = t.secondary_container;
        let fill_w = bounds.width * self.fraction;
        let r = BAR_H * 0.5;

        if fill_w >= BAR_H {
            renderer.fill_quad(
                Quad {
                    bounds: Rectangle {
                        width: fill_w.min(bounds.width),
                        ..bounds
                    },
                    border: Border {
                        radius: r.into(),
                        ..Default::default()
                    },
                    ..Quad::default()
                },
                Background::Color(active),
            );
        }

        let track_x = if fill_w >= BAR_H {
            bounds.x + fill_w + BAR_GAP
        } else {
            bounds.x
        };
        let track_w = bounds.x + bounds.width - track_x;
        if track_w >= BAR_H {
            renderer.fill_quad(
                Quad {
                    bounds: Rectangle {
                        x: track_x,
                        y: bounds.y,
                        width: track_w,
                        height: BAR_H,
                    },
                    border: Border {
                        radius: r.into(),
                        ..Default::default()
                    },
                    ..Quad::default()
                },
                Background::Color(track),
            );
            if track_w > STOP_DOT_D * 2.0 {
                renderer.fill_quad(
                    Quad {
                        bounds: Rectangle {
                            x: bounds.x + bounds.width - STOP_DOT_D,
                            y: bounds.y,
                            width: STOP_DOT_D,
                            height: STOP_DOT_D,
                        },
                        border: Border {
                            radius: (STOP_DOT_D * 0.5).into(),
                            ..Default::default()
                        },
                        ..Quad::default()
                    },
                    Background::Color(active),
                );
            }
        }
    }
}

/// Material 3 circular indeterminate spinner rasterized at 2x with `tiny-skia` for crisp edges.
pub fn circular_progress<'a, Message: 'a>(
    size: f32,
    turn: f32,
    color: Color,
) -> Element<'a, Message> {
    Element::new(CircularProgress {
        size,
        turn: turn.rem_euclid(1.0),
        color,
    })
}

struct CircularProgress {
    size: f32,
    turn: f32,
    color: Color,
}

#[derive(Default)]
struct SpinnerCache {
    size_px: u32,
    rgba: [u8; 4],
    track_rgba: [u8; 4],
    handle: Option<iced::widget::image::Handle>,
    _alloc: Option<Allocation>,
}

fn rasterize_spinner(size: f32, color: Color, track: Color) -> Option<iced::widget::image::Handle> {
    use tiny_skia as sk;
    let dim = (size * RASTER_SCALE).ceil().max(4.0) as u32;
    let mut pixmap = sk::Pixmap::new(dim, dim)?;
    let stroke_w = (size * 0.11).clamp(2.2, 4.0);
    let r = size * 0.5 - stroke_w * 0.75;
    let c = size * 0.5;
    let ts = sk::Transform::from_scale(RASTER_SCALE, RASTER_SCALE);

    let mut track_paint = sk::Paint::default();
    track_paint
        .set_color(sk::Color::from_rgba(track.r, track.g, track.b, track.a).unwrap_or(sk::Color::TRANSPARENT));
    track_paint.anti_alias = true;
    let stroke = sk::Stroke {
        width: stroke_w,
        line_cap: sk::LineCap::Round,
        ..sk::Stroke::default()
    };
    if let Some(circle) = sk::PathBuilder::from_circle(c, c, r) {
        pixmap.stroke_path(&circle, &track_paint, &stroke, ts, None);
    }

    // 260-degree sweep arc rotated via renderer `rotation` every frame (zero texture churn!).
    let mut pb = sk::PathBuilder::new();
    let steps = 48usize;
    let sweep = std::f32::consts::TAU * 0.72;
    for i in 0..=steps {
        let a = sweep * (i as f32 / steps as f32);
        let x = c + a.cos() * r;
        let y = c + a.sin() * r;
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    if let Some(arc) = pb.finish() {
        let mut arc_paint = sk::Paint::default();
        arc_paint.set_color(
            sk::Color::from_rgba(color.r, color.g, color.b, color.a).unwrap_or(sk::Color::BLACK),
        );
        arc_paint.anti_alias = true;
        pixmap.stroke_path(&arc, &arc_paint, &stroke, ts, None);
    }

    Some(super::pixmap_to_handle(&pixmap, color))
}

impl<Message> Widget<Message, Theme, Renderer> for CircularProgress {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<RefCell<SpinnerCache>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(RefCell::new(SpinnerCache::default()))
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
        _tree: &mut Tree,
        _event: &Event,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        _shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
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
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        let size_px = self.size.round().max(4.0) as u32;
        let track = theme::with_alpha(self.color, 0.18);
        let rgba = self.color.into_rgba8();
        let track_rgba = track.into_rgba8();
        let cache = tree.state.downcast_ref::<RefCell<SpinnerCache>>();
        let mut cache = cache.borrow_mut();
        if (cache.handle.is_none()
            || cache.size_px != size_px
            || cache.rgba != rgba
            || cache.track_rgba != track_rgba)
            && let Some(handle) = rasterize_spinner(self.size, self.color, track)
        {
            cache._alloc = renderer.load_image(&handle).ok();
            cache.handle = Some(handle);
            cache.size_px = size_px;
            cache.rgba = rgba;
            cache.track_rgba = track_rgba;
        }
        if let Some(handle) = cache.handle.as_ref() {
            renderer.draw_image(
                Image::new(handle.clone())
                    .filter_method(FilterMethod::Linear)
                    .rotation(iced::Radians(self.turn * std::f32::consts::TAU)),
                bounds,
                clip,
            );
        }
    }
}
