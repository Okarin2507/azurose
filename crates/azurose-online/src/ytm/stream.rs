//! Pure-Rust YouTube Music stream resolution.
//!
//! The resolver talks to Innertube `/player` with the client cascade from the Android app
//! (anonymous VISIONOS, then signed-in WEB_REMIX), picks formats with [`super::player`] and
//! executes the vendored yt-dlp EJS `base.js` solver in-process for `signatureCipher` and `n`
//! throttling bypass. No `yt-dlp`, Node.js or other subprocess is launched.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use azurose_core::{YtmQuality, is_valid_video_id};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tracing::{debug, warn};

use crate::innertube_http::{
    INNERTUBE_CONNECT_TIMEOUT, current_client_version, shared_ytm_api_agent,
};

use super::decipher::{self, SignatureCipher};
use super::models::{ResolvedStream, YtmAuthContext, YtmError, YtmToolStatus};
use super::parse::{extract_visitor_id, is_auth_expired_response};
use super::player::{
    self, AudioChoice, Playability, analyze_player_response, parse_expire_unix,
};
use super::solver;

const CACHE_MAX_TTL: Duration = Duration::from_secs(4 * 3600);
const CACHE_DEFAULT_TTL: Duration = Duration::from_secs(2 * 3600);

/// Desktop browser user agent for `music.youtube.com` (WEB_REMIX); matches Android/Kopuz.
const WEB_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0";
const MUSIC_ORIGIN: &str = "https://music.youtube.com";
const FALLBACK_WEB_REMIX_VERSION: &str = "1.20250101.01.00";

const VISIONOS_CLIENT_NAME: &str = "VISIONOS";
const VISIONOS_CLIENT_ID: &str = "101";
const VISIONOS_CLIENT_VERSION: &str = "1.02";
const VISIONOS_UA: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";

const PLAYER_HTTP_TIMEOUT: Duration = Duration::from_secs(20);
/// Innertube JSON answers are a few MB at most; anything bigger is refused (Android limit).
const MAX_PLAYER_BODY_BYTES: u64 = 12 * 1024 * 1024;
const MAX_PLAYER_ERROR_BYTES: u64 = 64 * 1024;
/// Watch pages and `base.js` are ~3 MB; the Android client caps both at 8 MB.
const MAX_PAGE_BYTES: u64 = 8 * 1024 * 1024;
const PLAYER_TTL: Duration = Duration::from_secs(6 * 3600);
/// Persisted preprocessed player TTL: `base.js` revisions stay valid for days, and playback
/// failures / solver errors automatically invalidate the cache and re-fetch fresh.
const DISK_PLAYER_TTL: Duration = Duration::from_secs(7 * 24 * 3600);
const PLAYER_CACHE_FILENAME: &str = "ytm-player-cache.json";
/// Preprocessed `base.js` output from `yt_dlp_ejs` is ~4.5 MB raw (~4.7 MB JSON-escaped);
/// cap at 16 MiB so real player revisions always persist cleanly while still rejecting corrupt files.
const MAX_DISK_CACHE_BYTES: u64 = 16 * 1024 * 1024;
/// Cooldown after a fresh `base.js` fails QuickJS installation/solving so playback falls back
/// immediately instead of burning seconds re-running a broken extraction on every track.
const SOLVER_FAILURE_COOLDOWN: Duration = Duration::from_secs(5 * 60);
const SOLVER_COOLDOWN_SKIP_MSG: &str = "signature solver temporarily skipped after recent failure";
static DISK_CACHE_TMP_SEQ: AtomicU64 = AtomicU64::new(0);
/// Public, universally available video ID used solely to extract the current `base.js` URL when
/// pre-warming the `WEB_REMIX` signature solver in the background.
const WARMUP_WATCH_VIDEO_ID: &str = "jNQXAC9IVRw";
/// After anonymous VISIONOS fails with a bot check / login-required prompt, prefer signed-in
/// WEB_REMIX directly for this window instead of burning ~270 ms on every track.
const VISIONOS_BOT_COOLDOWN: Duration = Duration::from_secs(15 * 60);
const PLAYER_RETRY_DELAY: Duration = Duration::from_millis(250);

static PLAYER_PAGE_AGENT: OnceLock<ureq::Agent> = OnceLock::new();
#[cfg(not(test))]
static PLAYER_PREWARM_AT: Mutex<Option<Instant>> = Mutex::new(None);
#[cfg(not(test))]
const PLAYER_PREWARM_COOLDOWN: Duration = Duration::from_secs(45);

/// Pre-warms pooled TLS sockets for `music.youtube.com` (2 concurrent keep-alive sockets for
/// Search/Library bursts) and `www.youtube.com` (both `player_api_agent` and `player_page_agent`),
/// plus guest `visitor_id`, on a detached background thread. Safe to call repeatedly (cooldown-gated).
/// Returns `true` when the cooldown elapsed and a pre-warm was scheduled.
pub fn prewarm_tls_connections(signed_in: bool) -> bool {
    #[cfg(test)]
    {
        let _ = signed_in;
        false
    }
    #[cfg(not(test))]
    {
        let now = Instant::now();
        let mut guard = PLAYER_PREWARM_AT
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.is_some_and(|at| now.saturating_duration_since(at) < PLAYER_PREWARM_COOLDOWN) {
            return false;
        }
        *guard = Some(now);
        drop(guard);
        let _ = std::thread::Builder::new()
            .name("ytm-tls-prewarm".to_owned())
            .stack_size(YTM_BG_THREAD_STACK_BYTES)
            .spawn(move || {
                let api_agent = player_api_agent();
                let page_agent = player_page_agent();
                std::thread::scope(|scope| {
                    // Two parallel `music.youtube.com` sockets pre-populate the idle pool so
                    // Search/Library bursts reuse warm TLS 1.3 sessions immediately, while also
                    // fetching guest `visitor_id` off the interactive playback critical path.
                    let _ = std::thread::Builder::new()
                        .name("ytm-tls-music-1".to_owned())
                        .stack_size(YTM_BG_THREAD_STACK_BYTES)
                        .spawn_scoped(scope, || {
                            let _ = api_agent
                                .head("https://music.youtube.com/generate_204")
                                .header("User-Agent", WEB_USER_AGENT)
                                .call();
                            if super::visitor::get_guest().is_none() {
                                let cancel = AtomicBool::new(false);
                                let _ = fetch_visitor_id(api_agent, None, &cancel);
                            }
                        });
                    let _ = std::thread::Builder::new()
                        .name("ytm-tls-music-2".to_owned())
                        .stack_size(YTM_BG_THREAD_STACK_BYTES)
                        .spawn_scoped(scope, || {
                            let _ = api_agent
                                .head("https://music.youtube.com/generate_204")
                                .header("User-Agent", WEB_USER_AGENT)
                                .call();
                        });
                    let _ = std::thread::Builder::new()
                        .name("ytm-tls-www-api".to_owned())
                        .stack_size(YTM_BG_THREAD_STACK_BYTES)
                        .spawn_scoped(scope, || {
                            let _ = api_agent
                                .head("https://www.youtube.com/generate_204")
                                .header("User-Agent", VISIONOS_UA)
                                .call();
                        });
                    let _ = std::thread::Builder::new()
                        .name("ytm-tls-www-page".to_owned())
                        .stack_size(YTM_BG_THREAD_STACK_BYTES)
                        .spawn_scoped(scope, || {
                            let _ = page_agent
                                .head("https://www.youtube.com/generate_204")
                                .header("User-Agent", WEB_USER_AGENT)
                                .call();
                        });
                });
            });
        let _ = signed_in;
        true
    }
}

/// Explicit OS stack size for background YTM pre-warm threads (`ureq`/`rustls` + JSON cache
/// deserialization exceed Windows' default 1 MiB thread stack headroom).
#[cfg(not(test))]
const YTM_BG_THREAD_STACK_BYTES: usize = 4 * 1024 * 1024;

/// Pre-warms the shared TLS pool and (when signed in) the embedded JS solver in the background.
pub(crate) fn prewarm_player_connection(signed_in: bool) {
    let triggered = prewarm_tls_connections(signed_in);
    #[cfg(test)]
    let _ = triggered;
    #[cfg(not(test))]
    if triggered && signed_in {
        let _ = std::thread::Builder::new()
            .name("ytm-solver-prewarm".to_owned())
            .stack_size(YTM_BG_THREAD_STACK_BYTES)
            .spawn(move || {
                let cancel = AtomicBool::new(false);
                shared_resolver().warm_player(&cancel);
            });
    }
}

fn build_agent(max_redirects: u32, timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .timeout_connect(Some(INNERTUBE_CONNECT_TIMEOUT))
        .max_idle_connections(16)
        .max_idle_connections_per_host(6)
        .https_only(true)
        .max_redirects(max_redirects)
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        .user_agent(WEB_USER_AGENT)
        .build()
        .new_agent()
}

fn player_api_agent() -> &'static ureq::Agent {
    shared_ytm_api_agent()
}

fn player_page_agent() -> &'static ureq::Agent {
    PLAYER_PAGE_AGENT.get_or_init(|| build_agent(2, PLAYER_HTTP_TIMEOUT))
}

pub trait StreamResolver: Send + Sync {
    fn resolve(
        &self,
        video_id: &str,
        quality: YtmQuality,
        auth: Option<&YtmAuthContext>,
        cancel: &AtomicBool,
    ) -> Result<ResolvedStream, YtmError>;

    /// Like [`Self::resolve`], tuned for a track the user is waiting on: prefers signed-in
    /// `WEB_REMIX` for `High` quality (so the very first track gets Premium 256 kbps instead of
    /// falling down to 128 kbps) while keeping the fast anonymous `VISIONOS` path for `Normal` /
    /// `Low` and Guest requests.
    fn resolve_now(
        &self,
        video_id: &str,
        quality: YtmQuality,
        auth: Option<&YtmAuthContext>,
        cancel: &AtomicBool,
    ) -> Result<ResolvedStream, YtmError> {
        self.resolve(video_id, quality, auth, cancel)
    }

    /// Best-effort background pre-warm of the player `base.js` script and embedded JS solver so
    /// the first signed-in High-quality `WEB_REMIX` resolve starts immediately.
    fn warm_player(&self, _cancel: &AtomicBool) {}

