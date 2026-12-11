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

use crate::ytm::decipher::{SignatureCipher, query_param, split_signature_cipher};
use crate::ytm::models::{YtmQuality, is_valid_video_id};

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
/// type, `codec` is not carried: height/fps/codec preference already
/// decided the pick (see [`codec_rank`]).
#[derive(Debug, Clone, PartialEq)]
pub struct VideoChoice {
    pub itag: u32,
    pub mime: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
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
fn num_u64(val: Option<&Value>) -> Option<u64> {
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

/// YouTube's human-readable refusal (`playabilityStatus.reason`), or `""`.
pub fn playability_reason(json: &Value) -> &str {
    json.pointer("/playabilityStatus/reason")
        .and_then(Value::as_str)
        .unwrap_or("")
}

/// Kopuz's playability status classification, kept internal: the public
/// [`Playability`] is derived from it by [`classify_playability`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlayabilityStatus {
    Ok,
    Unknown,
    LoginRequired,
    Unplayable,
    Error,
    AgeCheck,
    /// Any future YT-side status we haven't enumerated yet.
    Other,
}

impl PlayabilityStatus {
    fn from_response(json: &Value) -> Self {
        match json
            .pointer("/playabilityStatus/status")
            .and_then(Value::as_str)
        {
            Some("OK") => Self::Ok,
            Some("LOGIN_REQUIRED") => Self::LoginRequired,
            Some("UNPLAYABLE") => Self::Unplayable,
            Some("ERROR") => Self::Error,
            Some("AGE_CHECK_REQUIRED") | Some("CONTENT_CHECK_REQUIRED") => Self::AgeCheck,
            Some(_) => Self::Other,
            None => Self::Unknown,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::Unknown => "UNKNOWN",
            Self::LoginRequired => "LOGIN_REQUIRED",
            Self::Unplayable => "UNPLAYABLE",
            Self::Error => "ERROR",
            Self::AgeCheck => "AGE_CHECK_REQUIRED",
            Self::Other => "OTHER",
        }
    }

    /// Whether the response is worth reading formats out of: `Ok`, and the
    /// `Unknown` inferred when YouTube omits the field entirely.
    fn is_attemptable(self) -> bool {
        matches!(self, Self::Ok | Self::Unknown)
    }
}

/// Whether the response is a live stream (desktop detection:
/// `videoDetails.isLive`, or a `playabilityStatus.liveStreamability`).
pub fn is_live(json: &Value) -> bool {
    json.pointer("/videoDetails/isLive")
        .and_then(Value::as_bool)
        == Some(true)
        || json
            .pointer("/playabilityStatus/liveStreamability")
            .is_some()
}

/// Whether a playability reason/subreason is YouTube's bot check ("Sign in
/// to confirm you're not a bot") rather than an ordinary sign-in demand.
fn is_bot_check(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    // "Sign in to confirm your age" is an age check, not a bot check, so
    // the confirm phrasing only counts together with a bot mention.
    text.contains("not a bot") || (text.contains("sign in to confirm") && text.contains("bot"))
}

/// Classify one `/player` response into [`Playability`]. Live detection
/// wins over status (desktop); a bot check wins over `LOGIN_REQUIRED`
/// (Kopuz); a missing status is attemptable and classifies as `Ok`
/// (Kopuz `Unknown`); age/content checks classify as `LoginRequired`.
pub fn classify_playability(json: &Value) -> Playability {
    if is_live(json) {
        return Playability::Live;
    }
    let status = PlayabilityStatus::from_response(json);
    let reason = playability_reason(json);
    let subreason = json
        .pointer("/playabilityStatus/subreason")
        .and_then(Value::as_str)
        .unwrap_or("");
    let detail = format!("{reason} {subreason}").trim().to_owned();
    if is_bot_check(&detail) {
        return Playability::BotCheck(if reason.is_empty() {
            detail
        } else {
            reason.to_owned()
        });
    }
    if status.is_attemptable() {
        return Playability::Ok;
    }
    let fallback = status.as_str();
    let text = if detail.is_empty() {
        fallback.to_owned()
    } else {
        detail
    };
    match status {
        PlayabilityStatus::LoginRequired | PlayabilityStatus::AgeCheck => {
            Playability::LoginRequired(text)
        }
        PlayabilityStatus::Unplayable => Playability::Unplayable(text),
        // Error, and Other (unrecognised status): the detail/fallback text
        // is carried either way.
        _ => Playability::Error(text),
    }
}

/// A format's itag, when it carries a positive numeric/string one (Kopuz
/// `itag_of`, extended to string itags).
pub fn itag_of(format: &Value) -> Option<u32> {
    let n = num_u64(format.get("itag"))?;
    u32::try_from(n).ok().filter(|&i| i > 0)
}

/// `averageBitrate` where YouTube sends it: `bitrate` is the peak, which for
/// 251 can sit above the Normal cap while the stream averages ~130 kbps
/// (Kopuz).
pub fn average_bitrate(format: &Value) -> u64 {
    num_u64(format.get("averageBitrate"))
        .or_else(|| num_u64(format.get("bitrate")))
        .unwrap_or(0)
}

/// Whether an itag is one only a Premium subscription unlocks: 774 (Opus
/// ~256k), 141 (AAC 256k), 256/258 (AAC 192/384k). A free/anon account
/// never sees these — it caps at 251/140 (~128k) — so any of them proves
/// the account is Premium (Kopuz).
pub fn is_premium_itag(itag: Option<u32>) -> bool {
    matches!(itag, Some(774 | 141 | 256 | 258))
}

/// Whether the response offers any Premium-tier format at all, regardless
/// of whether the caller may decipher it (Kopuz).
pub fn offers_premium(json: &Value) -> bool {
    json.pointer("/streamingData/adaptiveFormats")
        .and_then(Value::as_array)
        .is_some_and(|formats| formats.iter().any(|f| is_premium_itag(itag_of(f))))
}

/// `playerConfig.audioConfig` loudness rebased onto the WEB_REMIX target:
/// absolute/perceptual LKFS values (VISIONOS states them against -14) are
/// shifted by `- YTM_LOUDNESS_TARGET_LKFS`; a bare relative `loudnessDb`
/// passes through (Kopuz).
pub fn loudness_db(json: &Value) -> Option<f32> {
    let audio = json.pointer("/playerConfig/audioConfig")?;
    audio
        .get("trackAbsoluteLoudnessLkfs")
        .or_else(|| audio.get("perceptualLoudnessDb"))
        .and_then(Value::as_f64)
        .map(|lkfs| lkfs - YTM_LOUDNESS_TARGET_LKFS)
        .or_else(|| audio.get("loudnessDb").and_then(Value::as_f64))
        .map(|db| db as f32)
        .filter(|db| db.is_finite())
}

/// Whether this is the default (original-language) audio track: with no
/// `audioTrack` object every format counts as default; with one, only
/// `audioIsDefault == true` does (desktop).
fn is_default_audio_track(format: &Value) -> bool {
    if format.get("audioTrack").is_some() {
        format
            .pointer("/audioTrack/audioIsDefault")
            .and_then(Value::as_bool)
            == Some(true)
    } else {
        true
    }
}

/// Whether a format is a DRC (dynamic-range-compressed) encode, by the
/// desktop signals: `isDrc`, `xtags` containing `drc=1`, or the (effective)
/// URL containing `drc=1` / `drc%3d1`.
fn is_drc_format(format: &Value, effective_url: &str) -> bool {
    if format.get("isDrc").and_then(Value::as_bool) == Some(true) {
        return true;
    }
    if format
        .get("xtags")
        .and_then(Value::as_str)
        .is_some_and(|x| x.to_ascii_lowercase().contains("drc=1"))
    {
        return true;
    }
    let url_lc = effective_url.to_ascii_lowercase();
    url_lc.contains("drc=1") || url_lc.contains("drc%3d1")
}

/// Merged audio ranking (higher wins): default track first (desktop), then
/// non-Premium tier for capped qualities (Kopuz), then in-cap, then average
/// bitrate — negated over the cap so the closest/smallest over-cap format
/// wins when nothing is in cap (desktop Low; Kopuz's smallest-format
/// fallback for Normal/Low), then the webm preference (Kopuz, as a
/// tiebreak), Opus, and sample rate (desktop).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct AudioScore {
    is_default: bool,
    standard_tier: bool,
    in_cap: bool,
    abr_rank: i64,
    webm_preferred: bool,
    is_opus: bool,
    asr_hz: i32,
}

