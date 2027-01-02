//! Music-video picture selection from `/player` responses.

use serde_json::Value;

use azurose_core::YtmQuality;

use crate::ytm::decipher::{query_param, split_signature_cipher};
use super::analysis::{base_mime, itag_of};
use super::{
    MusicVideoChoice, VideoChoice, analyze_player_value, average_bitrate, classify_playability,
    num_u64, parse_codec_from_mime, parse_expire_unix, parse_num_i32,
    validate_googlevideo_https_url, MAX_VIDEO_HEIGHT,
};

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
    // AVPlayer on iOS hardware-decodes H.264/HEVC inside MP4 containers (`video/mp4`) and does
    // not play WebM/VP9 directly.
    #[cfg(target_os = "ios")]
    if !mime_full.starts_with("video/mp4") {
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
        codec,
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
    pick_video_stream_value(&root, max_height, allow_cipher)
}

pub fn pick_video_stream_value(
    root: &Value,
    max_height: u32,
    allow_cipher: bool,
) -> Option<VideoChoice> {
    if !classify_playability(root).is_ok() {
        return None;
    }
    let formats = root.pointer("/streamingData/adaptiveFormats")?.as_array()?;
    pick_direct_video(formats, max_height, allow_cipher)
}

/// Pair the music-video picture with the best audio from an already-parsed `/player` JSON
/// [`Value`] (single JSON parse across playability, audio, and video selection).
pub fn parse_direct_video_value(
    root: &Value,
    video_id: &str,
    max_height: u32,
    allow_cipher: bool,
) -> Option<MusicVideoChoice> {
    let analysis = analyze_player_value(root, video_id, YtmQuality::High, allow_cipher);
    let audio = analysis.audio?;
    let video = pick_video_stream_value(root, max_height, allow_cipher)?;
    Some(MusicVideoChoice {
        video_id: video_id.to_owned(),
        duration_s: analysis.duration_s.or(audio.duration_s),
        video,
        audio,
    })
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
    let root: Value = serde_json::from_str(raw_json).ok()?;
    parse_direct_video_value(&root, video_id, max_height, allow_cipher)
}
