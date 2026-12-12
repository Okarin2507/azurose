//! Material 3 Checkbox with animated checkmark fade and unified row state layer.

use std::cell::Cell;
use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::svg::{Renderer as _, Svg};
use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::widget::{row, text};
use iced::{
    Alignment, Background, Border, Color, Element, Event, Length, Radians, Rectangle, Renderer,
    Size, Theme, mouse, window,
};

use crate::motion::{Ease, Tween, dur, lerp, lerp_color};
use crate::{theme};
use crate::ui::icons;

const BOX_SIZE: f32 = 18.0;
const HIT_SIZE: f32 = 36.0;

pub fn checkbox<'a, Message: Clone + 'a>(
    checked: bool,
    label: &'a str,
    on_toggle: Message,
) -> Element<'a, Message> {
    let box_el: Element<'a, Message> = Element::new(M3Checkbox { checked });
    let label_el = text(label).size(13).color(if checked {
        theme::t().on_surface
    } else {
        theme::t().on_surface_variant
    });
    crate::motion::button(
        row![box_el, label_el]
            .spacing(8)
            .align_y(Alignment::Center),
    )
    .padding([2, 6])
    .style(|_t, st| {
        let t = theme::t();
        let bg = if matches!(st, crate::motion::button::Status::Pressed) {
            theme::with_alpha(t.on_surface, 0.12)
        } else if matches!(st, crate::motion::button::Status::Hovered) {
            theme::with_alpha(t.on_surface, 0.08)
        } else {
            Color::TRANSPARENT
        };
        crate::motion::button::Style {
            background: Some(Background::Color(bg)),
            text_color: t.on_surface,
            border: theme::rounded(t.radius.small),
            ..Default::default()
        }
    })
    .on_press(on_toggle)
    .into()
}

struct M3Checkbox {
    checked: bool,
}

#[derive(Default)]
struct State {
    check_tween: Cell<Option<Tween>>,
}

impl<Message> Widget<Message, Theme, Renderer> for M3Checkbox {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(HIT_SIZE), Length::Fixed(HIT_SIZE))
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, Length::Fixed(HIT_SIZE), Length::Fixed(HIT_SIZE))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();

        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let _ = Tween::step(
                &state.check_tween,
                1,
                if self.checked { 1.0 } else { 0.0 },
                *now,
                dur::SHORT_2,
                Ease::Standard,
            );
            if state
                .check_tween
                .get()
                .is_some_and(|t| t.active(*now, dur::SHORT_2))
            {
                shell.request_redraw();
            }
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
        let c = state
            .check_tween
            .get()
            .map_or(if self.checked { 1.0 } else { 0.0 }, |tw| {
                tw.at(now, dur::SHORT_2, Ease::Standard)
            })
            .clamp(0.0, 1.0);

        let bounds = layout.bounds();
        let t = theme::t();

        let box_rect = Rectangle {
            x: bounds.center_x() - BOX_SIZE * 0.5,
            y: bounds.center_y() - BOX_SIZE * 0.5,
            width: BOX_SIZE,
            height: BOX_SIZE,
        };
        let fill = if c > 0.01 {
            theme::with_alpha(t.primary, c)
        } else {
            Color::TRANSPARENT
        };
        let border_col = lerp_color(t.on_surface_variant, t.primary, c);
        renderer.fill_quad(
            Quad {
                bounds: box_rect,
                border: Border {
                    color: border_col,
                    width: lerp(2.0, 0.0, c),
                    radius: 3.0.into(),
                },
                ..Quad::default()
            },
            Background::Color(fill),
        );

        if c > 0.1
            && let Some(clip) = box_rect.intersection(viewport)
        {
            let icon_sz = 14.0 * lerp(0.7, 1.0, c);
            renderer.draw_svg(
                Svg {
                    handle: icons::handle("check"),
                    color: Some(t.on_primary),
                    rotation: Radians(0.0),
                    opacity: c,
                },
                Rectangle {
                    x: box_rect.center_x() - icon_sz * 0.5,
                    y: box_rect.center_y() - icon_sz * 0.5,
                    width: icon_sz,
                    height: icon_sz,
                },
                clip,
            );
        }
    }
}