struct AudioScoreInput<'a> {
    itag: Option<u32>,
    abr_bps: u64,
    codec: &'a str,
    mime: &'a str,
    asr_hz: i32,
    is_default: bool,
    quality: YtmQuality,
    prefer_webm: bool,
}

fn audio_score(input: AudioScoreInput<'_>) -> AudioScore {
    let AudioScoreInput {
        itag,
        abr_bps,
        codec,
        mime,
        asr_hz,
        is_default,
        quality,
        prefer_webm,
    } = input;
    let abr_rank_bps = i64::try_from(abr_bps).unwrap_or(i64::MAX);
    let (in_cap, abr_rank) = match quality {
        YtmQuality::Low => {
            let cap = abr_bps > 0 && abr_bps <= LOW_CAP_BPS;
            (cap, if cap { abr_rank_bps } else { -abr_rank_bps })
        }
        YtmQuality::Normal => {
            let cap = abr_bps > 0 && abr_bps <= NORMAL_CAP_BPS;
            (cap, if cap { abr_rank_bps } else { -abr_rank_bps })
        }
        YtmQuality::High => (true, abr_rank_bps),
    };
    AudioScore {
        is_default,
        standard_tier: quality == YtmQuality::High || !is_premium_itag(itag),
        in_cap,
        abr_rank,
        webm_preferred: prefer_webm && mime.contains("webm"),
        is_opus: codec.eq_ignore_ascii_case("opus"),
        asr_hz,
    }
}

/// Base media type of a full `mimeType` (`audio/webm; codecs="opus"` ->
/// `audio/webm`).
fn base_mime(mime: &str) -> String {
    mime.split(';').next().unwrap_or(mime).trim().to_owned()
}

/// Build the [`AudioChoice`] for one format when it is usable: an audio
/// format with a positive itag, not DRC, and either a validated plain URL
/// or (when `allow_cipher`) a split cipher whose base URL validates.
/// Plain URLs win when a format somehow carries both.
fn build_scored_audio(
    format: &Value,
    root_duration_s: Option<f64>,
    quality: YtmQuality,
    prefer_webm: bool,
    allow_cipher: bool,
) -> Option<(AudioScore, AudioChoice)> {
    let mime_full = format.get("mimeType")?.as_str()?;
    if !mime_full.starts_with("audio/") {
        return None;
    }
    let itag = itag_of(format)?;

    let mut url = None;
    if let Some(raw) = format.get("url").and_then(Value::as_str) {
        if is_drc_format(format, raw) {
            return None;
        }
        url = validate_googlevideo_https_url(raw).ok();
    }
    let mut cipher = None;
    if url.is_none() && allow_cipher {
        let split = split_signature_cipher(format).ok()?;
        if is_drc_format(format, &split.url) {
            return None;
        }
        validate_googlevideo_https_url(&split.url).ok()?;
        cipher = Some(split);
    }
    let effective_url = url.as_deref().or(cipher.as_ref().map(|c| c.url.as_str()))?;

    let codec = parse_codec_from_mime(mime_full);
    let abr_bps = average_bitrate(format);
    let sample_rate = parse_num_i32(format.get("audioSampleRate"));
    let score = audio_score(AudioScoreInput {
        itag: Some(itag),
        abr_bps,
        codec: &codec,
        mime: mime_full,
        asr_hz: sample_rate,
        is_default: is_default_audio_track(format),
        quality,
        prefer_webm,
    });
    let choice = AudioChoice {
        itag,
        mime: base_mime(mime_full),
        codec,
        // Average bitrate rounded to kbps (desktop), not truncated.
        abr_kbps: u32::try_from(abr_bps / 1000 + u64::from(abr_bps % 1000 >= 500)).unwrap_or(0),
        sample_rate: u32::try_from(sample_rate).unwrap_or(0),
        content_length: num_u64(format.get("contentLength")),
        duration_s: parse_num_f64(format.get("approxDurationMs"))
            .map(|ms| ms / 1000.0)
            .or(root_duration_s),
        needs_n: query_param(effective_url, "n").is_some(),
        expires_at_unix: parse_expire_unix(effective_url),
        is_premium: is_premium_itag(Some(itag)),
        url,
        cipher,
    };
    Some((score, choice))
}

fn best_audio_choice(
    formats: &[Value],
    root_duration_s: Option<f64>,
    quality: YtmQuality,
    prefer_webm: bool,
    allow_cipher: bool,
) -> Option<AudioChoice> {
    formats
        .iter()
        .filter_map(|f| build_scored_audio(f, root_duration_s, quality, prefer_webm, allow_cipher))
        .max_by_key(|(score, _)| *score)
        .map(|(_, choice)| choice)
}

