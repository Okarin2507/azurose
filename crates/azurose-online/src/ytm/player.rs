//! YouTube Music stream selection from Innertube `/player` responses.
//!
//! Sources, merged: Azurose for Linux `azurose-linux/src/ytm/stream.rs`
//! (`parse_direct_player_json` and its helpers — DRC exclusion, default
//! audio-track preference, quality scoring, `parse_codec_from_mime`,
//! `parse_num_f64`, `expire` parsing, live detection,
//! `validate_googlevideo_https_url`) and `video_stream.rs` (`codec_rank`,
//! `pick_direct_video`, `parse_direct_video_json`); Kopuz
//! `daemon/server/src/ytmusic/player.rs` (EUPL-1.2: `playability_reason` and
//! the playability classification, `pick_plain_format`, `choose_format`,
//! `offers_premium`, `is_premium_itag`, `loudness_db` including the VISIONOS
//! loudness rebasing, `itag_of`, `average_bitrate`, `pick_video_format`).
//!
//! Pure logic only: Kotlin POSTs to `/player` (VISIONOS anonymously, then
//! WEB_REMIX with cookies when signed in) and hands the raw JSON here. The
//! desktop `parse_direct_player_json` surfaces as [`analyze_player_response`]
//! (plain formats are validated; `signatureCipher` formats are returned as
//! [`crate::ytm::decipher::SignatureCipher`]s for the JS solver only when
//! `allow_cipher` is set), and `parse_direct_video_json` as
//! [`parse_direct_video_json`] returning a [`MusicVideoChoice`] pair.
//!
//! Where the sources disagree the desktop/`models.rs` semantics win (see
//! [`choose_format`]): the Low cap is 80 kbps average (so itag 250, ~68 kbps,
//! is in-cap; Kopuz caps Low at 64 kbps and picks 249), VP9 is an accepted
//! video fallback when no H.264 fits under the height cap (Kopuz's
//! `pick_video_format` is H.264-only and is kept separately), and the
//! default-audio-track preference outranks bitrate (desktop only).

use serde_json::Value;

use super::decipher::SignatureCipher;


/// Maximum accepted stream-URL length (desktop `MAX_HTTP_STREAM_URL_LEN`).
pub const MAX_HTTP_STREAM_URL_LEN: usize = 8192;
/// Seconds shaved off a server `expire` when computing a safe cache expiry.
pub const CACHE_EXPIRY_MARGIN_SECS: u64 = 300;
/// Longest safety cap applied to a computed stream expiry, in seconds.
pub const CACHE_MAX_TTL_SECS: u64 = 4 * 3600;
/// Fallback TTL when a URL carries no `expire`, in seconds.
pub const CACHE_DEFAULT_TTL_SECS: u64 = 2 * 3600;
/// Average-bitrate cap for `YtmQuality::Normal`, bits/sec (Kopuz).
pub const NORMAL_CAP_BPS: u64 = 160_000;
/// Average-bitrate cap for `YtmQuality::Low`, bits/sec. Desktop/models.rs
/// semantics (itag 249/250, <= 80 kbps); Kopuz caps Low at 64_000 instead.
pub const LOW_CAP_BPS: u64 = 80_000;
/// Tallest video `pick_video_format` (Kopuz) will consider, in pixels.
pub const MAX_VIDEO_HEIGHT: u32 = 1080;

/// WEB_REMIX's `loudnessDb` is relative to this target. VISIONOS states
/// absolute LKFS against -14, so it is rebased here to level a queue mixing
/// both clients (Kopuz).
const YTM_LOUDNESS_TARGET_LKFS: f64 = -7.0;

/// How a `/player` response says the track may (not) be played. Ported from
/// Kopuz's `PlayabilityStatus` + `Refusal` classification, collapsed to the
/// single-response variants the Android pipeline needs: an age/content check
/// arrives as `LOGIN_REQUIRED` (signing in is the remedy), and a bot check
/// ("Sign in to confirm you're not a bot") outranks the `LOGIN_REQUIRED`
/// status it usually rides on. Kopuz's multi-answer `Refusal` ordering
/// across decipher/anonymous/pot attempts is not ported: Kotlin owns the
/// attempt order, this classifies one response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Playability {
    /// Status `OK` (or absent, which Kopuz treats as attemptable), with
    /// formats to pick from.
    Ok,
    /// `LOGIN_REQUIRED` not explained by a bot check: sign-in (or account
    /// standing) is the remedy.
    LoginRequired(String),
    /// `UNPLAYABLE` (including unavailable/private items YouTube labels so).
    Unplayable(String),
    /// A bot check: "Sign in to confirm you're not a bot".
    BotCheck(String),
    /// A live stream (`videoDetails.isLive` / `liveStreamability`).
    Live,
    /// `ERROR`, an unrecognised status, an invalid id, or unparsable JSON.
    Error(String),
}

