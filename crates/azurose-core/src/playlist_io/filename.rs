//! Backup entry names and export-filename rules.

pub(crate) const FILE_COLLECTIONS: &str = "native-collections.json";
pub(crate) const FILE_STATS: &str = "native-stats.json";
pub(crate) const FILE_SETTINGS: &str = "native-settings.json";
pub(crate) const PLAYLIST_COVER_PREFIX: &str = "native_pl_";

/// Suggests a filesystem-safe export filename (e.g. `my_mix.m3u8` or `my_mix.zip`).
pub fn suggest_export_filename(name: &str, ext: &str) -> String {
    let sanitized: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = sanitized.trim_matches(|c: char| c == '.' || c == '_' || c.is_whitespace());
    // 80 code points (Android 1.0.1 rule, owner decision for 2.0).
    let base: String = trimmed.chars().take(80).collect();
    let stem = base.trim_matches(|c: char| c == '.' || c == '_' || c.is_whitespace());
    let stem = if stem.is_empty() { "playlist" } else { stem };
    let clean_ext = ext.trim().trim_start_matches('.');
    if clean_ext.is_empty() {
        stem.to_owned()
    } else {
        format!("{stem}.{clean_ext}")
    }
}