/// The best audio format by merged scoring (see [`AudioScore`]), over raw
/// format values with no URL/cipher eligibility filtering — callers filter
/// (plain-only, decipherable, ...) as Kopuz's `choose_format` callers did.
/// `prefer_webm` is a tiebreak only, not Kopuz's webm-first High rule: the
/// Android player handles MP4 as happily as WebM (see module docs).
pub fn choose_format<'a>(
    formats: impl IntoIterator<Item = &'a Value>,
    quality: YtmQuality,
    prefer_webm: bool,
) -> Option<&'a Value> {
    formats
        .into_iter()
        .filter(|f| {
            f.get("mimeType")
                .and_then(Value::as_str)
                .is_some_and(|m| m.starts_with("audio/"))
        })
        .max_by_key(|f| {
            let mime = f.get("mimeType").and_then(Value::as_str).unwrap_or("");
            audio_score(AudioScoreInput {
                itag: itag_of(f),
                abr_bps: average_bitrate(f),
                codec: &parse_codec_from_mime(mime),
                mime,
                asr_hz: parse_num_i32(f.get("audioSampleRate")),
                is_default: is_default_audio_track(f),
                quality,
                prefer_webm,
            })
        })
}

/// The best plain-`url` audio format in a response (Kopuz
/// `pick_plain_format`, adapted: no client/user-agent, URLs validated and
/// DRC formats excluded as on the desktop). `None` when every format needs
/// deciphering or carries no validated plain URL.
pub fn pick_plain_format(json: &Value, quality: YtmQuality) -> Option<AudioChoice> {
    let formats = json
        .pointer("/streamingData/adaptiveFormats")
        .and_then(Value::as_array)?;
    let root_duration_s = parse_num_f64(json.pointer("/videoDetails/lengthSeconds"));
    best_audio_choice(formats, root_duration_s, quality, true, false)
}

fn root_duration_s(json: &Value) -> Option<f64> {
    parse_num_f64(json.pointer("/videoDetails/lengthSeconds"))
}

/// Analyse one raw Innertube `/player` body for `video_id` at `quality`.
/// `allow_cipher` admits `signatureCipher` formats (WEB_REMIX signed-in
/// path); without it only validated plain formats are picked (VISIONOS
/// anonymous path). See [`PlayerAnalysis`] for what is reported when the
/// response is not playable.
pub fn analyze_player_response(
    raw_json: &str,
    video_id: &str,
    quality: YtmQuality,
    allow_cipher: bool,
) -> PlayerAnalysis {
    if !is_valid_video_id(video_id) {
        return PlayerAnalysis {
            playability: Playability::Error(format!("invalid video id: {video_id}")),
            duration_s: None,
            loudness_db: None,
            offers_premium: false,
            audio: None,
        };
    }
    let root: Value = match serde_json::from_str(raw_json) {
        Ok(root) => root,
        Err(e) => {
            return PlayerAnalysis {
                playability: Playability::Error(format!("invalid player JSON: {e}")),
                duration_s: None,
                loudness_db: None,
                offers_premium: false,
                audio: None,
            };
        }
    };
    let duration_s = root_duration_s(&root);
    let loudness = loudness_db(&root);
    let offers = offers_premium(&root);
    let playability = classify_playability(&root);
    if !playability.is_ok() {
        return PlayerAnalysis {
            playability,
            duration_s,
            loudness_db: loudness,
            offers_premium: offers,
            audio: None,
        };
    }
    let audio = root
        .pointer("/streamingData/adaptiveFormats")
        .and_then(Value::as_array)
        .and_then(|formats| {
            // Kopuz prefers WebM on the anonymous plain path only; the
            // decipher path ranks purely by the merged score.
            best_audio_choice(formats, duration_s, quality, !allow_cipher, allow_cipher)
        });
    PlayerAnalysis {
        duration_s: duration_s.or_else(|| audio.as_ref().and_then(|a| a.duration_s)),
        loudness_db: loudness,
        offers_premium: offers,
        playability,
        audio,
    }
}

/// Codec preference for music-video pictures: H.264 first, then VP9;
/// anything else (notably AV1) is never picked (desktop `codec_rank`).
pub fn codec_rank(codec: &str) -> Option<u8> {
    let c = codec.to_ascii_lowercase();
    if c.starts_with("avc1") || c.starts_with("avc3") {
        Some(2)
    } else if c.starts_with("vp9") || c.starts_with("vp09") {
        Some(1)
    } else {
        None
    }
}

/// Desktop `VideoScore`, extended with an average-bitrate tiebreak (Kopuz's
/// `(height, bitrate)` ordering) after the standard-fps preference.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct VideoScore {
    codec: u8,
    height: u32,
    /// Standard frame rates first: 60 fps doubles the software render work.
    standard_fps: bool,
    abr_bps: u64,
}

fn build_scored_video(
    format: &Value,
    max_height: u32,
    allow_cipher: bool,
) -> Option<(VideoScore, VideoChoice)> {
    let mime_full = format.get("mimeType")?.as_str()?;
    if !mime_full.starts_with("video/") {
        return None;
    }
    let codec = parse_codec_from_mime(mime_full);
    let rank = codec_rank(&codec)?;
    let height = parse_num_i32(format.get("height"));
    let height = u32::try_from(height)
        .ok()
        .filter(|&h| h > 0 && h <= max_height)?;
    let itag = itag_of(format)?;

    let mut url = None;
    if let Some(raw) = format.get("url").and_then(Value::as_str) {
        url = validate_googlevideo_https_url(raw).ok();
    }
    let mut cipher = None;
    if url.is_none() && allow_cipher {
        let split = split_signature_cipher(format).ok()?;
        validate_googlevideo_https_url(&split.url).ok()?;
        cipher = Some(split);
    }
    let effective_url = url.as_deref().or(cipher.as_ref().map(|c| c.url.as_str()))?;

    let fps = parse_num_i32(format.get("fps"));
    let score = VideoScore {
        codec: rank,
        height,
        standard_fps: fps <= 30,
        abr_bps: average_bitrate(format),
    };
    let choice = VideoChoice {
        itag,
        mime: base_mime(mime_full),
        width: u32::try_from(parse_num_i32(format.get("width"))).unwrap_or(0),
        height,
        fps: u32::try_from(fps).unwrap_or(0),
        needs_n: query_param(effective_url, "n").is_some(),
        expires_at_unix: parse_expire_unix(effective_url),
        url,
        cipher,
    };
    Some((score, choice))
}

/// The best picture-only format at or under `max_height` (desktop
/// `pick_direct_video`, extended to decipherable formats when
/// `allow_cipher`): H.264 over VP9, never AV1, tallest height first,
/// standard frame rates before 60 fps, bitrate as the final tiebreak.
pub fn pick_direct_video(
    formats: &[Value],
    max_height: u32,
    allow_cipher: bool,
) -> Option<VideoChoice> {
    formats
        .iter()
        .filter_map(|f| build_scored_video(f, max_height, allow_cipher))
        .max_by_key(|(score, _)| *score)
        .map(|(_, choice)| choice)
}

