//! An anchored popover: a control (the anchor) and, while open, a popup drawn over the window
//! right under it (or above it when there is no room below).
//!
//! The popup is an overlay of the anchor, so it follows the anchor through scrolling and is not
//! clipped by the scrollable it sits in. While the anchor is scrolled out of its viewport the
//! popup is not drawn (it comes back with the anchor). A press outside the popup and the anchor
//! publishes `on_dismiss`; a press on the anchor is left to the anchor (it usually toggles the
//! popup).

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Clipboard, Shell, Widget, overlay};
use iced::{Element, Event, Length, Point, Rectangle, Size, Vector, mouse};

/// Space between the anchor and the popup.
const GAP: f32 = 6.0;
/// Minimum distance kept between the popup and the window edges.
const MARGIN: f32 = 8.0;

/// `anchor`, with `popup` (when `Some`) shown under it.
pub fn dropdown<'a, Message: Clone + 'a>(
    anchor: impl Into<Element<'a, Message>>,
    popup: Option<Element<'a, Message>>,
    on_dismiss: Message,
) -> Element<'a, Message> {
    let mut children = vec![anchor.into()];
    children.extend(popup.map(|p| crate::motion::enter("dropdown", crate::motion::MENU_OPEN, p)));
    Element::new(Dropdown {
        children,
        on_dismiss,
    })
}

struct Dropdown<'a, Message> {
    /// `[anchor]` or `[anchor, popup]`.
    children: Vec<Element<'a, Message>>,
    on_dismiss: Message,
}

impl<Message: Clone> Widget<Message, iced::Theme, iced::Renderer> for Dropdown<'_, Message> {
    fn size(&self) -> Size<Length> {
        self.children[0].as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.children[0].as_widget().size_hint()
    }

    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.children[0]
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.children[0].as_widget_mut().operate(
            &mut tree.children[0],
            layout,
            renderer,
            operation,
        );
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.children[0].as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.children[0].as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.children[0].as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, iced::Theme, iced::Renderer>> {
        let anchor = layout.bounds() + translation;
        let (first, rest) = self.children.split_at_mut(1);
        let (anchor_tree, popup_tree) = tree.children.split_at_mut(1);
        // A popup whose anchor has scrolled out of sight would float over whatever covers the
        // scrollable (the top bar): hide it until the anchor is back.
        let popup = rest
            .first_mut()
            .filter(|_| viewport.contains(anchor.center()));
        // The anchor's own overlays (a tooltip) still work while the popup is closed.
        let Some(popup) = popup else {
            return first[0].as_widget_mut().overlay(
                &mut anchor_tree[0],
                layout,
                renderer,
                viewport,
                translation,
            );
        };
        Some(overlay::Element::new(Box::new(Popup {
            popup,
            tree: &mut popup_tree[0],
            anchor,
            on_dismiss: &self.on_dismiss,
        })))
    }
}

struct Popup<'a, 'b, Message> {
    popup: &'a mut Element<'b, Message>,
    tree: &'a mut Tree,
    /// The anchor's bounds in window coordinates.
    anchor: Rectangle,
    on_dismiss: &'a Message,
}

/// Where a popup of `size` goes for `anchor` inside a window of `window`: left-aligned under the
/// anchor, flipped above it when it does not fit below, and shifted to stay on screen.
fn place(anchor: Rectangle, size: Size, window: Size) -> Point {
    let max_x = (window.width - size.width - MARGIN).max(MARGIN);
    let x = anchor.x.clamp(MARGIN, max_x);
    let below = anchor.y + anchor.height + GAP;
    let above = anchor.y - GAP - size.height;
    let y = if below + size.height <= window.height - MARGIN || above < MARGIN {
        below
    } else {
        above
    };
    let max_y = (window.height - size.height - MARGIN).max(MARGIN);
    Point::new(x, y.clamp(MARGIN, max_y))
}

impl<Message: Clone> overlay::Overlay<Message, iced::Theme, iced::Renderer>
    for Popup<'_, '_, Message>
{
    fn layout(&mut self, renderer: &iced::Renderer, bounds: Size) -> layout::Node {
        let limits = layout::Limits::new(
            Size::ZERO,
            Size::new(
                (bounds.width - 2.0 * MARGIN).max(0.0),
                (bounds.height - 2.0 * MARGIN).max(0.0),
            ),
        );
        let node = self
            .popup
            .as_widget_mut()
            .layout(self.tree, renderer, &limits);
        let at = place(self.anchor, node.size(), bounds);
        node.move_to(at)
    }

    fn draw(
        &self,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        self.popup.as_widget().draw(
            self.tree,
            renderer,
            theme,
            style,
            layout,
            cursor,
            &layout.bounds(),
        );
    }

    fn operate(
        &mut self,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.popup
            .as_widget_mut()
            .operate(self.tree, layout, renderer, operation);
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let bounds = layout.bounds();
        self.popup.as_widget_mut().update(
            self.tree, event, layout, cursor, renderer, clipboard, shell, &bounds,
        );
        if let Event::Mouse(mouse::Event::ButtonPressed(_)) = event {
            if cursor.is_over(bounds) {
                // Presses on the popup's padding never fall through to what lies under it.
                shell.capture_event();
            } else if !cursor.is_over(self.anchor) {
                shell.publish(self.on_dismiss.clone());
            }
        }
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if !cursor.is_over(layout.bounds()) {
            return mouse::Interaction::None;
        }
        // Anything but `None` hides the cursor from the page under the popup (no hover there).
        match self.popup.as_widget().mouse_interaction(
            self.tree,
            layout,
            cursor,
            &layout.bounds(),
            renderer,
        ) {
            mouse::Interaction::None => mouse::Interaction::Idle,
            other => other,
        }
    }

    fn overlay<'c>(
        &'c mut self,
        layout: Layout<'c>,
        renderer: &iced::Renderer,
    ) -> Option<overlay::Element<'c, Message, iced::Theme, iced::Renderer>> {
        self.popup.as_widget_mut().overlay(
            self.tree,
            layout,
            renderer,
            &layout.bounds(),
            Vector::ZERO,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Size = Size::new(1000.0, 700.0);

    #[test]
    fn flips_above_when_there_is_no_room_below() {
        let anchor = Rectangle::new(Point::new(300.0, 600.0), Size::new(80.0, 30.0));
        let at = place(anchor, Size::new(260.0, 200.0), WINDOW);
        assert_eq!(at.y, 600.0 - GAP - 200.0);
    }
}
