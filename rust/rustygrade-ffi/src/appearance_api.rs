//! Theme and artist-picture helpers for the Android UI: the Material 3 scheme of a cover accent
//! (`rustygrade_core::ui_scheme`, identical to the desktop build), theme settings, and the
//! on-disk artist picture store (`rustygrade_core::artist_images`).

use std::time::{SystemTime, UNIX_EPOCH};

use rustygrade_core::artist_images::{ArtistImageMisses, artist_image_path, save_artist_image};
use rustygrade_core::{ColorSchemePref, UiTheme, fold, material_scheme};

use crate::RustygradeEngine;
use crate::error::EngineError;

/// The Material 3 roles the app draws with, as `0xRRGGBB`.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MaterialSchemeInfo {
    pub dark: bool,
    pub primary: u32,
    pub on_primary: u32,
    pub primary_container: u32,
    pub on_primary_container: u32,
    pub inverse_primary: u32,
    pub secondary: u32,
    pub on_secondary: u32,
    pub secondary_container: u32,
    pub on_secondary_container: u32,
    pub tertiary: u32,
    pub on_tertiary: u32,
    pub tertiary_container: u32,
    pub on_tertiary_container: u32,
    pub error: u32,
    pub on_error: u32,
    pub error_container: u32,
    pub on_error_container: u32,
    pub surface: u32,
    pub surface_dim: u32,
    pub surface_bright: u32,
    pub surface_container_lowest: u32,
    pub surface_container_low: u32,
    pub surface_container: u32,
    pub surface_container_high: u32,
    pub surface_container_highest: u32,
    pub on_surface: u32,
    pub on_surface_variant: u32,
    pub outline: u32,
    pub outline_variant: u32,
    pub inverse_surface: u32,
    pub inverse_on_surface: u32,
}

fn rgb(c: [u8; 3]) -> u32 {
    (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2])
}

fn unrgb(c: u32) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}

/// The Tonal Spot scheme of a cover accent (`0xRRGGBB`); a colorless cover (`vivid == false`)
/// uses the fixed Orbit seed, like the desktop build.
#[uniffi::export]
pub fn material_scheme_of(accent: u32, vivid: bool, dark: bool) -> MaterialSchemeInfo {
    let s = material_scheme(unrgb(accent), vivid, dark);
    MaterialSchemeInfo {
        dark: s.dark,
        primary: rgb(s.primary),
        on_primary: rgb(s.on_primary),
        primary_container: rgb(s.primary_container),
        on_primary_container: rgb(s.on_primary_container),
        inverse_primary: rgb(s.inverse_primary),
        secondary: rgb(s.secondary),
        on_secondary: rgb(s.on_secondary),
        secondary_container: rgb(s.secondary_container),
        on_secondary_container: rgb(s.on_secondary_container),
        tertiary: rgb(s.tertiary),
        on_tertiary: rgb(s.on_tertiary),
        tertiary_container: rgb(s.tertiary_container),
        on_tertiary_container: rgb(s.on_tertiary_container),
        error: rgb(s.error),
        on_error: rgb(s.on_error),
        error_container: rgb(s.error_container),
        on_error_container: rgb(s.on_error_container),
        surface: rgb(s.surface),
        surface_dim: rgb(s.surface_dim),
        surface_bright: rgb(s.surface_bright),
        surface_container_lowest: rgb(s.surface_container_lowest),
        surface_container_low: rgb(s.surface_container_low),
        surface_container: rgb(s.surface_container),
        surface_container_high: rgb(s.surface_container_high),
        surface_container_highest: rgb(s.surface_container_highest),
        on_surface: rgb(s.on_surface),
        on_surface_variant: rgb(s.on_surface_variant),
        outline: rgb(s.outline),
        outline_variant: rgb(s.outline_variant),
        inverse_surface: rgb(s.inverse_surface),
        inverse_on_surface: rgb(s.inverse_on_surface),
    }
}

/// The key an artist's page and picture are stored under (the folded, trimmed name, like the
/// desktop `artist_key`).
pub(crate) fn picture_key(name: &str) -> String {
    let trimmed = name.trim();
    fold(if trimmed.is_empty() { "Unknown Artist" } else { trimmed })
}

#[uniffi::export]
pub fn artist_picture_key(name: String) -> String {
    picture_key(&name)
}

/// Where the picture of the artist with this key lives, whether or not it exists yet.
#[uniffi::export]
pub fn artist_picture_path(key: String) -> String {
    artist_image_path(&key).to_string_lossy().into_owned()
}