/// The tallest H.264 MP4 picture under the cap (Kopuz `pick_video_format`,
/// verbatim in spirit: `video/mp4` + `avc1`, height <= [`MAX_VIDEO_HEIGHT`],
/// plain URLs only when `plain_only`, tallest then highest bitrate). Kept
/// for compatibility; [`pick_video_stream`] is the Android picker (it adds
/// the VP9 fallback, the caller's height cap, cipher formats and the fps
/// preference).
pub fn pick_video_format(json: &Value, plain_only: bool) -> Option<&Value> {
    json.pointer("/streamingData/adaptiveFormats")?
        .as_array()?
        .iter()
        .filter(|f| {
            let mime = f
                .get("mimeType")
                .and_then(Value::as_str)
                .unwrap_or_default();
            mime.starts_with("video/mp4") && mime.contains("avc1")
        })
        .filter(|f| num_u64(f.get("height")).is_some_and(|h| h <= u64::from(MAX_VIDEO_HEIGHT)))
        .filter(|f| !plain_only || f.get("url").and_then(Value::as_str).is_some())
        .max_by_key(|f| (num_u64(f.get("height")), num_u64(f.get("bitrate"))))
}

/// Pick the music-video picture from a raw `/player` body: `None` for
/// unparsable, live or otherwise unplayable responses, and when no format
/// fits `max_height` with a validated plain URL (or a cipher, when
/// `allow_cipher`).
pub fn pick_video_stream(
    raw_json: &str,
    max_height: u32,
    allow_cipher: bool,
) -> Option<VideoChoice> {
    let root: Value = serde_json::from_str(raw_json).ok()?;
    if !classify_playability(&root).is_ok() {
        return None;
    }
    let formats = root.pointer("/streamingData/adaptiveFormats")?.as_array()?;
    pick_direct_video(formats, max_height, allow_cipher)
}

