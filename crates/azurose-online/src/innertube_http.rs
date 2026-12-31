//! Shared Innertube HTTP client helper used by both public playlist imports (ungated) and
//! YouTube Music discovery/playback (`ytm` feature).

#[cfg(feature = "ytm")]
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use thiserror::Error;
use tracing::debug;

pub(crate) const INNERTUBE_TIMEOUT: Duration = Duration::from_secs(15);
pub(crate) const INNERTUBE_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const INNERTUBE_RETRY_BACKOFF_MS: [u64; 2] = [200, 500];
pub(crate) const MAX_INNERTUBE_BODY_BYTES: u64 = 8 * 1024 * 1024;
const MAX_ERR_BODY_BYTES: u64 = 64 * 1024;
pub(crate) const INNERTUBE_BROWSER_UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const FALLBACK_WEB_REMIX_VERSION: &str = "1.20250101.01.00";
const FALLBACK_WEB_VERSION: &str = "2.20250101.01.00";

#[cfg(feature = "ytm")]
static SHARED_YTM_API_AGENT: OnceLock<ureq::Agent> = OnceLock::new();

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub(crate) enum InnertubeHttpError {
    #[error("authentication expired or rejected")]
    AuthExpired,
    #[error("resource not found or private")]
    NotFoundOrPrivate,
    #[error("rate limited by YouTube (HTTP 429)")]
    RateLimited,
    #[error("network or server error")]
    Network,
    #[error("failed to parse Innertube JSON")]
    Parse,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct InnertubeAuthHeaders<'a> {
    pub cookie: Option<&'a str>,
    pub authorization: Option<&'a str>,
    pub origin: Option<&'a str>,
    pub auth_user: Option<&'a str>,
}

pub(crate) struct InnertubeResponse {
    pub body: Value,
    pub visitor_id: Option<String>,
}

pub(crate) fn build_innertube_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(INNERTUBE_TIMEOUT))
        .timeout_connect(Some(INNERTUBE_CONNECT_TIMEOUT))
        .max_idle_connections(16)
        .max_idle_connections_per_host(6)
        .https_only(true)
        .max_redirects(3)
        .http_status_as_error(false)
        .user_agent(INNERTUBE_BROWSER_UA)
        .build()
        .new_agent()
}

/// Shared pooled agent for `music.youtube.com` / `www.youtube.com` Innertube API endpoints
/// (`browse`, `search`, `next`, `like`, `player`). Sharing one connection pool across discovery
/// and playback lets tapping a track reuse the warm TLS 1.3 socket established by browsing
/// instead of paying a fresh DNS + TCP + TLS handshake on every first tap.
#[cfg(feature = "ytm")]
pub(crate) fn shared_ytm_api_agent() -> &'static ureq::Agent {
    SHARED_YTM_API_AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .timeout_connect(Some(INNERTUBE_CONNECT_TIMEOUT))
            .max_idle_connections(16)
            .max_idle_connections_per_host(6)
            .https_only(true)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .user_agent(INNERTUBE_BROWSER_UA)
            .build()
            .new_agent()
    })
}

/// Computes a dynamic `1.YYYYMMDD.01.00` (or `2.YYYYMMDD.01.00` for `WEB`) clientVersion from the
/// current UTC date so requests never rely on a hardcoded multi-year-old version string.
pub(crate) fn current_client_version(major: u8) -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1_765_000_000, |d| d.as_secs() as i64);
    let (year, month, day) = civil_from_days(secs.div_euclid(86_400));
    format!("{major}.{year:04}{month:02}{day:02}.01.00")
}

/// Howard Hinnant's civil-from-days algorithm (UTC date without a date crate).
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

pub fn extract_visitor_id(body: &Value, header_visitor: Option<&str>) -> Option<String> {
    if let Some(v) = header_visitor.map(str::trim).filter(|s| !s.is_empty()) {
        return Some(v.to_owned());
    }
    body.pointer("/responseContext/visitorData")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn fallback_client_version(client_name: &str) -> &'static str {
    if client_name == "WEB_REMIX" {
        FALLBACK_WEB_REMIX_VERSION
    } else {
        FALLBACK_WEB_VERSION
    }
}

