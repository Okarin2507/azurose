//! Pure-Rust YouTube Music stream resolution.
//!
//! The resolver talks to Innertube `/player` with the client cascade from the Android app
//! (anonymous VISIONOS, then signed-in WEB_REMIX), picks formats with [`super::player`] and
//! executes the vendored yt-dlp EJS `base.js` solver in-process for `signatureCipher` and `n`
//! throttling bypass. No `yt-dlp`, Node.js or other subprocess is launched.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use azurose_core::{YtmQuality, is_valid_video_id};
use serde_json::{Value, json};
use tracing::debug;

use crate::artwork_lookup::normalize::resolve_redirect_url;
use crate::innertube_http::current_client_version;

use super::decipher::{self, SignatureCipher};
use super::models::{ResolvedStream, YtmAuthContext, YtmError, YtmToolStatus};
use super::parse::{extract_visitor_id, is_auth_expired_response};
use super::player::{
    self, AudioChoice, Playability, analyze_player_response, classify_playability, is_live,
    parse_expire_unix,
};
use super::solver;

const CACHE_MAX_TTL: Duration = Duration::from_secs(4 * 3600);
const CACHE_DEFAULT_TTL: Duration = Duration::from_secs(2 * 3600);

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
const PLAYER_TTL: Duration = Duration::from_secs(60 * 60);
const VISITOR_TTL: Duration = Duration::from_secs(30 * 60);

static STREAM_PROBE_AGENT: OnceLock<ureq::Agent> = OnceLock::new();
static PLAYER_API_AGENT: OnceLock<ureq::Agent> = OnceLock::new();
static PLAYER_PAGE_AGENT: OnceLock<ureq::Agent> = OnceLock::new();
static VISITOR_CACHE: Mutex<Option<(String, Instant)>> = Mutex::new(None);

fn build_agent(max_redirects: u32, timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .https_only(true)
        .max_redirects(max_redirects)
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        .user_agent(WEB_USER_AGENT)
        .build()
        .new_agent()
}

fn player_api_agent() -> &'static ureq::Agent {
    PLAYER_API_AGENT.get_or_init(|| build_agent(0, PLAYER_HTTP_TIMEOUT))
}

fn player_page_agent() -> &'static ureq::Agent {
    PLAYER_PAGE_AGENT.get_or_init(|| build_agent(2, PLAYER_HTTP_TIMEOUT))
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

pub trait StreamResolver: Send + Sync {
    fn resolve(
        &self,
        video_id: &str,
        quality: YtmQuality,
        auth: Option<&YtmAuthContext>,
        cancel: &AtomicBool,
    ) -> Result<ResolvedStream, YtmError>;

    /// Like [`Self::resolve`], tuned for a track the user is waiting on: prefers the fast
    /// anonymous VISIONOS path even for a signed-in High-quality request. Background
    /// pre-resolves keep using [`Self::resolve`], so Premium quality still reaches the next
    /// tracks.
    fn resolve_now(
        &self,
        video_id: &str,
        quality: YtmQuality,
        auth: Option<&YtmAuthContext>,
        cancel: &AtomicBool,
    ) -> Result<ResolvedStream, YtmError> {
        self.resolve(video_id, quality, auth, cancel)
    }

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
        .map_err(|_| YtmError::Offline(offline_message.to_owned()))
}

fn fetch_visitor_id(agent: &ureq::Agent, cancel: &AtomicBool) -> Option<String> {
    if let Ok(guard) = VISITOR_CACHE.lock()
        && let Some((vid, at)) = guard.as_ref()
        && at.elapsed() < VISITOR_TTL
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
    if let Ok(mut guard) = VISITOR_CACHE.lock() {
        *guard = Some((vid.clone(), Instant::now()));
    }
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
    let visitor = fetch_visitor_id(agent, cancel);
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
    let visitor = fetch_visitor_id(agent, cancel);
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
        let limit = if status == 200 {
            MAX_PLAYER_BODY_BYTES
        } else {
            MAX_PLAYER_ERROR_BYTES
        };
        let bytes = read_small_body(&mut resp, limit, "YouTube Music is unreachable")?;
        if status == 400 && idx == 0 {
            continue;
        }
        return decode_player_body(status, bytes, true);
    }
    Err(YtmError::Parse(
        "YouTube rejected the player request".to_owned(),
    ))
}

impl PlayerTransport for HttpPlayerTransport {
    fn visionos_player(&self, video_id: &str, cancel: &AtomicBool) -> Result<String, YtmError> {
        visionos_player_request(video_id, cancel)
    }

    fn web_remix_player(
        &self,
        video_id: &str,
        auth: &YtmAuthContext,
        signature_timestamp: u64,
        cancel: &AtomicBool,
    ) -> Result<String, YtmError> {
        web_remix_player_request(video_id, auth, signature_timestamp, cancel)
    }

    fn watch_page(&self, video_id: &str, cancel: &AtomicBool) -> Result<String, YtmError> {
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
        if resp.status().as_u16() != 200 {
            return Err(YtmError::Offline("YouTube Music is unreachable".to_owned()));
        }
        let bytes = read_small_body(&mut resp, MAX_PAGE_BYTES, "YouTube Music is unreachable")?;
        String::from_utf8(bytes)
            .map_err(|_| YtmError::Parse("watch page is not UTF-8".to_owned()))
    }

