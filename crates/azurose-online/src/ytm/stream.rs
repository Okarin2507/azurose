use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::io::{BufReader, Read};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use azurose_core::{YtmQuality, is_valid_video_id};
use serde_json::{Value, json};
use tracing::debug;

use super::models::{ResolvedStream, YtmAuthContext, YtmError, YtmToolStatus};
use crate::artwork_lookup::normalize::resolve_redirect_url;
use crate::innertube_http::{
    MAX_INNERTUBE_BODY_BYTES, current_client_version, extract_visitor_id,
};

pub(crate) const YTDLP_TIMEOUT: Duration = Duration::from_secs(20);
const PROBE_TIMEOUT: Duration = Duration::from_secs(3);
const MAX_YTDLP_STDOUT_BYTES: usize = 8 * 1024 * 1024;
const MAX_YTDLP_STDERR_BYTES: usize = 256 * 1024;
const CACHE_EXPIRY_MARGIN: Duration = Duration::from_secs(300);
const CACHE_MAX_TTL: Duration = Duration::from_secs(4 * 3600);
const CACHE_DEFAULT_TTL: Duration = Duration::from_secs(2 * 3600);
const MAX_HTTP_STREAM_URL_LEN: usize = 8192;

// Must match `FIXED_YTM_USER_AGENT` in `azurose-audio-mpv/src/mpv_engine/mod.rs` so readiness
// probes hit `googlevideo.com` with the exact same User-Agent as libmpv.
const STREAM_PROBE_USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const STREAM_PROBE_TIMEOUT: Duration = Duration::from_secs(4);
const MAX_STREAM_REDIRECTS: usize = 2;
const MAX_AVAILABLE_AT_WAIT: Duration = Duration::from_secs(20);
const AVAILABLE_AT_GRACE: Duration = Duration::from_secs(2);
const UNANNOUNCED_403_WAIT: Duration = Duration::from_secs(8);
const PROBE_POLL_INTERVAL: Duration = Duration::from_millis(500);
const CANCEL_POLL_STEP: Duration = Duration::from_millis(50);

static STREAM_PROBE_AGENT: OnceLock<ureq::Agent> = OnceLock::new();
static DIRECT_PLAYER_AGENT: OnceLock<ureq::Agent> = OnceLock::new();
static DIRECT_VISITOR_CACHE: Mutex<Option<(String, Instant)>> = Mutex::new(None);
static HIGH_COOKIES_HAS_PREMIUM: Mutex<Option<(u64, bool)>> = Mutex::new(None);

const DIRECT_PLAYER_TIMEOUT: Duration = Duration::from_secs(6);
const DIRECT_VISITOR_TTL: Duration = Duration::from_secs(30 * 60);
const VISIONOS_CLIENT_NAME: &str = "VISIONOS";
const VISIONOS_CLIENT_ID: &str = "101";
const VISIONOS_CLIENT_VERSION: &str = "1.02";
const VISIONOS_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";

fn direct_player_agent() -> &'static ureq::Agent {
    DIRECT_PLAYER_AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(DIRECT_PLAYER_TIMEOUT))
            .https_only(true)
            .max_redirects(2)
            .http_status_as_error(false)
            .build()
            .new_agent()
    })
}

fn high_cookies_may_have_premium(auth_epoch: u64) -> bool {
    let guard = HIGH_COOKIES_HAS_PREMIUM
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    !matches!(*guard, Some((ep, false)) if ep == auth_epoch)
}

fn record_high_cookies_premium(auth_epoch: u64, has_premium: bool) {
    let mut guard = HIGH_COOKIES_HAS_PREMIUM
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *guard = Some((auth_epoch, has_premium));
}

pub(crate) fn stream_probe_agent() -> &'static ureq::Agent {
    STREAM_PROBE_AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(STREAM_PROBE_TIMEOUT))
            .https_only(true)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .user_agent(STREAM_PROBE_USER_AGENT)
            .build()
            .new_agent()
    })
}

/// `yt-dlp --cookies` rewrites the cookie jar on exit; serialize invocations so parallel runs
/// never race on or corrupt the file.
pub(crate) static COOKIE_RUN_LOCK: Mutex<()> = Mutex::new(());

pub trait StreamResolver: Send + Sync {
    fn resolve(
        &self,
        video_id: &str,
        quality: YtmQuality,
        auth: Option<&YtmAuthContext>,
        cancel: &AtomicBool,
    ) -> Result<ResolvedStream, YtmError>;

    /// Like [`Self::resolve`], tuned for a track the user is waiting on: never spends seconds
    /// on the signed-in Premium probe (`yt-dlp` with cookies) before trying the fast direct
    /// path. Background pre-resolves keep using [`Self::resolve`], so Premium quality still
    /// reaches the tracks that follow.
    fn resolve_now(
        &self,
        video_id: &str,
        quality: YtmQuality,
        auth: Option<&YtmAuthContext>,
        cancel: &AtomicBool,
    ) -> Result<ResolvedStream, YtmError> {
        self.resolve(video_id, quality, auth, cancel)
    }
}

pub const fn format_selector_for_quality(quality: YtmQuality) -> &'static str {
    match quality {
        YtmQuality::Low => {
            "bestaudio[protocol=https][format_id!*=drc][abr<=80]/worstaudio[protocol=https][format_id!*=drc]/bestaudio[protocol!=http_dash_segments][format_id!*=drc]"
        }
        YtmQuality::Normal => {
            "bestaudio[protocol=https][format_id!*=drc][abr<=170]/bestaudio[protocol=https][format_id!*=drc]/bestaudio[protocol!=http_dash_segments][format_id!*=drc]"
        }
        YtmQuality::High => {
            "bestaudio[protocol=https][format_id!*=drc]/bestaudio[protocol!=http_dash_segments][format_id!*=drc]/bestaudio[protocol!=http_dash_segments]"
        }
    }
}

#[derive(Debug, Default)]
pub struct YtDlpResolver;

impl YtDlpResolver {
    pub fn new() -> Self {
        Self
    }
}

impl StreamResolver for YtDlpResolver {
    fn resolve(
        &self,
        video_id: &str,
        quality: YtmQuality,
        auth: Option<&YtmAuthContext>,
        cancel: &AtomicBool,
    ) -> Result<ResolvedStream, YtmError> {
        self.resolve_with(video_id, quality, auth, cancel, false)
    }

    fn resolve_now(
        &self,
        video_id: &str,
        quality: YtmQuality,
        auth: Option<&YtmAuthContext>,
        cancel: &AtomicBool,
    ) -> Result<ResolvedStream, YtmError> {
        self.resolve_with(video_id, quality, auth, cancel, true)
    }
}

impl YtDlpResolver {
    /// `fast`: try the direct VISIONOS player first even when a signed-in High-quality
    /// resolve would otherwise probe for Premium formats through `yt-dlp` first.
    fn resolve_with(
        &self,
        video_id: &str,
        quality: YtmQuality,
        auth: Option<&YtmAuthContext>,
        cancel: &AtomicBool,
        fast: bool,
    ) -> Result<ResolvedStream, YtmError> {
        if !is_valid_video_id(video_id) {
            return Err(YtmError::InvalidVideoId);
        }
        if cancel.load(Ordering::Relaxed) {
            return Err(YtmError::Cancelled);
        }

        let cookies_path = auth
            .and_then(|a| a.cookies_file.as_ref())
            .filter(|p| p.is_file())
            .cloned();
        let auth_epoch = auth.map_or(0, |a| a.auth_epoch);

        let skip_direct_for_premium_probe = !fast
            && cookies_path.is_some()
            && quality == YtmQuality::High
            && high_cookies_may_have_premium(auth_epoch);

        if !skip_direct_for_premium_probe
            && let Some(stream) = try_direct_visionos_resolve(video_id, quality, auth_epoch, cancel)?
        {
            return Ok(stream);
        }

        let parsed = {
            let _cookie_guard = if cookies_path.is_some() {
                Some(
                    COOKIE_RUN_LOCK
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner()),
                )
            } else {
                None
            };

            let res = run_ytdlp_resolve(video_id, quality, cookies_path.as_deref(), auth_epoch, cancel);
            if let Some(ref path) = cookies_path {
                enforce_cookie_permissions(path);
            }
            res?
        };
        let stream = wait_until_stream_ready(parsed, cancel)?;
        if cookies_path.is_some() && quality == YtmQuality::High {
            record_high_cookies_premium(auth_epoch, stream.abr_kbps >= 200);
        }
        Ok(stream)
    }
}