pub fn is_auth_expired_403(bytes: &[u8]) -> bool {
    let Ok(val) = serde_json::from_slice::<Value>(bytes) else {
        return false;
    };
    if val
        .pointer("/error/status")
        .and_then(Value::as_str)
        .is_some_and(|s| s.eq_ignore_ascii_case("UNAUTHENTICATED"))
    {
        return true;
    }
    let msg = val
        .pointer("/error/message")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    msg.contains("unauthenticated")
        || msg.contains("invalid authentication")
        || msg.contains("credentials")
        || msg.contains("cookie")
        || msg.contains("sapisid")
        || msg.contains("login required")
        || msg.contains("session expired")
}

#[allow(clippy::too_many_arguments)]
fn send_innertube_once(
    agent: &ureq::Agent,
    host: &str,
    url: &str,
    client_name: &str,
    client_version: &str,
    visitor_id: Option<&str>,
    auth: Option<&InnertubeAuthHeaders<'_>>,
    extra: &Value,
) -> Result<InnertubeResponse, (u16, InnertubeHttpError)> {
    let mut client_obj = json!({
        "clientName": client_name,
        "clientVersion": client_version,
        "hl": "en",
        "gl": "US"
    });
    if let Some(vid) = visitor_id.filter(|s| !s.trim().is_empty())
        && let Some(m) = client_obj.as_object_mut()
    {
        m.insert("visitorData".to_owned(), Value::String(vid.to_owned()));
    }

    let mut body = json!({
        "context": {
            "client": client_obj
        }
    });
    if let (Some(dst), Some(src)) = (body.as_object_mut(), extra.as_object()) {
        for (k, v) in src {
            dst.insert(k.clone(), v.clone());
        }
    }

    let payload = serde_json::to_vec(&body).map_err(|_| (0, InnertubeHttpError::Parse))?;
    let origin = auth
        .and_then(|a| a.origin)
        .map(str::to_owned)
        .unwrap_or_else(|| format!("https://{host}"));
    let mut req = agent
        .post(url)
        .header("Content-Type", "application/json")
        .header("Origin", &origin)
        .header("Referer", &format!("https://{host}/"))
        .header("Accept-Language", "en-US,en;q=0.9");
    if let Some(vid) = visitor_id.filter(|s| !s.trim().is_empty()) {
        req = req.header("X-Goog-Visitor-Id", vid);
    }
    let has_auth = auth.is_some_and(|a| a.cookie.is_some() || a.authorization.is_some());
    if let Some(a) = auth {
        if let Some(cookie) = a.cookie {
            req = req.header("Cookie", cookie);
        }
        if let Some(authorization) = a.authorization {
            req = req.header("Authorization", authorization);
        }
        if let Some(x_origin) = a.origin {
            req = req.header("X-Origin", x_origin);
        }
        if let Some(auth_user) = a.auth_user {
            req = req.header("X-Goog-AuthUser", auth_user);
        }
    }

    let mut resp = req.send(&payload).map_err(|err| {
        debug!(url, error = %err, "Innertube HTTP transport error");
        (0, InnertubeHttpError::Network)
    })?;
    let status = resp.status().as_u16();
    match status {
        200 => {}
        400 => {
            debug!(url, client_version, "Innertube HTTP 400");
            return Err((400, InnertubeHttpError::Parse));
        }
        401 => return Err((401, InnertubeHttpError::AuthExpired)),
        403 => {
            if has_auth {
                let err_bytes = resp
                    .body_mut()
                    .with_config()
                    .limit(MAX_ERR_BODY_BYTES)
                    .read_to_vec()
                    .unwrap_or_default();
                if is_auth_expired_403(&err_bytes) {
                    return Err((403, InnertubeHttpError::AuthExpired));
                }
            }
            debug!(url, "Innertube HTTP 403");
            return Err((403, InnertubeHttpError::NotFoundOrPrivate));
        }
        404 => return Err((404, InnertubeHttpError::NotFoundOrPrivate)),
        429 => {
            debug!(url, "Innertube HTTP 429 rate limited");
            return Err((429, InnertubeHttpError::RateLimited));
        }
        _ => {
            debug!(url, status, "Innertube HTTP unexpected status");
            return Err((status, InnertubeHttpError::Network));
        }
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
        .map_err(|err| {
            debug!(url, error = %err, "Innertube body read failed");
            match err {
                ureq::Error::BodyExceedsLimit(_) => (200, InnertubeHttpError::Parse),
                _ => (200, InnertubeHttpError::Network),
            }
        })?;
    let parsed: Value = serde_json::from_slice(&bytes).map_err(|_| (200, InnertubeHttpError::Parse))?;
    let visitor = extract_visitor_id(&parsed, header_visitor.as_deref());
    Ok(InnertubeResponse {
        body: parsed,
        visitor_id: visitor,
    })
}

#[allow(clippy::too_many_arguments)]
fn send_innertube_with_retry(
    agent: &ureq::Agent,
    host: &str,
    url: &str,
    client_name: &str,
    client_version: &str,
    visitor_id: Option<&str>,
    auth: Option<&InnertubeAuthHeaders<'_>>,
    extra: &Value,
) -> Result<InnertubeResponse, (u16, InnertubeHttpError)> {
    let mut attempt = 0usize;
    loop {
        match send_innertube_once(
            agent,
            host,
            url,
            client_name,
            client_version,
            visitor_id,
            auth,
            extra,
        ) {
            Ok(ok) => return Ok(ok),
            Err((status, InnertubeHttpError::Network))
                if attempt < INNERTUBE_RETRY_BACKOFF_MS.len()
                    && (status == 0 || status == 200 || status >= 500) =>
            {
                let delay = INNERTUBE_RETRY_BACKOFF_MS[attempt];
                attempt += 1;
                debug!(
                    url,
                    status,
                    attempt,
                    delay_ms = delay,
                    "Retrying transient Innertube network error"
                );
                std::thread::sleep(Duration::from_millis(delay));
            }
            Err(err) => return Err(err),
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn post_innertube_request(
    agent: &ureq::Agent,
    host: &str,
    endpoint: &str,
    client_name: &str,
    client_version: &str,
    visitor_id: Option<&str>,
    auth: Option<&InnertubeAuthHeaders<'_>>,
    extra: Value,
) -> Result<InnertubeResponse, InnertubeHttpError> {
    let endpoint = endpoint.trim_start_matches('/');
    let url = format!("https://{host}/youtubei/v1/{endpoint}?prettyPrint=false");

    match send_innertube_with_retry(
        agent,
        host,
        &url,
        client_name,
        client_version,
        visitor_id,
        auth,
        &extra,
    ) {
        Ok(ok) => Ok(ok),
        Err((400, _)) => {
            let fallback = fallback_client_version(client_name);
            if client_version == fallback {
                return Err(InnertubeHttpError::Parse);
            }
            send_innertube_with_retry(
                agent,
                host,
                &url,
                client_name,
                fallback,
                visitor_id,
                auth,
                &extra,
            )
            .map_err(|(_, e)| e)
        }
        Err((_, e)) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_version_formats_utc_date_cleanly() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        let v = current_client_version(1);
        assert!(v.starts_with("1.20") && v.ends_with(".01.00") && v.len() == 16);

        assert!(is_auth_expired_403(
            br#"{"error":{"code":403,"status":"UNAUTHENTICATED","message":"Request is missing required authentication credential."}}"#
        ));
        assert!(!is_auth_expired_403(
            br#"{"error":{"code":403,"status":"PERMISSION_DENIED","message":"This video is private."}}"#
        ));
    }
}