/// Decodes downloaded picture bytes, crops them square, caps them at 600 px and stores them.
/// Returns the saved file's path.
#[uniffi::export]
pub fn save_artist_picture(key: String, bytes: Vec<u8>) -> Result<String, EngineError> {
    save_artist_image(&key, &bytes)
        .map(|p| p.to_string_lossy().into_owned())
        .map_err(|e| EngineError::Library(e.to_string()))
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Keys among `keys` that missed recently (no picture anywhere) and should not be asked again yet.
#[uniffi::export]
pub fn artist_picture_recent_misses(keys: Vec<String>) -> Vec<String> {
    let misses = ArtistImageMisses::load();
    let now = now_secs();
    keys.into_iter().filter(|k| misses.is_fresh(k, now)).collect()
}

/// Remembers that no service had a picture of this artist (asked again after 30 days).
#[uniffi::export]
pub fn record_artist_picture_miss(key: String) {
    if let Err(e) = ArtistImageMisses::record(&key, now_secs()) {
        rustygrade_core::error_log::write("artist-images", &format!("could not save misses.json: {e}"));
    }
}

/// Clears all recorded artist-picture misses (called when sources widen in Settings).
#[uniffi::export]
pub fn clear_artist_picture_misses() {
    if let Err(e) = ArtistImageMisses::clear() {
        rustygrade_core::error_log::write("artist-images", &format!("could not clear misses.json: {e}"));
    }
}

/// fanart.tv project key baked at compile time from `RUSTYGRADE_FANART_KEY` (empty when absent).
const FANART_PROJECT_KEY: &str = match option_env!("RUSTYGRADE_FANART_KEY") {
    Some(key) => key,
    None => "",
};

/// Returns the sanitized compile-time fanart.tv project key, or empty string if this build has none.
#[uniffi::export]
pub fn fanart_project_key() -> String {
    let clean: String = FANART_PROJECT_KEY.chars().filter(|c| !c.is_control()).collect();
    let trimmed = clean.trim();
    if !trimmed.is_empty() && trimmed.bytes().all(|b| b.is_ascii_alphanumeric()) {
        trimmed.to_owned()
    } else {
        String::new()
    }
}

/// Artist picture source toggles and keys persisted in `native-settings.json`.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ArtistPictureSettingsInput {
    pub deezer: bool,
    pub netease: bool,
    pub theaudiodb: bool,
    pub theaudiodb_key: String,
    pub fanart: bool,
    pub fanart_key: String,
    pub discogs: bool,
    pub discogs_token: String,
}

#[uniffi::export]
impl RustygradeEngine {
    /// `"lonetrail"` or `"material"`; anything else is stored as Lonetrail.
    pub fn set_ui_theme(&self, theme: String) {
        let theme = UiTheme::parse(&theme);
        self.update_settings_field(|s| s.ui_theme = theme);
    }

    /// `"system"`, `"dark"` or `"light"`; anything else follows the system.
    pub fn set_color_scheme(&self, scheme: String) {
        let scheme = ColorSchemePref::parse(&scheme);
        self.update_settings_field(|s| s.color_scheme = scheme);
    }

    /// Saves all artist-picture source toggles and API keys/tokens atomically.
    pub fn set_artist_picture_settings(&self, input: ArtistPictureSettingsInput) {
        self.update_settings_field(|s| {
            s.artist_deezer = input.deezer;
            s.artist_netease = input.netease;
            s.artist_theaudiodb = input.theaudiodb;
            s.theaudiodb_key = input.theaudiodb_key;
            s.artist_fanart = input.fanart;
            s.fanart_key = input.fanart_key;
            s.artist_discogs = input.discogs;
            s.discogs_token = input.discogs_token;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustygrade_core::testing::TestEnv;

    #[test]
    fn scheme_matches_the_core_golden_values() {
        let dark = material_scheme_of(0xFF6B35, true, true);
        assert!(dark.dark);
        assert_eq!(dark.primary, 0xFFB59D);
        assert_eq!(dark.surface, 0x1A110F);
        let light = material_scheme_of(0x3F8CFF, true, false);
        assert_eq!(light.primary, 0x425E91);
        assert_eq!(light.on_surface, 0x1A1C20);
        // A colorless cover uses the Orbit seed.
        assert_eq!(material_scheme_of(0x808080, false, true), material_scheme_of(0xFF6B35, true, true));
    }

    #[test]
    fn artist_keys_fold_like_artist_pages() {
        assert_eq!(artist_picture_key("  Daft Punk ".into()), artist_picture_key("daft punk".into()));
        assert_eq!(artist_picture_key("   ".into()), artist_picture_key("Unknown Artist".into()));
    }

    #[test]
    fn misses_are_recorded_and_reported() {
        let _env = TestEnv::new("api-artist-misses");
        assert!(artist_picture_recent_misses(vec!["a".into()]).is_empty());
        record_artist_picture_miss("a".into());
        assert_eq!(artist_picture_recent_misses(vec!["a".into(), "b".into()]), vec!["a".to_owned()]);
        clear_artist_picture_misses();
        assert!(artist_picture_recent_misses(vec!["a".into()]).is_empty());
        assert!(artist_picture_path("a".into()).ends_with(".jpg"));
        assert!(save_artist_picture("a".into(), b"nope".to_vec()).is_err());
    }
}