    /// Like [`Self::resolve`], used after a previously resolved stream failed during playback
    /// (for example HTTP 403/410 from `googlevideo.com`). When signed in, prefers the
    /// authenticated `WEB_REMIX` client ahead of anonymous `VISIONOS` at any quality so a
    /// retry does not repeat the rejected anonymous client URL.
    fn resolve_fallback(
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

/// Validate a googlevideo stream URL (delegates to the pure player helper).
pub fn validate_googlevideo_https_url(url: &str) -> Result<String, YtmError> {
    player::validate_googlevideo_https_url(url).map_err(|msg| {
        if msg.starts_with("stream host") {
            YtmError::Permanent(msg)
        } else {
            YtmError::Parse(msg)
        }
    })
}

/// HTTP transport used by [`PureRustResolver`]. Kept behind a trait so unit tests can feed
/// canned `/player` responses, watch pages and `base.js` fixtures without network access.
pub(crate) trait PlayerTransport: Send + Sync {
    fn visionos_player(&self, video_id: &str, cancel: &AtomicBool) -> Result<String, YtmError>;

    fn web_remix_player(
        &self,
        video_id: &str,
        auth: &YtmAuthContext,
        signature_timestamp: u64,
        cancel: &AtomicBool,
    ) -> Result<String, YtmError>;

    fn watch_page(&self, video_id: &str, cancel: &AtomicBool) -> Result<String, YtmError>;

    fn player_js(&self, url: &str, cancel: &AtomicBool) -> Result<String, YtmError>;
}

pub(crate) struct HttpPlayerTransport;

fn read_small_body(
    resp: &mut ureq::http::Response<ureq::Body>,
    limit: u64,
    offline_message: &str,
) -> Result<Vec<u8>, YtmError> {
    resp.body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|err| match err {
            ureq::Error::BodyExceedsLimit(_) => {
                YtmError::Parse("YouTube response exceeded size limit".to_owned())
            }
            _ => YtmError::Offline(offline_message.to_owned()),
        })
}

fn fetch_visitor_id(
    agent: &ureq::Agent,
    auth: Option<&YtmAuthContext>,
    cancel: &AtomicBool,
) -> Option<String> {
    if let Some(vid) = super::visitor::get_for_auth(auth) {
        return Some(vid);
    }
    // Anonymous `/visitor_id` fetched previously is also safe as a fallback for signed-in
    // `WEB_REMIX` before a signed-in Home/Search response has populated the authed slot;
    // conversely, an authed visitor ID is never reused for anonymous `VISIONOS` requests.
    if auth.is_some()
        && let Some(vid) = super::visitor::get_guest()
    {
        return Some(vid);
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
        .header("User-Agent", WEB_USER_AGENT)
        .header("Origin", MUSIC_ORIGIN)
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
        .limit(MAX_PLAYER_BODY_BYTES)
        .read_to_vec()
        .ok()?;
    let val: Value = serde_json::from_slice(&bytes).ok()?;
    let vid = extract_visitor_id(&val, header_visitor.as_deref())?;
    super::visitor::set_guest(vid.clone());
    Some(vid)
}

fn map_player_status(status: u16, bytes: &[u8], signed: bool) -> Result<(), YtmError> {
    match status {
        200 => Ok(()),
        400 => Err(YtmError::Parse(
            "YouTube rejected the player request".to_owned(),
        )),
        401 => Err(YtmError::AuthExpired),
        403 => {
            if signed && is_auth_expired_response(bytes) {
                Err(YtmError::AuthExpired)
            } else {
                Err(YtmError::Permanent("YouTube refused the request".to_owned()))
            }
        }
        404 => Err(YtmError::Permanent(
            "This track is not found or private".to_owned(),
        )),
        429 => Err(YtmError::Transient(
            "YouTube Music is rate limiting requests; try again shortly".to_owned(),
        )),
        _ => Err(YtmError::Offline(
            "YouTube Music is unreachable".to_owned(),
        )),
    }
}

fn decode_player_body(status: u16, bytes: Vec<u8>, signed: bool) -> Result<String, YtmError> {
    map_player_status(status, &bytes, signed)?;
    String::from_utf8(bytes)
        .map_err(|_| YtmError::Parse("YouTube Music returned invalid UTF-8".to_owned()))
}

fn visionos_player_request(
    video_id: &str,
    cancel: &AtomicBool,
) -> Result<String, YtmError> {
    let agent = player_api_agent();
    let visitor = fetch_visitor_id(agent, None, cancel);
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
    if let Some(vid) = visitor.as_deref()
        && let Some(m) = client.as_object_mut()
    {
        m.insert("visitorData".to_owned(), Value::String(vid.to_owned()));
    }
    let payload = serde_json::to_vec(&json!({
        "videoId": video_id,
        "context": { "client": client },
        "contentCheckOk": true,
        "racyCheckOk": true
    }))
    .map_err(|e| YtmError::Parse(format!("player payload encode: {e}")))?;
    let mut req = agent
        .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
        .header("Content-Type", "application/json")
        .header("User-Agent", VISIONOS_UA)
        .header("X-YouTube-Client-Name", VISIONOS_CLIENT_ID)
        .header("X-YouTube-Client-Version", VISIONOS_CLIENT_VERSION);
    if let Some(vid) = visitor.as_deref() {
        req = req.header("X-Goog-Visitor-Id", vid);
    }
    let mut resp = req
        .send(&payload)
        .map_err(|_| YtmError::Offline("YouTube Music is unreachable".to_owned()))?;
    if cancel.load(Ordering::Relaxed) {
        return Err(YtmError::Cancelled);
    }
    let status = resp.status().as_u16();
    let limit = if status == 200 {
        MAX_PLAYER_BODY_BYTES
    } else {
        MAX_PLAYER_ERROR_BYTES
    };
    let bytes = read_small_body(&mut resp, limit, "YouTube Music is unreachable")?;
    decode_player_body(status, bytes, false)
}

fn web_remix_player_request(
    video_id: &str,
    auth: &YtmAuthContext,
    signature_timestamp: u64,
    cancel: &AtomicBool,
) -> Result<String, YtmError> {
    if cancel.load(Ordering::Relaxed) {
        return Err(YtmError::Cancelled);
    }
    let agent = player_api_agent();
    // Avoid blocking interactive signed-in `/player` calls on an extra `/visitor_id`
    // round-trip: reuse any already-cached visitor ID (from Home/Search or a prior `/player`
    // header), and capture the response's `X-Goog-Visitor-Id` header below.
    let visitor = super::visitor::get_for_auth(Some(auth)).or_else(super::visitor::get_guest);
    if cancel.load(Ordering::Relaxed) {
        return Err(YtmError::Cancelled);
    }
    let versions = [current_client_version(1), FALLBACK_WEB_REMIX_VERSION.to_owned()];
    for (idx, version) in versions.iter().enumerate() {
        let mut client = json!({
            "clientName": "WEB_REMIX",
            "clientVersion": version,
            "hl": "en",
            "gl": "US"
        });
        if let Some(vid) = visitor.as_deref()
            && let Some(m) = client.as_object_mut()
        {
            m.insert("visitorData".to_owned(), Value::String(vid.to_owned()));
        }
        let payload = serde_json::to_vec(&json!({
            "videoId": video_id,
            "context": {
                "client": client,
                "user": { "lockedSafetyMode": false }
            },
            "contentCheckOk": true,
            "racyCheckOk": true,
            "playbackContext": {
                "contentPlaybackContext": { "signatureTimestamp": signature_timestamp }
            }
        }))
        .map_err(|e| YtmError::Parse(format!("player payload encode: {e}")))?;
        let origin = MUSIC_ORIGIN;
        let auth_header = auth
            .sapisid
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|sap| super::auth::sapisidhash_header_now(sap, origin));
        let mut req = agent
            .post("https://music.youtube.com/youtubei/v1/player?prettyPrint=false")
            .header("Content-Type", "application/json")
            .header("User-Agent", WEB_USER_AGENT)
            .header("Origin", MUSIC_ORIGIN)
            .header("X-Goog-Api-Format-Version", "1")
            .header("X-YouTube-Client-Name", "67")
            .header("X-YouTube-Client-Version", version)
            .header("Referer", "https://music.youtube.com/")
            .header("Accept-Language", "en-US,en;q=0.9");
        if let Some(vid) = visitor.as_deref() {
            req = req.header("X-Goog-Visitor-Id", vid);
        }
        if let Some(cookie) = auth.cookie_header.as_deref().filter(|s| !s.is_empty()) {
            req = req.header("Cookie", cookie);
        }
        if let Some(authorization) = auth_header.as_deref() {
            req = req.header("Authorization", authorization);
        }
        req = req
            .header("X-Origin", origin)
            .header("X-Goog-AuthUser", auth.auth_user.as_deref().unwrap_or("0"));
        let mut resp = req
            .send(&payload)
            .map_err(|_| YtmError::Offline("YouTube Music is unreachable".to_owned()))?;
        if cancel.load(Ordering::Relaxed) {
            return Err(YtmError::Cancelled);
        }
        let status = resp.status().as_u16();
        let header_visitor = resp
            .headers()
            .get("X-Goog-Visitor-Id")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let limit = if status == 200 {
            MAX_PLAYER_BODY_BYTES
        } else {
            MAX_PLAYER_ERROR_BYTES
        };
        let bytes = read_small_body(&mut resp, limit, "YouTube Music is unreachable")?;
        if status == 400 && idx == 0 {
            continue;
        }
        if status == 200
            && let Some(vid) = header_visitor
        {
            super::visitor::set_for_auth(vid, Some(auth));
        }
        return decode_player_body(status, bytes, true);
    }
    Err(YtmError::Parse(
        "YouTube rejected the player request".to_owned(),
    ))
}

fn retry_player_network<T, F>(cancel: &AtomicBool, label: &str, mut op: F) -> Result<T, YtmError>
where
    F: FnMut() -> Result<T, YtmError>,
{
    match op() {
        Ok(val) => Ok(val),
        Err(YtmError::Offline(msg)) if !cancel.load(Ordering::Relaxed) => {
            debug!(label, error = %msg, "Retrying transient YTM player transport error");
            std::thread::sleep(PLAYER_RETRY_DELAY);
            if cancel.load(Ordering::Relaxed) {
                return Err(YtmError::Cancelled);
            }
            op()
        }
        Err(err) => Err(err),
    }
}

impl PlayerTransport for HttpPlayerTransport {
    fn visionos_player(&self, video_id: &str, cancel: &AtomicBool) -> Result<String, YtmError> {
        retry_player_network(cancel, "visionos_player", || {
            visionos_player_request(video_id, cancel)
        })
    }

