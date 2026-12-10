//! Semantic Material 3 color and shape tokens. Views read the active set through [`super::t`] so
//! the UI smoothly transitions between dynamic cover palettes and dark/light schemes.

use std::cell::Cell;
use std::sync::LazyLock;

use azurose_core::{CoverPalette, MaterialScheme, material_scheme};
use iced::Color;

use super::{color_from_rgb8, with_alpha};
use crate::motion::lerp_color;

/// Official Material 3 shape scale (corner radii in logical pixels).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Radii {
    pub none: f32,
    /// Small tags, tooltips, checkboxes.
    pub extra_small: f32,
    /// List rows, menu entries, fields, album cover thumbnails.
    pub small: f32,
    /// Cards, flyout menus, small FABs.
    pub medium: f32,
    /// Side sheets, panels, popups, large covers.
    pub large: f32,
    /// Modal dialogs.
    pub extra_large: f32,
    /// Pill buttons, chips, switches, circular icon buttons.
    pub full: f32,
}

impl Radii {
    pub const DEFAULT: Radii = Radii {
        none: 0.0,
        extra_small: 4.0,
        small: 8.0,
        medium: 12.0,
        large: 16.0,
        extra_large: 28.0,
        full: 999.0,
    };
}

/// Every color the UI draws with, mapped 1:1 to Material 3 semantic roles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tokens {
    // Surfaces.
    pub surface: Color,
    pub surface_dim: Color,
    pub surface_bright: Color,
    pub surface_container_lowest: Color,
    pub surface_container_low: Color,
    pub surface_container: Color,
    pub surface_container_high: Color,
    pub surface_container_highest: Color,
    pub inverse_surface: Color,
    pub inverse_on_surface: Color,
    pub inverse_primary: Color,

    // Text & outlines.
    pub on_surface: Color,
    pub on_surface_variant: Color,
    /// Softened secondary/muted copy (opaque blend toward surface so contrast holds everywhere).
    pub on_surface_muted: Color,
    pub outline: Color,
    pub outline_variant: Color,
    /// Hairline divider between closely related items.
    pub outline_subtle: Color,

    // Accents.
    pub primary: Color,
    pub on_primary: Color,
    pub primary_container: Color,
    pub on_primary_container: Color,

    pub secondary: Color,
    pub on_secondary: Color,
    pub secondary_container: Color,
    pub on_secondary_container: Color,

    pub tertiary: Color,
    pub on_tertiary: Color,
    pub tertiary_container: Color,
    pub on_tertiary_container: Color,

    pub error: Color,
    pub on_error: Color,
    pub error_container: Color,
    pub on_error_container: Color,

    /// Ambient cover tint used for detail headers and blurred backdrops.
    pub glow: Color,

    // Overlays.
    pub shadow: Color,
    pub scrim: Color,

    // Content over cover artwork (full-screen player, recap story): always light-on-dark.
    pub on_media: Color,
    pub on_media_soft: Color,
    pub on_media_variant: Color,
    pub media_outline: Color,
    pub media_surface: Color,
    pub media_surface_container: Color,
    pub media_primary: Color,
    pub on_media_primary: Color,
    pub media_primary_container: Color,
    pub on_media_primary_container: Color,
    pub media_secondary: Color,
    pub media_tertiary: Color,

    pub radius: Radii,
    /// Whether background surfaces are dark (the iced base theme follows it).
    pub dark: bool,
}

impl Tokens {
    /// Material 3 Tonal Spot scheme generated from the playing cover's accent.
    pub fn material(palette: CoverPalette, dark: bool) -> Tokens {
        let s = material_scheme(palette.accent, palette.vivid, dark);
        let media = if dark {
            s
        } else {
            material_scheme(palette.accent, palette.vivid, true)
        };
        Self::from_schemes(&s, &media, color_from_rgb8(palette.glow))
    }

