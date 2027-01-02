//! The cover palette seed and the colour preferences the Flutter theme is built from.
//!
//! D-13: Rust supplies the seed (the cover accent, or the default accent); Dart builds the scheme
//! with `ColorScheme.fromSeed(…, DynamicSchemeVariant.tonalSpot)`. [`material_scheme_roles`] stays
//! for WP4.4's cross-check test and is not used to paint the app (O-12 deletes `ui_scheme` in P7).
//!
//! Colours are packed as `0xRRGGBB`: `Color(0xFF000000 | seed)`.

use std::collections::HashMap;

use azurose_core::{AppSettings, CoverPalette, extract_cover_palette, scheme_seed};

use crate::api::engine::{BridgeError, engine};
use crate::api::settings::ColorSchemePref;

/// The palette a cover contributes, plus the seed a scheme is generated from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoverSeed {
    /// Brightened accent readable on dark panels.
    pub accent: u32,
    /// Ambient backdrop glow.
    pub glow: u32,
    /// A dominant vivid hue was found (false for grayscale covers and the default palette).
    pub vivid: bool,
    /// The seed for `ColorScheme.fromSeed`: the accent when the cover may drive the theme, else
    /// the default Azurose accent.
    pub seed: u32,
}

/// The palette for a cover path.
///
/// `cover_path` is the `cover_thumb`/`cover_full` path of an album, playlist or the current
/// track. `accent_from_cover` comes from the settings (`false` keeps the default accent). A
/// missing or unreadable image yields [`CoverPalette::DEFAULT`], never an error: the theme always
/// has a valid seed.
pub fn cover_seed(cover_path: Option<String>, accent_from_cover: bool) -> CoverSeed {
    let palette = cover_path
        .as_deref()
        .filter(|path| !path.is_empty())
        .and_then(|path| extract_cover_palette(std::path::Path::new(path)))
        .unwrap_or(CoverPalette::DEFAULT);
    let seed = scheme_seed(palette.accent, accent_from_cover && palette.vivid);
    CoverSeed {
        accent: pack(palette.accent),
        glow: pack(palette.glow),
        vivid: palette.vivid,
        seed: pack(seed),
    }
}

/// The cover thumbnail path for one track key.
///
/// The playback `TrackRef` carries no cover path, so the player bar and the
/// mini player look the current track's cover up here: the engine resolves the
/// key through the published library feed (`tracks_by_keys`) and the track's
/// album cover paths come back. The thumbnail is preferred (the UI decodes it
/// at display size, §7.3); the full path is the fallback. An unknown key — a
/// stream, a track the library no longer has — yields `None`, never an error,
/// so the UI falls back to the letter tile. This is a query, not a command: it
/// sends nothing to the coordinator.
pub async fn track_cover_path(track_key: String) -> Result<Option<String>, BridgeError> {
    let eng = engine()?;
    if track_key.starts_with("ytm:") {
        return Ok(eng.ytm_track_cover_path(&track_key).await.ok().flatten());
    }
    let tracks = eng.tracks_by_keys(&[track_key]).await?;
    let Some(track) = tracks.first() else {
        return Ok(None);
    };
    let (thumb, full) = track.cover_paths();
    Ok(thumb
        .or(full)
        .map(|path| path.to_string_lossy().into_owned()))
}

/// The theme preferences stored in the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorPreferences {
    pub accent_from_cover: bool,
    pub color_scheme: ColorSchemePref,
}

/// Reads the colour preferences from the engine's live settings.
///
/// For changes after startup: the first frame must not wait for the coordinator, so it uses
/// [`startup_color_preferences`] instead.
pub async fn color_preferences() -> Result<ColorPreferences, BridgeError> {
    let settings = crate::api::settings::current_settings().await?;
    Ok(ColorPreferences {
        accent_from_cover: settings.accent_from_cover,
        color_scheme: settings.color_scheme,
    })
}

/// The colour preferences for the **first frame**, read straight from `native-settings.json`.
///
/// No engine call, no library, no audio backend: the coordinator only answers after the library
/// and audio setup, and the window must paint the stored scheme before that (I4). The read is
/// [`AppSettings::load`], which returns the defaults for a missing or damaged file and never
/// fails, so the caller always gets a usable colour scheme.
///
/// The Flutter app reads this once at bootstrap for the first frame; after
/// that it re-reads [`color_preferences`] on `Settings::Saved` and takes the
/// live seed from the engine's `AccentPaletteChanged` events (WP5.1).
pub async fn startup_color_preferences() -> ColorPreferences {
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    if let Some((accent_from_cover, color_scheme)) = crate::preinit::cached_color_preferences() {
        return ColorPreferences {
            accent_from_cover,
            color_scheme,
        };
    }
    startup_color_preferences_from(&AppSettings::load())
}

/// The pure half of [`startup_color_preferences`], for tests.
pub(crate) fn startup_color_preferences_from(settings: &AppSettings) -> ColorPreferences {
    ColorPreferences {
        accent_from_cover: settings.accent_from_cover,
        color_scheme: settings.color_scheme,
    }
}

/// The Material 3 roles `material_scheme` computes, for WP4.4's Rust/Dart cross-check.
///
/// Keys are the `MaterialScheme` field names (`primary`, `surface_container`, …) and values are
/// `0xRRGGBB`. Unknown seeds are not an error; the generator always produces a scheme.
pub fn material_scheme_roles(accent: u32, vivid: bool, dark: bool) -> HashMap<String, u32> {
    let scheme = azurose_core::material_scheme(unpack(accent), vivid, dark);
    [
        ("primary", scheme.primary),
        ("on_primary", scheme.on_primary),
        ("primary_container", scheme.primary_container),
        ("on_primary_container", scheme.on_primary_container),
        ("inverse_primary", scheme.inverse_primary),
        ("secondary", scheme.secondary),
        ("on_secondary", scheme.on_secondary),
        ("secondary_container", scheme.secondary_container),
        ("on_secondary_container", scheme.on_secondary_container),
        ("tertiary", scheme.tertiary),
        ("on_tertiary", scheme.on_tertiary),
        ("tertiary_container", scheme.tertiary_container),
        ("on_tertiary_container", scheme.on_tertiary_container),
        ("error", scheme.error),
        ("on_error", scheme.on_error),
        ("error_container", scheme.error_container),
        ("on_error_container", scheme.on_error_container),
        ("surface", scheme.surface),
        ("surface_dim", scheme.surface_dim),
        ("surface_bright", scheme.surface_bright),
        ("surface_container_lowest", scheme.surface_container_lowest),
        ("surface_container_low", scheme.surface_container_low),
        ("surface_container", scheme.surface_container),
        ("surface_container_high", scheme.surface_container_high),
        (
            "surface_container_highest",
            scheme.surface_container_highest,
        ),
        ("on_surface", scheme.on_surface),
        ("on_surface_variant", scheme.on_surface_variant),
        ("outline", scheme.outline),
        ("outline_variant", scheme.outline_variant),
        ("inverse_surface", scheme.inverse_surface),
        ("inverse_on_surface", scheme.inverse_on_surface),
    ]
    .into_iter()
    .map(|(role, [r, g, b])| (role.to_owned(), pack([r, g, b])))
    .collect()
}

fn pack(rgb: [u8; 3]) -> u32 {
    (u32::from(rgb[0]) << 16) | (u32::from(rgb[1]) << 8) | u32::from(rgb[2])
}

fn unpack(rgb: u32) -> [u8; 3] {
    [
        ((rgb >> 16) & 0xFF) as u8,
        ((rgb >> 8) & 0xFF) as u8,
        (rgb & 0xFF) as u8,
    ]
}