    fn player_js(&self, url: &str, cancel: &AtomicBool) -> Result<String, YtmError> {
        if !url.starts_with("https://www.youtube.com/s/player/") {
            return Err(YtmError::Parse("invalid player script URL".to_owned()));
        }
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
        if resp.status().as_u16() != 200 {
            return Err(YtmError::Offline("YouTube Music is unreachable".to_owned()));
        }
        let bytes = read_small_body(&mut resp, MAX_PAGE_BYTES, "YouTube Music is unreachable")?;
        String::from_utf8(bytes)
            .map_err(|_| YtmError::Parse("player script is not UTF-8".to_owned()))
    }
}

#[derive(Clone)]
pub(crate) struct CachedPlayer {
    pub(crate) id: String,
    pub(crate) js: Arc<str>,
    pub(crate) sts: u64,
    url: String,
    fetched_at: Instant,
}

pub(crate) struct PlayerSession {
    cache: Mutex<Option<CachedPlayer>>,
}

impl PlayerSession {
    pub(crate) fn new() -> Self {
        Self {
            cache: Mutex::new(None),
        }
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

    /// Returns the current `base.js` revision, fetching the watch page and script when stale.
    pub(crate) fn player(
        &self,
        transport: &dyn PlayerTransport,
        video_id: &str,
        cancel: &AtomicBool,
    ) -> Result<CachedPlayer, YtmError> {
        if cancel.load(Ordering::Relaxed) {
            return Err(YtmError::Cancelled);
        }
        if let Some(cached) = self.cached_if_fresh() {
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
            js: Arc::from(js),
            sts,
            url,
            fetched_at: Instant::now(),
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

    pub(crate) fn solve_with_player(
        &self,
        player: &CachedPlayer,
        cipher: &SignatureCipher,
        cancel: &AtomicBool,
    ) -> Result<String, YtmError> {
        if cancel.load(Ordering::Relaxed) {
            return Err(YtmError::Cancelled);
        }
        let solved = solver::solve_cipher(&player.id, Arc::clone(&player.js), cipher, cancel)
            .map_err(|e| {
                if e == solver::SOLVER_CANCELLED || cancel.load(Ordering::Relaxed) {
                    YtmError::Cancelled
                } else {
                    YtmError::Transient(format!("signature solver failed: {e}"))
                }
            })?;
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
        self.solve_with_player(&player, cipher, cancel)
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
}

impl PureRustResolver {
    pub fn new() -> Self {
        Self {
            transport: Arc::new(HttpPlayerTransport),
            session: Arc::new(PlayerSession::new()),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_transport(transport: Arc<dyn PlayerTransport>) -> Self {
        Self {
            transport,
            session: Arc::new(PlayerSession::new()),
        }
    }

    pub(crate) fn transport(&self) -> &dyn PlayerTransport {
        self.transport.as_ref()
    }

    pub(crate) fn session(&self) -> &PlayerSession {
        self.session.as_ref()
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
            ResolvePreference::Standard => signed_in && quality == YtmQuality::High,
            ResolvePreference::Fast => false,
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
                    .solve_with_player(&player, cipher, cancel)?
            } else {
                validate_googlevideo_https_url(&cipher.url)?
            }
        } else if let Some(url) = audio.url.as_deref() {
            if audio.needs_n {
                let cipher = plain_cipher(url);
                self.session
                    .solve_with_player(&player, &cipher, cancel)?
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

    fn resolve_fallback(
        &self,
        video_id: &str,
        quality: YtmQuality,
        auth: Option<&YtmAuthContext>,
        cancel: &AtomicBool,
    ) -> Result<ResolvedStream, YtmError> {
        self.resolve_with(
            video_id,
            quality,
            auth,
            cancel,
            ResolvePreference::PreferSignedIn,
        )
    }
}

pub(crate) fn shared_resolver() -> &'static PureRustResolver {
    static SHARED: OnceLock<PureRustResolver> = OnceLock::new();
    SHARED.get_or_init(PureRustResolver::new)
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

#[allow(dead_code)]
#[derive(Debug, PartialEq)]
pub(crate) enum DirectPlayerOutcome {
    Resolved(ResolvedStream),
    LiveStream,
    Fallback,
}

#[allow(dead_code)]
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
    if is_live(&root) {
        return DirectPlayerOutcome::LiveStream;
    }
    if !classify_playability(&root).is_ok() {
        return DirectPlayerOutcome::Fallback;
    }
    let analysis = analyze_player_response(raw_json, video_id, quality, false);
    let Some(audio) = analysis.audio else {
        return DirectPlayerOutcome::Fallback;
    };
    let Some(url) = audio.url.as_deref() else {
        return DirectPlayerOutcome::Fallback;
    };
    let Ok(url) = validate_googlevideo_https_url(url) else {
        return DirectPlayerOutcome::Fallback;
    };
    DirectPlayerOutcome::Resolved(build_resolved_stream(
        video_id,
        url,
        &audio,
        analysis.duration_s,
        quality,
        auth_epoch,
        now,
    ))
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

#[allow(dead_code)]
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

#[allow(dead_code)]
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

#[allow(dead_code)]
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

#[allow(dead_code)]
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
            remix: Ok(remix_raw),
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

        // resolve_now prefers the fast anonymous path for signed-in High.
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
            .resolve_now("dQw4w9WgXcQ", YtmQuality::High, Some(&auth), &cancel)
            .unwrap();
        assert_eq!(fast.format_id, "251");
        assert_eq!(fast_mock.calls(), vec!["visionos"]);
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
    fn check_ytdlp_tools_reports_ready_without_external_tools() {
        let status = check_ytdlp_tools();
        assert!(status.is_ready());
        assert_eq!(status.ytdlp_version.as_deref(), Some("pure-rust"));
        assert_eq!(status.js_runtime.as_deref(), Some("embedded"));
    }

}