    fn from_schemes(s: &MaterialScheme, media: &MaterialScheme, glow: Color) -> Tokens {
        let c = color_from_rgb8;
        let surface = c(s.surface);
        let on_surface_variant = c(s.on_surface_variant);
        let outline_variant = c(s.outline_variant);
        Tokens {
            surface,
            surface_dim: c(s.surface_dim),
            surface_bright: c(s.surface_bright),
            surface_container_lowest: c(s.surface_container_lowest),
            surface_container_low: c(s.surface_container_low),
            surface_container: c(s.surface_container),
            surface_container_high: c(s.surface_container_high),
            surface_container_highest: c(s.surface_container_highest),
            inverse_surface: c(s.inverse_surface),
            inverse_on_surface: c(s.inverse_on_surface),
            inverse_primary: c(s.inverse_primary),

            on_surface: c(s.on_surface),
            on_surface_variant,
            on_surface_muted: lerp_color(on_surface_variant, surface, 0.14),
            outline: c(s.outline),
            outline_variant,
            outline_subtle: lerp_color(outline_variant, surface, 0.45),

            primary: c(s.primary),
            on_primary: c(s.on_primary),
            primary_container: c(s.primary_container),
            on_primary_container: c(s.on_primary_container),

            secondary: c(s.secondary),
            on_secondary: c(s.on_secondary),
            secondary_container: c(s.secondary_container),
            on_secondary_container: c(s.on_secondary_container),

            tertiary: c(s.tertiary),
            on_tertiary: c(s.on_tertiary),
            tertiary_container: c(s.tertiary_container),
            on_tertiary_container: c(s.on_tertiary_container),

            error: c(s.error),
            on_error: c(s.on_error),
            error_container: c(s.error_container),
            on_error_container: c(s.on_error_container),

            glow,

            shadow: if s.dark {
                Color::BLACK
            } else {
                c(s.outline)
            },
            scrim: Color::BLACK,

            on_media: Color::WHITE,
            on_media_soft: c(media.on_surface),
            on_media_variant: c(media.on_surface_variant),
            media_outline: with_alpha(Color::WHITE, 0.16),
            media_surface: c(media.surface_container_lowest),
            media_surface_container: c(media.surface_container),
            media_primary: c(media.primary),
            on_media_primary: c(media.on_primary),
            media_primary_container: c(media.primary_container),
            on_media_primary_container: c(media.on_primary_container),
            media_secondary: c(media.secondary),
            media_tertiary: c(media.tertiary),

            radius: Radii::DEFAULT,
            dark: s.dark,
        }
    }

    /// Opaque Material 3 state-layer blend (`base` tinted by `tint` at `alpha`).
    pub fn state_layer(&self, base: Color, tint: Color, alpha: f32) -> Color {
        lerp_color(base, tint, alpha)
    }

    /// Hover background for a primary-filled button (8% on_primary state layer).
    pub fn primary_hover(&self) -> Color {
        self.state_layer(self.primary, self.on_primary, 0.08)
    }

    /// Pressed background for a primary-filled button (12% on_primary state layer).
    pub fn primary_pressed(&self) -> Color {
        self.state_layer(self.primary, self.on_primary, 0.12)
    }

    /// M3 disabled filled container (`12%` on_surface).
    pub fn disabled_container(&self) -> Color {
        with_alpha(self.on_surface, 0.12)
    }

    /// M3 disabled label/icon ink (`38%` on_surface).
    pub fn disabled_content(&self) -> Color {
        with_alpha(self.on_surface, 0.38)
    }
}

macro_rules! color_roles {
    ($($f:ident),+ $(,)?) => {
        impl Tokens {
            /// Colors between `a` and `b`; mode and radii are already `b`'s.
            pub fn lerp(a: &Tokens, b: &Tokens, t: f32) -> Tokens {
                Tokens {
                    $($f: lerp_color(a.$f, b.$f, t),)+
                    radius: b.radius,
                    dark: b.dark,
                }
            }
        }
    };
}