impl Playability {
    /// Whether formats may be picked from this response.
    pub fn is_ok(&self) -> bool {
        matches!(self, Self::Ok)
    }

    /// The YouTube reason carried by this classification, or `""` for
    /// `Ok`/`Live`.
    pub fn reason(&self) -> &str {
        match self {
            Self::Ok | Self::Live => "",
            Self::LoginRequired(s) | Self::Unplayable(s) | Self::BotCheck(s) | Self::Error(s) => s,
        }
    }
}

/// The chosen audio format: either a validated plain `url` (VISIONOS) or a
/// `cipher` to decipher first (WEB_REMIX), never both. `mime` is the base
/// media type (the part before `;`), `codec` the parsed `codecs=` value.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioChoice {
    pub itag: u32,
    pub mime: String,
    pub codec: String,
    /// Average bitrate in kbps (`averageBitrate`, else peak `bitrate`).
    pub abr_kbps: u32,
    pub sample_rate: u32,
    pub content_length: Option<u64>,
    pub duration_s: Option<f64>,
    /// Validated plain `https://*.googlevideo.com` URL, when the format
    /// carried one.
    pub url: Option<String>,
    /// Split `signatureCipher`, when the format needs deciphering.
    pub cipher: Option<SignatureCipher>,
    /// Whether the effective URL carries an `n` throttle param to solve.
    pub needs_n: bool,
    /// Raw `expire` value (unix seconds) from the effective URL, when it
    /// carries one. Use [`parse_stream_expiry`] for the margined/capped
    /// cache expiry.
    pub expires_at_unix: Option<u64>,
    /// Whether this itag only a Premium subscription unlocks.
    pub is_premium: bool,
}

/// Everything the playback layer needs from one `/player` response. `audio`
/// is `None` whenever the response is not playable, carries no usable
/// format, or every usable format needs deciphering while `allow_cipher`
/// was false; `duration_s`/`loudness_db`/`offers_premium` are still filled
/// from the response when present.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerAnalysis {
    pub playability: Playability,
    pub duration_s: Option<f64>,
    pub loudness_db: Option<f32>,
    pub offers_premium: bool,
    pub audio: Option<AudioChoice>,
}

/// The chosen picture-only video format for the music-video view (the sound
/// plays through the separate [`AudioChoice`]). `mime` is the base media
/// type and `codec` is the parsed `codecs=` value; height/fps/codec preference
/// already decided the pick (see [`codec_rank`]).
#[derive(Debug, Clone, PartialEq)]
pub struct VideoChoice {
    pub itag: u32,
    pub mime: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// Parsed `codecs=` video codec (`avc1...`, `vp9`, ...).
    pub codec: String,
    /// Validated plain URL, when the format carried one.
    pub url: Option<String>,
    /// Split `signatureCipher`, when the format needs deciphering.
    pub cipher: Option<SignatureCipher>,
    /// Whether the effective URL carries an `n` throttle param to solve.
    pub needs_n: bool,
    /// Raw `expire` value (unix seconds) from the effective URL, when present.
    pub expires_at_unix: Option<u64>,
}

/// A music-video pair: the picture at or under the height cap plus the best
/// audio for the same response (desktop `parse_direct_video_json`).
#[derive(Debug, Clone, PartialEq)]
pub struct MusicVideoChoice {
    pub video_id: String,
    pub video: VideoChoice,
    pub audio: AudioChoice,
    pub duration_s: Option<f64>,
}

/// Validate a googlevideo stream URL (desktop `validate_googlevideo_https_url`):
/// printable-ASCII `https://` URL, at most [`MAX_HTTP_STREAM_URL_LEN`], a
/// plain authority (no userinfo/backslash/percent), a numeric port if any,
/// and host exactly `googlevideo.com` or a `*.googlevideo.com` subdomain.
/// Returns the trimmed URL on success.
pub fn validate_googlevideo_https_url(url: &str) -> Result<String, String> {
    let trimmed = url.trim();
    if trimmed.len() > MAX_HTTP_STREAM_URL_LEN
        || !trimmed.starts_with("https://")
        || !trimmed.bytes().all(|b| matches!(b, 0x21..=0x7e))
    {
        return Err("invalid stream URL".to_owned());
    }
    let after = &trimmed["https://".len()..];
    let authority_end = after.find(['/', '?', '#']).unwrap_or(after.len());
    let authority = &after[..authority_end];
    if authority.is_empty() || authority.contains(['@', '\\', '%']) {
        return Err("invalid stream URL authority".to_owned());
    }
    let (host, port) = match authority.split_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (authority, None),
    };
    if host.is_empty()
        || port.is_some_and(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err("invalid stream URL host/port".to_owned());
    }
    let host_lc = host.to_ascii_lowercase();
    if host_lc != "googlevideo.com" && !host_lc.ends_with(".googlevideo.com") {
        return Err(format!("stream host `{host_lc}` is not *.googlevideo.com"));
    }
    Ok(trimmed.to_owned())
}

