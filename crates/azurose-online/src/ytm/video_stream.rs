//! Music-video streams: a video-only adaptive format plus the best audio format, played
//! together by mpv (`audio-files-append`). H.264 (`avc1`) is preferred over VP9; AV1 is never
//! picked (software decoding is too heavy for the software render path).

use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use azurose_core::{YtmQuality, is_valid_video_id};
use serde_json::Value;
use tracing::debug;

use super::models::{YtmAuthContext, YtmError};
use super::stream::{
    COOKIE_RUN_LOCK, DirectPlayerOutcome, ProbeOutcome, YTDLP_TIMEOUT, classify_ytdlp_stderr,
    enforce_cookie_permissions, fetch_visionos_player_json, parse_codec_from_mime,
    parse_direct_player_json, parse_num_f64, parse_num_i32, parse_stream_expiry,
    probe_stream_url_status, run_command_with_pgid_timeout, stream_probe_agent,
    validate_googlevideo_https_url,
};

/// A resolved music video: separate video and audio stream URLs.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedVideoStream {
    pub video_id: String,
    pub video_url: String,
    pub audio_url: String,
    pub height: u32,
    /// Picture width when the source reports it (0 = unknown), for the display aspect.
    pub width: u32,
    pub vcodec: String,
    pub acodec: String,
    pub abr_kbps: i32,
    pub asr_hz: i32,
    pub duration_s: Option<f64>,
    pub auth_epoch: u64,
    /// The earlier expiry of the two URLs.
    pub expires_at: SystemTime,
}