pub(crate) fn enforce_cookie_permissions(path: &Path) {
    if path.exists() {
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
}

fn read_capped<R: Read>(reader: R, limit: usize) -> Vec<u8> {
    let mut br = BufReader::new(reader);
    let mut out = Vec::new();
    let _ = br.by_ref().take(limit as u64).read_to_end(&mut out);
    // Drain excess bytes so child processes never block on a full stdout/stderr pipe.
    let _ = std::io::copy(&mut br, &mut std::io::sink());
    out
}

pub(crate) struct CappedOutput {
    pub status_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
    pub cancelled: bool,
}

pub(crate) fn run_command_with_pgid_timeout(
    cmd: &mut Command,
    timeout: Duration,
    cancel: &AtomicBool,
) -> std::io::Result<CappedOutput> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);

    let mut child = cmd.spawn()?;
    let pgid = child.id() as libc::pid_t;

    let stdout_handle = child.stdout.take().map(|out| {
        std::thread::spawn(move || read_capped(out, MAX_YTDLP_STDOUT_BYTES))
    });
    let stderr_handle = child.stderr.take().map(|err| {
        std::thread::spawn(move || read_capped(err, MAX_YTDLP_STDERR_BYTES))
    });

    let started = Instant::now();
    let mut timed_out = false;
    let mut cancelled = false;
    let status = loop {
        match child.try_wait()? {
            Some(st) => break st,
            None => {
                if cancel.load(Ordering::Relaxed) {
                    cancelled = true;
                    unsafe {
                        libc::killpg(pgid, libc::SIGKILL);
                    }
                    break child.wait()?;
                }
                if started.elapsed() >= timeout {
                    timed_out = true;
                    unsafe {
                        libc::killpg(pgid, libc::SIGKILL);
                    }
                    break child.wait()?;
                }
                std::thread::sleep(Duration::from_millis(35));
            }
        }
    };

    let stdout_bytes = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let stderr_bytes = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    Ok(CappedOutput {
        status_code: status.code(),
        stdout: String::from_utf8_lossy(&stdout_bytes).into_owned(),
        stderr: String::from_utf8_lossy(&stderr_bytes).into_owned(),
        timed_out,
        cancelled,
    })
}

#[derive(Debug, Clone, PartialEq)]
struct FallbackStream {
    stream: ResolvedStream,
    available_at: Option<SystemTime>,
}

#[derive(Debug, Clone, PartialEq)]
struct ParsedResolvedStream {
    stream: ResolvedStream,
    available_at: Option<SystemTime>,
    fallback: Option<FallbackStream>,
}

fn run_ytdlp_resolve(
    video_id: &str,
    quality: YtmQuality,
    cookies: Option<&Path>,
    auth_epoch: u64,
    cancel: &AtomicBool,
) -> Result<ParsedResolvedStream, YtmError> {
    let url = format!("https://music.youtube.com/watch?v={video_id}");
    let mut cmd = Command::new(ytdlp_program());
    cmd.args([
        "--ignore-config",
        "--no-playlist",
        "-J",
        "--no-progress",
        "--extractor-args",
        "youtube:formats=duplicate;skip=hls,dash",
        "-f",
        format_selector_for_quality(quality),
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
            "yt-dlp timed out while resolving audio stream".to_owned(),
        ));
    }

    if out.status_code != Some(0) {
        return Err(classify_ytdlp_stderr(&out.stderr, cookies.is_some()));
    }

    parse_ytdlp_json_inner(&out.stdout, video_id, quality, auth_epoch, SystemTime::now())
}

pub fn validate_googlevideo_https_url(url: &str) -> Result<String, YtmError> {
    let trimmed = url.trim();
    if trimmed.len() > MAX_HTTP_STREAM_URL_LEN
        || !trimmed.starts_with("https://")
        || !trimmed.bytes().all(|b| matches!(b, 0x21..=0x7e))
    {
        return Err(YtmError::Parse("invalid stream URL".to_owned()));
    }
    let after = &trimmed["https://".len()..];
    let authority_end = after.find(['/', '?', '#']).unwrap_or(after.len());
    let authority = &after[..authority_end];
    if authority.is_empty() || authority.contains(['@', '\\', '%']) {
        return Err(YtmError::Parse("invalid stream URL authority".to_owned()));
    }
    let (host, port) = match authority.split_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (authority, None),
    };
    if host.is_empty()
        || port.is_some_and(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(YtmError::Parse("invalid stream URL host/port".to_owned()));
    }
    let host_lc = host.to_ascii_lowercase();
    if host_lc != "googlevideo.com" && !host_lc.ends_with(".googlevideo.com") {
        return Err(YtmError::Permanent(format!(
            "stream host `{host_lc}` is not *.googlevideo.com"
        )));
    }
    Ok(trimmed.to_owned())
}

pub(crate) fn parse_stream_expiry(url: &str, now: SystemTime) -> SystemTime {
    let before_frag = url.split('#').next().unwrap_or("");
    let (path_part, query) = before_frag.split_once('?').unwrap_or((before_frag, ""));
    let expire_secs = query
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
        });
    let max_expiry = now + CACHE_MAX_TTL;
    match expire_secs {
        Some(secs) => {
            let server_exp = UNIX_EPOCH + Duration::from_secs(secs);
            let safe = server_exp
                .checked_sub(CACHE_EXPIRY_MARGIN)
                .unwrap_or(now);
            safe.min(max_expiry)
        }
        None => (now + CACHE_DEFAULT_TTL).min(max_expiry),
    }
}

fn parse_available_at(val: Option<&Value>) -> Option<SystemTime> {
    let val = val?;
    let secs = val.as_u64().or_else(|| {
        val.as_f64()
            .filter(|f| f.is_finite() && *f > 0.0)
            .map(|f| f.ceil() as u64)
    })?;
    (secs > 0).then(|| UNIX_EPOCH + Duration::from_secs(secs))
}

fn itag_base(format_id: &str) -> &str {
    format_id.split('-').next().unwrap_or(format_id)
}