/// Pair the music-video picture with the best audio from the same response
/// (desktop `parse_direct_video_json`, at `YtmQuality::High`): both must be
/// present and playable for a pair to be returned.
pub fn parse_direct_video_json(
    raw_json: &str,
    video_id: &str,
    max_height: u32,
    allow_cipher: bool,
) -> Option<MusicVideoChoice> {
    let analysis = analyze_player_response(raw_json, video_id, YtmQuality::High, allow_cipher);
    let audio = analysis.audio?;
    let video = pick_video_stream(raw_json, max_height, allow_cipher)?;
    Some(MusicVideoChoice {
        video_id: video_id.to_owned(),
        duration_s: analysis.duration_s.or(audio.duration_s),
        video,
        audio,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const PLAYER_FORMATS: &str = include_str!("testdata/player_formats.json");
    const PLAYER_WEB_REMIX: &str = include_str!("testdata/player_web_remix.json");
    const VID: &str = "dQw4w9WgXcQ";

    fn fmt(itag: u32, mime: &str, height: Option<u32>, fps: u32) -> Value {
        let mut f = json!({
            "itag": itag,
            "mimeType": mime,
            "url": format!("https://rr1---sn-x.googlevideo.com/videoplayback?itag={itag}&expire=1700003600"),
            "bitrate": 130000,
            "averageBitrate": 128000,
            "audioSampleRate": "48000",
            "approxDurationMs": "212000",
            "fps": fps,
        });
        if let Some(h) = height {
            f["height"] = json!(h);
        }
        f
    }

    fn player(formats: Vec<Value>) -> String {
        json!({
            "playabilityStatus": {"status": "OK"},
            "videoDetails": {"lengthSeconds": "212"},
            "streamingData": {"adaptiveFormats": formats},
        })
        .to_string()
    }

    // --- Desktop stream.rs: parse_direct_player_json, expiry, validation ---

    #[test]
    fn parse_direct_player_json_selects_quality_excludes_drc_and_detects_live() {
        let exp = 1_700_000_000u64 + 3600;
        let json = format!(
            r#"{{
                "playabilityStatus": {{ "status": "OK" }},
                "videoDetails": {{ "lengthSeconds": "240" }},
                "streamingData": {{
                    "adaptiveFormats": [
                        {{
                            "itag": 139,
                            "mimeType": "audio/mp4; codecs=\"mp4a.40.5\"",
                            "bitrate": 58000,
                            "averageBitrate": 49000,
                            "audioSampleRate": "22050",
                            "approxDurationMs": "240100",
                            "url": "https://rr1.googlevideo.com/videoplayback?itag=139&expire={exp}"
                        }},
                        {{
                            "itag": 250,
                            "mimeType": "audio/webm; codecs=\"opus\"",
                            "bitrate": 74000,
                            "averageBitrate": 68000,
                            "audioSampleRate": "48000",
                            "approxDurationMs": "240100",
                            "url": "https://rr1.googlevideo.com/videoplayback?itag=250&expire={exp}"
                        }},
                        {{
                            "itag": 140,
                            "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                            "bitrate": 148000,
                            "averageBitrate": 130000,
                            "audioSampleRate": "44100",
                            "approxDurationMs": "240100",
                            "url": "https://rr1.googlevideo.com/videoplayback?itag=140&expire={exp}"
                        }},
                        {{
                            "itag": 251,
                            "mimeType": "audio/webm; codecs=\"opus\"",
                            "bitrate": 145000,
                            "averageBitrate": 134000,
                            "audioSampleRate": "48000",
                            "approxDurationMs": "240100",
                            "url": "https://rr1.googlevideo.com/videoplayback?itag=251&expire={exp}"
                        }},
                        {{
                            "itag": 251,
                            "mimeType": "audio/webm; codecs=\"opus\"",
                            "bitrate": 220000,
                            "averageBitrate": 210000,
                            "audioSampleRate": "48000",
                            "isDrc": true,
                            "url": "https://rr1.googlevideo.com/videoplayback?itag=251&drc=1&expire={exp}"
                        }}
                    ]
                }}
            }}"#
        );

        let low = analyze_player_response(&json, VID, YtmQuality::Low, false)
            .audio
            .expect("low pick");
        assert_eq!(low.itag, 250);
        assert_eq!(low.codec, "opus");
        assert_eq!(low.abr_kbps, 68);
        assert_eq!(low.duration_s, Some(240.1));
        assert_eq!(low.expires_at_unix, Some(exp));

        let normal = analyze_player_response(&json, VID, YtmQuality::Normal, false)
            .audio
            .expect("normal pick");
        assert_eq!(normal.itag, 251);
        assert_eq!(normal.abr_kbps, 134);

        let high = analyze_player_response(&json, VID, YtmQuality::High, false)
            .audio
            .expect("high pick");
        // DRC 210k format must be skipped.
        assert_eq!(high.itag, 251);
        assert_eq!(high.abr_kbps, 134);

        // Live stream detection.
        let live_json = r#"{"playabilityStatus":{"status":"OK"},"videoDetails":{"isLive":true}}"#;
        let live = analyze_player_response(live_json, VID, YtmQuality::High, false);
        assert_eq!(live.playability, Playability::Live);
        assert!(live.audio.is_none());
        let live_streamability = r#"{"playabilityStatus":{"status":"OK","liveStreamability":{}}}"#;
        assert_eq!(
            analyze_player_response(live_streamability, VID, YtmQuality::High, false).playability,
            Playability::Live
        );

        // Non-OK status: no audio, classified (desktop fell back).
        let err_json =
            r#"{"playabilityStatus":{"status":"LOGIN_REQUIRED","reason":"Please sign in"}}"#;
        let err = analyze_player_response(err_json, VID, YtmQuality::High, false);
        assert_eq!(
            err.playability,
            Playability::LoginRequired("Please sign in".into())
        );
        assert!(err.audio.is_none());

        // Cipher-only (no `url`) or untrusted host: nothing usable.
        let cipher_json = r#"{
            "playabilityStatus":{"status":"OK"},
            "streamingData":{"adaptiveFormats":[
                {"itag":251,"mimeType":"audio/webm; codecs=\"opus\"","signatureCipher":"s=..."},
                {"itag":140,"mimeType":"audio/mp4; codecs=\"mp4a.40.2\"","url":"https://evil.example.com/a"}
            ]}
        }"#;
        assert!(
            analyze_player_response(cipher_json, VID, YtmQuality::High, false)
                .audio
                .is_none()
        );
        // Even with cipher allowed, that cipher carries no url to split.
        assert!(
            analyze_player_response(cipher_json, VID, YtmQuality::High, true)
                .audio
                .is_none()
        );

        // Default audioTrack preference over dubbed track even with higher bitrate.
        let dubbed_json = format!(
            r#"{{
                "playabilityStatus":{{"status":"OK"}},
                "streamingData":{{"adaptiveFormats":[
                    {{"itag":251,"mimeType":"audio/webm; codecs=\"opus\"","averageBitrate":160000,"audioTrack":{{"audioIsDefault":false}},"url":"https://rr1.googlevideo.com/vp?dub=1&expire={exp}"}},
                    {{"itag":140,"mimeType":"audio/mp4; codecs=\"mp4a.40.2\"","averageBitrate":128000,"audioTrack":{{"audioIsDefault":true}},"url":"https://rr1.googlevideo.com/vp?orig=1&expire={exp}"}}
                ]}}
            }}"#
        );
        let picked = analyze_player_response(&dubbed_json, VID, YtmQuality::High, false)
            .audio
            .expect("dubbed pick");
        assert_eq!(picked.itag, 140);
        assert!(picked.url.expect("plain url").contains("orig=1"));
    }

    #[test]
    fn parse_stream_expiry_supports_path_segment_expire_and_caps_like_desktop() {
        let now = 1_700_000_000u64;
        let hls = "https://manifest.googlevideo.com/api/manifest/hls_playlist/expire/1700001000/ei/abc/index.m3u8";
        assert_eq!(parse_expire_unix(hls), Some(1_700_001_000));
        assert_eq!(parse_stream_expiry(hls, now), now + 700);

        // Query param, near-term: expire - 300s margin.
        let near = "https://rr1.googlevideo.com/vp?expire=1700001000&itag=251";
        assert_eq!(parse_stream_expiry(near, now), now + 700);
        // Far-future expiry caps at now + 4h (desktop CACHE_MAX_TTL).
        let far = "https://rr1.googlevideo.com/vp?expire=1700021600";
        assert_eq!(parse_stream_expiry(far, now), now + CACHE_MAX_TTL_SECS);
        // No expire anywhere: default TTL.
        let none = "https://rr1.googlevideo.com/vp?itag=251";
        assert_eq!(parse_expire_unix(none), None);
        assert_eq!(parse_stream_expiry(none, now), now + CACHE_DEFAULT_TTL_SECS);
    }

    #[test]
    fn validate_googlevideo_https_url_accepts_googlevideo_and_rejects_the_rest() {
        assert_eq!(
            validate_googlevideo_https_url("https://rr2---sn-4g5e6nsz.googlevideo.com/vp?x=1")
                .unwrap(),
            "https://rr2---sn-4g5e6nsz.googlevideo.com/vp?x=1"
        );
        assert!(validate_googlevideo_https_url("https://googlevideo.com/v").is_ok());
        assert!(validate_googlevideo_https_url("https://r1.googlevideo.com:443/v").is_ok());
        // Surrounding whitespace is trimmed (desktop behaviour).
        assert!(validate_googlevideo_https_url("  https://r1.googlevideo.com/v  ").is_ok());

        for bad in [
            "http://rr1.googlevideo.com/v",
            "https://evil.example.com/a",
            "https://googlevideo.com.evil.com/a",
            "https://evilgooglevideo.com/a",
            "https://user@rr1.googlevideo.com/a",
            "https://rr1.googlevideo.com:abc/a",
            "https://rr1.googlevideo.com:/a",
            "https:///a",
            "https://rr1.googlevideo.com/a b",
            "",
        ] {
            assert!(validate_googlevideo_https_url(bad).is_err(), "{bad}");
        }
        let too_long = format!("https://rr1.googlevideo.com/{}", "a".repeat(9000));
        assert!(validate_googlevideo_https_url(&too_long).is_err());
    }

    #[test]
    fn parse_codec_and_num_helpers_match_desktop() {
        assert_eq!(parse_codec_from_mime("audio/webm; codecs=\"opus\""), "opus");
        assert_eq!(
            parse_codec_from_mime("audio/mp4; codecs=\"mp4a.40.2\""),
            "mp4a.40.2"
        );
        assert_eq!(parse_codec_from_mime("audio/webm"), "opus");
        assert_eq!(parse_codec_from_mime("audio/mp4"), "mp4a");
        assert_eq!(parse_codec_from_mime("video/mp4"), "audio");

        assert_eq!(parse_num_f64(Some(&json!(240))), Some(240.0));
        assert_eq!(parse_num_f64(Some(&json!("240.5"))), Some(240.5));
        assert_eq!(parse_num_f64(Some(&json!(0))), None);
        assert_eq!(parse_num_f64(Some(&json!(-3))), None);
        assert_eq!(parse_num_f64(None), None);
        assert_eq!(parse_num_i32(Some(&json!("48000"))), 48000);
        assert_eq!(parse_num_i32(Some(&json!(1080))), 1080);
        assert_eq!(parse_num_i32(None), 0);
    }

    // --- Desktop video_stream.rs ---

    #[test]
    fn codec_rank_prefers_h264_then_vp9_and_never_av1() {
        assert_eq!(codec_rank("avc1.640028"), Some(2));
        assert_eq!(codec_rank("avc3.640028"), Some(2));
        assert_eq!(codec_rank("vp9"), Some(1));
        assert_eq!(codec_rank("vp09.00.10.08"), Some(1));
        assert_eq!(codec_rank("av01.0.12M.08"), None);
        assert_eq!(codec_rank("opus"), None);
    }

    #[test]
    fn direct_pick_prefers_h264_within_the_height_cap_and_never_av1() {
        let raw = player(vec![
            fmt(401, "video/mp4; codecs=\"av01.0.12M.08\"", Some(2160), 30),
            fmt(248, "video/webm; codecs=\"vp9\"", Some(1080), 30),
            fmt(137, "video/mp4; codecs=\"avc1.640028\"", Some(1080), 30),
            fmt(299, "video/mp4; codecs=\"avc1.64002a\"", Some(1080), 60),
            fmt(136, "video/mp4; codecs=\"avc1.4D401F\"", Some(720), 30),
            fmt(251, "audio/webm; codecs=\"opus\"", None, 0),
        ]);
        let s = parse_direct_video_json(&raw, VID, 1080, false).unwrap();
        assert_eq!(s.video.itag, 137);
        assert!(s.video.url.expect("plain").contains("itag=137"));
        assert_eq!(s.audio.itag, 251);
        assert_eq!((s.video.height, s.video_id.as_str()), (1080, VID));
        assert_eq!(s.audio.codec, "opus");

        let s = parse_direct_video_json(&raw, VID, 720, false).unwrap();
        assert_eq!(s.video.itag, 136);

        // Only AV1 / no audio: nothing usable.
        let av1_only = player(vec![
            fmt(401, "video/mp4; codecs=\"av01.0.12M.08\"", Some(1080), 30),
            fmt(251, "audio/webm; codecs=\"opus\"", None, 0),
        ]);
        assert!(parse_direct_video_json(&av1_only, VID, 1080, false).is_none());
        let no_audio = player(vec![fmt(137, "video/mp4; codecs=\"avc1\"", Some(1080), 30)]);
        assert!(parse_direct_video_json(&no_audio, VID, 1080, false).is_none());
    }

    #[test]
    fn vp9_is_used_when_no_h264_fits() {
        let raw = player(vec![
            fmt(247, "video/webm; codecs=\"vp9\"", Some(720), 30),
            fmt(140, "audio/mp4; codecs=\"mp4a.40.2\"", None, 0),
        ]);
        let s = parse_direct_video_json(&raw, VID, 1080, false).unwrap();
        assert_eq!(s.video.height, 720);
        assert_eq!(s.video.itag, 247);
        assert_eq!(s.video.mime, "video/webm");
    }

    #[test]
    fn pick_video_stream_reads_dimensions_fps_and_expiry() {
        let mut video = fmt(136, "video/mp4; codecs=\"avc1.4D401F\"", Some(720), 30);
        video["width"] = json!(1280);
        let raw = player(vec![
            video,
            fmt(251, "audio/webm; codecs=\"opus\"", None, 0),
        ]);
        let picked = pick_video_stream(&raw, 1080, false).expect("video pick");
        assert_eq!((picked.width, picked.height, picked.fps), (1280, 720, 30));
        assert_eq!(picked.expires_at_unix, Some(1_700_003_600));
        assert!(!picked.needs_n);
        // Over the cap: nothing.
        assert!(pick_video_stream(&raw, 360, false).is_none());
        // Unplayable response: nothing.
        let refused = r#"{"playabilityStatus":{"status":"UNPLAYABLE","reason":"nope"}}"#;
        assert!(pick_video_stream(refused, 1080, true).is_none());
    }

    // --- Kopuz player.rs: playability classification ---

    #[test]
    fn a_bot_check_is_reported_as_one() {
        let json = json!({ "playabilityStatus": {
            "status": "LOGIN_REQUIRED",
            "reason": "Sign in to confirm you're not a bot"
        }});
        assert_eq!(
            classify_playability(&json),
            Playability::BotCheck("Sign in to confirm you're not a bot".into())
        );
        // The markers are recognised in the subreason too.
        let json = json!({ "playabilityStatus": {
            "status": "LOGIN_REQUIRED", "reason": "Please sign in",
            "subreason": "confirm you're not a bot"
        }});
        assert!(matches!(
            classify_playability(&json),
            Playability::BotCheck(_)
        ));
    }

    #[test]
    fn an_ordinary_login_required_is_reported_as_one() {
        // Single-response analogue of Kopuz's "only a signed-in
        // LOGIN_REQUIRED blames the session": the reason is carried so the
        // caller can tell a session expiry from a gated track.
        let json = json!({ "playabilityStatus": {
            "status": "LOGIN_REQUIRED", "reason": "Please sign in"
        }});
        assert_eq!(
            classify_playability(&json),
            Playability::LoginRequired("Please sign in".into())
        );
        // Age/content checks need a sign-in too.
        let json = json!({ "playabilityStatus": {
            "status": "AGE_CHECK_REQUIRED", "reason": "Sign in to confirm your age"
        }});
        assert!(matches!(
            classify_playability(&json),
            Playability::LoginRequired(_)
        ));
    }

    #[test]
    fn unavailable_items_classify_by_status_with_the_reason_carried() {
        let err = json!({ "playabilityStatus": {
            "status": "ERROR", "reason": "Video unavailable"
        }});
        assert_eq!(
            classify_playability(&err),
            Playability::Error("Video unavailable".into())
        );
        let unplayable = json!({ "playabilityStatus": {
            "status": "UNPLAYABLE", "reason": "This video is private"
        }});
        assert_eq!(
            classify_playability(&unplayable),
            Playability::Unplayable("This video is private".into())
        );
        let again = json!({ "playabilityStatus": {
            "status": "UNPLAYABLE", "reason": "try again later"
        }});
        assert_eq!(
            classify_playability(&again),
            Playability::Unplayable("try again later".into())
        );
        // playability_reason is the raw Kopuz helper.
        assert_eq!(playability_reason(&unplayable), "This video is private");
        assert_eq!(playability_reason(&json!({})), "");
    }

    #[test]
    fn a_missing_status_is_attemptable_and_unknown_statuses_are_errors() {
        // Kopuz Unknown: worth reading formats out of.
        assert_eq!(classify_playability(&json!({})), Playability::Ok);
        assert_eq!(
            classify_playability(&json!({ "playabilityStatus": { "status": "OK" } })),
            Playability::Ok
        );
        let future = json!({ "playabilityStatus": {
            "status": "SOME_FUTURE_STATUS", "reason": "mystery"
        }});
        assert_eq!(
            classify_playability(&future),
            Playability::Error("mystery".into())
        );
    }

    // --- Kopuz player.rs: format choice, premium, loudness ---

    #[test]
    fn pick_plain_format_carries_bitrate_and_itag() {
        let json = json!({
            "streamingData": { "adaptiveFormats": [
                { "itag": 251, "mimeType": "audio/webm; codecs=\"opus\"",
                  "bitrate": 136544, "contentLength": "3433755",
                  "url": "https://r.googlevideo.com/v?n=N" }
            ]},
            "videoDetails": { "lengthSeconds": "212" }
        });
        let choice =
            pick_plain_format(&json, YtmQuality::High).expect("should pick a plain format");
        assert_eq!(choice.itag, 251);
        // No averageBitrate: peak bitrate / 1000, rounded.
        assert_eq!(choice.abr_kbps, 137);
        assert_eq!(choice.content_length, Some(3_433_755));
        assert_eq!(choice.duration_s, Some(212.0));
        assert!(choice.needs_n);
        assert!(choice.url.is_some() && choice.cipher.is_none());
    }

    #[test]
    fn the_video_is_the_tallest_h264_under_the_cap() {
        let json = json!({ "streamingData": { "adaptiveFormats": [
            { "itag": 137, "mimeType": "video/mp4; codecs=\"avc1.640028\"", "height": 1080,
              "bitrate": 4000000, "url": "https://r.googlevideo.com/137", "contentLength": "80911999" },
            { "itag": 401, "mimeType": "video/mp4; codecs=\"av01.0.12M.08\"", "height": 2160,
              "bitrate": 9000000, "url": "https://r.googlevideo.com/401" },
            { "itag": 248, "mimeType": "video/webm; codecs=\"vp9\"", "height": 1080,
              "bitrate": 2000000, "url": "https://r.googlevideo.com/248" },
            { "itag": 299, "mimeType": "video/mp4; codecs=\"avc1.64002a\"", "height": 1440,
              "bitrate": 6000000, "url": "https://r.googlevideo.com/299" },
            { "itag": 136, "mimeType": "video/mp4; codecs=\"avc1.4D401F\"", "height": 720,
              "bitrate": 1500000, "signatureCipher": "s=abc&sp=sig&url=https%3A%2F%2Fr.googlevideo.com%2F136" },
            { "itag": 251, "mimeType": "audio/webm; codecs=\"opus\"", "bitrate": 136544,
              "url": "https://r.googlevideo.com/251" }
        ]}});
        let format = pick_video_format(&json, true).expect("a plain H.264 format");
        assert_eq!(format["itag"], 137);
        // Kopuz's video_stream_from split the mime and parsed contentLength.
        let mime = format["mimeType"].as_str().unwrap();
        assert_eq!(mime.split(';').next().unwrap().trim(), "video/mp4");
        assert_eq!(
            format["contentLength"]
                .as_str()
                .and_then(|s| s.parse::<u64>().ok()),
            Some(80_911_999)
        );

        let mut ciphered = json.clone();
        ciphered["streamingData"]["adaptiveFormats"][0]["url"] = Value::Null;
        assert!(pick_video_format(&ciphered, true).is_none());
        assert_eq!(pick_video_format(&ciphered, false).unwrap()["itag"], 137);
    }

    #[test]
    fn a_recorded_player_response_carries_its_loudness() {
        let json: Value = serde_json::from_str(PLAYER_WEB_REMIX).unwrap();
        let formats = json
            .pointer("/streamingData/adaptiveFormats")
            .and_then(Value::as_array)
            .into_iter()
            .flatten();
        let fmt = choose_format(formats, YtmQuality::High, false).expect("an audio format");
        assert_eq!(itag_of(fmt), Some(251));
        let loudness = loudness_db(&json).expect("loudnessDb");
        assert!((loudness - -6.11).abs() < 1e-3, "{loudness}");

        // The recorded fixture was stripped of urls/ciphers upstream, so the
        // full analysis reports metadata but no usable audio.
        let analysis =
            analyze_player_response(PLAYER_WEB_REMIX, "IluRBvnYMoY", YtmQuality::High, true);
        assert_eq!(analysis.playability, Playability::Ok);
        assert_eq!(analysis.duration_s, Some(283.0));
        assert!((analysis.loudness_db.expect("loudness") - -6.11).abs() < 1e-3);
        assert!(!analysis.offers_premium);
        assert!(analysis.audio.is_none());
    }

    #[test]
    fn visionos_loudness_is_rebased_onto_the_web_target() {
        let json = json!({ "playerConfig": { "audioConfig": {
            "perceptualLoudnessDb": -5.24,
            "trackAbsoluteLoudnessLkfs": -5.24,
            "loudnessTargetLkfs": -14
        }}});
        let loudness = loudness_db(&json).expect("loudness");
        assert!((loudness - 1.76).abs() < 1e-3, "{loudness}");

        let only_relative = json!({ "playerConfig": { "audioConfig": { "loudnessDb": 2.5 }}});
        assert_eq!(loudness_db(&only_relative), Some(2.5));
    }

    #[test]
    fn a_response_without_loudness_carries_none() {
        let json = json!({ "videoDetails": { "lengthSeconds": "212" } });
        assert_eq!(loudness_db(&json), None);
    }

    fn fixture() -> Value {
        serde_json::from_str(PLAYER_FORMATS).expect("fixture parses")
    }

    fn chosen(json: &Value, quality: YtmQuality, plain: bool) -> Option<u32> {
        let formats = json
            .pointer("/streamingData/adaptiveFormats")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|f| !plain || f.get("url").is_some());
        choose_format(formats, quality, plain).and_then(itag_of)
    }

    #[test]
    fn the_signed_in_path_picks_by_quality() {
        let json = fixture();
        assert!(offers_premium(&json));
        assert_eq!(chosen(&json, YtmQuality::High, false), Some(774));
        // Normal stays on 251: its peak bitrate is over the cap, but the cap
        // is on the average.
        assert_eq!(chosen(&json, YtmQuality::Normal, false), Some(251));
        // Merged Low cap is 80 kbps (desktop/models.rs), so 250 (~68 kbps)
        // is in-cap and wins; Kopuz's 64 kbps cap picked 249 here.
        assert_eq!(chosen(&json, YtmQuality::Low, false), Some(250));
    }

    #[test]
    fn the_anonymous_path_picks_by_quality() {
        let json = fixture();
        for (quality, itag) in [
            (YtmQuality::High, 251),
            (YtmQuality::Normal, 251),
            // 250, not Kopuz's 249: see the Low-cap note above.
            (YtmQuality::Low, 250),
        ] {
            assert_eq!(chosen(&json, quality, true), Some(itag), "{quality:?}");
            let info = pick_plain_format(&json, quality).expect("a plain format");
            assert_eq!(info.itag, itag, "{quality:?}");
        }
    }

    #[test]
    fn quality_falls_back_to_aac_and_then_to_the_smallest_format() {
        let mut json = fixture();
        let formats = json
            .pointer_mut("/streamingData/adaptiveFormats")
            .and_then(Value::as_array_mut)
            .expect("formats");
        formats.retain(|f| !f["mimeType"].as_str().unwrap_or("").contains("webm"));
        assert!(offers_premium(&json), "141 is still offered");
        assert_eq!(chosen(&json, YtmQuality::High, false), Some(141));
        assert_eq!(chosen(&json, YtmQuality::Normal, false), Some(140));
        assert_eq!(chosen(&json, YtmQuality::Low, false), Some(139));

        let only_large = serde_json::json!([
            { "itag": 140, "mimeType": "audio/mp4", "averageBitrate": 129478 },
            { "itag": 251, "mimeType": "audio/webm", "averageBitrate": 131468 },
        ]);
        let pick = choose_format(only_large.as_array().unwrap(), YtmQuality::Low, true);
        assert_eq!(pick.and_then(itag_of), Some(140));
    }

    #[test]
    fn premium_itags_and_helpers_match_kopuz() {
        for itag in [774, 141, 256, 258] {
            assert!(is_premium_itag(Some(itag)), "{itag}");
        }
        for itag in [251, 140, 249, 139] {
            assert!(!is_premium_itag(Some(itag)), "{itag}");
        }
        assert!(!is_premium_itag(None));

        let fmt = json!({ "itag": 251, "averageBitrate": 131468, "bitrate": 163474 });
        assert_eq!(itag_of(&fmt), Some(251));
        assert_eq!(average_bitrate(&fmt), 131_468);
        let peak_only = json!({ "bitrate": 163474 });
        assert_eq!(average_bitrate(&peak_only), 163_474);
        assert_eq!(itag_of(&peak_only), None);
        assert_eq!(average_bitrate(&json!({})), 0);
    }

    // --- analyze_player_response on the fixtures ---

    #[test]
    fn visionos_plain_fixture_picks_by_quality_without_cipher() {
        for (quality, itag) in [
            (YtmQuality::High, 251),
            (YtmQuality::Normal, 251),
            (YtmQuality::Low, 250),
        ] {
            let analysis = analyze_player_response(PLAYER_FORMATS, "fixture0001", quality, false);
            assert_eq!(analysis.playability, Playability::Ok);
            assert_eq!(analysis.duration_s, Some(212.0));
            // Premium formats are offered even when not decipherable here.
            assert!(analysis.offers_premium, "{quality:?}");
            let audio = analysis.audio.expect("plain pick");
            assert_eq!(audio.itag, itag, "{quality:?}");
            assert!(audio.url.is_some() && audio.cipher.is_none(), "{quality:?}");
            assert!(!audio.is_premium, "{quality:?}");
        }
    }

    #[test]
    fn web_remix_fixture_yields_a_cipher_choice_only_when_cipher_is_allowed() {
        // High + cipher allowed: the Premium 774 cipher wins.
        let analysis =
            analyze_player_response(PLAYER_FORMATS, "fixture0001", YtmQuality::High, true);
        let audio = analysis.audio.expect("cipher pick");
        assert_eq!(audio.itag, 774);
        assert!(audio.is_premium);
        assert!(audio.url.is_none());
        let cipher = audio.cipher.expect("cipher");
        assert_eq!(cipher.s, "SIG");
        assert_eq!(cipher.sp, "sig");
        assert!(cipher.url.contains("itag=774"));
        assert!(!audio.needs_n);

        // Normal/Low never take the Premium itag, cipher or not.
        for quality in [YtmQuality::Normal, YtmQuality::Low] {
            let analysis = analyze_player_response(PLAYER_FORMATS, "fixture0001", quality, true);
            let audio = analysis.audio.expect("pick");
            assert!(!audio.is_premium, "{quality:?}");
            assert!(audio.url.is_some(), "{quality:?}");
        }

        // All-cipher response: nothing without permission, a pick with it.
        let all_cipher = json!({
            "playabilityStatus": {"status": "OK"},
            "videoDetails": {"lengthSeconds": "283"},
            "streamingData": {"adaptiveFormats": [
                { "itag": 251, "mimeType": "audio/webm; codecs=\"opus\"",
                  "averageBitrate": 134781, "audioSampleRate": "48000",
                  "contentLength": "4773628",
                  "signatureCipher": "s=SCRAMBLED&sp=sig&url=https%3A%2F%2Fr1.googlevideo.com%2Fvideoplayback%3Fn%3DTOKEN%26itag%3D251" }
            ]}
        })
        .to_string();
        assert!(
            analyze_player_response(&all_cipher, "IluRBvnYMoY", YtmQuality::High, false)
                .audio
                .is_none()
        );
        let audio = analyze_player_response(&all_cipher, "IluRBvnYMoY", YtmQuality::High, true)
            .audio
            .expect("cipher pick");
        assert_eq!(audio.itag, 251);
        assert_eq!(audio.sample_rate, 48000);
        assert_eq!(audio.content_length, Some(4_773_628));
        assert!(audio.needs_n);
        assert_eq!(audio.cipher.expect("cipher").s, "SCRAMBLED");
    }

    #[test]
    fn analyze_rejects_invalid_ids_and_unparsable_json() {
        let bad_id = analyze_player_response(PLAYER_FORMATS, "short", YtmQuality::High, true);
        assert!(matches!(bad_id.playability, Playability::Error(_)));
        assert!(bad_id.audio.is_none());

        let garbage = analyze_player_response("not json", VID, YtmQuality::High, true);
        assert!(matches!(garbage.playability, Playability::Error(_)));
        assert!(garbage.audio.is_none());
        assert_eq!(garbage.duration_s, None);
    }

    #[test]
    fn deciphered_cipher_format_picks_video_too() {
        // A ciphered H.264 picture is picked only when cipher is allowed.
        let raw = json!({
            "playabilityStatus": {"status": "OK"},
            "videoDetails": {"lengthSeconds": "100"},
            "streamingData": {"adaptiveFormats": [
                { "itag": 136, "mimeType": "video/mp4; codecs=\"avc1.4D401F\"",
                  "height": 720, "width": 1280, "fps": 30, "bitrate": 1500000,
                  "signatureCipher": "s=VSIG&sp=sig&url=https%3A%2F%2Fr1.googlevideo.com%2Fvideoplayback%3Fn%3DVN%26itag%3D136" },
                { "itag": 251, "mimeType": "audio/webm; codecs=\"opus\"",
                  "averageBitrate": 130000,
                  "url": "https://r1.googlevideo.com/videoplayback?itag=251" }
            ]}
        })
        .to_string();
        assert!(pick_video_stream(&raw, 1080, false).is_none());
        let video = pick_video_stream(&raw, 1080, true).expect("cipher video pick");
        assert_eq!(video.itag, 136);
        assert!(video.url.is_none());
        assert_eq!(video.cipher.expect("cipher").s, "VSIG");
        assert!(video.needs_n);

        let pair = parse_direct_video_json(&raw, VID, 1080, true).expect("pair");
        assert_eq!((pair.video.itag, pair.audio.itag), (136, 251));
        assert_eq!(pair.duration_s, Some(100.0));
    }
}