/// Codec preference: H.264 first, then VP9; anything else is skipped.
fn codec_rank(codec: &str) -> Option<u8> {
    let c = codec.to_ascii_lowercase();
    if c.starts_with("avc1") || c.starts_with("avc3") {
        Some(2)
    } else if c.starts_with("vp9") || c.starts_with("vp09") {
        Some(1)
    } else {
        None
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct VideoScore {
    codec: u8,
    height: u32,
    /// Standard frame rates first: 60 fps doubles the software render work.
    standard_fps: bool,
}

struct PickedVideo {
    url: String,
    height: u32,
    width: u32,
    vcodec: String,
}

fn pick_direct_video(formats: &[Value], max_height: u32) -> Option<PickedVideo> {
    let mut best: Option<(VideoScore, PickedVideo)> = None;
    for fmt in formats {
        let Some(mime) = fmt.get("mimeType").and_then(Value::as_str) else {
            continue;
        };
        if !mime.starts_with("video/") {
            continue;
        }
        let vcodec = parse_codec_from_mime(mime);
        let Some(codec) = codec_rank(&vcodec) else {
            continue;
        };
        let height = parse_num_i32(fmt.get("height")).max(0) as u32;
        if height == 0 || height > max_height {
            continue;
        }
        let Some(url) = fmt
            .get("url")
            .and_then(Value::as_str)
            .and_then(|u| validate_googlevideo_https_url(u).ok())
        else {
            continue;
        };
        let fps = parse_num_i32(fmt.get("fps"));
        let score = VideoScore {
            codec,
            height,
            standard_fps: fps <= 30,
        };
        if best.as_ref().is_none_or(|(b, _)| score > *b) {
            best = Some((
                score,
                PickedVideo {
                    url,
                    height,
                    width: parse_num_i32(fmt.get("width")).max(0) as u32,
                    vcodec,
                },
            ));
        }
    }
    best.map(|(_, v)| v)
}

/// Picks the video and audio formats from a `/player` response.
pub(crate) fn parse_direct_video_json(
    raw_json: &str,
    video_id: &str,
    max_height: u32,
    auth_epoch: u64,
    now: SystemTime,
) -> Option<ResolvedVideoStream> {
    let DirectPlayerOutcome::Resolved(audio) =
        parse_direct_player_json(raw_json, video_id, YtmQuality::High, auth_epoch, now)
    else {
        return None;
    };
    let root: Value = serde_json::from_str(raw_json).ok()?;
    let formats = root
        .pointer("/streamingData/adaptiveFormats")
        .and_then(Value::as_array)?;
    let video = pick_direct_video(formats, max_height)?;
    let expires_at = parse_stream_expiry(&video.url, now).min(audio.expires_at);
    Some(ResolvedVideoStream {
        video_id: video_id.to_owned(),
        video_url: video.url,
        audio_url: audio.url,
        height: video.height,
        width: video.width,
        vcodec: video.vcodec,
        acodec: audio.acodec,
        abr_kbps: audio.abr_kbps,
        asr_hz: audio.asr_hz,
        duration_s: audio.duration_s,
        auth_epoch,
        expires_at,
    })
}

/// `yt-dlp -f` selector for a separate video + audio pair (H.264, then VP9; never AV1).
pub fn video_format_selector(max_height: u32) -> String {
    let audio = "ba[protocol=https][format_id!*=drc]";
    format!(
        "bv*[height<={max_height}][protocol=https][vcodec^=avc1]+{audio}/\
         bv*[height<={max_height}][protocol=https][vcodec^=vp]+{audio}"
    )
}

/// Reads `requested_formats` (video, then audio) from `yt-dlp -J` output.
pub(crate) fn parse_ytdlp_video_json(
    raw_json: &str,
    video_id: &str,
    auth_epoch: u64,
    now: SystemTime,
) -> Result<ResolvedVideoStream, YtmError> {
    let root: Value =
        serde_json::from_str(raw_json).map_err(|e| YtmError::Parse(format!("yt-dlp JSON: {e}")))?;
    let formats = root
        .get("requested_formats")
        .and_then(Value::as_array)
        .ok_or_else(|| YtmError::Parse("yt-dlp JSON has no requested_formats".to_owned()))?;
    let codec = |f: &Value, key: &str| {
        f.get(key)
            .and_then(Value::as_str)
            .filter(|c| *c != "none" && !c.is_empty())
            .map(str::to_owned)
    };
    let video = formats
        .iter()
        .find(|f| codec(f, "vcodec").is_some())
        .ok_or_else(|| YtmError::Parse("yt-dlp picked no video format".to_owned()))?;
    let audio = formats
        .iter()
        .find(|f| codec(f, "vcodec").is_none() && codec(f, "acodec").is_some())
        .ok_or_else(|| YtmError::Parse("yt-dlp picked no audio format".to_owned()))?;
    let vcodec = codec(video, "vcodec").unwrap_or_default();
    if codec_rank(&vcodec).is_none() {
        return Err(YtmError::Permanent(format!(
            "unsupported video codec {vcodec}"
        )));
    }
    let url_of = |f: &Value| {
        f.get("url")
            .and_then(Value::as_str)
            .ok_or_else(|| YtmError::Parse("yt-dlp format has no url".to_owned()))
            .and_then(validate_googlevideo_https_url)
    };
    let video_url = url_of(video)?;
    let audio_url = url_of(audio)?;
    let expires_at = parse_stream_expiry(&video_url, now).min(parse_stream_expiry(&audio_url, now));
    Ok(ResolvedVideoStream {
        video_id: video_id.to_owned(),
        video_url,
        audio_url,
        height: parse_num_i32(video.get("height")).max(0) as u32,
        width: parse_num_i32(video.get("width")).max(0) as u32,
        vcodec,
        acodec: codec(audio, "acodec").unwrap_or_else(|| "audio".to_owned()),
        abr_kbps: parse_num_f64(audio.get("abr")).map_or(0, |v| v.round() as i32),
        asr_hz: parse_num_i32(audio.get("asr")),
        duration_s: parse_num_f64(root.get("duration")),
        auth_epoch,
        expires_at,
    })
}

/// Probes both URLs at once (two round trips in parallel instead of in sequence).
fn both_ready(stream: &ResolvedVideoStream) -> bool {
    let agent = stream_probe_agent();
    std::thread::scope(|s| {
        let audio = s.spawn(|| probe_stream_url_status(agent, &stream.audio_url));
        let video = probe_stream_url_status(agent, &stream.video_url) == ProbeOutcome::Ready;
        let audio = audio.join().is_ok_and(|o| o == ProbeOutcome::Ready);
        video && audio
    })
}

fn run_ytdlp_video(
    video_id: &str,
    max_height: u32,
    cookies: Option<&Path>,
    auth_epoch: u64,
    cancel: &AtomicBool,
) -> Result<ResolvedVideoStream, YtmError> {
    let url = format!("https://www.youtube.com/watch?v={video_id}");
    let mut cmd = Command::new(super::stream::ytdlp_program());
    cmd.args([
        "--ignore-config",
        "--no-playlist",
        "-J",
        "--no-progress",
        "--extractor-args",
        "youtube:skip=hls,dash",
        "-f",
        &video_format_selector(max_height),
    ]);
    if let Some(cookie_path) = cookies {
        cmd.arg("--cookies").arg(cookie_path);
    }
    cmd.arg("--").arg(&url);
    let out = match run_command_with_pgid_timeout(&mut cmd, YTDLP_TIMEOUT, cancel) {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(YtmError::ToolMissing(
                "yt-dlp executable was not found on PATH".to_owned(),
            ));
        }
        Err(e) => return Err(YtmError::Transient(format!("failed to start yt-dlp: {e}"))),
    };
    if out.cancelled {
        return Err(YtmError::Cancelled);
    }
    if out.timed_out {
        return Err(YtmError::Transient(
            "yt-dlp timed out while resolving the music video".to_owned(),
        ));
    }
    if out.status_code != Some(0) {
        return Err(classify_ytdlp_stderr(&out.stderr, cookies.is_some()));
    }
    parse_ytdlp_video_json(&out.stdout, video_id, auth_epoch, SystemTime::now())
}

/// Resolves the streams of a music video at most `max_height` tall: the direct VISIONOS
/// player first, `yt-dlp` as the fallback. Blocking; call off the UI thread.
pub fn resolve_music_video(
    video_id: &str,
    max_height: u32,
    auth: Option<&YtmAuthContext>,
    cancel: &AtomicBool,
) -> Result<ResolvedVideoStream, YtmError> {
    if !is_valid_video_id(video_id) {
        return Err(YtmError::InvalidVideoId);
    }
    let auth_epoch = auth.map_or(0, |a| a.auth_epoch);
    if let Some(raw) = fetch_visionos_player_json(video_id, cancel)?
        && let Some(stream) =
            parse_direct_video_json(&raw, video_id, max_height, auth_epoch, SystemTime::now())
    {
        if cancel.load(Ordering::Relaxed) {
            return Err(YtmError::Cancelled);
        }
        if both_ready(&stream) {
            debug!(
                video_id,
                height = stream.height,
                vcodec = %stream.vcodec,
                "Resolved YTM music video via direct VISIONOS player"
            );
            return Ok(stream);
        }
    }

    let cookies_path = auth
        .and_then(|a| a.cookies_file.as_ref())
        .filter(|p| p.is_file())
        .cloned();
    let stream = {
        let _cookie_guard = cookies_path
            .as_ref()
            .map(|_| COOKIE_RUN_LOCK.lock().unwrap_or_else(|p| p.into_inner()));
        let res = run_ytdlp_video(
            video_id,
            max_height,
            cookies_path.as_deref(),
            auth_epoch,
            cancel,
        );
        if let Some(ref path) = cookies_path {
            enforce_cookie_permissions(path);
        }
        res?
    };
    if cancel.load(Ordering::Relaxed) {
        return Err(YtmError::Cancelled);
    }
    if !both_ready(&stream) {
        return Err(YtmError::Transient(
            "Music video stream is not available yet".to_owned(),
        ));
    }
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::{Duration, UNIX_EPOCH};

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

    /// `AZUROSE_TEST_NET=1 cargo test -p azurose-online -- --ignored resolves_a_real`
    #[test]
    #[ignore = "network"]
    fn resolves_a_real_music_video() {
        if std::env::var_os("AZUROSE_TEST_NET").is_none() {
            return;
        }
        let cancel = AtomicBool::new(false);
        let s = resolve_music_video("dQw4w9WgXcQ", 720, None, &cancel).expect("resolves");
        assert!(s.height <= 720 && s.height >= 360, "height {}", s.height);
        assert!(codec_rank(&s.vcodec).is_some());
        if let Some(out) = std::env::var_os("AZUROSE_TEST_VIDEO_OUT") {
            let _ = std::fs::write(out, format!("{}\n{}\n", s.video_url, s.audio_url));
        }
    }

    #[test]
    fn direct_pick_prefers_h264_within_the_height_cap_and_never_av1() {
        let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let raw = player(vec![
            fmt(401, "video/mp4; codecs=\"av01.0.12M.08\"", Some(2160), 30),
            fmt(248, "video/webm; codecs=\"vp9\"", Some(1080), 30),
            fmt(137, "video/mp4; codecs=\"avc1.640028\"", Some(1080), 30),
            fmt(299, "video/mp4; codecs=\"avc1.64002a\"", Some(1080), 60),
            fmt(136, "video/mp4; codecs=\"avc1.4D401F\"", Some(720), 30),
            fmt(251, "audio/webm; codecs=\"opus\"", None, 0),
        ]);
        let s = parse_direct_video_json(&raw, "dQw4w9WgXcQ", 1080, 3, now).unwrap();
        assert!(s.video_url.contains("itag=137"));
        assert!(s.audio_url.contains("itag=251"));
        assert_eq!((s.height, s.auth_epoch), (1080, 3));
        assert_eq!(s.acodec, "opus");

        let s = parse_direct_video_json(&raw, "dQw4w9WgXcQ", 720, 0, now).unwrap();
        assert!(s.video_url.contains("itag=136"));

        // Only AV1 / no audio: nothing usable.
        let av1_only = player(vec![
            fmt(401, "video/mp4; codecs=\"av01.0.12M.08\"", Some(1080), 30),
            fmt(251, "audio/webm; codecs=\"opus\"", None, 0),
        ]);
        assert!(parse_direct_video_json(&av1_only, "dQw4w9WgXcQ", 1080, 0, now).is_none());
        let no_audio = player(vec![fmt(137, "video/mp4; codecs=\"avc1\"", Some(1080), 30)]);
        assert!(parse_direct_video_json(&no_audio, "dQw4w9WgXcQ", 1080, 0, now).is_none());
    }

    #[test]
    fn vp9_is_used_when_no_h264_fits() {
        let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let raw = player(vec![
            fmt(247, "video/webm; codecs=\"vp9\"", Some(720), 30),
            fmt(140, "audio/mp4; codecs=\"mp4a.40.2\"", None, 0),
        ]);
        let s = parse_direct_video_json(&raw, "dQw4w9WgXcQ", 1080, 0, now).unwrap();
        assert_eq!((s.height, s.vcodec.as_str()), (720, "vp9"));
    }

    #[test]
    fn ytdlp_requested_formats_give_video_and_audio_urls() {
        let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let raw = json!({
            "duration": 213.0,
            "requested_formats": [
                {"format_id": "137", "vcodec": "avc1.640028", "acodec": "none", "height": 1080,
                 "url": "https://rr2---sn-y.googlevideo.com/videoplayback?itag=137&expire=1700007200"},
                {"format_id": "251", "vcodec": "none", "acodec": "opus", "abr": 129.5, "asr": 48000,
                 "url": "https://rr2---sn-y.googlevideo.com/videoplayback?itag=251&expire=1700003600"},
            ]
        })
        .to_string();
        let s = parse_ytdlp_video_json(&raw, "dQw4w9WgXcQ", 1, now).unwrap();
        assert!(s.video_url.contains("itag=137") && s.audio_url.contains("itag=251"));
        assert_eq!((s.height, s.abr_kbps, s.asr_hz), (1080, 130, 48000));
        assert_eq!(s.duration_s, Some(213.0));
        // The earlier expiry wins.
        assert!(s.expires_at < UNIX_EPOCH + Duration::from_secs(1_700_003_600));

        let bad_host = raw.replace("rr2---sn-y.googlevideo.com", "evil.example.com");
        assert!(parse_ytdlp_video_json(&bad_host, "dQw4w9WgXcQ", 1, now).is_err());
        assert!(video_format_selector(720).contains("height<=720"));
        assert!(!video_format_selector(720).contains("av01"));
    }
}
