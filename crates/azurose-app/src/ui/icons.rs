//! SVG icons: Material Symbols path data (`icon_paths.rs`), cached per icon name.

use std::cell::RefCell;
use std::collections::HashMap;

use iced::widget::svg;
use iced::{Color, Element, Length};

use crate::ui::icon_paths::ICONS;

thread_local! {
    static CACHE: RefCell<HashMap<&'static str, svg::Handle>> = RefCell::new(HashMap::new());
}

pub(crate) fn handle(name: &str) -> svg::Handle {
    let &(key, d) = ICONS.iter().find(|(n, _)| *n == name).unwrap_or(&("", ""));
    CACHE.with(|c| {
        c.borrow_mut()
            .entry(key)
            .or_insert_with(|| {
                let doc = format!(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 -960 960 960\" fill=\"white\">\
                     <path d=\"{d}\"/></svg>"
                );
                svg::Handle::from_memory(doc.into_bytes())
            })
            .clone()
    })
}

/// An icon of the given name, `size` px square, tinted `color`.
pub fn icon<'a, M: 'a>(name: &str, size: f32, color: Color) -> Element<'a, M> {
    svg(handle(name))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_t, _s| svg::Style { color: Some(color) })
        .into()
}

/// The two-tone Azurose mark (the app icon without its tile), from the packaged artwork.
const LOGO_SVG: &str = include_str!("../../../../packaging/linux/icons/azurose-bare.svg");

/// The artwork's 512 px canvas is mostly empty margin around the mark; crop to the mark so it
/// reads at title-bar size.
fn logo_svg() -> String {
    LOGO_SVG.replace("viewBox=\"0 0 512 512\"", "viewBox=\"86 86 340 340\"")
}

thread_local! {
    /// `[light, dark]` logo handles: the dark variant uses the lighter tones of `azurose-dark.svg`.
    static LOGO: [svg::Handle; 2] = [
        svg::Handle::from_memory(logo_svg().into_bytes()),
        svg::Handle::from_memory(
            logo_svg()
                .replace("#2563EB", "#7FA8FF")
                .replace("#F0507A", "#FF7A9C")
                .into_bytes(),
        ),
    ];
}

/// The Azurose mark, `size` px square, in its own colors (lighter tones on a dark theme).
pub fn logo<'a, M: 'a>(size: f32) -> Element<'a, M> {
    let handle = LOGO.with(|l| l[usize::from(crate::theme::t().dark)].clone());
    svg(handle)
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}
