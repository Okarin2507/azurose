//! Small shared text formatters: plural counts and audio rate labels.
//!
//! A count and its unit are composed here instead of every view spelling
//! `format!("{n} tracks")` (which produced "1 tracks").

/// `1 track` / `2 tracks`; `n` is the number shown.
pub(crate) fn plural(n: usize, singular: &str, plural: &str) -> String {
    format!("{n} {}", if n == 1 { singular } else { plural })
}

/// `1 track` / `2 tracks`.
pub(crate) fn tracks(n: usize) -> String {
    plural(n, "track", "tracks")
}

/// `1 album` / `2 albums`.
pub(crate) fn albums(n: usize) -> String {
    plural(n, "album", "albums")
}

/// `44.1 kHz` / `96 kHz`, the label used by the settings audio panel and the full-screen badges.
pub(crate) fn fmt_audio_rate(rate: i32) -> String {
    if rate % 1000 == 0 {
        format!("{} kHz", rate / 1000)
    } else {
        format!("{:.1} kHz", rate as f64 / 1000.0)
    }
}