fn extract_resolved_stream(
    obj: &Value,
    root_duration_s: Option<f64>,
    video_id: &str,
    quality: YtmQuality,
    auth_epoch: u64,
    now: SystemTime,
) -> Result<(ResolvedStream, Option<SystemTime>), YtmError> {
    let vcodec = obj
        .get("vcodec")
        .and_then(Value::as_str)
        .unwrap_or("none");
    if vcodec != "none" {
        return Err(YtmError::Permanent(format!(
            "selected yt-dlp format has video stream ({vcodec})"
        )));
    }

    let raw_url = obj
        .get("url")
        .and_then(Value::as_str)
        .ok_or_else(|| YtmError::Parse("yt-dlp JSON missing audio stream url".to_owned()))?;
    let url = validate_googlevideo_https_url(raw_url)?;
    let expires_at = parse_stream_expiry(&url, now);
    let available_at = parse_available_at(obj.get("available_at"));

    let format_id = obj
        .get("format_id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let acodec = obj
        .get("acodec")
        .and_then(Value::as_str)
        .filter(|s| *s != "none" && !s.is_empty())
        .unwrap_or("audio")
        .to_owned();
    let abr_kbps = obj
        .get("abr")
        .and_then(Value::as_f64)
        .map(|v| v.round() as i32)
        .unwrap_or(0);
    let asr_hz = obj
        .get("asr")
        .and_then(Value::as_i64)
        .map(|v| v as i32)
        .unwrap_or(0);
    let duration_s = obj
        .get("duration")
        .and_then(Value::as_f64)
        .filter(|d| d.is_finite() && *d > 0.0)
        .or(root_duration_s);

    Ok((
        ResolvedStream {
            video_id: video_id.to_owned(),
            url,
            format_id,
            acodec,
            abr_kbps,
            asr_hz,
            duration_s,
            quality,
            auth_epoch,
            expires_at,
        },
        available_at,
    ))
}

fn find_best_ready_duplicate_candidate(
    root: &Value,
    primary: &ResolvedStream,
    root_duration_s: Option<f64>,
    video_id: &str,
    quality: YtmQuality,
    auth_epoch: u64,
    now: SystemTime,
) -> Option<FallbackStream> {
    let formats = root.get("formats").and_then(Value::as_array)?;
    let root_lang = root.get("language").and_then(Value::as_str);
    let root_lang_pref = root.get("language_preference").and_then(Value::as_i64);
    let primary_base = itag_base(&primary.format_id);

    let mut best: Option<((bool, bool, i32), FallbackStream)> = None;
    for fmt in formats {
        if fmt.get("vcodec").and_then(Value::as_str).unwrap_or("none") != "none" {
            continue;
        }
        if fmt.get("protocol").and_then(Value::as_str) != Some("https") {
            continue;
        }
        let Some(cand_acodec) = fmt
            .get("acodec")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty() && *s != "none")
        else {
            continue;
        };
        let cand_format_id = fmt.get("format_id").and_then(Value::as_str).unwrap_or("");
        if cand_format_id.to_ascii_lowercase().contains("drc") {
            continue;
        }
        if fmt.get("language").and_then(Value::as_str) != root_lang
            || fmt.get("language_preference").and_then(Value::as_i64) != root_lang_pref
        {
            continue;
        }

        let Ok((cand, cand_available_at)) =
            extract_resolved_stream(fmt, root_duration_s, video_id, quality, auth_epoch, now)
        else {
            continue;
        };
        if cand.url == primary.url {
            continue;
        }
        if cand_available_at.is_some_and(|t| t > now) {
            continue;
        }

        let cand_base = itag_base(&cand.format_id);
        let same_itag_base = !primary_base.is_empty() && cand_base == primary_base;
        let within_quality_cap = match quality {
            YtmQuality::Low => primary.abr_kbps > 80 || cand.abr_kbps <= 80,
            YtmQuality::Normal => primary.abr_kbps > 170 || cand.abr_kbps <= 170,
            YtmQuality::High => true,
        };
        let comparable_abr =
            cand.abr_kbps >= primary.abr_kbps.saturating_sub(10) && within_quality_cap;
        if !same_itag_base && !comparable_abr {
            continue;
        }

        let same_acodec = cand_acodec == primary.acodec;
        let score = (same_itag_base, same_acodec, cand.abr_kbps);
        if best
            .as_ref()
            .is_none_or(|(best_score, _)| score > *best_score)
        {
            best = Some((
                score,
                FallbackStream {
                    stream: cand,
                    available_at: cand_available_at,
                },
            ));
        }
    }
    best.map(|(_, fb)| fb)
}

fn parse_ytdlp_json_inner(
    raw_json: &str,
    video_id: &str,
    quality: YtmQuality,
    auth_epoch: u64,
    now: SystemTime,
) -> Result<ParsedResolvedStream, YtmError> {
    if !is_valid_video_id(video_id) {
        return Err(YtmError::InvalidVideoId);
    }
    let root: Value = serde_json::from_str(raw_json)
        .map_err(|e| YtmError::Parse(format!("yt-dlp JSON parse error: {e}")))?;

    if root.get("is_live").and_then(Value::as_bool) == Some(true) {
        return Err(YtmError::Permanent(
            "Live streams are not supported".to_owned(),
        ));
    }

    let root_duration_s = root
        .get("duration")
        .and_then(Value::as_f64)
        .filter(|d| d.is_finite() && *d > 0.0);

    let (primary, primary_available_at) =
        extract_resolved_stream(&root, root_duration_s, video_id, quality, auth_epoch, now)?;
    let ready_dup = find_best_ready_duplicate_candidate(
        &root,
        &primary,
        root_duration_s,
        video_id,
        quality,
        auth_epoch,
        now,
    );

    if primary_available_at.is_some_and(|t| t > now)
        && let Some(cand) = ready_dup
    {
        return Ok(ParsedResolvedStream {
            stream: cand.stream,
            available_at: None,
            fallback: Some(FallbackStream {
                stream: primary,
                available_at: primary_available_at,
            }),
        });
    }

    Ok(ParsedResolvedStream {
        stream: primary,
        available_at: primary_available_at,
        fallback: ready_dup,
    })
}

#[derive(Debug, PartialEq)]
pub(crate) enum DirectPlayerOutcome {
    Resolved(ResolvedStream),
    LiveStream,
    Fallback,
}

