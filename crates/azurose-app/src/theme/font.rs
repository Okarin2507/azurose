//! Material 3 Roboto typeface setup. Loads the bundled Roboto faces once and points iced's generic
//! sans-serif family at Roboto so every text widget uses it automatically.

use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::Once;

use iced::Font;
use iced::advanced::graphics::text::{cosmic_text::fontdb, font_system};
use iced::font::{Family, Weight};

const ROBOTO: [&[u8]; 3] = [
    include_bytes!("../../../../assets/fonts/Roboto-Regular.ttf"),
    include_bytes!("../../../../assets/fonts/Roboto-Medium.ttf"),
    include_bytes!("../../../../assets/fonts/Roboto-Bold.ttf"),
];

static INIT: Once = Once::new();

/// Emphasised text (Material 3 medium weight).
pub fn bold() -> Font {
    Font {
        weight: Weight::Medium,
        ..Font::DEFAULT
    }
}

/// The bundled typeface by name, for canvas text.
pub fn canvas_font(weight: Weight) -> Font {
    Font {
        family: Family::Name("Roboto"),
        weight,
        ..Font::DEFAULT
    }
}

/// Loads bundled Roboto faces and points the generic sans-serif family at Roboto (idempotent).
pub fn init_family() {
    INIT.call_once(|| {
        let Ok(mut fonts) = font_system().write() else {
            return;
        };
        let db = fonts.raw().db_mut();
        for bytes in ROBOTO {
            db.load_font_source(fontdb::Source::Binary(std::sync::Arc::new(bytes)));
        }
        db.set_sans_serif_family("Roboto".to_owned());
        // Loading a font bumps the font system's version so paragraphs re-shape; drop the duplicate.
        let known: HashSet<fontdb::ID> = fonts.raw().db().faces().map(|f| f.id).collect();
        fonts.load_font(Cow::Owned(ROBOTO[0].to_vec()));
        let db = fonts.raw().db_mut();
        let added: Vec<fontdb::ID> = db
            .faces()
            .map(|f| f.id)
            .filter(|id| !known.contains(id))
            .collect();
        for id in added {
            db.remove_face(id);
        }
    });
}
