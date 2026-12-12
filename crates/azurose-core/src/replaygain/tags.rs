//! ReplayGain / R128 tag parsing and reading (ADR 0003 R3).
//!
//! The reader accepts every form both 1.x apps read. `REPLAYGAIN_*` wins over `R128_*`: like mpv,
//! the two sources are never mixed, and R128 is used only when no `REPLAYGAIN_TRACK_GAIN` exists.
//! Opus `R128_*` values are Q7.8 integers relative to -23 LUFS; the ReplayGain dB here is the
//! -18 LUFS reference, so the reader adds 5 dB.

use std::path::Path;

use lofty::config::ParseOptions;
use lofty::file::{TaggedFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::ItemKey;

/// Fast conservative check for existing ReplayGain tags using `lofty`.
///
/// Returns `true` only when a non-empty track gain tag (and album gain tag if `require_album`) is
/// verified; unreadable or unrecognized files return `false` so `rsgain -S` makes the final call.
pub fn has_replaygain_tags(path: &Path, require_album: bool) -> bool {
    let Ok(probe) = Probe::open(path) else {
        return false;
    };
    let Ok(tagged) = probe
        .options(
            ParseOptions::new()
                .read_properties(false)
                .read_cover_art(false),
        )
        .read()
    else {
        return false;
    };

    let mut has_track = false;
    let mut has_album = false;
    for tag in tagged.tags() {
        for item in tag.items() {
            if !item.value().text().is_some_and(|v| !v.trim().is_empty()) {
                continue;
            }
            match item.key() {
                ItemKey::ReplayGainTrackGain | ItemKey::R128TrackGain => has_track = true,
                ItemKey::ReplayGainAlbumGain | ItemKey::R128AlbumGain => has_album = true,
                _ => {}
            }
        }
    }

    has_track && (!require_album || has_album)
}

/// ReplayGain values read from a file's tags (dB / linear peak). `None` = tag absent or unparsable.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ReplayGainTags {
    pub track_gain_db: Option<f64>,
    pub track_peak: Option<f64>,
    pub album_gain_db: Option<f64>,
    pub album_peak: Option<f64>,
}

/// Parses a gain string such as `"-6.54 dB"`, `"+1.20 dB"`, `"-6.54"` or `" -3,5 dB"`.
pub(crate) fn parse_gain_db(s: &str) -> Option<f64> {
    let t = s.trim();
    let t = match t.len().checked_sub(2).and_then(|i| t.get(i..)) {
        Some(suffix) if suffix.eq_ignore_ascii_case("db") => t[..t.len() - 2].trim_end(),
        _ => t,
    };
    let v: f64 = t.replace(',', ".").parse().ok()?;
    v.is_finite().then_some(v)
}

/// Parses a linear peak string such as `"0.988525"`; must be finite and non-negative.
pub(crate) fn parse_peak(s: &str) -> Option<f64> {
    let v: f64 = s.trim().replace(',', ".").parse().ok()?;
    (v.is_finite() && v >= 0.0).then_some(v)
}

/// Converts an R128 gain (Q7.8 integer relative to -23 LUFS) into ReplayGain dB (-18 LUFS reference).
/// RFC 7845 defines the tag as a signed 16-bit integer: a value outside that range is corrupt and
/// ignored (Android behaviour), never wrapped or clamped.
pub(crate) fn parse_r128_gain_db(s: &str) -> Option<f64> {
    let q: i16 = s.trim().parse().ok()?;
    let v = f64::from(q) / 256.0 + 5.0;
    v.is_finite().then_some(v)
}

/// [`read_replaygain_tags`] for a file that is already parsed: no second open or probe.
pub(crate) fn read_replaygain_from_tagged(tagged: &TaggedFile) -> ReplayGainTags {
    let first = |key: ItemKey| -> Option<String> {
        tagged
            .tags()
            .iter()
            .flat_map(|t| t.get_strings(key))
            .map(str::trim)
            .find(|v| !v.is_empty())
            .map(str::to_owned)
    };
    let rg = |key: ItemKey| first(key).and_then(|v| parse_gain_db(&v));
    let r128 = |key: ItemKey| first(key).and_then(|v| parse_r128_gain_db(&v));
    let peak = |key: ItemKey| first(key).and_then(|v| parse_peak(&v));

    // Like mpv, never mix sources: a REPLAYGAIN_TRACK_GAIN tag selects the RG tags exclusively;
    // R128 is only used when no RG track gain exists.
    if let Some(track_gain_db) = rg(ItemKey::ReplayGainTrackGain) {
        return ReplayGainTags {
            track_gain_db: Some(track_gain_db),
            track_peak: peak(ItemKey::ReplayGainTrackPeak),
            album_gain_db: rg(ItemKey::ReplayGainAlbumGain),
            album_peak: peak(ItemKey::ReplayGainAlbumPeak),
        };
    }
    if let Some(track_gain_db) = r128(ItemKey::R128TrackGain) {
        return ReplayGainTags {
            track_gain_db: Some(track_gain_db),
            track_peak: None,
            album_gain_db: r128(ItemKey::R128AlbumGain),
            album_peak: None,
        };
    }
    ReplayGainTags::default()
}

/// Reads ReplayGain tags with `lofty`. Unreadable files yield `ReplayGainTags::default()`.
pub fn read_replaygain_tags(path: &Path) -> ReplayGainTags {
    let Ok(probe) = Probe::open(path) else {
        return ReplayGainTags::default();
    };
    let Ok(tagged) = probe
        .options(
            ParseOptions::new()
                .read_properties(false)
                .read_cover_art(false),
        )
        .read()
    else {
        return ReplayGainTags::default();
    };
    read_replaygain_from_tagged(&tagged)
}

impl ReplayGainTags {
    /// Gain in dB mpv would apply for `mode` (`"track"` or `"album"`) with `replaygain-clip=yes`,
    /// preamp 0 and fallback 0 (mirrors mpv's `decode_rgain`).
    ///
    /// A track gain is required: without it there is no ReplayGain (0 dB) in either mode. Album mode
    /// uses album gain + peak when album gain exists, else the track values. A missing peak counts as
    /// 1.0, so positive gain is capped at 0 dB. Unknown modes yield `0.0`. The result is clamped to
    /// `[-60, 30]` dB.
    pub fn gain_db(&self, mode: &str) -> f64 {
        let Some(track_gain) = self.track_gain_db.filter(|g| g.is_finite()) else {
            return 0.0;
        };
        let (gain, peak) = match mode {
            "track" => (track_gain, self.track_peak),
            "album" => match self.album_gain_db.filter(|g| g.is_finite()) {
                Some(g) => (g, self.album_peak),
                None => (track_gain, self.track_peak),
            },
            _ => return 0.0,
        };
        let peak = peak.filter(|p| p.is_finite() && *p >= 0.0).unwrap_or(1.0);
        let mut g = gain;
        if peak > 0.0 {
            g = g.min(-20.0 * peak.log10());
        }
        if g.is_finite() {
            g.clamp(-60.0, 30.0)
        } else {
            0.0
        }
    }
}
