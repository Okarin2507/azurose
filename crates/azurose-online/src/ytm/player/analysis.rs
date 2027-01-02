//! `/player` response analysis: playability, premium formats, loudness and audio choice.

use serde_json::Value;

use crate::ytm::decipher::{query_param, split_signature_cipher};
use super::{
    AudioChoice, LOW_CAP_BPS, NORMAL_CAP_BPS, Playability, PlayerAnalysis,
    YTM_LOUDNESS_TARGET_LKFS, num_u64, parse_codec_from_mime, parse_expire_unix, parse_num_f64,
    parse_num_i32, validate_googlevideo_https_url,
};
use azurose_core::{YtmQuality, is_valid_video_id};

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
pub(super) fn base_mime(mime: &str) -> String {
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
    // AVPlayer on iOS decodes MP4/AAC natively (`audio/mp4`, itags 139/140/141) but does not
    // open WebM/Opus streams directly.
    #[cfg(target_os = "ios")]
    if !mime_full.starts_with("audio/mp4") {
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
    analyze_player_value(&root, video_id, quality, allow_cipher)
}

/// Like [`analyze_player_response`], operating on an already-parsed `/player` JSON [`Value`] so
/// callers that also pick a video stream avoid parsing the 200–600 KB payload multiple times.
pub fn analyze_player_value(
    root: &Value,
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
    let duration_s = root_duration_s(root);
    let loudness = loudness_db(root);
    let offers = offers_premium(root);
    let playability = classify_playability(root);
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