    fn web_remix_player(
        &self,
        video_id: &str,
        auth: &YtmAuthContext,
        signature_timestamp: u64,
        cancel: &AtomicBool,
    ) -> Result<String, YtmError> {
        retry_player_network(cancel, "web_remix_player", || {
            web_remix_player_request(video_id, auth, signature_timestamp, cancel)
        })
    }

    fn watch_page(&self, video_id: &str, cancel: &AtomicBool) -> Result<String, YtmError> {
        retry_player_network(cancel, "watch_page", || {
            if cancel.load(Ordering::Relaxed) {
                return Err(YtmError::Cancelled);
            }
            let url = format!("https://www.youtube.com/watch?v={video_id}&bpctr=9999999999");
            let mut resp = player_page_agent()
                .get(&url)
                .header("User-Agent", WEB_USER_AGENT)
                .header("Cookie", "SOCS=CAI")
                .call()
                .map_err(|_| YtmError::Offline("YouTube Music is unreachable".to_owned()))?;
            if cancel.load(Ordering::Relaxed) {
                return Err(YtmError::Cancelled);
            }
            let status = resp.status().as_u16();
            if status != 200 {
                return Err(if status == 429 || status >= 500 {
                    YtmError::Offline("YouTube Music is unreachable".to_owned())
                } else {
                    YtmError::Permanent(format!("watch page HTTP {status}"))
                });
            }
            let bytes = read_small_body(&mut resp, MAX_PAGE_BYTES, "YouTube Music is unreachable")?;
            String::from_utf8(bytes)
                .map_err(|_| YtmError::Parse("watch page is not UTF-8".to_owned()))
        })
    }