color_roles!(
    surface,
    surface_dim,
    surface_bright,
    surface_container_lowest,
    surface_container_low,
    surface_container,
    surface_container_high,
    surface_container_highest,
    inverse_surface,
    inverse_on_surface,
    inverse_primary,
    on_surface,
    on_surface_variant,
    on_surface_muted,
    outline,
    outline_variant,
    outline_subtle,
    primary,
    on_primary,
    primary_container,
    on_primary_container,
    secondary,
    on_secondary,
    secondary_container,
    on_secondary_container,
    tertiary,
    on_tertiary,
    tertiary_container,
    on_tertiary_container,
    error,
    on_error,
    error_container,
    on_error_container,
    glow,
    shadow,
    scrim,
    on_media,
    on_media_soft,
    on_media_variant,
    media_outline,
    media_surface,
    media_surface_container,
    media_primary,
    on_media_primary,
    media_primary_container,
    on_media_primary_container,
    media_secondary,
    media_tertiary,
);

static DEFAULT_DARK: LazyLock<Tokens> =
    LazyLock::new(|| Tokens::material(CoverPalette::DEFAULT, true));

thread_local! {
    static CURRENT: Cell<Option<Tokens>> = const { Cell::new(None) };
}

/// The tokens the UI is currently drawn with.
pub fn t() -> Tokens {
    CURRENT.with(|c| c.get().unwrap_or_else(|| *DEFAULT_DARK))
}

/// Makes `tokens` the set [`t`] returns on this thread.
pub fn install(tokens: Tokens) {
    CURRENT.with(|c| c.set(Some(tokens)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb8_of(c: Color) -> [u8; 3] {
        let [r, g, b, _] = c.into_rgba8();
        [r, g, b]
    }

    #[test]
    fn material_text_reads_on_every_surface_it_is_drawn_on() {
        let lum = |c: Color| {
            let l = |v: f32| {
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * l(c.r) + 0.7152 * l(c.g) + 0.0722 * l(c.b)
        };
        let contrast = |a: Color, b: Color| {
            let (a, b) = (lum(a), lum(b));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        };
        for accent in [
            [0xFF, 0x6B, 0x35],
            [0x3F, 0x8C, 0xFF],
            [0x2E, 0xD0, 0x70],
            [0xE0, 0x40, 0xA0],
        ] {
            for dark in [true, false] {
                let t = Tokens::material(
                    CoverPalette {
                        accent,
                        glow: accent,
                        vivid: true,
                    },
                    dark,
                );
                for bg in [
                    t.surface,
                    t.surface_container_lowest,
                    t.surface_container_low,
                    t.surface_container,
                    t.surface_container_high,
                    t.surface_container_highest,
                ] {
                    for fg in [t.on_surface, t.on_surface_variant, t.on_surface_muted] {
                        let c = contrast(fg, bg);
                        assert!(c >= 4.0, "{accent:?} dark={dark}: {c:.2}");
                    }
                    for fg in [t.primary, t.secondary, t.tertiary, t.error] {
                        let c = contrast(fg, bg);
                        assert!(c >= 3.0, "{accent:?} dark={dark}: role {c:.2}");
                    }
                }
                assert!(contrast(t.on_primary, t.primary_pressed()) >= 4.5);
                assert!(contrast(t.on_primary_container, t.primary_container) >= 4.5);
                assert!(contrast(t.on_secondary_container, t.secondary_container) >= 4.5);
                assert!(contrast(t.on_tertiary_container, t.tertiary_container) >= 4.5);
                assert!(contrast(t.on_error_container, t.error_container) >= 4.5);
                assert!(contrast(t.inverse_on_surface, t.inverse_surface) >= 4.5);
                assert!(contrast(t.on_media, t.media_surface) >= 4.5);
                assert!(contrast(t.on_media_primary, t.media_primary) >= 4.5);
            }
        }
    }

    #[test]
    fn lerp_ends_on_both_sides_and_keeps_target_mode() {
        let a = Tokens::material(CoverPalette::DEFAULT, true);
        let b = Tokens::material(CoverPalette::DEFAULT, false);
        let end = Tokens::lerp(&a, &b, 1.0);
        for (x, y) in [
            (end.surface, b.surface),
            (end.media_primary, b.media_primary),
        ] {
            assert_eq!(rgb8_of(x), rgb8_of(y));
        }
        let start = Tokens::lerp(&a, &b, 0.0);
        assert_eq!(start.surface, a.surface);
        assert_eq!(start.media_primary, a.media_primary);
        assert_eq!(start.radius, b.radius);
        assert!(!start.dark);
    }
}