pub(crate) fn parse_codec_from_mime(mime: &str) -> String {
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

pub(crate) fn parse_num_f64(val: Option<&Value>) -> Option<f64> {
    let val = val?;
    val.as_f64()
        .or_else(|| val.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
        .filter(|n| n.is_finite() && *n > 0.0)
}

pub(crate) fn parse_num_i32(val: Option<&Value>) -> i32 {
    let Some(val) = val else {
        return 0;
    };
    val.as_i64()
        .or_else(|| val.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
        .map(|v| v.clamp(0, i32::MAX as i64) as i32)
        .unwrap_or(0)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct DirectScore {
    is_default: bool,
    in_cap: bool,
    abr_rank: i32,
    is_opus: bool,
    asr_hz: i32,
}

pub(crate) fn parse_direct_player_json(
    raw_json: &str,
    video_id: &str,
    quality: YtmQuality,
    auth_epoch: u64,
    now: SystemTime,
) -> DirectPlayerOutcome {
    if !is_valid_video_id(video_id) {
        return DirectPlayerOutcome::Fallback;
    }
    let Ok(root) = serde_json::from_str::<Value>(raw_json) else {
        return DirectPlayerOutcome::Fallback;
    };

    if root.pointer("/videoDetails/isLive").and_then(Value::as_bool) == Some(true)
        || root.pointer("/playabilityStatus/liveStreamability").is_some()
    {
        return DirectPlayerOutcome::LiveStream;
    }

    if root
        .pointer("/playabilityStatus/status")
        .and_then(Value::as_str)
        != Some("OK")
    {
        return DirectPlayerOutcome::Fallback;
    }

    let Some(formats) = root
        .pointer("/streamingData/adaptiveFormats")
        .and_then(Value::as_array)
    else {
        return DirectPlayerOutcome::Fallback;
    };

    let root_duration_s = parse_num_f64(root.pointer("/videoDetails/lengthSeconds"));
    let mut best: Option<(DirectScore, ResolvedStream)> = None;

    for fmt in formats {
        let Some(mime) = fmt.get("mimeType").and_then(Value::as_str) else {
            continue;
        };
        if !mime.starts_with("audio/") {
            continue;
        }
        let Some(raw_url) = fmt.get("url").and_then(Value::as_str) else {
            continue;
        };
        let Ok(url) = validate_googlevideo_https_url(raw_url) else {
            continue;
        };
        if fmt.get("isDrc").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        if fmt
            .get("xtags")
            .and_then(Value::as_str)
            .is_some_and(|x| x.to_ascii_lowercase().contains("drc=1"))
        {
            continue;
        }
        let url_lc = url.to_ascii_lowercase();
        if url_lc.contains("drc=1") || url_lc.contains("drc%3d1") {
            continue;
        }
        let Some(itag) = fmt.get("itag").and_then(Value::as_i64).filter(|&i| i > 0) else {
            continue;
        };

        let is_default = if fmt.get("audioTrack").is_some() {
            fmt.pointer("/audioTrack/audioIsDefault")
                .and_then(Value::as_bool)
                == Some(true)
        } else {
            true
        };
        let acodec = parse_codec_from_mime(mime);
        let is_opus = acodec.eq_ignore_ascii_case("opus");
        let abr_bps = parse_num_f64(fmt.get("averageBitrate"))
            .or_else(|| parse_num_f64(fmt.get("bitrate")))
            .unwrap_or(0.0);
        let abr_kbps = (abr_bps / 1000.0).round() as i32;
        let asr_hz = parse_num_i32(fmt.get("audioSampleRate"));
        let duration_s = parse_num_f64(fmt.get("approxDurationMs"))
            .map(|ms| ms / 1000.0)
            .or(root_duration_s);
        let expires_at = parse_stream_expiry(&url, now);

        let (in_cap, abr_rank) = match quality {
            YtmQuality::Low => {
                let cap = abr_kbps > 0 && abr_kbps <= 80;
                (cap, if cap { abr_kbps } else { -abr_kbps })
            }
            YtmQuality::Normal => {
                let cap = abr_kbps > 0 && abr_kbps <= 170;
                (cap, abr_kbps)
            }
            YtmQuality::High => (true, abr_kbps),
        };
        let score = DirectScore {
            is_default,
            in_cap,
            abr_rank,
            is_opus,
            asr_hz,
        };

        if best
            .as_ref()
            .is_none_or(|(best_score, _)| score > *best_score)
        {
            best = Some((
                score,
                ResolvedStream {
                    video_id: video_id.to_owned(),
                    url,
                    format_id: itag.to_string(),
                    acodec,
                    abr_kbps,
                    asr_hz,
                    duration_s,
                    quality,
                    auth_epoch,
                    expires_at,
                },
            ));
        }
    }

    match best {
        Some((_, stream)) => DirectPlayerOutcome::Resolved(stream),
        None => DirectPlayerOutcome::Fallback,
    }
}

fn fetch_direct_visitor_id(agent: &ureq::Agent, cancel: &AtomicBool) -> Option<String> {
    if let Ok(guard) = DIRECT_VISITOR_CACHE.lock()
        && let Some((vid, at)) = guard.as_ref()
        && at.elapsed() < DIRECT_VISITOR_TTL
    {
        return Some(vid.clone());
    }
    if cancel.load(Ordering::Relaxed) {
        return None;
    }

    let payload = serde_json::to_vec(&json!({
        "context": {
            "client": {
                "clientName": "WEB_REMIX",
                "clientVersion": current_client_version(1),
                "hl": "en",
                "gl": "US"
            }
        }
    }))
    .ok()?;

    let mut resp = agent
        .post("https://music.youtube.com/youtubei/v1/visitor_id?prettyPrint=false")
        .header("Content-Type", "application/json")
        .header("Origin", "https://music.youtube.com")
        .send(&payload)
        .ok()?;
    if resp.status().as_u16() != 200 || cancel.load(Ordering::Relaxed) {
        return None;
    }

    let header_visitor = resp
        .headers()
        .get("X-Goog-Visitor-Id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let bytes = resp
        .body_mut()
        .with_config()
        .limit(MAX_INNERTUBE_BODY_BYTES)
        .read_to_vec()
        .ok()?;
    let val: Value = serde_json::from_slice(&bytes).ok()?;
    let vid = extract_visitor_id(&val, header_visitor.as_deref())?;
    if let Ok(mut guard) = DIRECT_VISITOR_CACHE.lock() {
        *guard = Some((vid.clone(), Instant::now()));
    }
    Some(vid)
}

/// Fetches the VISIONOS `/player` response for `video_id` (no cookies). `Ok(None)` when the
/// request fails or is refused, so callers fall back to `yt-dlp`.
pub(crate) fn fetch_visionos_player_json(
    video_id: &str,
    cancel: &AtomicBool,
) -> Result<Option<String>, YtmError> {
    if cancel.load(Ordering::Relaxed) {
        return Err(YtmError::Cancelled);
    }
    let agent = direct_player_agent();
    let visitor_id = fetch_direct_visitor_id(agent, cancel);
    if cancel.load(Ordering::Relaxed) {
        return Err(YtmError::Cancelled);
    }

    let mut client = json!({
        "clientName": VISIONOS_CLIENT_NAME,
        "clientVersion": VISIONOS_CLIENT_VERSION,
        "deviceMake": "Apple",
        "deviceModel": "RealityDevice17,1",
        "userAgent": VISIONOS_UA,
        "osName": "visionOS",
        "osVersion": "26.5.23O471",
        "hl": "en",
        "gl": "US"
    });
    if let Some(vid) = visitor_id.as_deref()
        && let Some(m) = client.as_object_mut()
    {
        m.insert("visitorData".to_owned(), Value::String(vid.to_owned()));
    }

    let Ok(payload) = serde_json::to_vec(&json!({
        "videoId": video_id,
        "context": { "client": client },
        "contentCheckOk": true,
        "racyCheckOk": true
    })) else {
        return Ok(None);
    };

    let mut req = agent
        .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
        .header("Content-Type", "application/json")
        .header("User-Agent", VISIONOS_UA)
        .header("X-Youtube-Client-Name", VISIONOS_CLIENT_ID)
        .header("X-Youtube-Client-Version", VISIONOS_CLIENT_VERSION);
    if let Some(vid) = visitor_id.as_deref() {
        req = req.header("X-Goog-Visitor-Id", vid);
    }

    let Ok(mut resp) = req.send(&payload) else {
        return Ok(None);
    };
    if cancel.load(Ordering::Relaxed) {
        return Err(YtmError::Cancelled);
    }
    if resp.status().as_u16() != 200 {
        return Ok(None);
    }

    let Ok(bytes) = resp
        .body_mut()
        .with_config()
        .limit(MAX_INNERTUBE_BODY_BYTES)
        .read_to_vec()
    else {
        return Ok(None);
    };
    let Ok(raw_json) = String::from_utf8(bytes) else {
        return Ok(None);
    };

    Ok(Some(raw_json))
}

fn try_direct_visionos_resolve(
    video_id: &str,
    quality: YtmQuality,
    auth_epoch: u64,
    cancel: &AtomicBool,
) -> Result<Option<ResolvedStream>, YtmError> {
    let Some(raw_json) = fetch_visionos_player_json(video_id, cancel)? else {
        return Ok(None);
    };

    match parse_direct_player_json(&raw_json, video_id, quality, auth_epoch, SystemTime::now()) {
        DirectPlayerOutcome::LiveStream => Err(YtmError::Permanent(
            "Live streams are not supported".to_owned(),
        )),
        DirectPlayerOutcome::Fallback => Ok(None),
        DirectPlayerOutcome::Resolved(stream) => {
            if cancel.load(Ordering::Relaxed) {
                return Err(YtmError::Cancelled);
            }
            if probe_stream_url_status(stream_probe_agent(), &stream.url) == ProbeOutcome::Ready {
                debug!(
                    video_id = %stream.video_id,
                    format_id = %stream.format_id,
                    abr_kbps = stream.abr_kbps,
                    "Resolved YTM stream via direct VISIONOS player"
                );
                Ok(Some(stream))
            } else {
                Ok(None)
            }
        }
    }
}

pub fn parse_ytdlp_json(
    raw_json: &str,
    video_id: &str,
    quality: YtmQuality,
    auth_epoch: u64,
    now: SystemTime,
) -> Result<ResolvedStream, YtmError> {
    parse_ytdlp_json_inner(raw_json, video_id, quality, auth_epoch, now).map(|p| p.stream)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProbeOutcome {
    Ready,
    Forbidden,
    TransportOrOther,
}

pub(crate) fn probe_stream_url_status(agent: &ureq::Agent, url: &str) -> ProbeOutcome {
    let Ok(mut current) = validate_googlevideo_https_url(url) else {
        return ProbeOutcome::TransportOrOther;
    };
    for _ in 0..=MAX_STREAM_REDIRECTS {
        let Ok(resp) = agent.get(&current).header("Range", "bytes=0-0").call() else {
            return ProbeOutcome::TransportOrOther;
        };
        let status = resp.status().as_u16();
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            let Some(loc) = resp.headers().get("location").and_then(|v| v.to_str().ok()) else {
                return ProbeOutcome::TransportOrOther;
            };
            let Some(next) = resolve_redirect_url(&current, loc)
                .and_then(|u| validate_googlevideo_https_url(&u).ok())
            else {
                return ProbeOutcome::TransportOrOther;
            };
            current = next;
            continue;
        }
        return match status {
            200 | 206 => ProbeOutcome::Ready,
            403 => ProbeOutcome::Forbidden,
            _ => ProbeOutcome::TransportOrOther,
        };
    }
    ProbeOutcome::TransportOrOther
}

fn sleep_cancellable(dur: Duration, cancel: &AtomicBool) -> bool {
    let mut remaining = dur;
    while !remaining.is_zero() {
        if cancel.load(Ordering::Relaxed) {
            return false;
        }
        let step = remaining.min(CANCEL_POLL_STEP);
        std::thread::sleep(step);
        remaining = remaining.saturating_sub(step);
    }
    !cancel.load(Ordering::Relaxed)
}

fn wait_until_stream_ready(
    parsed: ParsedResolvedStream,
    cancel: &AtomicBool,
) -> Result<ResolvedStream, YtmError> {
    let agent = stream_probe_agent();
    wait_until_stream_ready_with(
        parsed,
        SystemTime::now(),
        cancel,
        &mut |url| probe_stream_url_status(agent, url),
        &mut sleep_cancellable,
    )
}

fn wait_until_stream_ready_with<P, S>(
    mut parsed: ParsedResolvedStream,
    now: SystemTime,
    cancel: &AtomicBool,
    probe: &mut P,
    sleep: &mut S,
) -> Result<ResolvedStream, YtmError>
where
    P: FnMut(&str) -> ProbeOutcome,
    S: FnMut(Duration, &AtomicBool) -> bool,
{
    if cancel.load(Ordering::Relaxed) {
        return Err(YtmError::Cancelled);
    }

    let wait_hint = parsed
        .available_at
        .and_then(|t| t.duration_since(now).ok())
        .filter(|d| !d.is_zero());

    let started = Instant::now();
    let mut slept = Duration::ZERO;

    let Some(hint) = wait_hint else {
        match probe(&parsed.stream.url) {
            ProbeOutcome::Ready | ProbeOutcome::TransportOrOther => return Ok(parsed.stream),
            ProbeOutcome::Forbidden => {
                if let Some(fb) = parsed.fallback.take()
                    && fb.available_at.is_none_or(|t| t <= now)
                    && probe(&fb.stream.url) == ProbeOutcome::Ready
                {
                    return Ok(fb.stream);
                }
                let mut elapsed = slept.max(started.elapsed());
                while elapsed < UNANNOUNCED_403_WAIT {
                    let step = PROBE_POLL_INTERVAL.min(UNANNOUNCED_403_WAIT - elapsed);
                    if !sleep(step, cancel) {
                        return Err(YtmError::Cancelled);
                    }
                    slept += step;
                    match probe(&parsed.stream.url) {
                        ProbeOutcome::Ready => {
                            debug!(
                                video_id = %parsed.stream.video_id,
                                format_id = %parsed.stream.format_id,
                                "YTM stream became ready"
                            );
                            return Ok(parsed.stream);
                        }
                        ProbeOutcome::TransportOrOther => return Ok(parsed.stream),
                        ProbeOutcome::Forbidden => {
                            elapsed = slept.max(started.elapsed());
                        }
                    }
                }
                if cancel.load(Ordering::Relaxed) {
                    return Err(YtmError::Cancelled);
                }
                return Err(YtmError::Transient(
                    "YouTube stream returned HTTP 403 Forbidden".to_owned(),
                ));
            }
        }
    };

    let capped_hint = hint.min(MAX_AVAILABLE_AT_WAIT);
    let budget = hint
        .saturating_add(AVAILABLE_AT_GRACE)
        .min(MAX_AVAILABLE_AT_WAIT);
    let initial_sleep = capped_hint.min(Duration::from_secs(1));
    if !initial_sleep.is_zero() {
        if !sleep(initial_sleep, cancel) {
            return Err(YtmError::Cancelled);
        }
        slept += initial_sleep;
    }

    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(YtmError::Cancelled);
        }
        match probe(&parsed.stream.url) {
            ProbeOutcome::Ready => {
                debug!(
                    video_id = %parsed.stream.video_id,
                    format_id = %parsed.stream.format_id,
                    "YTM stream became ready"
                );
                return Ok(parsed.stream);
            }
            ProbeOutcome::TransportOrOther => {
                let elapsed = slept.max(started.elapsed());
                if elapsed < capped_hint && !sleep(capped_hint - elapsed, cancel) {
                    return Err(YtmError::Cancelled);
                }
                return Ok(parsed.stream);
            }
            ProbeOutcome::Forbidden => {
                let elapsed = slept.max(started.elapsed());
                if elapsed >= budget {
                    if let Some(fb) = parsed.fallback.take()
                        && probe(&fb.stream.url) == ProbeOutcome::Ready
                    {
                        debug!(
                            video_id = %fb.stream.video_id,
                            format_id = %fb.stream.format_id,
                            "YTM fallback stream ready"
                        );
                        return Ok(fb.stream);
                    }
                    return Err(YtmError::Transient(
                        "YouTube stream remained HTTP 403 Forbidden past available_at".to_owned(),
                    ));
                }
                let step = PROBE_POLL_INTERVAL.min(budget - elapsed);
                if !sleep(step, cancel) {
                    return Err(YtmError::Cancelled);
                }
                slept += step;
            }
        }
    }
}

pub fn classify_ytdlp_stderr(stderr: &str, used_cookies: bool) -> YtmError {
    let lc = stderr.to_ascii_lowercase();

    if lc.contains("temporary failure in name resolution")
        || lc.contains("could not resolve host")
        || lc.contains("failed to resolve")
        || lc.contains("network is unreachable")
        || lc.contains("no route to host")
        || lc.contains("connection refused")
        || lc.contains("name or service not known")
    {
        return YtmError::Offline("Network unreachable while contacting YouTube Music".to_owned());
    }

    // Check deterministic track-specific permanent errors before auth/cookie heuristics
    // ("Sign in to confirm your age", "Private video. Sign in if you've been granted access").
    if lc.contains("video unavailable")
        || lc.contains("private video")
        || lc.contains("this video is not available")
        || lc.contains("not available in your country")
        || lc.contains("members-only")
        || lc.contains("join this channel")
        || lc.contains("sign in to confirm your age")
        || lc.contains("premieres in")
        || lc.contains("this live event will begin")
        || lc.contains("requested format is not available")
    {
        let summary = stderr
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("Video unavailable")
            .trim()
            .to_owned();
        return YtmError::Permanent(summary);
    }

    if lc.contains("sign in to confirm you're not a bot")
        || lc.contains("sign in to confirm you’re not a bot")
        || lc.contains("http error 429")
        || lc.contains("too many requests")
        || lc.contains("timed out")
    {
        return YtmError::Transient(
            "YouTube temporarily rate-limited or challenged stream resolution".to_owned(),
        );
    }

    if used_cookies
        && (lc.contains("cookies are no longer valid")
            || lc.contains("cookies have expired")
            || lc.contains("login required")
            || lc.contains("authentication")
            || lc.contains("http error 401")
            || lc.contains("your session has expired")
            || lc.contains("sign in to view"))
    {
        return YtmError::AuthExpired;
    }

    let detail = stderr
        .lines()
        .rev()
        .find(|l| l.contains("ERROR:") || !l.trim().is_empty())
        .unwrap_or("yt-dlp exited with an error")
        .trim()
        .to_owned();
    YtmError::Transient(detail)
}

fn is_executable_file(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
}

/// Resolves the `yt-dlp` executable: uses `"yt-dlp"` when present on `PATH`, else falls back to
/// common user-local / distro locations missing from minimal GUI `.desktop` session `PATH`s.
pub(crate) fn resolve_ytdlp_program_in(path_env: Option<&OsStr>, home: Option<&Path>) -> OsString {
    if let Some(paths) = path_env {
        for dir in std::env::split_paths(paths) {
            if is_executable_file(&dir.join("yt-dlp")) {
                return OsString::from("yt-dlp");
            }
        }
    }
    let mut candidates: Vec<PathBuf> = Vec::with_capacity(4);
    if let Some(home) = home {
        candidates.push(home.join(".local/bin/yt-dlp"));
        candidates.push(home.join(".nix-profile/bin/yt-dlp"));
    }
    candidates.push(PathBuf::from("/home/linuxbrew/.linuxbrew/bin/yt-dlp"));
    candidates.push(PathBuf::from("/snap/bin/yt-dlp"));
    for cand in candidates {
        if is_executable_file(&cand) {
            return cand.into_os_string();
        }
    }
    OsString::from("yt-dlp")
}

pub(crate) fn ytdlp_program() -> OsString {
    let path_env = std::env::var_os("PATH");
    let home = std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from);
    resolve_ytdlp_program_in(path_env.as_deref(), home.as_deref())
}

fn probe_one(bin: impl AsRef<OsStr>, arg: &str) -> Option<String> {
    let cancel = AtomicBool::new(false);
    let mut cmd = Command::new(bin.as_ref());
    cmd.arg(arg);
    let out = run_command_with_pgid_timeout(&mut cmd, PROBE_TIMEOUT, &cancel).ok()?;
    if out.timed_out || out.cancelled || out.status_code != Some(0) {
        return None;
    }
    let first = out.stdout.lines().next()?.trim();
    if first.is_empty() {
        None
    } else {
        Some(first.to_owned())
    }
}

pub fn check_ytdlp_tools() -> YtmToolStatus {
    let ytdlp_version = probe_one(ytdlp_program(), "--version");
    let js_runtime = [
        ("deno", "--version", "deno"),
        ("node", "--version", "node"),
        ("bun", "--version", "bun"),
    ]
    .into_iter()
    .find_map(|(bin, arg, label)| {
        probe_one(bin, arg).map(|ver| {
            let short = ver.strip_prefix(label).map(str::trim).unwrap_or(&ver);
            format!("{label} {short}")
        })
    });
    YtmToolStatus {
        ytdlp_version,
        js_runtime,
    }
}

#[derive(Debug, Default)]
pub struct StreamUrlCache {
    entries: HashMap<(String, YtmQuality, u64), ResolvedStream>,
}

impl StreamUrlCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(
        &self,
        video_id: &str,
        quality: YtmQuality,
        auth_epoch: u64,
        now: SystemTime,
    ) -> Option<&ResolvedStream> {
        let key = (video_id.to_owned(), quality, auth_epoch);
        let entry = self.entries.get(&key)?;
        (entry.expires_at > now).then_some(entry)
    }

    pub fn insert(&mut self, stream: ResolvedStream) {
        self.retain_unexpired(SystemTime::now());
        let key = (stream.video_id.clone(), stream.quality, stream.auth_epoch);
        self.entries.insert(key, stream);
    }

    pub fn invalidate_video(&mut self, video_id: &str) {
        self.entries.retain(|(vid, _, _), _| vid != video_id);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn retain_unexpired(&mut self, now: SystemTime) {
        self.entries.retain(|_, v| v.expires_at > now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_ytdlp_json_validates_audio_url_and_computes_capped_expiry() {
        let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let exp = 1_700_021_600u64; // +6h
        let json = format!(
            r#"{{
                "id": "dQw4w9WgXcQ",
                "format_id": "251",
                "acodec": "opus",
                "vcodec": "none",
                "abr": 136.4,
                "asr": 48000,
                "duration": 212.5,
                "is_live": false,
                "url": "https://rr2---sn-4g5e6nsz.googlevideo.com/videoplayback?expire={exp}&itag=251"
            }}"#
        );
        let stream = parse_ytdlp_json(&json, "dQw4w9WgXcQ", YtmQuality::High, 3, now).unwrap();
        assert_eq!(stream.format_id, "251");
        assert_eq!(stream.acodec, "opus");
        assert_eq!(stream.abr_kbps, 136);
        assert_eq!(stream.asr_hz, 48000);
        assert_eq!(stream.duration_s, Some(212.5));
        assert_eq!(stream.auth_epoch, 3);
        // Capped at now + 4h rather than expire - 5m (+5h55m).
        assert_eq!(stream.expires_at, now + CACHE_MAX_TTL);

        // Near-term server expiry uses expire - 300s when smaller than 4h.
        let near_exp = 1_700_001_000u64; // +1000s -> safe = +700s
        let near_json = format!(
            r#"{{"vcodec":"none","acodec":"opus","url":"https://rr1.googlevideo.com/vp?expire={near_exp}"}}"#
        );
        let near = parse_ytdlp_json(&near_json, "dQw4w9WgXcQ", YtmQuality::High, 0, now).unwrap();
        assert_eq!(near.expires_at, now + Duration::from_secs(700));
    }

    #[test]
    fn parse_ytdlp_json_rejects_bad_video_id_video_formats_and_hosts() {
        let now = SystemTime::now();
        assert_eq!(
            YtDlpResolver::new()
                .resolve("bad", YtmQuality::High, None, &AtomicBool::new(false))
                .unwrap_err(),
            YtmError::InvalidVideoId
        );
        let non_audio = r#"{"vcodec":"avc1","acodec":"mp4a","url":"https://r1.googlevideo.com/a"}"#;
        assert!(parse_ytdlp_json(non_audio, "dQw4w9WgXcQ", YtmQuality::High, 0, now).is_err());

        let bad_host = r#"{"vcodec":"none","acodec":"opus","url":"https://evil.example.com/a"}"#;
        assert!(parse_ytdlp_json(bad_host, "dQw4w9WgXcQ", YtmQuality::High, 0, now).is_err());

        let live = r#"{"vcodec":"none","acodec":"opus","is_live":true,"url":"https://r1.googlevideo.com/a"}"#;
        assert!(parse_ytdlp_json(live, "dQw4w9WgXcQ", YtmQuality::High, 0, now).unwrap_err().is_permanent());
    }

    #[test]
    fn classify_ytdlp_stderr_distinguishes_auth_offline_permanent_and_transient() {
        assert_eq!(
            classify_ytdlp_stderr("ERROR: [youtube] cookies are no longer valid", true),
            YtmError::AuthExpired
        );
        assert!(
            classify_ytdlp_stderr(
                "ERROR: [youtube] abc: Private video. Sign in if you've been granted access",
                true
            )
            .is_permanent()
        );
        assert!(
            classify_ytdlp_stderr(
                "ERROR: [youtube] abc: Sign in to confirm your age",
                true
            )
            .is_permanent()
        );
        assert!(
            classify_ytdlp_stderr("ERROR: Unable to download webpage: [Errno -3] Temporary failure in name resolution", false)
                .is_offline()
        );
        assert!(
            classify_ytdlp_stderr("ERROR: [youtube] abc: Video unavailable. This video is private", false)
                .is_permanent()
        );
        assert!(
            classify_ytdlp_stderr("ERROR: HTTP Error 429: Too Many Requests", false)
                .is_transient()
        );
    }

    #[test]
    fn stream_url_cache_respects_quality_auth_epoch_and_expiry() {
        let t0 = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let mut cache = StreamUrlCache::new();
        cache.insert(ResolvedStream {
            video_id: "dQw4w9WgXcQ".to_owned(),
            url: "https://r1.googlevideo.com/v".to_owned(),
            format_id: "251".to_owned(),
            acodec: "opus".to_owned(),
            abr_kbps: 140,
            asr_hz: 48000,
            duration_s: Some(212.0),
            quality: YtmQuality::High,
            auth_epoch: 0,
            expires_at: t0 + Duration::from_secs(600),
        });
        assert!(cache.get("dQw4w9WgXcQ", YtmQuality::High, 0, t0 + Duration::from_secs(100)).is_some());
        assert!(cache.get("dQw4w9WgXcQ", YtmQuality::Low, 0, t0 + Duration::from_secs(100)).is_none());
        assert!(cache.get("dQw4w9WgXcQ", YtmQuality::High, 1, t0 + Duration::from_secs(100)).is_none());
        assert!(cache.get("dQw4w9WgXcQ", YtmQuality::High, 0, t0 + Duration::from_secs(600)).is_none());
    }

    #[test]
    fn parse_stream_expiry_supports_path_segment_expire() {
        let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let hls = "https://manifest.googlevideo.com/api/manifest/hls_playlist/expire/1700001000/ei/abc/index.m3u8";
        assert_eq!(parse_stream_expiry(hls, now), now + Duration::from_secs(700));
    }

    #[test]
    fn parse_ytdlp_json_promotes_ready_duplicate_and_rejects_mismatched_candidates() {
        let now_secs = 1_700_000_000u64;
        let now = UNIX_EPOCH + Duration::from_secs(now_secs);
        let future = now_secs + 6;
        let past = now_secs - 2;
        let exp = now_secs + 1_000;
        let json = format!(
            r#"{{
                "id": "dQw4w9WgXcQ",
                "format_id": "251-0",
                "acodec": "opus",
                "vcodec": "none",
                "abr": 130.0,
                "asr": 48000,
                "duration": 212.5,
                "language": "ja",
                "language_preference": 1,
                "available_at": {future},
                "is_live": false,
                "url": "https://rr1.googlevideo.com/videoplayback?itag=251&c=TVHTML5&expire={exp}",
                "formats": [
                    {{
                        "format_id": "251-drc",
                        "protocol": "https",
                        "acodec": "opus",
                        "vcodec": "none",
                        "abr": 130.0,
                        "asr": 48000,
                        "language": "ja",
                        "language_preference": 1,
                        "available_at": {past},
                        "url": "https://rr2.googlevideo.com/videoplayback?itag=251&drc=1&expire={exp}"
                    }},
                    {{
                        "format_id": "251-en",
                        "protocol": "https",
                        "acodec": "opus",
                        "vcodec": "none",
                        "abr": 130.0,
                        "asr": 48000,
                        "language": "en",
                        "language_preference": -1,
                        "available_at": {past},
                        "url": "https://rr3.googlevideo.com/videoplayback?itag=251&lang=en&expire={exp}"
                    }},
                    {{
                        "format_id": "139",
                        "protocol": "https",
                        "acodec": "mp4a.40.5",
                        "vcodec": "none",
                        "abr": 49.0,
                        "asr": 22050,
                        "language": "ja",
                        "language_preference": 1,
                        "available_at": {past},
                        "url": "https://rr4.googlevideo.com/videoplayback?itag=139&expire={exp}"
                    }},
                    {{
                        "format_id": "251-1",
                        "protocol": "https",
                        "acodec": "opus",
                        "vcodec": "none",
                        "abr": 129.6,
                        "asr": 48000,
                        "language": "ja",
                        "language_preference": 1,
                        "available_at": {past},
                        "url": "https://rr5.googlevideo.com/videoplayback?itag=251&c=VISIONOS&expire={exp}"
                    }},
                    {{
                        "format_id": "251-0",
                        "protocol": "https",
                        "acodec": "opus",
                        "vcodec": "none",
                        "abr": 130.0,
                        "asr": 48000,
                        "language": "ja",
                        "language_preference": 1,
                        "available_at": {future},
                        "url": "https://rr1.googlevideo.com/videoplayback?itag=251&c=TVHTML5&expire={exp}"
                    }}
                ]
            }}"#
        );

        let parsed =
            parse_ytdlp_json_inner(&json, "dQw4w9WgXcQ", YtmQuality::High, 0, now).unwrap();
        assert_eq!(parsed.stream.format_id, "251-1");
        assert!(parsed.stream.url.contains("c=VISIONOS"));
        assert_eq!(parsed.stream.duration_s, Some(212.5));
        assert!(parsed.available_at.is_none());
        let fb = parsed.fallback.expect("should keep delayed primary as fallback");
        assert_eq!(fb.stream.format_id, "251-0");
        assert_eq!(fb.available_at, Some(UNIX_EPOCH + Duration::from_secs(future)));

        // If the only other ready format differs in language or is DRC/lower bitrate, keep primary.
        let mismatched_json = format!(
            r#"{{
                "id": "dQw4w9WgXcQ",
                "format_id": "251-0",
                "acodec": "opus",
                "vcodec": "none",
                "abr": 130.0,
                "language": "ja",
                "language_preference": 1,
                "available_at": {future},
                "url": "https://rr1.googlevideo.com/videoplayback?itag=251&expire={exp}",
                "formats": [
                    {{
                        "format_id": "251-drc",
                        "protocol": "https",
                        "acodec": "opus",
                        "vcodec": "none",
                        "abr": 130.0,
                        "language": "ja",
                        "language_preference": 1,
                        "available_at": {past},
                        "url": "https://rr2.googlevideo.com/videoplayback?drc=1"
                    }},
                    {{
                        "format_id": "251-1",
                        "protocol": "https",
                        "acodec": "opus",
                        "vcodec": "none",
                        "abr": 130.0,
                        "language": "en",
                        "language_preference": -1,
                        "available_at": {past},
                        "url": "https://rr3.googlevideo.com/videoplayback?lang=en"
                    }},
                    {{
                        "format_id": "139",
                        "protocol": "https",
                        "acodec": "mp4a.40.5",
                        "vcodec": "none",
                        "abr": 49.0,
                        "language": "ja",
                        "language_preference": 1,
                        "available_at": {past},
                        "url": "https://rr4.googlevideo.com/videoplayback?low=1"
                    }}
                ]
            }}"#
        );
        let kept =
            parse_ytdlp_json_inner(&mismatched_json, "dQw4w9WgXcQ", YtmQuality::High, 0, now)
                .unwrap();
        assert_eq!(kept.stream.format_id, "251-0");
        assert!(kept.fallback.is_none());
    }

    fn make_parsed_stream(
        now: SystemTime,
        available_at: Option<SystemTime>,
        fallback: Option<FallbackStream>,
    ) -> ParsedResolvedStream {
        ParsedResolvedStream {
            stream: ResolvedStream {
                video_id: "dQw4w9WgXcQ".to_owned(),
                url: "https://rr1.googlevideo.com/primary".to_owned(),
                format_id: "251-0".to_owned(),
                acodec: "opus".to_owned(),
                abr_kbps: 130,
                asr_hz: 48000,
                duration_s: Some(212.0),
                quality: YtmQuality::High,
                auth_epoch: 0,
                expires_at: now + Duration::from_secs(600),
            },
            available_at,
            fallback,
        }
    }

    #[test]
    fn wait_until_stream_ready_handles_immediate_delayed_fallback_transport_and_cancel() {
        let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let cancel = AtomicBool::new(false);

        // 1. Immediate ready: 1 probe, 0 sleeps.
        let mut sleeps = Vec::new();
        let mut probes = 0usize;
        let out = wait_until_stream_ready_with(
            make_parsed_stream(now, None, None),
            now,
            &cancel,
            &mut |_| {
                probes += 1;
                ProbeOutcome::Ready
            },
            &mut |d, _| {
                sleeps.push(d);
                true
            },
        )
        .unwrap();
        assert_eq!(out.format_id, "251-0");
        assert_eq!(probes, 1);
        assert!(sleeps.is_empty());

        // 2. Delayed stream flipping Forbidden -> Forbidden -> Ready early (1s + 500ms).
        let mut sleeps = Vec::new();
        let mut seq = [
            ProbeOutcome::Forbidden,
            ProbeOutcome::Forbidden,
            ProbeOutcome::Ready,
        ]
        .into_iter();
        let out = wait_until_stream_ready_with(
            make_parsed_stream(now, Some(now + Duration::from_secs(5)), None),
            now,
            &cancel,
            &mut |_| seq.next().unwrap_or(ProbeOutcome::Ready),
            &mut |d, _| {
                sleeps.push(d);
                true
            },
        )
        .unwrap();
        assert_eq!(out.format_id, "251-0");
        assert_eq!(
            sleeps,
            vec![
                Duration::from_secs(1),
                Duration::from_millis(500),
                Duration::from_millis(500),
            ]
        );

        // 3. Unannounced 403 falling back to ready fallback immediately.
        let mut sleeps = Vec::new();
        let mut fallback_stream = make_parsed_stream(now, None, None).stream;
        fallback_stream.url = "https://rr2.googlevideo.com/fallback".to_owned();
        fallback_stream.format_id = "251-1".to_owned();
        let out = wait_until_stream_ready_with(
            make_parsed_stream(
                now,
                None,
                Some(FallbackStream {
                    stream: fallback_stream,
                    available_at: None,
                }),
            ),
            now,
            &cancel,
            &mut |url| {
                if url.contains("fallback") {
                    ProbeOutcome::Ready
                } else {
                    ProbeOutcome::Forbidden
                }
            },
            &mut |d, _| {
                sleeps.push(d);
                true
            },
        )
        .unwrap();
        assert_eq!(out.format_id, "251-1");
        assert!(sleeps.is_empty());

        // 4. TransportOrOther on delayed stream sleeps remaining capped_hint and returns Ok.
        let mut sleeps = Vec::new();
        let out = wait_until_stream_ready_with(
            make_parsed_stream(now, Some(now + Duration::from_secs(5)), None),
            now,
            &cancel,
            &mut |_| ProbeOutcome::TransportOrOther,
            &mut |d, _| {
                sleeps.push(d);
                true
            },
        )
        .unwrap();
        assert_eq!(out.format_id, "251-0");
        assert_eq!(
            sleeps.iter().copied().sum::<Duration>(),
            Duration::from_secs(5)
        );

        // 5. Persistent Forbidden past deadline returns Err(YtmError::Transient).
        let err = wait_until_stream_ready_with(
            make_parsed_stream(now, Some(now + Duration::from_secs(2)), None),
            now,
            &cancel,
            &mut |_| ProbeOutcome::Forbidden,
            &mut |_, _| true,
        )
        .unwrap_err();
        assert!(err.is_transient());

        // 6. Cancellation mid-wait returns Err(YtmError::Cancelled).
        let cancel_flag = AtomicBool::new(false);
        let err = wait_until_stream_ready_with(
            make_parsed_stream(now, Some(now + Duration::from_secs(5)), None),
            now,
            &cancel_flag,
            &mut |_| ProbeOutcome::Forbidden,
            &mut |_, c| {
                c.store(true, Ordering::Relaxed);
                false
            },
        )
        .unwrap_err();
        assert_eq!(err, YtmError::Cancelled);
    }

    #[test]
    fn parse_direct_player_json_selects_quality_excludes_drc_and_detects_live() {
        let now_secs = 1_700_000_000u64;
        let now = UNIX_EPOCH + Duration::from_secs(now_secs);
        let exp = now_secs + 3600;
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

        let low = match parse_direct_player_json(&json, "dQw4w9WgXcQ", YtmQuality::Low, 1, now) {
            DirectPlayerOutcome::Resolved(s) => s,
            other => panic!("expected Resolved, got {other:?}"),
        };
        assert_eq!(low.format_id, "250");
        assert_eq!(low.acodec, "opus");
        assert_eq!(low.abr_kbps, 68);
        assert_eq!(low.duration_s, Some(240.1));

        let normal = match parse_direct_player_json(&json, "dQw4w9WgXcQ", YtmQuality::Normal, 1, now) {
            DirectPlayerOutcome::Resolved(s) => s,
            other => panic!("expected Resolved, got {other:?}"),
        };
        assert_eq!(normal.format_id, "251");
        assert_eq!(normal.abr_kbps, 134);

        let high = match parse_direct_player_json(&json, "dQw4w9WgXcQ", YtmQuality::High, 1, now) {
            DirectPlayerOutcome::Resolved(s) => s,
            other => panic!("expected Resolved, got {other:?}"),
        };
        // DRC 210k format must be skipped.
        assert_eq!(high.format_id, "251");
        assert_eq!(high.abr_kbps, 134);

        // Live stream detection.
        let live_json = r#"{"playabilityStatus":{"status":"OK"},"videoDetails":{"isLive":true}}"#;
        assert_eq!(
            parse_direct_player_json(live_json, "dQw4w9WgXcQ", YtmQuality::High, 0, now),
            DirectPlayerOutcome::LiveStream
        );

        // Non-OK status falls back.
        let err_json = r#"{"playabilityStatus":{"status":"LOGIN_REQUIRED"}}"#;
        assert_eq!(
            parse_direct_player_json(err_json, "dQw4w9WgXcQ", YtmQuality::High, 0, now),
            DirectPlayerOutcome::Fallback
        );

        // Cipher-only (no `url`) or untrusted host falls back.
        let cipher_json = r#"{
            "playabilityStatus":{"status":"OK"},
            "streamingData":{"adaptiveFormats":[
                {"itag":251,"mimeType":"audio/webm; codecs=\"opus\"","signatureCipher":"s=..."},
                {"itag":140,"mimeType":"audio/mp4; codecs=\"mp4a.40.2\"","url":"https://evil.example.com/a"}
            ]}
        }"#;
        assert_eq!(
            parse_direct_player_json(cipher_json, "dQw4w9WgXcQ", YtmQuality::High, 0, now),
            DirectPlayerOutcome::Fallback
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
        let picked = match parse_direct_player_json(&dubbed_json, "dQw4w9WgXcQ", YtmQuality::High, 0, now) {
            DirectPlayerOutcome::Resolved(s) => s,
            other => panic!("expected Resolved, got {other:?}"),
        };
        assert_eq!(picked.format_id, "140");
        assert!(picked.url.contains("orig=1"));
    }

    #[test]
    #[ignore = "hits live YouTube Music CDN via yt-dlp and spawns mpv"]
    fn live_ytdlp_resolver_and_mpv_play_five_tracks() {
        let resolver = YtDlpResolver::new();
        let cancel = AtomicBool::new(false);
        let vids = [
            "RVFo1gt82yI",
            "H5Qtu8fCycE",
            "dHy-GxIP4IA",
            "7mZlRSAUSsU",
            "hpn6NOCCahA",
        ];
        for vid in vids {
            let t0 = Instant::now();
            let stream = resolver
                .resolve(vid, YtmQuality::High, None, &cancel)
                .unwrap_or_else(|e| panic!("resolve failed for {vid}: {e}"));
            let resolve_ms = t0.elapsed().as_millis();
            let ua_arg = format!("--user-agent={STREAM_PROBE_USER_AGENT}");
            let status = Command::new("mpv")
                .args([
                    "--no-config",
                    "--ytdl=no",
                    "--video=no",
                    "--ao=null",
                    "--end=0.5",
                    "--network-timeout=15",
                    "--stream-lavf-o=reconnect=1,reconnect_streamed=1,reconnect_delay_max=5",
                    &ua_arg,
                    &stream.url,
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .expect("mpv binary runnable");
            eprintln!(
                "LIVE OK {vid}: resolve={resolve_ms}ms fmt={} acodec={} abr={}k asr={}Hz mpv={status}",
                stream.format_id, stream.acodec, stream.abr_kbps, stream.asr_hz
            );
            assert!(status.success(), "mpv failed for {vid}: {status}");
        }
        for q in [YtmQuality::Low, YtmQuality::Normal] {
            let stream = resolver
                .resolve("7mZlRSAUSsU", q, None, &cancel)
                .unwrap_or_else(|e| panic!("resolve {q:?} failed: {e}"));
            eprintln!(
                "LIVE QUALITY {q:?}: fmt={} acodec={} abr={}k",
                stream.format_id, stream.acodec, stream.abr_kbps
            );
        }
    }

    #[test]
    fn resolves_ytdlp_from_path_or_fallback_locations() {
        let root = std::env::temp_dir().join(format!(
            "azurose-ytdlp-resolve-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let path_dir = root.join("bin");
        let home_dir = root.join("home");
        let local_bin = home_dir.join(".local/bin");
        let nix_bin = home_dir.join(".nix-profile/bin");
        std::fs::create_dir_all(&path_dir).unwrap();
        std::fs::create_dir_all(&local_bin).unwrap();
        std::fs::create_dir_all(&nix_bin).unwrap();

        // Non-executable file and directory named `yt-dlp` on PATH are ignored.
        let non_exec_path = path_dir.join("yt-dlp");
        std::fs::write(&non_exec_path, b"#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&non_exec_path, std::fs::Permissions::from_mode(0o644)).unwrap();

        let dir_path = root.join("dir_on_path");
        std::fs::create_dir_all(dir_path.join("yt-dlp")).unwrap();

        let nix_ytdlp = nix_bin.join("yt-dlp");
        std::fs::write(&nix_ytdlp, b"#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&nix_ytdlp, std::fs::Permissions::from_mode(0o755)).unwrap();

        let joined_path = std::env::join_paths([&path_dir, &dir_path]).unwrap();
        assert_eq!(
            resolve_ytdlp_program_in(Some(joined_path.as_os_str()), Some(&home_dir)),
            nix_ytdlp.as_os_str()
        );

        // `~/.local/bin/yt-dlp` takes precedence over `~/.nix-profile/bin/yt-dlp` when not on PATH.
        let local_ytdlp = local_bin.join("yt-dlp");
        std::fs::write(&local_ytdlp, b"#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&local_ytdlp, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(
            resolve_ytdlp_program_in(Some(joined_path.as_os_str()), Some(&home_dir)),
            local_ytdlp.as_os_str()
        );

        // When executable on PATH, returns `"yt-dlp"` directly.
        std::fs::set_permissions(&non_exec_path, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(
            resolve_ytdlp_program_in(Some(joined_path.as_os_str()), Some(&home_dir)),
            OsString::from("yt-dlp")
        );

        let _ = std::fs::remove_dir_all(&root);
    }
}