    fn player_js(&self, url: &str, cancel: &AtomicBool) -> Result<String, YtmError> {
        if !url.starts_with("https://www.youtube.com/s/player/") {
            return Err(YtmError::Parse("invalid player script URL".to_owned()));
        }
        retry_player_network(cancel, "player_js", || {
            if cancel.load(Ordering::Relaxed) {
                return Err(YtmError::Cancelled);
            }
            let mut resp = player_page_agent()
                .get(url)
                .header("User-Agent", WEB_USER_AGENT)
                .call()
                .map_err(|_| YtmError::Offline("YouTube Music is unreachable".to_owned()))?;
            if cancel.load(Ordering::Relaxed) {
                return Err(YtmError::Cancelled);
            }
            let status = resp.status().as_u16();
            if status != 200 {
                return Err(if status == 429 || status >= 500 {
                    YtmError::Offline("YouTube Music is unreachable".to_owned())
                } else {
                    YtmError::Permanent(format!("player script HTTP {status}"))
                });
            }
            let bytes = read_small_body(&mut resp, MAX_PAGE_BYTES, "YouTube Music is unreachable")?;
            String::from_utf8(bytes)
                .map_err(|_| YtmError::Parse("player script is not UTF-8".to_owned()))
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
struct DiskPlayerCache {
    version: u32,
    url: String,
    id: String,
    sts: u64,
    preprocessed_js: String,
    saved_at_unix: u64,
}

#[derive(Serialize)]
struct DiskPlayerCacheRef<'a> {
    version: u32,
    url: &'a str,
    id: &'a str,
    sts: u64,
    preprocessed_js: &'a str,
    saved_at_unix: u64,
}

fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn default_disk_cache_path() -> Option<PathBuf> {
    #[cfg(test)]
    {
        None
    }
    #[cfg(not(test))]
    {
        Some(azurose_core::CoverPaths::app_dir().join(PLAYER_CACHE_FILENAME))
    }
}

fn load_disk_player_cache(path: &Path) -> Option<CachedPlayer> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > MAX_DISK_CACHE_BYTES {
        warn!(
            bytes = meta.len(),
            limit = MAX_DISK_CACHE_BYTES,
            "Removing oversized YTM disk player cache file"
        );
        let _ = std::fs::remove_file(path);
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let entry: DiskPlayerCache = serde_json::from_slice(&bytes).ok()?;
    if entry.version != decipher::PREPROCESSED_CACHE_VERSION
        || entry.id.is_empty()
        || entry.url.is_empty()
        || entry.preprocessed_js.is_empty()
    {
        return None;
    }
    let age_secs = unix_now_secs().saturating_sub(entry.saved_at_unix);
    if age_secs >= DISK_PLAYER_TTL.as_secs() {
        return None;
    }
    Some(CachedPlayer {
        id: entry.id,
        js: None,
        preprocessed: Some(Arc::from(entry.preprocessed_js)),
        sts: entry.sts,
        url: entry.url,
        fetched_at: Instant::now(),
        from_disk: true,
    })
}

fn save_disk_player_cache(path: &Path, player: &CachedPlayer, preprocessed_js: &str) {
    if preprocessed_js.is_empty() {
        return;
    }
    if preprocessed_js.len() as u64 > MAX_DISK_CACHE_BYTES {
        warn!(
            player_id = %player.id,
            bytes = preprocessed_js.len(),
            limit = MAX_DISK_CACHE_BYTES,
            "Skipping YTM disk player cache save: preprocessed player exceeds size cap"
        );
        return;
    }
    let payload = DiskPlayerCacheRef {
        version: decipher::PREPROCESSED_CACHE_VERSION,
        url: &player.url,
        id: &player.id,
        sts: player.sts,
        preprocessed_js,
        saved_at_unix: unix_now_secs(),
    };
    let Ok(bytes) = serde_json::to_vec(&payload) else {
        return;
    };
    if bytes.len() as u64 > MAX_DISK_CACHE_BYTES {
        warn!(
            player_id = %player.id,
            bytes = bytes.len(),
            limit = MAX_DISK_CACHE_BYTES,
            "Skipping YTM disk player cache save: serialized JSON exceeds size cap"
        );
        return;
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let seq = DISK_CACHE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_extension(format!("json.{}.{seq}.tmp", std::process::id()));
    if std::fs::write(&tmp, &bytes).is_ok() {
        if std::fs::rename(&tmp, path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    } else {
        let _ = std::fs::remove_file(&tmp);
    }
}

#[derive(Clone)]
pub(crate) struct CachedPlayer {
    pub(crate) id: String,
    pub(crate) js: Option<Arc<str>>,
    pub(crate) preprocessed: Option<Arc<str>>,
    pub(crate) sts: u64,
    url: String,
    fetched_at: Instant,
    from_disk: bool,
}

pub(crate) struct PlayerSession {
    cache: Mutex<Option<CachedPlayer>>,
    /// Serializes cold watch-page + `base.js` downloads so a background pre-warm and an
    /// interactive first-track resolve share a single fetch instead of downloading twice.
    fetch_lock: Mutex<()>,
    /// Tracks a `player_id` whose fresh `base.js` recently failed QuickJS extraction/solving
    /// so subsequent tracks skip straight to fallback instead of burning seconds per track.
    failed_solver: Mutex<Option<(String, Instant)>>,
    disk_cache_path: Option<PathBuf>,
    disk_probed: AtomicBool,
    disk_io_lock: Arc<Mutex<()>>,
    disk_epoch: Arc<AtomicU64>,
}

impl PlayerSession {
    pub(crate) fn new() -> Self {
        Self {
            cache: Mutex::new(None),
            fetch_lock: Mutex::new(()),
            failed_solver: Mutex::new(None),
            disk_cache_path: default_disk_cache_path(),
            disk_probed: AtomicBool::new(false),
            disk_io_lock: Arc::new(Mutex::new(())),
            disk_epoch: Arc::new(AtomicU64::new(0)),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_disk_cache(path: PathBuf) -> Self {
        Self {
            cache: Mutex::new(None),
            fetch_lock: Mutex::new(()),
            failed_solver: Mutex::new(None),
            disk_cache_path: Some(path),
            disk_probed: AtomicBool::new(false),
            disk_io_lock: Arc::new(Mutex::new(())),
            disk_epoch: Arc::new(AtomicU64::new(0)),
        }
    }

    pub(crate) fn is_solver_recently_failed(&self, player_id: &str) -> bool {
        let guard = self
            .failed_solver
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard
            .as_ref()
            .is_some_and(|(id, at)| id == player_id && at.elapsed() < SOLVER_FAILURE_COOLDOWN)
    }

    pub(crate) fn check_solver_ready(&self, player: &CachedPlayer) -> Result<(), YtmError> {
        if !player.from_disk && self.is_solver_recently_failed(&player.id) {
            return Err(YtmError::Transient(SOLVER_COOLDOWN_SKIP_MSG.to_owned()));
        }
        Ok(())
    }

    /// If `player_id` previously failed the solver and its cooldown has now expired, clears the
    /// failure record and returns `true` so `player()` evicts the stale broken `base.js` instead
    /// of pinning it for the full 6-hour `PLAYER_TTL`.
    fn take_expired_solver_failure(&self, player_id: &str) -> bool {
        let mut guard = self
            .failed_solver
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard
            .as_ref()
            .is_some_and(|(id, at)| id == player_id && at.elapsed() >= SOLVER_FAILURE_COOLDOWN)
        {
            *guard = None;
            return true;
        }
        false
    }

    fn note_solver_failure(&self, player_id: &str) {
        self.note_solver_failure_at(player_id, Instant::now());
    }

    fn note_solver_failure_at(&self, player_id: &str, at: Instant) {
        let mut guard = self
            .failed_solver
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = Some((player_id.to_owned(), at));
    }

    fn clear_solver_failure(&self) {
        let mut guard = self
            .failed_solver
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = None;
    }

    fn clear_solver_failure_for(&self, player_id: &str) {
        let mut guard = self
            .failed_solver
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.as_ref().is_some_and(|(id, _)| id == player_id) {
            *guard = None;
        }
    }

    fn evict_cached_id(&self, player_id: &str) {
        let mut guard = self
            .cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.as_ref().is_some_and(|p| p.id == player_id) {
            *guard = None;
        }
    }

    fn fresh_cached_player(&self) -> Option<CachedPlayer> {
        let cached = self.cached_if_fresh()?;
        if !cached.from_disk && self.take_expired_solver_failure(&cached.id) {
            self.evict_cached_id(&cached.id);
            return None;
        }
        Some(cached)
    }

    fn cached_if_fresh(&self) -> Option<CachedPlayer> {
        let guard = self
            .cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard
            .as_ref()
            .filter(|p| p.fetched_at.elapsed() < PLAYER_TTL)
            .cloned()
    }

    fn try_load_disk_cache(&self) -> Option<CachedPlayer> {
        if self.disk_probed.swap(true, Ordering::AcqRel) {
            return None;
        }
        let path = self.disk_cache_path.as_deref()?;
        let loaded = load_disk_player_cache(path)?;
        let mut guard = self
            .cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.is_none() {
            *guard = Some(loaded.clone());
        }
        debug!(player_id = %loaded.id, sts = loaded.sts, "Loaded YTM preprocessed player from disk cache");
        Some(loaded)
    }

    pub(crate) fn invalidate(&self) {
        let mut guard = self
            .cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = None;
        drop(guard);
        self.clear_solver_failure();
        self.disk_epoch.fetch_add(1, Ordering::AcqRel);
        if let Some(path) = self.disk_cache_path.as_deref() {
            let _io = self
                .disk_io_lock
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let _ = std::fs::remove_file(path);
        }
    }

    pub(crate) fn invalidate_if_from_disk(&self) {
        let is_disk = {
            let guard = self
                .cache
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard.as_ref().is_some_and(|p| p.from_disk)
        };
        if is_disk {
            self.invalidate();
        }
    }

    fn record_preprocessed(&self, player: &CachedPlayer, preprocessed_js: String) {
        let epoch = self.disk_epoch.load(Ordering::Acquire);
        let pre_arc: Arc<str> = Arc::from(preprocessed_js.as_str());
        let already_stored = {
            let mut guard = self
                .cache
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(cached) = guard.as_mut()
                && cached.id == player.id
            {
                let had = cached.preprocessed.is_some();
                cached.preprocessed = Some(pre_arc);
                had
            } else {
                false
            }
        };
        if !already_stored
            && let Some(path) = self.disk_cache_path.clone()
        {
            #[cfg(test)]
            {
                let _io = self
                    .disk_io_lock
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                if self.disk_epoch.load(Ordering::Acquire) == epoch {
                    save_disk_player_cache(&path, player, &preprocessed_js);
                }
            }
            #[cfg(not(test))]
            {
                // Persist the ~4.7 MB preprocessed player JSON off the interactive resolve critical
                // path so flash I/O never delays time-to-first-audio (especially on mobile).
                let player = player.clone();
                let disk_io_lock = Arc::clone(&self.disk_io_lock);
                let disk_epoch = Arc::clone(&self.disk_epoch);
                let _ = std::thread::Builder::new()
                    .name("ytm-player-cache-save".to_owned())
                    .stack_size(YTM_BG_THREAD_STACK_BYTES)
                    .spawn(move || {
                        let _io = disk_io_lock
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        if disk_epoch.load(Ordering::Acquire) == epoch {
                            save_disk_player_cache(&path, &player, &preprocessed_js);
                        }
                    });
            }
        }
    }

    /// Returns the current `base.js` revision, reusing the disk-cached preprocessed player when
    /// available and otherwise fetching the watch page and script.
    pub(crate) fn player(
        &self,
        transport: &dyn PlayerTransport,
        video_id: &str,
        cancel: &AtomicBool,
    ) -> Result<CachedPlayer, YtmError> {
        if cancel.load(Ordering::Relaxed) {
            return Err(YtmError::Cancelled);
        }
        if let Some(cached) = self.fresh_cached_player() {
            return Ok(cached);
        }
        if let Some(disk) = self.try_load_disk_cache() {
            return Ok(disk);
        }
        let _fetch_guard = self
            .fetch_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if cancel.load(Ordering::Relaxed) {
            return Err(YtmError::Cancelled);
        }
        if let Some(cached) = self.fresh_cached_player() {
            return Ok(cached);
        }
        let watch = transport.watch_page(video_id, cancel)?;
        if cancel.load(Ordering::Relaxed) {
            return Err(YtmError::Cancelled);
        }
        let url = decipher::extract_player_js_url(&watch)
            .ok_or_else(|| YtmError::Parse("No player script in the watch page".to_owned()))?;
        if let Some(cached) = self.same_url_cached(&url) {
            return Ok(cached);
        }
        let js = transport.player_js(&url, cancel)?;
        if cancel.load(Ordering::Relaxed) {
            return Err(YtmError::Cancelled);
        }
        let sts = decipher::extract_signature_timestamp(&js)
            .ok_or_else(|| YtmError::Parse("No signature timestamp in the player script".to_owned()))?;
        let id = decipher::player_id(&js);
        let cached = CachedPlayer {
            id,
            js: Some(Arc::from(js)),
            preprocessed: None,
            sts,
            url,
            fetched_at: Instant::now(),
            from_disk: false,
        };
        let mut guard = self
            .cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = Some(cached.clone());
        Ok(cached)
    }

    fn same_url_cached(&self, url: &str) -> Option<CachedPlayer> {
        let mut guard = self
            .cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let cached = guard.as_mut()?;
        if cached.url != url {
            return None;
        }
        cached.fetched_at = Instant::now();
        Some(cached.clone())
    }

    pub(crate) fn warm_with_player(
        &self,
        player: &CachedPlayer,
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        if !player.from_disk && self.is_solver_recently_failed(&player.id) {
            return Err(SOLVER_COOLDOWN_SKIP_MSG.to_owned());
        }
        let extracted = match solver::warm_player_with_cache(
            &player.id,
            player.js.clone(),
            player.preprocessed.clone(),
            cancel,
        ) {
            Ok(extracted) => {
                self.clear_solver_failure_for(&player.id);
                extracted
            }
            Err(err) => {
                if err != solver::SOLVER_CANCELLED && !cancel.load(Ordering::Relaxed) {
                    warn!(
                        player_id = %player.id,
                        from_disk = player.from_disk,
                        error = %err,
                        "YTM signature solver warm failed"
                    );
                    if !player.from_disk {
                        self.note_solver_failure(&player.id);
                    }
                }
                return Err(err);
            }
        };
        if let Some(pre) = extracted {
            self.record_preprocessed(player, pre);
        }
        Ok(())
    }

    pub(crate) fn solve_with_player(
        &self,
        player: &CachedPlayer,
        cipher: &SignatureCipher,
        cancel: &AtomicBool,
    ) -> Result<String, YtmError> {
        if cancel.load(Ordering::Relaxed) {
            return Err(YtmError::Cancelled);
        }
        self.check_solver_ready(player)?;
        let (solved, extracted) = solver::solve_cipher_with_cache(
            &player.id,
            player.js.clone(),
            player.preprocessed.clone(),
            cipher,
            cancel,
        )
        .map_err(|e| {
            if e == solver::SOLVER_CANCELLED || cancel.load(Ordering::Relaxed) {
                YtmError::Cancelled
            } else {
                warn!(
                    player_id = %player.id,
                    from_disk = player.from_disk,
                    error = %e,
                    "YTM signature solver failed"
                );
                if !player.from_disk {
                    self.note_solver_failure(&player.id);
                }
                YtmError::Transient(format!("signature solver failed: {e}"))
            }
        })?;
        self.clear_solver_failure_for(&player.id);
        if let Some(pre) = extracted {
            self.record_preprocessed(player, pre);
        }
        if cancel.load(Ordering::Relaxed) {
            return Err(YtmError::Cancelled);
        }
        validate_googlevideo_https_url(&solved)
    }

    /// Solve `cipher` after fetching/caching the player script for `video_id`.
    pub(crate) fn solve_cipher(
        &self,
        transport: &dyn PlayerTransport,
        video_id: &str,
        cipher: &SignatureCipher,
        cancel: &AtomicBool,
    ) -> Result<String, YtmError> {
        let player = self.player(transport, video_id, cancel)?;
        match self.solve_with_player(&player, cipher, cancel) {
            Ok(url) => Ok(url),
            Err(YtmError::Cancelled) => Err(YtmError::Cancelled),
            Err(_) if player.from_disk => {
                self.invalidate();
                let fresh = self.player(transport, video_id, cancel)?;
                self.solve_with_player(&fresh, cipher, cancel)
            }
            Err(err) => Err(err),
        }
    }
}

pub(crate) fn playability_error(playability: &Playability) -> Option<YtmError> {
    match playability {
        Playability::Ok => None,
        Playability::Live => Some(YtmError::Permanent(
            "Live streams are not supported".to_owned(),
        )),
        Playability::LoginRequired(reason) => Some(YtmError::Permanent(
            if reason.trim().is_empty() {
                "Sign in to play this track".to_owned()
            } else {
                reason.clone()
            },
        )),
        Playability::BotCheck(reason) => Some(YtmError::Permanent(
            if reason.trim().is_empty() {
                "YouTube asked to confirm you are not a bot; try again later or sign in"
                    .to_owned()
            } else {
                reason.clone()
            },
        )),
        Playability::Unplayable(reason) => Some(YtmError::Permanent(
            if reason.trim().is_empty() {
                "This track is not available".to_owned()
            } else {
                reason.clone()
            },
        )),
        Playability::Error(reason) => Some(YtmError::Permanent(
            if reason.trim().is_empty() {
                "This track is not available".to_owned()
            } else {
                reason.clone()
            },
        )),
    }
}

pub(crate) fn plain_cipher(url: &str) -> SignatureCipher {
    SignatureCipher {
        url: url.to_owned(),
        s: String::new(),
        sp: "sig".to_owned(),
    }
}

pub(crate) fn solve_n_best_effort(
    session: &PlayerSession,
    transport: &dyn PlayerTransport,
    video_id: &str,
    url: &str,
    cancel: &AtomicBool,
) -> Result<String, YtmError> {
    let cipher = plain_cipher(url);
    match session.solve_cipher(transport, video_id, &cipher, cancel) {
        Ok(solved) => Ok(solved),
        Err(YtmError::Cancelled) => Err(YtmError::Cancelled),
        Err(err) => {
            debug!(video_id, error = %err, "YTM n-parameter solve failed; keeping throttled URL");
            Ok(url.to_owned())
        }
    }
}

fn build_resolved_stream(
    video_id: &str,
    url: String,
    audio: &AudioChoice,
    duration_s: Option<f64>,
    quality: YtmQuality,
    auth_epoch: u64,
    now: SystemTime,
) -> ResolvedStream {
    let expires_at = parse_stream_expiry(&url, now);
    ResolvedStream {
        video_id: video_id.to_owned(),
        url,
        format_id: audio.itag.to_string(),
        acodec: audio.codec.clone(),
        abr_kbps: i32::try_from(audio.abr_kbps).unwrap_or(i32::MAX),
        asr_hz: i32::try_from(audio.sample_rate).unwrap_or(i32::MAX),
        duration_s: audio.duration_s.or(duration_s),
        quality,
        auth_epoch,
        expires_at,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ResolvePreference {
    /// Background/pre-resolve: signed-in High tries WEB_REMIX first for Premium.
    Standard,
    /// Interactive resolve: try fast anonymous VISIONOS first.
    Fast,
    /// Playback-failure retry: when signed in, try authenticated WEB_REMIX first at any quality.
    PreferSignedIn,
}

#[derive(Clone)]
pub struct PureRustResolver {
    transport: Arc<dyn PlayerTransport>,
    session: Arc<PlayerSession>,
    visionos_bot_blocked_until: Arc<Mutex<Option<Instant>>>,
}

impl PureRustResolver {
    pub fn new() -> Self {
        Self {
            transport: Arc::new(HttpPlayerTransport),
            session: Arc::new(PlayerSession::new()),
            visionos_bot_blocked_until: Arc::new(Mutex::new(None)),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_transport(transport: Arc<dyn PlayerTransport>) -> Self {
        Self {
            transport,
            session: Arc::new(PlayerSession::new()),
            visionos_bot_blocked_until: Arc::new(Mutex::new(None)),
        }
    }

    pub(crate) fn transport(&self) -> &dyn PlayerTransport {
        self.transport.as_ref()
    }

    pub(crate) fn session(&self) -> &PlayerSession {
        self.session.as_ref()
    }

    pub(crate) fn visionos_recently_bot_blocked(&self) -> bool {
        let guard = self
            .visionos_bot_blocked_until
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        guard.is_some_and(|until| Instant::now() < until)
    }

    pub(crate) fn note_visionos_playability(&self, playability: &Playability) {
        let is_bot_block = match playability {
            Playability::BotCheck(_) => true,
            // Do not match bare "confirm": age checks say "Sign in to confirm your age".
            Playability::LoginRequired(reason) => {
                reason.to_ascii_lowercase().contains("not a bot")
            }
            _ => false,
        };
        if is_bot_block {
            debug!("VISIONOS flagged with bot-check; preferring signed-in WEB_REMIX during cooldown");
            let mut guard = self
                .visionos_bot_blocked_until
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            *guard = Some(Instant::now() + VISIONOS_BOT_COOLDOWN);
        }
    }

    fn resolve_with(
        &self,
        video_id: &str,
        quality: YtmQuality,
        auth: Option<&YtmAuthContext>,
        cancel: &AtomicBool,
        pref: ResolvePreference,
    ) -> Result<ResolvedStream, YtmError> {
        if !is_valid_video_id(video_id) {
            return Err(YtmError::InvalidVideoId);
        }
        if cancel.load(Ordering::Relaxed) {
            return Err(YtmError::Cancelled);
        }
        let signed_in = auth.is_some();
        let remix_first = match pref {
            ResolvePreference::Standard | ResolvePreference::Fast => {
                signed_in && (quality == YtmQuality::High || self.visionos_recently_bot_blocked())
            }
            ResolvePreference::PreferSignedIn => signed_in,
        };
        let use_remix = signed_in;
        let order: &[bool] = match (remix_first, use_remix) {
            (true, _) => &[true, false], // true = Remix path
            (false, true) => &[false, true],
            (false, false) => &[false],
        };
        let mut failure: Option<YtmError> = None;
        for &remix_path in order {
            if cancel.load(Ordering::Relaxed) {
                return Err(YtmError::Cancelled);
            }
            let result = if remix_path {
                match auth {
                    Some(auth_ctx) => self.via_remix(video_id, quality, auth_ctx, cancel),
                    None => Ok(None),
                }
            } else {
                self.via_visionos(video_id, quality, auth, cancel)
            };
            match result {
                Ok(Some(stream)) => {
                    debug!(
                        video_id = %stream.video_id,
                        format_id = %stream.format_id,
                        abr_kbps = stream.abr_kbps,
                        remix = remix_path,
                        "Resolved YTM stream via pure-Rust resolver"
                    );
                    return Ok(stream);
                }
                Ok(None) => {}
                Err(YtmError::Cancelled) => return Err(YtmError::Cancelled),
                Err(err @ YtmError::AuthExpired) => {
                    // Let the engine expire the session and fall back to Guest mode.
                    return Err(err);
                }
                Err(err) => {
                    if remix_path {
                        if matches!(&err, YtmError::Transient(m) if m == SOLVER_COOLDOWN_SKIP_MSG) {
                            debug!(
                                video_id,
                                "Skipping YTM signed-in WEB_REMIX during solver failure cooldown"
                            );
                        } else {
                            warn!(
                                video_id,
                                error = %err,
                                "YTM signed-in WEB_REMIX resolve failed; trying fallback"
                            );
                        }
                    }
                    if failure.is_none()
                        || failure.as_ref().is_some_and(YtmError::is_offline) && !err.is_offline()
                    {
                        failure = Some(err);
                    }
                }
            }
        }
        Err(failure.unwrap_or_else(|| {
            if signed_in {
                YtmError::Permanent("This track is not available".to_owned())
            } else {
                YtmError::Permanent("This track needs a YouTube Music sign-in".to_owned())
            }
        }))
    }

    fn via_visionos(
        &self,
        video_id: &str,
        quality: YtmQuality,
        auth: Option<&YtmAuthContext>,
        cancel: &AtomicBool,
    ) -> Result<Option<ResolvedStream>, YtmError> {
        let raw = self.transport.visionos_player(video_id, cancel)?;
        let analysis = analyze_player_response(&raw, video_id, quality, false);
        self.note_visionos_playability(&analysis.playability);
        if let Some(err) = playability_error(&analysis.playability) {
            return Err(err);
        }
        let Some(audio) = analysis.audio else {
            return Ok(None);
        };
        let Some(raw_url) = audio.url.as_deref() else {
            return Ok(None);
        };
        let mut url = validate_googlevideo_https_url(raw_url)?;
        if audio.needs_n {
            url = solve_n_best_effort(self.session.as_ref(), self.transport.as_ref(), video_id, &url, cancel)?;
        }
        let auth_epoch = auth.map_or(0, |a| a.auth_epoch);
        Ok(Some(build_resolved_stream(
            video_id,
            url,
            &audio,
            analysis.duration_s,
            quality,
            auth_epoch,
            SystemTime::now(),
        )))
    }

    fn via_remix(
        &self,
        video_id: &str,
        quality: YtmQuality,
        auth: &YtmAuthContext,
        cancel: &AtomicBool,
    ) -> Result<Option<ResolvedStream>, YtmError> {
        let player = self
            .session
            .player(self.transport.as_ref(), video_id, cancel)?;
        self.session.check_solver_ready(&player)?;
        match self.via_remix_with_player(&player, video_id, quality, auth, cancel) {
            Ok(res) => Ok(res),
            Err(err @ (YtmError::Cancelled | YtmError::AuthExpired | YtmError::Offline(_))) => {
                Err(err)
            }
            Err(err) if player.from_disk => {
                debug!(
                    video_id,
                    error = %err,
                    "Disk-cached YTM player failed; invalidating and refreshing base.js"
                );
                self.session.invalidate();
                let fresh = self
                    .session
                    .player(self.transport.as_ref(), video_id, cancel)?;
                self.via_remix_with_player(&fresh, video_id, quality, auth, cancel)
            }
            Err(err) => Err(err),
        }
    }

    fn via_remix_with_player(
        &self,
        player: &CachedPlayer,
        video_id: &str,
        quality: YtmQuality,
        auth: &YtmAuthContext,
        cancel: &AtomicBool,
    ) -> Result<Option<ResolvedStream>, YtmError> {
        let raw = self.transport.web_remix_player(
            video_id,
            auth,
            player.sts,
            cancel,
        )?;
        let analysis = analyze_player_response(&raw, video_id, quality, true);
        if let Some(err) = playability_error(&analysis.playability) {
            return Err(err);
        }
        let Some(audio) = analysis.audio else {
            return Ok(None);
        };
        let url = if let Some(cipher) = audio.cipher.as_ref() {
            if cipher.has_signature() || cipher.needs_n() {
                self.session
                    .solve_with_player(player, cipher, cancel)?
            } else {
                validate_googlevideo_https_url(&cipher.url)?
            }
        } else if let Some(url) = audio.url.as_deref() {
            if audio.needs_n {
                let cipher = plain_cipher(url);
                self.session
                    .solve_with_player(player, &cipher, cancel)?
            } else {
                validate_googlevideo_https_url(url)?
            }
        } else {
            return Ok(None);
        };
        Ok(Some(build_resolved_stream(
            video_id,
            url,
            &audio,
            analysis.duration_s,
            quality,
            auth.auth_epoch,
            SystemTime::now(),
        )))
    }
}

impl Default for PureRustResolver {
    fn default() -> Self {
        Self::new()
    }
}

/// Backwards-compatible name used by the engine; resolution is pure Rust now.
pub type YtDlpResolver = PureRustResolver;

impl StreamResolver for PureRustResolver {
    fn resolve(
        &self,
        video_id: &str,
        quality: YtmQuality,
        auth: Option<&YtmAuthContext>,
        cancel: &AtomicBool,
    ) -> Result<ResolvedStream, YtmError> {
        self.resolve_with(video_id, quality, auth, cancel, ResolvePreference::Standard)
    }

    fn resolve_now(
        &self,
        video_id: &str,
        quality: YtmQuality,
        auth: Option<&YtmAuthContext>,
        cancel: &AtomicBool,
    ) -> Result<ResolvedStream, YtmError> {
        self.resolve_with(video_id, quality, auth, cancel, ResolvePreference::Fast)
    }

    fn warm_player(&self, cancel: &AtomicBool) {
        prewarm_tls_connections(true);
        if let Ok(player) = self
            .session
            .player(self.transport.as_ref(), WARMUP_WATCH_VIDEO_ID, cancel)
        {
            match self.session.warm_with_player(&player, cancel) {
                Ok(()) => {
                    debug!(
                        player_id = %player.id,
                        from_disk = player.from_disk,
                        "YTM solver pre-warmed"
                    );
                }
                Err(err) if player.from_disk => {
                    debug!(error = %err, "Disk-cached YTM solver warm failed; refreshing");
                    self.session.invalidate();
                    if let Ok(fresh) = self
                        .session
                        .player(self.transport.as_ref(), WARMUP_WATCH_VIDEO_ID, cancel)
                    {
                        let _ = self.session.warm_with_player(&fresh, cancel);
                    }
                }
                Err(err) => {
                    debug!(error = %err, "YTM solver background pre-warm skipped");
                }
            }
        }
    }

    fn resolve_fallback(
        &self,
        video_id: &str,
        quality: YtmQuality,
        auth: Option<&YtmAuthContext>,
        cancel: &AtomicBool,
    ) -> Result<ResolvedStream, YtmError> {
        self.session.invalidate_if_from_disk();
        self.resolve_with(
            video_id,
            quality,
            auth,
            cancel,
            ResolvePreference::PreferSignedIn,
        )
    }
}

pub fn shared_resolver() -> Arc<PureRustResolver> {
    static SHARED: OnceLock<Arc<PureRustResolver>> = OnceLock::new();
    Arc::clone(SHARED.get_or_init(|| Arc::new(PureRustResolver::new())))
}

pub(crate) fn parse_stream_expiry(url: &str, now: SystemTime) -> SystemTime {
    let max_expiry = now + CACHE_MAX_TTL;
    match parse_expire_unix(url) {
        Some(secs) => {
            let Some(server_exp) = UNIX_EPOCH.checked_add(Duration::from_secs(secs)) else {
                return max_expiry;
            };
            let safe = server_exp
                .checked_sub(Duration::from_secs(300))
                .unwrap_or(now);
            safe.min(max_expiry)
        }
        None => (now + CACHE_DEFAULT_TTL).min(max_expiry),
    }
}

/// Reports the built-in resolver as ready without probing for `yt-dlp` or Node.js.
pub fn check_ytdlp_tools() -> YtmToolStatus {
    YtmToolStatus {
        ytdlp_version: Some("pure-rust".to_owned()),
        js_runtime: Some("embedded".to_owned()),
    }
}

#[derive(Debug, Default)]
pub struct StreamUrlCache {
    entries: HashMap<(String, YtmQuality, u64), ResolvedStream>,
}

impl StreamUrlCache {
    const MAX_ENTRIES: usize = 128;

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
        if !self.entries.contains_key(&key) {
            while self.entries.len() >= Self::MAX_ENTRIES {
                let oldest = self
                    .entries
                    .iter()
                    .min_by_key(|(_, v)| v.expires_at)
                    .map(|(k, _)| k.clone());
                let Some(evict) = oldest else {
                    break;
                };
                self.entries.remove(&evict);
            }
        }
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

pub fn parse_ytdlp_json(
    raw_json: &str,
    video_id: &str,
    quality: YtmQuality,
    auth_epoch: u64,
    now: SystemTime,
) -> Result<ResolvedStream, YtmError> {
    parse_ytdlp_json_inner(raw_json, video_id, quality, auth_epoch, now).map(|p| p.stream)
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

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "linux")]
    use std::ffi::OsString;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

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

    #[test]
    #[ignore = "hits live YouTube Music Innertube / CDN endpoints"]
    fn live_pure_rust_resolver_resolves_tracks() {
        if std::env::var_os("AZUROSE_TEST_NET").is_none() {
            return;
        }
        let resolver = PureRustResolver::new();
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
            eprintln!(
                "LIVE OK {vid}: resolve={}ms fmt={} acodec={} abr={}k asr={}Hz",
                t0.elapsed().as_millis(),
                stream.format_id,
                stream.acodec,
                stream.abr_kbps,
                stream.asr_hz
            );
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
    #[cfg(target_os = "linux")]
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
            crate::ytm::browser::resolve_ytdlp_program_in(Some(joined_path.as_os_str()), Some(&home_dir)),
            nix_ytdlp.as_os_str()
        );

        // `~/.local/bin/yt-dlp` takes precedence over `~/.nix-profile/bin/yt-dlp` when not on PATH.
        let local_ytdlp = local_bin.join("yt-dlp");
        std::fs::write(&local_ytdlp, b"#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&local_ytdlp, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(
            crate::ytm::browser::resolve_ytdlp_program_in(Some(joined_path.as_os_str()), Some(&home_dir)),
            local_ytdlp.as_os_str()
        );

        // When executable on PATH, returns `"yt-dlp"` directly.
        std::fs::set_permissions(&non_exec_path, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(
            crate::ytm::browser::resolve_ytdlp_program_in(Some(joined_path.as_os_str()), Some(&home_dir)),
            OsString::from("yt-dlp")
        );

        let _ = std::fs::remove_dir_all(&root);
    }
    // --- Pure-Rust resolver offline tests (mock transport) ---

    struct MockTransport {
        visionos: Result<String, YtmError>,
        remix: Result<String, YtmError>,
        watch: Result<String, YtmError>,
        js: Result<String, YtmError>,
        calls: Mutex<Vec<String>>,
        remix_sts: Mutex<Option<u64>>,
    }

    impl MockTransport {
        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }

        fn record(&self, name: &str) {
            self.calls.lock().unwrap().push(name.to_owned());
        }
    }

    fn watch_page_html() -> String {
        r#"<html>{"jsUrl":"\/s\/player\/test1234\/player_es6_tcl.vflset\/en_US\/base.js"}</html>"#.to_owned()
    }

    fn test_auth_context(epoch: u64) -> YtmAuthContext {
        YtmAuthContext {
            cookies_file: None,
            cookie_header: Some("SAPISID=test_sap".to_owned()),
            sapisid: Some("test_sap".to_owned()),
            auth_user: Some("0".to_owned()),
            account_hint: Some("Test".to_owned()),
            auth_epoch: epoch,
        }
    }

    fn player_response(formats: serde_json::Value) -> String {
        serde_json::json!({
            "playabilityStatus": {"status": "OK"},
            "videoDetails": {"lengthSeconds": "240"},
            "streamingData": {"adaptiveFormats": formats},
        })
        .to_string()
    }

    fn plain_audio_formats() -> serde_json::Value {
        serde_json::json!([
            {
                "itag": 139,
                "mimeType": "audio/mp4; codecs=\"mp4a.40.5\"",
                "bitrate": 58000,
                "averageBitrate": 49000,
                "audioSampleRate": "22050",
                "approxDurationMs": "240100",
                "url": "https://rr1.googlevideo.com/videoplayback?itag=139&expire=4102444800"
            },
            {
                "itag": 250,
                "mimeType": "audio/webm; codecs=\"opus\"",
                "bitrate": 74000,
                "averageBitrate": 68000,
                "audioSampleRate": "48000",
                "approxDurationMs": "240100",
                "url": "https://rr1.googlevideo.com/videoplayback?itag=250&expire=4102444800"
            },
            {
                "itag": 140,
                "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                "bitrate": 148000,
                "averageBitrate": 130000,
                "audioSampleRate": "44100",
                "approxDurationMs": "240100",
                "url": "https://rr1.googlevideo.com/videoplayback?itag=140&expire=4102444800"
            },
            {
                "itag": 251,
                "mimeType": "audio/webm; codecs=\"opus\"",
                "bitrate": 145000,
                "averageBitrate": 134000,
                "audioSampleRate": "48000",
                "approxDurationMs": "240100",
                "url": "https://rr1.googlevideo.com/videoplayback?itag=251&expire=4102444800"
            },
            {
                "itag": 251,
                "mimeType": "audio/webm; codecs=\"opus\"",
                "bitrate": 220000,
                "averageBitrate": 210000,
                "audioSampleRate": "48000",
                "isDrc": true,
                "url": "https://rr1.googlevideo.com/videoplayback?itag=251&drc=1&expire=4102444800"
            }
        ])
    }

    impl PlayerTransport for MockTransport {
        fn visionos_player(&self, _video_id: &str, _cancel: &AtomicBool) -> Result<String, YtmError> {
            self.record("visionos");
            self.visionos.clone()
        }

        fn web_remix_player(
            &self,
            _video_id: &str,
            _auth: &YtmAuthContext,
            signature_timestamp: u64,
            _cancel: &AtomicBool,
        ) -> Result<String, YtmError> {
            self.record("remix");
            *self.remix_sts.lock().unwrap() = Some(signature_timestamp);
            self.remix.clone()
        }

        fn watch_page(&self, _video_id: &str, _cancel: &AtomicBool) -> Result<String, YtmError> {
            self.record("watch");
            self.watch.clone()
        }

        fn player_js(&self, _url: &str, _cancel: &AtomicBool) -> Result<String, YtmError> {
            self.record("js");
            self.js.clone()
        }
    }

    fn mock_with_solver(mut mock: MockTransport) -> Arc<MockTransport> {
        mock.watch = Ok(watch_page_html());
        mock.js = Ok(crate::ytm::solver::FAKE_PLAYER_JS.to_owned());
        Arc::new(mock)
    }

    #[test]
    fn pure_resolver_selects_visionos_quality_without_web_remix() {
        let raw = player_response(plain_audio_formats());
        let mock = mock_with_solver(MockTransport {
            visionos: Ok(raw),
            remix: Err(YtmError::Transient("should not be called".to_owned())),
            watch: Err(YtmError::Transient("should not be called".to_owned())),
            js: Err(YtmError::Transient("should not be called".to_owned())),
            calls: Mutex::new(Vec::new()),
            remix_sts: Mutex::new(None),
        });
        let resolver = PureRustResolver::with_transport(mock.clone());

        let low = resolver
            .resolve("dQw4w9WgXcQ", YtmQuality::Low, None, &AtomicBool::new(false))
            .unwrap();
        assert_eq!(low.format_id, "250");
        assert_eq!(low.acodec, "opus");
        assert_eq!(low.abr_kbps, 68);
        assert_eq!(low.duration_s, Some(240.1));

        let normal = resolver
            .resolve("dQw4w9WgXcQ", YtmQuality::Normal, None, &AtomicBool::new(false))
            .unwrap();
        assert_eq!(normal.format_id, "251");
        assert_eq!(normal.abr_kbps, 134);

        let high = resolver
            .resolve("dQw4w9WgXcQ", YtmQuality::High, None, &AtomicBool::new(false))
            .unwrap();
        // DRC 210k format must be skipped.
        assert_eq!(high.format_id, "251");
        assert_eq!(high.abr_kbps, 134);

        assert_eq!(mock.calls(), vec!["visionos", "visionos", "visionos"]);
        assert_eq!(
            resolver
                .resolve("bad", YtmQuality::High, None, &AtomicBool::new(false))
                .unwrap_err(),
            YtmError::InvalidVideoId
        );
    }

    #[test]
    fn pure_resolver_solves_n_with_embedded_solver_and_caches_player_js() {
        let raw = player_response(serde_json::json!([{
            "itag": 251,
            "mimeType": "audio/webm; codecs=\"opus\"",
            "averageBitrate": 134000,
            "audioSampleRate": "48000",
            "url": "https://rr1.googlevideo.com/videoplayback?itag=251&n=abc&expire=4102444800"
        }]));
        let mock = mock_with_solver(MockTransport {
            visionos: Ok(raw),
            remix: Err(YtmError::Permanent("unused".to_owned())),
            watch: Err(YtmError::Permanent("unused".to_owned())),
            js: Err(YtmError::Permanent("unused".to_owned())),
            calls: Mutex::new(Vec::new()),
            remix_sts: Mutex::new(None),
        });
        let resolver = PureRustResolver::with_transport(mock.clone());
        let cancel = AtomicBool::new(false);
        let first = resolver
            .resolve("dQw4w9WgXcQ", YtmQuality::High, None, &cancel)
            .unwrap();
        assert!(first.url.contains("n=Tcba"), "{}", first.url);
        assert_eq!(first.format_id, "251");

        let second = resolver
            .resolve("Qp3b-RXtz4w", YtmQuality::High, None, &cancel)
            .unwrap();
        assert!(second.url.contains("n=Tcba"), "{}", second.url);
        let calls = mock.calls();
        assert_eq!(calls.iter().filter(|c| c.as_str() == "watch").count(), 1);
        assert_eq!(calls.iter().filter(|c| c.as_str() == "js").count(), 1);
    }

    #[test]
    fn signed_in_high_uses_web_remix_and_deciphers_cipher() {
        let cipher_url = "https%3A%2F%2Frr1.googlevideo.com%2Fvideoplayback%3Fitag%3D251%26n%3Dabc%26expire%3D4102444800";
        let remix_raw = player_response(serde_json::json!([{
            "itag": 251,
            "mimeType": "audio/webm; codecs=\"opus\"",
            "averageBitrate": 134000,
            "audioSampleRate": "48000",
            "signatureCipher": format!("s=SIG&sp=sig&url={cipher_url}")
        }]));
        let visionos_raw = player_response(plain_audio_formats());
        let mock = mock_with_solver(MockTransport {
            visionos: Ok(visionos_raw),
            remix: Ok(remix_raw.clone()),
            watch: Err(YtmError::Permanent("unused".to_owned())),
            js: Err(YtmError::Permanent("unused".to_owned())),
            calls: Mutex::new(Vec::new()),
            remix_sts: Mutex::new(None),
        });
        let resolver = PureRustResolver::with_transport(mock.clone());
        let auth = test_auth_context(7);
        let cancel = AtomicBool::new(false);
        let stream = resolver
            .resolve("dQw4w9WgXcQ", YtmQuality::High, Some(&auth), &cancel)
            .unwrap();
        assert_eq!(stream.auth_epoch, 7);
        assert_eq!(stream.format_id, "251");
        assert!(stream.url.contains("n=Tcba"), "{}", stream.url);
        assert!(stream.url.ends_with("&sig=SIG-S"), "{}", stream.url);
        assert_eq!(*mock.remix_sts.lock().unwrap(), Some(12345));
        let calls = mock.calls();
        assert!(calls.contains(&"remix".to_owned()));
        assert!(!calls.contains(&"visionos".to_owned()));

        // resolve_now also prefers signed-in WEB_REMIX for High quality so the very first track
        // receives Premium 256 kbps rather than dropping to anonymous 128 kbps; Normal/Low still
        // take the fast anonymous VISIONOS path.
        let high_now = resolver
            .resolve_now("dQw4w9WgXcQ", YtmQuality::High, Some(&auth), &cancel)
            .unwrap();
        assert_eq!(high_now.format_id, "251");

        let fast_mock = mock_with_solver(MockTransport {
            visionos: Ok(player_response(plain_audio_formats())),
            remix: Err(YtmError::Permanent("unused".to_owned())),
            watch: Err(YtmError::Permanent("unused".to_owned())),
            js: Err(YtmError::Permanent("unused".to_owned())),
            calls: Mutex::new(Vec::new()),
            remix_sts: Mutex::new(None),
        });
        let fast_resolver = PureRustResolver::with_transport(fast_mock.clone());
        let fast = fast_resolver
            .resolve_now("dQw4w9WgXcQ", YtmQuality::Normal, Some(&auth), &cancel)
            .unwrap();
        assert_eq!(fast.format_id, "251");
        assert_eq!(fast_mock.calls(), vec!["visionos"]);

        // Background pre-warm fetches base.js once and subsequent WEB_REMIX resolves reuse it
        // without hitting watch/js again.
        let warm_mock = mock_with_solver(MockTransport {
            visionos: Err(YtmError::Permanent("unused".to_owned())),
            remix: Ok(remix_raw),
            watch: Err(YtmError::Permanent("unused".to_owned())),
            js: Err(YtmError::Permanent("unused".to_owned())),
            calls: Mutex::new(Vec::new()),
            remix_sts: Mutex::new(None),
        });
        let warm_resolver = PureRustResolver::with_transport(warm_mock.clone());
        warm_resolver.warm_player(&cancel);
        assert_eq!(warm_mock.calls(), vec!["watch", "js"]);
        let after_warm = warm_resolver
            .resolve_now("dQw4w9WgXcQ", YtmQuality::High, Some(&auth), &cancel)
            .unwrap();
        assert_eq!(after_warm.format_id, "251");
        assert_eq!(warm_mock.calls(), vec!["watch", "js", "remix"]);
    }

    #[test]
    fn signed_in_remix_failure_falls_back_and_auth_expiry_propagates() {
        let auth = test_auth_context(3);
        let cancel = AtomicBool::new(false);
        let visionos_raw = player_response(plain_audio_formats());
        let fallback_mock = mock_with_solver(MockTransport {
            visionos: Ok(visionos_raw),
            remix: Err(YtmError::Transient("remix unavailable".to_owned())),
            watch: Err(YtmError::Permanent("unused".to_owned())),
            js: Err(YtmError::Permanent("unused".to_owned())),
            calls: Mutex::new(Vec::new()),
            remix_sts: Mutex::new(None),
        });
        let resolver = PureRustResolver::with_transport(fallback_mock.clone());
        let stream = resolver
            .resolve("dQw4w9WgXcQ", YtmQuality::High, Some(&auth), &cancel)
            .unwrap();
        assert_eq!(stream.format_id, "251");
        assert!(fallback_mock.calls().contains(&"visionos".to_owned()));
        assert!(fallback_mock.calls().contains(&"remix".to_owned()));

        let expired_mock = mock_with_solver(MockTransport {
            visionos: Ok(player_response(plain_audio_formats())),
            remix: Err(YtmError::AuthExpired),
            watch: Err(YtmError::Permanent("unused".to_owned())),
            js: Err(YtmError::Permanent("unused".to_owned())),
            calls: Mutex::new(Vec::new()),
            remix_sts: Mutex::new(None),
        });
        let resolver = PureRustResolver::with_transport(expired_mock.clone());
        let err = resolver
            .resolve("dQw4w9WgXcQ", YtmQuality::High, Some(&auth), &cancel)
            .unwrap_err();
        assert_eq!(err, YtmError::AuthExpired);
        assert!(!expired_mock.calls().contains(&"visionos".to_owned()));

        // An offline guest failure is reported as Offline; unplayable is Permanent.
        let live_mock = mock_with_solver(MockTransport {
            visionos: Ok(serde_json::json!({
                "playabilityStatus": {"status": "OK"},
                "videoDetails": {"isLive": true}
            })
            .to_string()),
            remix: Err(YtmError::Permanent("unused".to_owned())),
            watch: Err(YtmError::Permanent("unused".to_owned())),
            js: Err(YtmError::Permanent("unused".to_owned())),
            calls: Mutex::new(Vec::new()),
            remix_sts: Mutex::new(None),
        });
        let resolver = PureRustResolver::with_transport(live_mock);
        let err = resolver
            .resolve("dQw4w9WgXcQ", YtmQuality::High, None, &cancel)
            .unwrap_err();
        assert!(err.is_permanent());
    }

    #[test]
    fn resolve_fallback_prefers_signed_in_web_remix_at_any_quality() {
        let cipher_url = "https%3A%2F%2Frr1.googlevideo.com%2Fvideoplayback%3Fitag%3D251%26n%3Dabc%26expire%3D4102444800";
        let remix_raw = player_response(serde_json::json!([{
            "itag": 251,
            "mimeType": "audio/webm; codecs=\"opus\"",
            "averageBitrate": 134000,
            "audioSampleRate": "48000",
            "signatureCipher": format!("s=SIG&sp=sig&url={cipher_url}")
        }]));
        let auth = test_auth_context(9);
        let cancel = AtomicBool::new(false);

        // Normal quality: resolve_now picks anonymous VISIONOS first, while resolve_fallback
        // switches to signed-in WEB_REMIX first so a playback 403 retry does not repeat VISIONOS.
        let mock = mock_with_solver(MockTransport {
            visionos: Ok(player_response(plain_audio_formats())),
            remix: Ok(remix_raw),
            watch: Err(YtmError::Permanent("unused".to_owned())),
            js: Err(YtmError::Permanent("unused".to_owned())),
            calls: Mutex::new(Vec::new()),
            remix_sts: Mutex::new(None),
        });
        let resolver = PureRustResolver::with_transport(mock.clone());
        let stream = resolver
            .resolve_fallback("dQw4w9WgXcQ", YtmQuality::Normal, Some(&auth), &cancel)
            .unwrap();
        assert_eq!(stream.auth_epoch, 9);
        assert!(mock.calls().contains(&"remix".to_owned()));
        assert!(!mock.calls().contains(&"visionos".to_owned()));

        // Signed-out fallback still uses anonymous VISIONOS cleanly.
        let guest_mock = mock_with_solver(MockTransport {
            visionos: Ok(player_response(plain_audio_formats())),
            remix: Err(YtmError::Permanent("unused".to_owned())),
            watch: Err(YtmError::Permanent("unused".to_owned())),
            js: Err(YtmError::Permanent("unused".to_owned())),
            calls: Mutex::new(Vec::new()),
            remix_sts: Mutex::new(None),
        });
        let guest_resolver = PureRustResolver::with_transport(guest_mock.clone());
        let guest = guest_resolver
            .resolve_fallback("dQw4w9WgXcQ", YtmQuality::Normal, None, &cancel)
            .unwrap();
        assert_eq!(guest.format_id, "251");
        assert_eq!(guest_mock.calls(), vec!["visionos"]);
    }

    #[test]
    fn visionos_bot_cooldown_ignores_age_checks_and_activates_on_bot_block() {
        let resolver = PureRustResolver::new();
        assert!(!resolver.visionos_recently_bot_blocked());

        resolver.note_visionos_playability(&Playability::LoginRequired(
            "Sign in to confirm your age".to_owned(),
        ));
        assert!(!resolver.visionos_recently_bot_blocked());

        resolver.note_visionos_playability(&Playability::BotCheck(
            "Sign in to confirm you're not a bot".to_owned(),
        ));
        assert!(resolver.visionos_recently_bot_blocked());
    }

    #[test]
    fn check_ytdlp_tools_reports_ready_without_external_tools() {
        let status = check_ytdlp_tools();
        assert!(status.is_ready());
        assert_eq!(status.ytdlp_version.as_deref(), Some("pure-rust"));
        assert_eq!(status.js_runtime.as_deref(), Some("embedded"));
    }

    #[test]
    fn disk_cached_preprocessed_player_skips_watch_page_and_base_js() {
        let dir = std::env::temp_dir().join(format!(
            "azurose-ytm-player-cache-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let cache_path = dir.join(PLAYER_CACHE_FILENAME);
        let _ = std::fs::remove_file(&cache_path);

        let cipher_url = decipher::pct_encode(
            "https://rr1---sn-a.googlevideo.com/videoplayback?expire=1900000000&itag=774&n=abc",
        );
        let remix_raw = player_response(json!([{
            "itag": 774,
            "mimeType": "audio/webm; codecs=\"opus\"",
            "averageBitrate": 256000,
            "audioSampleRate": "48000",
            "signatureCipher": format!("s=SIG&sp=sig&url={cipher_url}")
        }]));
        let auth = test_auth_context(11);
        let cancel = AtomicBool::new(false);

        // Cold run: fetches watch page + base.js, extracts and persists preprocessed_player.
        let cold_mock = mock_with_solver(MockTransport {
            visionos: Err(YtmError::Permanent("unused".to_owned())),
            remix: Ok(remix_raw.clone()),
            watch: Err(YtmError::Permanent("unused".to_owned())),
            js: Err(YtmError::Permanent("unused".to_owned())),
            calls: Mutex::new(Vec::new()),
            remix_sts: Mutex::new(None),
        });
        let cold = PureRustResolver {
            transport: cold_mock.clone(),
            session: Arc::new(PlayerSession::with_disk_cache(cache_path.clone())),
            visionos_bot_blocked_until: Arc::new(Mutex::new(None)),
        };
        let s1 = cold
            .resolve_now("dQw4w9WgXcQ", YtmQuality::High, Some(&auth), &cancel)
            .expect("cold resolve populates disk cache");
        assert_eq!(s1.format_id, "774");
        assert!(s1.url.contains("n=Tcba") && s1.url.contains("&sig=SIG-S"));
        assert!(cache_path.is_file(), "disk cache must be written");

        // Second "process" (fresh PlayerSession reading the same disk cache): watch_page and
        // player_js are NOT called at all; resolve goes straight to WEB_REMIX + preprocessed JS.
        let warm_mock = Arc::new(MockTransport {
            visionos: Err(YtmError::Permanent("unused".to_owned())),
            remix: Ok(remix_raw),
            watch: Err(YtmError::Permanent("must not fetch watch_page".to_owned())),
            js: Err(YtmError::Permanent("must not fetch base.js".to_owned())),
            calls: Mutex::new(Vec::new()),
            remix_sts: Mutex::new(None),
        });
        let warm = PureRustResolver {
            transport: warm_mock.clone(),
            session: Arc::new(PlayerSession::with_disk_cache(cache_path.clone())),
            visionos_bot_blocked_until: Arc::new(Mutex::new(None)),
        };
        let s2 = warm
            .resolve_now("dQw4w9WgXcQ", YtmQuality::High, Some(&auth), &cancel)
            .expect("warm resolve uses disk cache without watch/js");
        assert_eq!(s2.format_id, "774");
        assert!(s2.url.contains("n=Tcba") && s2.url.contains("&sig=SIG-S"));
        assert_eq!(warm_mock.calls(), vec!["remix"]);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn disk_player_cache_persists_large_preprocessed_player_and_enforces_serialized_cap() {
        let dir = std::env::temp_dir().join(format!(
            "azurose-ytm-large-player-cache-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let cache_path = dir.join(PLAYER_CACHE_FILENAME);
        let _ = std::fs::remove_file(&cache_path);

        let player = CachedPlayer {
            id: "e03ac44d".to_owned(),
            js: None,
            preprocessed: None,
            sts: 20802,
            url: "https://www.youtube.com/s/player/e03ac44d/player_ias.vflset/en_US/base.js"
                .to_owned(),
            fetched_at: Instant::now(),
            from_disk: false,
        };

        // Live preprocessed YouTube base.js is ~4.5 MB raw (~4.7 MB JSON); must persist cleanly.
        let realistic_large_pre = "a".repeat(5 * 1024 * 1024);
        save_disk_player_cache(&cache_path, &player, &realistic_large_pre);
        let loaded = load_disk_player_cache(&cache_path)
            .expect("5 MiB preprocessed player must round-trip through disk cache");
        assert_eq!(loaded.id, player.id);
        assert_eq!(loaded.sts, player.sts);
        assert_eq!(
            loaded.preprocessed.as_deref().map(str::len),
            Some(realistic_large_pre.len())
        );

        // A payload whose JSON-escaped serialization exceeds MAX_DISK_CACHE_BYTES must not be
        // written (prevents writing a file that load_disk_player_cache would immediately reject).
        let _ = std::fs::remove_file(&cache_path);
        let escaping_oversize = "\"".repeat((MAX_DISK_CACHE_BYTES as usize) / 2 + 1024);
        save_disk_player_cache(&cache_path, &player, &escaping_oversize);
        assert!(
            !cache_path.exists(),
            "oversized JSON-escaped cache must not be written"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn solver_failure_cooldown_skips_broken_base_js_and_refreshes_after_expiry() {
        let cipher_url = decipher::pct_encode(
            "https://rr1---sn-a.googlevideo.com/videoplayback?expire=4102444800&itag=774&n=abc",
        );
        let remix_raw = player_response(json!([{
            "itag": 774,
            "mimeType": "audio/webm; codecs=\"opus\"",
            "averageBitrate": 256000,
            "audioSampleRate": "48000",
            "signatureCipher": format!("s=SIG&sp=sig&url={cipher_url}")
        }]));
        let broken_js = "var _yt_player={signatureTimestamp:12345}; (function(){})();";
        let broken_id = decipher::player_id(broken_js);
        let mock = Arc::new(MockTransport {
            visionos: Ok(player_response(plain_audio_formats())),
            remix: Ok(remix_raw),
            watch: Ok(
                r#"<html>"jsUrl":"\/s\/player\/deadbeef\/player_ias.vflset\/en_US\/base.js"</html>"#
                    .to_owned(),
            ),
            js: Ok(broken_js.to_owned()),
            calls: Mutex::new(Vec::new()),
            remix_sts: Mutex::new(None),
        });
        let resolver = PureRustResolver::with_transport(mock.clone());
        let auth = test_auth_context(5);
        let cancel = AtomicBool::new(false);

        // First track: WEB_REMIX hits broken base.js -> solver fails -> falls back to VISIONOS.
        let s1 = resolver
            .resolve_now("dQw4w9WgXcQ", YtmQuality::High, Some(&auth), &cancel)
            .expect("falls back to VISIONOS after solver failure");
        assert_eq!(s1.format_id, "251");
        assert_eq!(mock.calls(), vec!["watch", "js", "remix", "visionos"]);

        // Second track: solver failure cooldown skips WEB_REMIX entirely (no extra `remix` call).
        let s2 = resolver
            .resolve_now("Qp3b-RXtz4w", YtmQuality::High, Some(&auth), &cancel)
            .expect("falls back directly to VISIONOS during solver failure cooldown");
        assert_eq!(s2.format_id, "251");
        assert_eq!(
            mock.calls(),
            vec!["watch", "js", "remix", "visionos", "visionos"]
        );

        // Once the cooldown expires, player() evicts the stale broken base.js and checks watch_page
        // again rather than pinning the broken revision for the full 6-hour PLAYER_TTL.
        if let Some(expired_at) = Instant::now().checked_sub(SOLVER_FAILURE_COOLDOWN) {
            resolver
                .session()
                .note_solver_failure_at(&broken_id, expired_at);
            let _ = resolver
                .resolve_now("jNQXAC9IVRw", YtmQuality::High, Some(&auth), &cancel)
                .expect("falls back again after checking fresh watch page");
            assert_eq!(
                mock.calls(),
                vec![
                    "watch", "js", "remix", "visionos", "visionos", "watch", "js", "remix",
                    "visionos"
                ]
            );
        }

        // Invalidating the session clears the cooldown so a fresh base.js can be retried.
        resolver.session().invalidate();
        assert!(!resolver.session().is_solver_recently_failed(&broken_id));
    }

}