/// Parse the codec out of a `mimeType` (`audio/webm; codecs="opus"` ->
/// `opus`), with the desktop fallbacks: `audio/webm` -> `opus`, `audio/mp4`
/// -> `mp4a`, anything else -> `audio`.
pub fn parse_codec_from_mime(mime: &str) -> String {
    if let Some(after) = mime.split("codecs=").nth(1) {
        let trimmed = after.trim().trim_start_matches(['"', '\'']);
        if let Some(end) = trimmed.find(['"', '\'', ';']) {
            let codec = trimmed[..end].trim();
            if !codec.is_empty() {
                return codec.to_owned();
            }
        } else if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    if mime.starts_with("audio/webm") {
        "opus".to_owned()
    } else if mime.starts_with("audio/mp4") {
        "mp4a".to_owned()
    } else {
        "audio".to_owned()
    }
}

/// Parse a positive finite number from a JSON number or numeric string
/// (desktop `parse_num_f64`); zero/negative/non-finite yield `None`.
pub fn parse_num_f64(val: Option<&Value>) -> Option<f64> {
    let val = val?;
    val.as_f64()
        .or_else(|| val.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
        .filter(|n| n.is_finite() && *n > 0.0)
}

/// Parse a non-negative integer from a JSON number or numeric string,
/// clamped to `i32::MAX` (desktop `parse_num_i32`); missing/invalid -> 0.
pub fn parse_num_i32(val: Option<&Value>) -> i32 {
    let Some(val) = val else {
        return 0;
    };
    val.as_i64()
        .or_else(|| val.as_f64().map(|f| f.round() as i64))
        .or_else(|| val.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
        .map_or(0, |v| v.clamp(0, i64::from(i32::MAX)) as i32)
}

/// Parse a non-negative integer from a JSON number (int or float) or a
/// numeric string; missing/invalid/negative -> `None`.
pub(super) fn num_u64(val: Option<&Value>) -> Option<u64> {
    let val = val?;
    if let Some(u) = val.as_u64() {
        return Some(u);
    }
    if let Some(i) = val.as_i64() {
        return u64::try_from(i).ok();
    }
    if let Some(f) = val.as_f64() {
        return (f.is_finite() && f >= 0.0).then(|| f.round() as u64);
    }
    let s = val.as_str()?.trim();
    s.parse::<u64>().ok().or_else(|| {
        s.parse::<f64>()
            .ok()
            .filter(|f| f.is_finite() && *f >= 0.0)
            .map(|f| f as u64)
    })
}

/// The raw `expire` timestamp (unix seconds) carried by a stream URL: the
/// `expire=` query param, or an `/expire/<seconds>/` path segment.
pub fn parse_expire_unix(url: &str) -> Option<u64> {
    let before_frag = url.split('#').next().unwrap_or("");
    let (path_part, query) = before_frag.split_once('?').unwrap_or((before_frag, ""));
    query
        .split('&')
        .find_map(|pair| {
            pair.strip_prefix("expire=")
                .and_then(|v| v.parse::<u64>().ok())
        })
        .or_else(|| {
            let mut segs = path_part.split('/');
            while let Some(seg) = segs.next() {
                if seg == "expire" {
                    return segs.next().and_then(|v| v.parse::<u64>().ok());
                }
            }
            None
        })
}

/// The safe cache expiry for a stream URL at `now_unix`, porting the
/// desktop `parse_stream_expiry` arithmetic to unix seconds: the server
/// `expire` minus [`CACHE_EXPIRY_MARGIN_SECS`], capped at
/// `now + CACHE_MAX_TTL_SECS`; URLs without `expire` get
/// `now + CACHE_DEFAULT_TTL_SECS` (also capped).
pub fn parse_stream_expiry(url: &str, now_unix: u64) -> u64 {
    let max_expiry = now_unix.saturating_add(CACHE_MAX_TTL_SECS);
    match parse_expire_unix(url) {
        Some(secs) => secs
            .checked_sub(CACHE_EXPIRY_MARGIN_SECS)
            .unwrap_or(now_unix)
            .min(max_expiry),
        None => now_unix
            .saturating_add(CACHE_DEFAULT_TTL_SECS)
            .min(max_expiry),
    }
}

mod analysis;
mod video;

pub use analysis::{
    analyze_player_response, analyze_player_value, average_bitrate, choose_format,
    classify_playability, is_live, is_premium_itag, itag_of, loudness_db, offers_premium,
    pick_plain_format, playability_reason,
};
pub use video::{
    codec_rank, parse_direct_video_json, parse_direct_video_value, pick_direct_video,
    pick_video_format, pick_video_stream,
};

#[cfg(test)]
mod tests;
