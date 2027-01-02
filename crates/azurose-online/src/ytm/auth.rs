//! YouTube Music authentication: cookie parsing (Netscape `cookies.txt` and raw `Cookie:`
//! headers), `SAPISIDHASH`, private cookie storage, and Linux browser-cookie import.
//!
//! Parsing helpers are pure: no files, processes or network. Error messages never include cookie
//! names or values. `YtmAuthStore` owns the on-disk cookies file and metadata.

use std::collections::{HashMap, HashSet};
use std::fmt::{self, Write as _};
use std::fs::{self, OpenOptions};
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
#[cfg(target_os = "linux")]
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
#[cfg(target_os = "linux")]
use std::time::Duration;
use std::time::{SystemTime, UNIX_EPOCH};

use azurose_core::CoverPaths;
use serde::{Deserialize, Serialize};

#[cfg(target_os = "linux")]
use super::browser::{
    cookies_from_browser_arg, extra_profile_dirs, run_command_with_pgid_timeout, ytdlp_keyrings,
    ytdlp_program,
};
use super::models::{YtmAuthContext, YtmAuthStatus, YtmError};
use super::shared::YtmBrowserSource;

pub(crate) static COOKIE_RUN_LOCK: Mutex<()> = Mutex::new(());
static AUTH_TMP_SEQ: AtomicU64 = AtomicU64::new(0);
#[cfg(target_os = "linux")]
const BROWSER_IMPORT_TIMEOUT: Duration = Duration::from_secs(25);
/// Never fetched: yt-dlp loads the browser cookies, then errors on the unsupported scheme.
#[cfg(target_os = "linux")]
const FAST_IMPORT_URL: &str = "about:blank";
#[cfg(target_os = "linux")]
const WATCH_IMPORT_URL: &str = "https://music.youtube.com/watch?v=dQw4w9WgXcQ";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedYtmAuth {
    pub status: YtmAuthStatus,
    pub context: Option<YtmAuthContext>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PersistedAuthMeta {
    #[serde(default)]
    pub auth_epoch: u64,
    #[serde(default)]
    pub account_hint: Option<String>,
    #[serde(default)]
    pub needs_reauth: Option<String>,
    #[serde(default)]
    pub auth_user: Option<String>,
}

/// Maximum size of a Netscape cookies file accepted by
/// [`parse_netscape_cookies`] / [`parse_cookies_auto`].
pub const MAX_COOKIES_FILE_BYTES: usize = 2 * 1024 * 1024;

/// Maximum size of a raw `Cookie:` header accepted by
/// [`parse_raw_cookie_header`] / [`parse_cookies_auto`].
pub const MAX_COOKIE_HEADER_BYTES: usize = 256 * 1024;

/// Errors from the YouTube Music cookie/auth helpers.
///
/// Messages are user-presentable English and never include cookie values
/// (or names), so they are safe to show in the UI and to log.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum YtmAuthError {
    /// Input exceeds the supported size for its format.
    #[error("cookies are too large to import")]
    TooLarge,
    /// No usable signed-in YouTube cookies were found in the input.
    #[error("no signed-in YouTube cookies found; sign in to YouTube Music and try again")]
    NoYoutubeCookies,
    /// Cookies were present, but none was a SAPISID-family cookie.
    #[error("missing SAPISID / __Secure-3PAPISID cookie; sign in to YouTube Music and try again")]
    MissingSapisid,
    /// The input was malformed in some other way (static message, no input echoed).
    #[error("invalid cookie data: {0}")]
    Invalid(String),
}

/// Cookies parsed from a Netscape file or a raw `Cookie:` header.
///
/// `cookie_header` is the normalized `Cookie` header value sent to
/// `music.youtube.com`. `Debug` redacts every cookie value.
#[derive(Clone, PartialEq, Eq)]
pub struct ParsedCookies {
    /// Normalized Netscape-format jar (always headed by
    /// `# Netscape HTTP Cookie File`).
    pub netscape_text: String,
    /// Normalized `name=value; name2=value2` header built from the
    /// YouTube-scoped cookies (raw-header input counts as YouTube-scoped).
    pub cookie_header: String,
    /// Value of the picked SAPISID-family cookie (`SAPISID`, else
    /// `__Secure-3PAPISID`, else `__Secure-1PAPISID`).
    pub sapisid: String,
    /// Number of unique cookies in `cookie_header` (last occurrence of a
    /// name wins, matching [`format_cookie_header`]).
    pub cookie_count: usize,
    /// Earliest non-zero expiry (unix secs, as stored in the jar) among the
    /// unique cookies in `cookie_header` — or, for a Netscape file whose
    /// only SAPISID-family cookie is a `google.com` cookie, among the
    /// cookies that supplied the SAPISID. `None` when those cookies carry
    /// no expiry: session cookies (expiry 0) in a Netscape file, or any
    /// raw `Cookie:` header, which has no expiry information (the
    /// synthetic expiry written into its generated `netscape_text` is not
    /// reported here).
    pub expires_at: Option<u64>,
}

impl fmt::Debug for ParsedCookies {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ParsedCookies")
            .field("netscape_text", &"<redacted>")
            .field("cookie_header", &"<redacted>")
            .field("sapisid", &"<redacted>")
            .field("cookie_count", &self.cookie_count)
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

/// Computes pure-Rust RFC 3174 SHA-1 lowercase hex digest.
pub fn sha1_hex(data: &[u8]) -> String {
    let mut h: [u32; 5] = [
        0x6745_2301,
        0xefcd_ab89,
        0x98ba_dcfe,
        0x1032_5476,
        0xc3d2_e1f0,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let rem = (data.len() + 1) % 64;
    let pad_zeros = if rem <= 56 { 56 - rem } else { 64 - rem + 56 };
    let mut msg = Vec::with_capacity(data.len() + 1 + pad_zeros + 8);
    msg.extend_from_slice(data);
    msg.push(0x80);
    msg.resize(msg.len() + pad_zeros, 0);
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for (i, word) in w.iter_mut().take(16).enumerate() {
            let off = i * 4;
            *word =
                u32::from_be_bytes([chunk[off], chunk[off + 1], chunk[off + 2], chunk[off + 3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }

        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5a82_7999u32),
                20..=39 => (b ^ c ^ d, 0x6ed9_eba1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1b_bcdcu32),
                _ => (b ^ c ^ d, 0xca62_c1d6u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(wi)
                .wrapping_add(k);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }

    let mut hex = String::with_capacity(40);
    for word in h {
        let _ = write!(hex, "{word:08x}");
    }
    hex
}

/// The SAPISIDHASH Authorization header value:
/// `SAPISIDHASH <unix_secs>_<sha1("{unix_secs} {sapisid} {origin}")>`.
pub fn sapisidhash_header(sapisid: &str, origin: &str, unix_secs: u64) -> String {
    let payload = format!("{unix_secs} {sapisid} {origin}");
    let digest = sha1_hex(payload.as_bytes());
    format!("SAPISIDHASH {unix_secs}_{digest}")
}

/// The full `Authorization` header value sent to `music.youtube.com`.
///
/// This matches the desktop exactly: a single `SAPISIDHASH` header derived
/// from the picked SAPISID-family cookie value (see [`pick_sapisid`]). The
/// desktop sends no `SAPISID1PHASH` / `SAPISID3PHASH` variants, so none are
/// produced here either.
pub fn sapisidhash_authorization(sapisid: &str, origin: &str, unix_secs: u64) -> String {
    sapisidhash_header(sapisid, origin, unix_secs)
}

/// Current-time [`sapisidhash_header`] for requests to `music.youtube.com`.
pub fn sapisidhash_header_now(sapisid: &str, origin: &str) -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    sapisidhash_header(sapisid, origin, secs)
}

/// Whether `raw` is a YouTube cookie domain (`youtube.com` or a subdomain,
/// optionally with a leading dot, case-insensitive).
pub fn is_youtube_cookie_domain(raw: &str) -> bool {
    let host = raw.trim().trim_start_matches('.').to_ascii_lowercase();
    host == "youtube.com" || host.ends_with(".youtube.com")
}

/// Whether `raw` is a cookie domain accepted from a jar: YouTube domains
/// plus `google.com` and its subdomains.
pub fn is_allowed_cookie_domain(raw: &str) -> bool {
    let host = raw.trim().trim_start_matches('.').to_ascii_lowercase();
    is_youtube_cookie_domain(&host) || host == "google.com" || host.ends_with(".google.com")
}

/// Whether `name` is a valid cookie name (non-empty printable ASCII token
/// without `;`, `=`, `(` or `)`).
pub fn is_valid_cookie_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| matches!(b, 0x21..=0x7e) && !matches!(b, b';' | b'=' | b'(' | b')'))
}

/// Whether `val` contains no control characters, DEL, CR, LF or NUL.
pub fn is_valid_cookie_value(val: &str) -> bool {
    !val.bytes()
        .any(|b| b < 0x20 || b == 0x7f || b == b'\r' || b == b'\n' || b == b'\0')
}

/// Picks the SAPISID-family cookie value: last non-empty `SAPISID`, else
/// `__Secure-3PAPISID`, else `__Secure-1PAPISID`.
pub fn pick_sapisid(pairs: &[(String, String)]) -> Option<String> {
    for target in ["SAPISID", "__Secure-3PAPISID", "__Secure-1PAPISID"] {
        if let Some((_, val)) = pairs
            .iter()
            .rev()
            .find(|(k, v)| k == target && !v.trim().is_empty())
        {
            return Some(val.trim().to_owned());
        }
    }
    None
}

/// Formats `pairs` as a `Cookie` header value, deduplicating by name with
/// the last occurrence winning (order of last occurrences preserved).
pub fn format_cookie_header(pairs: &[(String, String)]) -> String {
    let mut seen = HashSet::new();
    let mut rev_unique = Vec::new();
    for (k, v) in pairs.iter().rev() {
        if seen.insert(k.clone()) {
            rev_unique.push(format!("{k}={v}"));
        }
    }
    rev_unique.reverse();
    rev_unique.join("; ")
}

/// Parses a Netscape expiry field into unix secs: plain digits, or a
/// `digits.digits` float (Firefox 142) truncated to its integer part.
/// Anything else (including empty and negative values) yields 0
/// (session cookie).
pub fn parse_netscape_expiry(raw: &str) -> u64 {
    let s = raw.trim();
    if s.is_empty() {
        return 0;
    }
    if s.bytes().all(|b| b.is_ascii_digit()) {
        return s.parse::<u64>().unwrap_or(0);
    }
    if let Some((int_part, frac_part)) = s.split_once('.')
        && !int_part.is_empty()
        && !frac_part.is_empty()
        && int_part.bytes().all(|b| b.is_ascii_digit())
        && frac_part.bytes().all(|b| b.is_ascii_digit())
    {
        return int_part.parse::<u64>().unwrap_or(0);
    }
    0
}

/// Unique `(count, earliest non-zero expiry)` over `pairs` with their
/// parallel `expiries`, deduplicating by name with the last occurrence
/// winning (matching [`format_cookie_header`]). `pairs` and `expiries`
/// must have the same length.
fn deduped_cookie_stats(pairs: &[(String, String)], expiries: &[u64]) -> (usize, Option<u64>) {
    debug_assert_eq!(pairs.len(), expiries.len());
    let mut seen: HashSet<&str> = HashSet::new();
    let mut earliest: Option<u64> = None;
    for ((name, _), &expiry) in pairs.iter().zip(expiries).rev() {
        if seen.insert(name.as_str()) && expiry > 0 {
            earliest = Some(earliest.map_or(expiry, |e: u64| e.min(expiry)));
        }
    }
    (seen.len(), earliest)
}

/// Parses a Netscape-format cookies file.
///
/// Only YouTube/Google domains with valid names/values survive; other
/// domains (e.g. `evil.com`) are dropped. The returned `Cookie` header is
/// built strictly from `.youtube.com` cookies so `.google.com`
/// SID/HSID/SSID values never overwrite YouTube-scoped session cookies
/// sent to `music.youtube.com` (the SAPISID lookup still falls back to
/// Google cookies, as on the desktop).
pub fn parse_netscape_cookies(raw: &str) -> Result<ParsedCookies, YtmAuthError> {
    if raw.len() > MAX_COOKIES_FILE_BYTES {
        return Err(YtmAuthError::TooLarge);
    }

    let mut out_lines = vec!["# Netscape HTTP Cookie File".to_owned()];
    let mut yt_pairs: Vec<(String, String)> = Vec::new();
    let mut yt_expiries: Vec<u64> = Vec::new();
    let mut all_pairs: Vec<(String, String)> = Vec::new();
    let mut all_expiries: Vec<u64> = Vec::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (http_only, body) = if let Some(rest) = trimmed.strip_prefix("#HttpOnly_") {
            (true, rest)
        } else if trimmed.starts_with('#') {
            continue;
        } else {
            (false, trimmed)
        };

        let cols: Vec<&str> = body.split('\t').collect();
        if cols.len() < 7 {
            continue;
        }
        let domain = cols[0].trim();
        let include_subdomains = if cols[1].trim().eq_ignore_ascii_case("true") {
            "TRUE"
        } else {
            "FALSE"
        };
        let path = cols[2].trim();
        let secure = if cols[3].trim().eq_ignore_ascii_case("true") {
            "TRUE"
        } else {
            "FALSE"
        };
        let expires = parse_netscape_expiry(cols[4]);
        let name = cols[5].trim();
        let value = cols[6].trim();

        if !is_allowed_cookie_domain(domain)
            || !is_valid_cookie_name(name)
            || !is_valid_cookie_value(value)
            || path.is_empty()
            || !is_valid_cookie_value(path)
        {
            continue;
        }

        let dom_prefix = if http_only { "#HttpOnly_" } else { "" };
        out_lines.push(format!(
            "{dom_prefix}{domain}\t{include_subdomains}\t{path}\t{secure}\t{expires}\t{name}\t{value}"
        ));
        let pair = (name.to_owned(), value.to_owned());
        if is_youtube_cookie_domain(domain) {
            yt_pairs.push(pair.clone());
            yt_expiries.push(expires);
        }
        all_pairs.push(pair);
        all_expiries.push(expires);
    }

    let Some(sapisid) = pick_sapisid(&yt_pairs).or_else(|| pick_sapisid(&all_pairs)) else {
        return Err(if all_pairs.is_empty() {
            YtmAuthError::NoYoutubeCookies
        } else {
            YtmAuthError::MissingSapisid
        });
    };

    let mut netscape_text = out_lines.join("\n");
    netscape_text.push('\n');
    // Build `Cookie:` strictly from `.youtube.com` cookies so `.google.com` SID/HSID/SSID values
    // never overwrite YouTube-scoped session cookies sent to `music.youtube.com`.
    let cookie_header = format_cookie_header(&yt_pairs);
    let (cookie_count, yt_expiry) = deduped_cookie_stats(&yt_pairs, &yt_expiries);
    let expires_at = if yt_pairs.is_empty() {
        deduped_cookie_stats(&all_pairs, &all_expiries).1
    } else {
        yt_expiry
    };
    Ok(ParsedCookies {
        netscape_text,
        cookie_header,
        sapisid,
        cookie_count,
        expires_at,
    })
}

/// Parses a raw `Cookie:` header value (an optional leading `Cookie:`
/// prefix is stripped). All pairs are treated as YouTube cookies;
/// duplicate names keep their last value. The generated `netscape_text`
/// carries a synthetic expiry 180 days out (as on the desktop), but
/// `expires_at` is `None` because a raw header carries no expiry.
pub fn parse_raw_cookie_header(raw: &str) -> Result<ParsedCookies, YtmAuthError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(YtmAuthError::Invalid("Cookie header is empty".to_owned()));
    }
    if trimmed.len() > MAX_COOKIE_HEADER_BYTES {
        return Err(YtmAuthError::TooLarge);
    }
    if !is_valid_cookie_value(trimmed) {
        return Err(YtmAuthError::Invalid(
            "Cookie header contains invalid control characters or line breaks".to_owned(),
        ));
    }

    let stripped = match trimmed.get(..7) {
        // `get` + the ASCII match guarantee `7` is a char boundary below.
        Some(prefix) if prefix.eq_ignore_ascii_case("cookie:") => trimmed[7..].trim(),
        _ => trimmed,
    };

    let mut map_order = Vec::new();
    let mut latest: HashMap<String, String> = HashMap::new();
    for segment in stripped.split(';') {
        let seg = segment.trim();
        if seg.is_empty() {
            continue;
        }
        let Some((k, v)) = seg.split_once('=') else {
            return Err(YtmAuthError::Invalid(
                "Malformed cookie pair (expected name=value separated by `;`)".to_owned(),
            ));
        };
        let name = k.trim();
        let value = v.trim();
        if !is_valid_cookie_name(name) || !is_valid_cookie_value(value) {
            // Never echo the name or value: errors must not leak cookie data.
            return Err(YtmAuthError::Invalid("Invalid cookie entry".to_owned()));
        }
        if !latest.contains_key(name) {
            map_order.push(name.to_owned());
        }
        latest.insert(name.to_owned(), value.to_owned());
    }

    let pairs: Vec<(String, String)> = map_order
        .into_iter()
        .filter_map(|k| latest.remove(&k).map(|v| (k, v)))
        .collect();

    let Some(sapisid) = pick_sapisid(&pairs) else {
        return Err(YtmAuthError::MissingSapisid);
    };

    let expires = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1_900_000_000, |d| d.as_secs())
        .saturating_add(180 * 86_400);

    let mut lines = vec!["# Netscape HTTP Cookie File".to_owned()];
    for (k, v) in &pairs {
        lines.push(format!(".youtube.com\tTRUE\t/\tTRUE\t{expires}\t{k}\t{v}"));
    }
    let mut netscape_text = lines.join("\n");
    netscape_text.push('\n');
    let cookie_header = format_cookie_header(&pairs);

    Ok(ParsedCookies {
        netscape_text,
        cookie_header,
        sapisid,
        cookie_count: pairs.len(),
        expires_at: None,
    })
}

/// Parses cookies from either supported text form, auto-detected:
///
/// - a Netscape `cookies.txt` (a `# Netscape HTTP Cookie File` header line,
///   or any line with at least 7 tab-separated fields, `#HttpOnly_` lines
///   included), dispatched to [`parse_netscape_cookies`];
/// - otherwise a raw `Cookie:` header / `name=value; name2=value2` string
///   (an optional leading `Cookie:` prefix is stripped), dispatched to
///   [`parse_raw_cookie_header`] — this is also the form returned by
///   Android WebView's
///   `CookieManager.getCookie("https://music.youtube.com")`.
///
/// Input over the larger (file) size cap is rejected as
/// [`YtmAuthError::TooLarge`] before detection; each parser then enforces
/// its own format-specific cap.
pub fn parse_cookies_auto(raw: &str) -> Result<ParsedCookies, YtmAuthError> {
    if raw.len() > MAX_COOKIES_FILE_BYTES {
        return Err(YtmAuthError::TooLarge);
    }
    if looks_like_netscape(raw) {
        parse_netscape_cookies(raw)
    } else {
        parse_raw_cookie_header(raw)
    }
}

/// Whether `raw` looks like a Netscape cookies file: the
/// `# Netscape HTTP Cookie File` header, or any data line (including
/// `#HttpOnly_`-prefixed ones) with at least 7 tab-separated fields.
fn looks_like_netscape(raw: &str) -> bool {
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.eq_ignore_ascii_case("# Netscape HTTP Cookie File") {
            return true;
        }
        let body = trimmed.strip_prefix("#HttpOnly_").unwrap_or(trimmed);
        if body.split('\t').count() >= 7 {
            return true;
        }
    }
    false
}


#[cfg(unix)]
pub(crate) fn enforce_cookie_permissions(path: &Path) {
    if path.exists() {
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
}

#[cfg(not(unix))]
pub(crate) fn enforce_cookie_permissions(_path: &Path) {}

#[cfg(unix)]
fn create_private_file(path: &Path) -> std::io::Result<std::fs::File> {
    OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
}

#[cfg(not(unix))]
fn create_private_file(path: &Path) -> std::io::Result<std::fs::File> {
    OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(path)
}

#[cfg(unix)]
fn set_private_permissions(path: &Path) -> std::io::Result<()> {
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn set_private_permissions(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

fn atomic_write_0600(path: &Path, bytes: &[u8]) -> Result<(), YtmError> {
    let dir = path
        .parent()
        .ok_or_else(|| YtmError::Permanent("Missing parent directory for auth file".to_owned()))?;
    fs::create_dir_all(dir)
        .map_err(|e| YtmError::Permanent(format!("Failed to create auth dir: {e}")))?;

    let tmp = dir.join(format!(
        ".ytm_tmp.{}.{}",
        std::process::id(),
        AUTH_TMP_SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let write_res = (|| -> std::io::Result<()> {
        let mut f = create_private_file(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)?;
        set_private_permissions(path)?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(YtmError::Permanent(format!("Failed writing auth file: {e}")));
    }
    Ok(())
}

fn load_meta() -> PersistedAuthMeta {
    let path = CoverPaths::ytm_auth_path();
    let Ok(text) = fs::read_to_string(&path) else {
        return PersistedAuthMeta::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn save_meta(meta: &PersistedAuthMeta) -> Result<(), YtmError> {
    let json = serde_json::to_vec_pretty(meta)
        .map_err(|e| YtmError::Permanent(format!("Failed encoding auth metadata: {e}")))?;
    atomic_write_0600(&CoverPaths::ytm_auth_path(), &json)
}

fn sweep_stale_browser_import_temps(dir: &Path) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let name = entry.file_name();
        if let Some(s) = name.to_str()
            && s.starts_with(".ytm-browser-import.")
            && s.ends_with(".txt")
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

pub struct YtmAuthStore;

impl YtmAuthStore {
    pub fn load() -> LoadedYtmAuth {
        sweep_stale_browser_import_temps(&CoverPaths::app_dir());
        let meta = load_meta();
        if let Some(reason) = meta.needs_reauth {
            return LoadedYtmAuth {
                status: YtmAuthStatus::NeedsReauth {
                    reason,
                    auth_epoch: meta.auth_epoch,
                },
                context: None,
            };
        }

        let cookies_path = CoverPaths::ytm_cookies_path();
        if !cookies_path.is_file() {
            return LoadedYtmAuth {
                status: YtmAuthStatus::Guest,
                context: None,
            };
        }
        enforce_cookie_permissions(&cookies_path);
        let Ok(raw) = fs::read_to_string(&cookies_path) else {
            return LoadedYtmAuth {
                status: YtmAuthStatus::Guest,
                context: None,
            };
        };
        match parse_netscape_cookies(&raw) {
            Ok(parsed) => {
                let epoch = meta.auth_epoch.max(1);
                let hint = meta.account_hint.clone();
                LoadedYtmAuth {
                    status: YtmAuthStatus::SignedIn {
                        account_hint: hint.clone(),
                        auth_epoch: epoch,
                    },
                    context: Some(YtmAuthContext {
                        cookies_file: Some(cookies_path),
                        cookie_header: Some(parsed.cookie_header),
                        sapisid: Some(parsed.sapisid),
                        auth_user: meta.auth_user.or_else(|| Some("0".to_owned())),
                        account_hint: hint,
                        auth_epoch: epoch,
                    }),
                }
            }
            Err(_) => LoadedYtmAuth {
                status: YtmAuthStatus::Guest,
                context: None,
            },
        }
    }

    fn install_parsed(
        parsed: ParsedCookies,
        account_hint: Option<String>,
    ) -> Result<LoadedYtmAuth, YtmError> {
        let _guard = COOKIE_RUN_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let prev = load_meta();
        let next_epoch = prev.auth_epoch.wrapping_add(1).max(1);
        let cookies_path = CoverPaths::ytm_cookies_path();
        atomic_write_0600(&cookies_path, parsed.netscape_text.as_bytes())?;
        let hint = account_hint.or_else(|| Some("Google account".to_owned()));
        let meta = PersistedAuthMeta {
            auth_epoch: next_epoch,
            account_hint: hint.clone(),
            needs_reauth: None,
            auth_user: Some("0".to_owned()),
        };
        save_meta(&meta)?;
        Ok(LoadedYtmAuth {
            status: YtmAuthStatus::SignedIn {
                account_hint: hint.clone(),
                auth_epoch: next_epoch,
            },
            context: Some(YtmAuthContext {
                cookies_file: Some(cookies_path),
                cookie_header: Some(parsed.cookie_header),
                sapisid: Some(parsed.sapisid),
                auth_user: Some("0".to_owned()),
                account_hint: hint,
                auth_epoch: next_epoch,
            }),
        })
    }

    pub fn import_cookies_file(path: &Path) -> Result<LoadedYtmAuth, YtmError> {
        let meta = fs::metadata(path)
            .map_err(|e| YtmError::Permanent(format!("Failed to open cookies file: {e}")))?;
        if meta.len() > MAX_COOKIES_FILE_BYTES as u64 {
            return Err(YtmError::Permanent(
                YtmAuthError::TooLarge.to_string(),
            ));
        }
        let raw = fs::read_to_string(path)
            .map_err(|e| YtmError::Permanent(format!("Failed reading cookies file: {e}")))?;
        let parsed = parse_cookies_auto(&raw)
            .map_err(|e| YtmError::Permanent(e.to_string()))?;
        Self::install_parsed(parsed, Some("Imported cookies.txt".to_owned()))
    }

    pub fn import_raw_header(raw: &str) -> Result<LoadedYtmAuth, YtmError> {
        let parsed = parse_cookies_auto(raw)
            .map_err(|e| YtmError::Permanent(e.to_string()))?;
        Self::install_parsed(parsed, Some("Cookie header".to_owned()))
    }

    #[cfg(target_os = "linux")]
    pub fn import_from_browser(
        source: &YtmBrowserSource,
        cancel: &AtomicBool,
    ) -> Result<LoadedYtmAuth, YtmError> {

        let label = source.label();
        let keyrings = if source.browser.is_chromium_based() {
            ytdlp_keyrings()
        } else {
            vec![None]
        };

        let mut best_err: Option<(String, bool)> = None;
        for keyring in keyrings {
            match Self::browser_import_attempt(source, keyring, &label, cancel) {
                Ok(auth) => return Ok(auth),
                Err(AttemptFailure::Fatal(err)) => return Err(err),
                Err(AttemptFailure::MissingDb(msg)) => return Err(YtmError::Permanent(msg)),
                Err(AttemptFailure::NoSession(msg)) => {
                    // Decryption succeeded with this keyring, so the active profile simply had no
                    // YouTube session. Check any remaining profiles under the same root before
                    // giving up (without switching keyrings).
                    for extra_dir in extra_profile_dirs(source) {
                        let extra_source = YtmBrowserSource {
                            browser: source.browser,
                            install: source.install.clone(),
                            profile_root: Some(extra_dir),
                        };
                        match Self::browser_import_attempt(&extra_source, keyring, &label, cancel) {
                            Ok(auth) => return Ok(auth),
                            Err(AttemptFailure::Fatal(err)) => return Err(err),
                            Err(_) => {}
                        }
                    }
                    return Err(YtmError::Permanent(msg));
                }
                Err(AttemptFailure::KeyringOrDecrypt {
                    msg,
                    unsupported_keyring,
                }) => {
                    if best_err
                        .as_ref()
                        .is_none_or(|(_, prev_unsup)| *prev_unsup && !unsupported_keyring)
                    {
                        best_err = Some((msg, unsupported_keyring));
                    }
                }
                Err(AttemptFailure::OtherPermanent(msg)) => {
                    if best_err
                        .as_ref()
                        .is_none_or(|(_, prev_unsup)| *prev_unsup)
                    {
                        best_err = Some((msg, false));
                    }
                }
            }
        }

        let msg = best_err
            .map(|(m, _)| m)
            .unwrap_or_else(|| browser_import_error(&label, ""));
        Err(YtmError::Permanent(msg))
        }

    #[cfg(not(target_os = "linux"))]
    pub fn import_from_browser(
        source: &YtmBrowserSource,
        cancel: &AtomicBool,
    ) -> Result<LoadedYtmAuth, YtmError> {
        let _ = (source, cancel);
        Err(YtmError::Permanent(
            "Browser cookie import is only available on Linux; import cookies.txt or paste a Cookie header".to_owned(),
        ))
    }

    /// Tries each source in order (the caller passes the selected / default browser first)
    /// and returns the first signed-in import plus the source that worked. Stops on
    /// cancellation or a missing `yt-dlp`. When every source fails, the error of the first
    /// one is returned, annotated with the other browsers that were tried.
    pub fn import_from_browsers(
        sources: &[YtmBrowserSource],
        cancel: &AtomicBool,
    ) -> Result<(LoadedYtmAuth, YtmBrowserSource), YtmError> {
        let mut first_err: Option<YtmError> = None;
        for source in sources {
            match Self::import_from_browser(source, cancel) {
                Ok(auth) => return Ok((auth, source.clone())),
                Err(e @ (YtmError::Cancelled | YtmError::ToolMissing(_))) => return Err(e),
                Err(e) => {
                    first_err.get_or_insert(e);
                }
            }
        }
        let Some(err) = first_err else {
            return Err(YtmError::Permanent(
                "No browser to import a YouTube session from was found".to_owned(),
            ));
        };
        if sources.len() > 1
            && let YtmError::Permanent(msg) = &err
        {
            let others = sources[1..]
                .iter()
                .map(YtmBrowserSource::label)
                .collect::<Vec<_>>()
                .join(", ");
            return Err(YtmError::Permanent(format!(
                "{msg} (also tried: {others})"
            )));
        }
        Err(err)
    }

    #[cfg(target_os = "linux")]
    fn browser_import_attempt(
        source: &YtmBrowserSource,
        keyring: Option<&str>,
        label: &str,
        cancel: &AtomicBool,
    ) -> Result<LoadedYtmAuth, AttemptFailure> {
        let browser_arg = cookies_from_browser_arg(source, keyring)
            .map_err(AttemptFailure::OtherPermanent)?;
        let hint_label = format!("{label} session");

        // Fast path: no network. yt-dlp loads the browser cookies, fails on the `about:` URL
        // and still saves the jar at exit, so success is judged by the jar, not the exit code.
        let (stderr, raw) =
            Self::run_cookie_jar(&browser_arg, FAST_IMPORT_URL, cancel).map_err(AttemptFailure::Fatal)?;
        if let Some(raw_text) = raw.as_deref()
            && let Ok(parsed) = parse_netscape_cookies(raw_text)
        {
            return Self::install_parsed(parsed, Some(hint_label))
                .map_err(AttemptFailure::Fatal);
        }

        let failure = classify_attempt_failure(label, &stderr, raw.as_deref());
        if !matches!(failure, AttemptFailure::OtherPermanent(_))
            || raw.as_deref().is_some_and(jar_has_any_cookies)
            || !fast_import_needs_fallback(&stderr)
        {
            return Err(failure);
        }

        // No cookies extracted and no sign of a cookie / keyring / DB problem: retry once with
        // a real watch URL, the way imports worked before the fast path existed.
        let (stderr, raw) = Self::run_cookie_jar(&browser_arg, WATCH_IMPORT_URL, cancel)
            .map_err(AttemptFailure::Fatal)?;
        if let Some(raw_text) = raw.as_deref()
            && let Ok(parsed) = parse_netscape_cookies(raw_text)
        {
            return Self::install_parsed(parsed, Some(hint_label))
                .map_err(AttemptFailure::Fatal);
        }
        Err(classify_attempt_failure(label, &stderr, raw.as_deref()))
    }

    /// Runs `yt-dlp --cookies-from-browser <arg> --cookies <tmp> -- <url>` and returns its
    /// stderr plus whatever it saved to the temp jar.
    #[cfg(target_os = "linux")]
    fn run_cookie_jar(
        browser_arg: &str,
        url: &str,
        cancel: &AtomicBool,
    ) -> Result<(String, Option<String>), YtmError> {
        let (cmd_res, raw_tmp) = {
            let _guard = COOKIE_RUN_LOCK
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let app_dir = CoverPaths::app_dir();
            fs::create_dir_all(&app_dir)
                .map_err(|e| YtmError::Permanent(format!("Failed to prepare app dir: {e}")))?;
            let tmp = app_dir.join(format!(
                ".ytm-browser-import.{}.{}.txt",
                std::process::id(),
                AUTH_TMP_SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            // yt-dlp loads an existing `--cookies` file before writing it back, and rejects
            // an empty one: seed the 0600 jar with the Netscape header (it then truncates
            // and rewrites the file in place, keeping the mode).
            create_private_file(&tmp)
                .and_then(|mut f| f.write_all(b"# Netscape HTTP Cookie File\n"))
                .map_err(|e| {
                    let _ = fs::remove_file(&tmp);
                    YtmError::Permanent(format!("Failed creating temp cookie jar: {e}"))
                })?;

            let mut cmd = Command::new(ytdlp_program());
            cmd.args(["--ignore-config", "--no-progress"]);
            if url == WATCH_IMPORT_URL {
                cmd.args(["--no-playlist", "--skip-download", "-J"]);
            }
            cmd.args(["--cookies-from-browser", browser_arg, "--cookies"]);
            cmd.arg(&tmp);
            cmd.args(["--", url]);

            let cmd_res = run_command_with_pgid_timeout(&mut cmd, BROWSER_IMPORT_TIMEOUT, cancel);
            let raw_tmp = fs::read_to_string(&tmp).ok();
            let _ = fs::remove_file(&tmp);
            (cmd_res, raw_tmp)
        };

        let out = match cmd_res {
            Ok(o) => o,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(YtmError::ToolMissing(
                    "yt-dlp executable was not found on PATH".to_owned(),
                ));
            }
            Err(e) => return Err(YtmError::Transient(format!("yt-dlp failed: {e}"))),
        };
        if out.cancelled {
            return Err(YtmError::Cancelled);
        }
        if out.timed_out {
            return Err(YtmError::Transient(
                "Timed out reading cookies from browser".to_owned(),
            ));
        }
        Ok((out.stderr, raw_tmp))
    }

    pub fn mark_needs_reauth(reason: &str) -> LoadedYtmAuth {
        let _guard = COOKIE_RUN_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut meta = load_meta();
        meta.auth_epoch = meta.auth_epoch.wrapping_add(1).max(1);
        meta.needs_reauth = Some(reason.to_owned());
        let _ = save_meta(&meta);
        LoadedYtmAuth {
            status: YtmAuthStatus::NeedsReauth {
                reason: reason.to_owned(),
                auth_epoch: meta.auth_epoch,
            },
            context: None,
        }
    }

    pub fn clear_reauth_notice() -> LoadedYtmAuth {
        let _guard = COOKIE_RUN_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut meta = load_meta();
        meta.needs_reauth = None;
        let _ = save_meta(&meta);
        Self::load()
    }

    pub fn sign_out() -> LoadedYtmAuth {
        let _guard = COOKIE_RUN_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let _ = fs::remove_file(CoverPaths::ytm_cookies_path());
        let _ = fs::remove_file(CoverPaths::ytm_auth_path());
        LoadedYtmAuth {
            status: YtmAuthStatus::Guest,
            context: None,
        }
    }
}

#[cfg(target_os = "linux")]
enum AttemptFailure {
    Fatal(YtmError),
    NoSession(String),
    MissingDb(String),
    KeyringOrDecrypt {
        msg: String,
        unsupported_keyring: bool,
    },
    OtherPermanent(String),
}

#[cfg(target_os = "linux")]
fn jar_has_any_cookies(raw: &str) -> bool {
    raw.lines().any(|line| {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return false;
        }
        let body = if let Some(rest) = trimmed.strip_prefix("#HttpOnly_") {
            rest
        } else if trimmed.starts_with('#') {
            return false;
        } else {
            trimmed
        };
        body.split('\t').count() >= 7
    })
}

#[cfg(target_os = "linux")]
fn classify_attempt_failure(label: &str, stderr: &str, raw: Option<&str>) -> AttemptFailure {
    let lower = stderr.to_ascii_lowercase();
    let msg = browser_import_error(label, stderr);
    if lower.contains("could not find") && lower.contains("cookies database") {
        return AttemptFailure::MissingDb(msg);
    }
    let unsupported_keyring = lower.contains("unsupported keyring");
    let keyring_or_decrypt = unsupported_keyring
        || [
            "keyring",
            "kwallet",
            "secretstorage",
            "cannot decrypt",
            "could not be decrypted",
            "failed to decrypt",
        ]
        .iter()
        .any(|k| lower.contains(k));
    if keyring_or_decrypt {
        return AttemptFailure::KeyringOrDecrypt {
            msg,
            unsupported_keyring,
        };
    }
    if stderr.lines().any(|l| real_error_line(l).is_some()) {
        return AttemptFailure::OtherPermanent(msg);
    }
    if raw.is_some_and(jar_has_any_cookies) {
        return AttemptFailure::NoSession(msg);
    }
    AttemptFailure::OtherPermanent(msg)
}

/// The text of an `ERROR:` or `yt-dlp: error:` line, except the expected one the fast import's
/// `about:` URL causes.
#[cfg(target_os = "linux")]
fn real_error_line(line: &str) -> Option<&str> {
    let trimmed = line.trim();
    let err = if let Some(rest) = trimmed.strip_prefix("ERROR:") {
        rest
    } else {
        const ARGPARSE_PREFIX: &str = "yt-dlp: error:";
        if trimmed.len() >= ARGPARSE_PREFIX.len()
            && trimmed[..ARGPARSE_PREFIX.len()].eq_ignore_ascii_case(ARGPARSE_PREFIX)
        {
            &trimmed[ARGPARSE_PREFIX.len()..]
        } else {
            return None;
        }
    };
    // The expected failure on the `about:blank` URL, matched loosely across yt-dlp versions
    // ("Unsupported url scheme: \"about\"", "Unsupported URL: about:blank", …).
    let lower = err.to_ascii_lowercase();
    let about_url = lower.contains("about:blank")
        || (lower.contains("about")
            && (lower.contains("scheme") || lower.contains("unsupported url")));
    (!about_url).then_some(err)
}

/// True when the fast import left no signed-in jar but stderr shows no cookie, profile or
/// keyring problem, so a retry with a real watch URL is worth one more run.
#[cfg(target_os = "linux")]
fn fast_import_needs_fallback(stderr: &str) -> bool {
    let lower = stderr.to_ascii_lowercase();
    let cookie_trouble = [
        "keyring",
        "kwallet",
        "secretstorage",
        "decrypt",
        "cookie",
        "permission denied",
    ]
    .iter()
    .any(|k| lower.contains(k));
    !cookie_trouble && !stderr.lines().any(|l| real_error_line(l).is_some())
}

/// Explains a failed `--cookies-from-browser` run from yt-dlp's stderr (`-J` keeps it quiet,
/// so only `WARNING:` / `ERROR:` lines reach it): the cause plus what the user can do.
#[cfg(target_os = "linux")]
fn browser_import_error(label: &str, stderr: &str) -> String {
    let lower = stderr.to_ascii_lowercase();
    let error_line = stderr
        .lines()
        .map(str::trim)
        .find_map(real_error_line)
        .map(|l| {
            l.trim()
                .trim_end_matches('.')
                .chars()
                .take(400)
                .collect::<String>()
        });

    if lower.contains("secretstorage") {
        if lower.contains("could not be initialized") {
            return match error_line {
                Some(err) => format!("Could not read the {label} cookies: {err}"),
                None => format!(
                    "Could not read the {label} cookies: secretstorage could not be initialized."
                ),
            };
        }
        return format!(
            "Could not read the {label} cookies: they are encrypted with your desktop keyring \
             and yt-dlp needs the Python \"secretstorage\" module to open it. Install it \
             (Arch: python-secretstorage, Debian/Ubuntu/Mint/Fedora/openSUSE/Void: \
             python3-secretstorage, Alpine: py3-secretstorage, pipx: pipx inject yt-dlp \
             secretstorage) and try again."
        );
    }
    if lower.contains("kwallet-query") && lower.contains("not found") {
        return format!(
            "Could not read the {label} cookies: yt-dlp needs \"kwallet-query\" to read KWallet. \
             Install it (Arch: kwallet, Debian/Ubuntu: kwallet6 or libkf5wallet-bin, \
             Fedora/openSUSE: kf6-kwallet) and try again."
        );
    }
    if lower.contains("kwallet-query failed") {
        return format!(
            "Could not read the {label} cookies from KWallet (the wallet may be locked or access \
             was denied). Unlock KWallet and try again."
        );
    }
    if lower.contains("without sqlite3 support") {
        return format!(
            "Could not read the {label} cookies: yt-dlp's Python interpreter was built without \
             sqlite3 support. Reinstall yt-dlp or use Manual options."
        );
    }
    if lower.contains("permission denied") {
        return format!(
            "Could not read the {label} cookies: permission denied (if yt-dlp is installed as a \
             Snap or sandboxed package, try a native yt-dlp install or use Manual options)."
        );
    }

    let keyring_trouble = lower.contains("keyring") || lower.contains("kwallet");
    match error_line {
        Some(err) if lower.contains("unsupported keyring") => {
            format!("Could not import {label} cookies: {err}")
        }
        Some(err) if keyring_trouble => format!(
            "Could not import {label} cookies: {err}. Unlock your desktop keyring and try again."
        ),
        Some(err) => format!("Could not import {label} cookies: {err}"),
        None if lower.contains("cannot decrypt")
            || lower.contains("could not be decrypted")
            || lower.contains("failed to decrypt") =>
        {
            format!(
                "No signed-in YouTube session could be read from {label}: its cookies are \
                 encrypted with a desktop keyring yt-dlp could not open. Unlock the keyring \
                 and try again."
            )
        }
        None => format!(
            "No signed-in YouTube session found in {label}. Sign in at music.youtube.com in \
             {label}, then try again."
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "linux")]
    fn browser_import_errors_explain_the_cause() {
        let missing = "[debug] Chosen keyring: GNOMEKEYRING\nERROR: secretstorage not available as \
                       the `secretstorage` module is not installed.\n  File \"x.py\"";
        let msg = browser_import_error("Brave Origin", missing);
        assert!(msg.contains("python-secretstorage") && msg.contains("Brave Origin"));

        // What `yt-dlp -J` really prints when the keyring could not be used.
        let locked = "WARNING: cannot decrypt v11 cookies: no key found\n";
        let msg = browser_import_error("Brave", locked);
        assert!(msg.contains("could not open") && msg.contains("Unlock"), "{msg}");

        let msg = browser_import_error("Brave", "ERROR: boom.");
        assert_eq!(msg, "Could not import Brave cookies: boom");

        let msg = browser_import_error("Brave", "ERROR: failed to read from keyring.\n");
        assert!(msg.ends_with("keyring. Unlock your desktop keyring and try again."), "{msg}");

        let msg = browser_import_error("Firefox", "");
        assert!(msg.starts_with("No signed-in YouTube session found in Firefox"));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn browser_import_errors_ignore_the_about_scheme_error() {
        let about = "ERROR: Unable to handle request: Unsupported url scheme: \"about\"";
        let msg = browser_import_error("Zen", about);
        assert!(msg.starts_with("No signed-in YouTube session found in Zen"), "{msg}");
        let both = format!("{about}\nERROR: failed to read from keyring.\n");
        let msg = browser_import_error("Zen", &both);
        assert!(msg.contains("keyring") && !msg.contains("Unsupported"), "{msg}");
        let both = format!("ERROR: boom.\n{about}");
        assert_eq!(browser_import_error("Zen", &both), "Could not import Zen cookies: boom");
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn fast_import_falls_back_only_without_cookie_trouble() {
        let about = "ERROR: Unable to handle request: Unsupported url scheme: \"about\"";
        assert!(fast_import_needs_fallback(""));
        assert!(fast_import_needs_fallback(about));
        assert!(!fast_import_needs_fallback("WARNING: cannot decrypt v11 cookies\n"));
        assert!(!fast_import_needs_fallback(&format!("{about}\nERROR: boom")));
        assert!(!fast_import_needs_fallback("ERROR: failed to read from keyring"));
        assert!(fast_import_needs_fallback("ERROR: Unsupported URL: about:blank"));
        assert!(fast_import_needs_fallback("ERROR: [generic] 'about' is not a supported url scheme"));
    }

    #[test]
    fn sha1_matches_nist_vectors() {
        assert_eq!(sha1_hex(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(
            sha1_hex(b"abc"),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            sha1_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
        );
    }

    #[test]
    fn sapisidhash_header_matches_spec() {
        let header = sapisidhash_header("my_sapisid", "https://music.youtube.com", 1_700_000_000);
        let expected_digest = sha1_hex(b"1700000000 my_sapisid https://music.youtube.com");
        assert_eq!(header, format!("SAPISIDHASH 1700000000_{expected_digest}"));
    }

    #[test]
    fn cookie_domain_allow_list_rejects_foreign_hosts() {
        assert!(is_allowed_cookie_domain(".youtube.com"));
        assert!(is_allowed_cookie_domain("music.youtube.com"));
        assert!(is_allowed_cookie_domain(".google.com"));
        assert!(!is_allowed_cookie_domain(".youtube.com.evil.com"));
        assert!(!is_allowed_cookie_domain("notyoutube.com"));
        assert!(!is_allowed_cookie_domain("example.org"));
    }

    #[test]
    #[cfg(unix)]
    fn netscape_and_raw_parsers_filter_domains_and_enforce_0600_and_signout() {
        let dir = std::env::temp_dir().join(format!("azurose-ytm-auth-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let netscape = "\
# Netscape HTTP Cookie File
.evil.com\tTRUE\t/\tTRUE\t1900000000\tevil\t1
.youtube.com\tTRUE\t/\tTRUE\t1900000000\tSAPISID\tsecret_sap
.youtube.com\tTRUE\t/\tTRUE\t1900000000\tSID\tyt_sid
#HttpOnly_.google.com\tTRUE\t/\tTRUE\t1900000000\tSID\tgoogle_sid
";
        let parsed = parse_netscape_cookies(netscape).unwrap();
        assert!(!parsed.cookie_header.contains("evil="));
        assert!(parsed.cookie_header.contains("SAPISID=secret_sap"));
        assert!(parsed.cookie_header.contains("SID=yt_sid"));
        assert!(!parsed.cookie_header.contains("google_sid"));
        assert!(parsed.netscape_text.contains("google_sid"));
        assert_eq!(parsed.sapisid, "secret_sap");
        assert_eq!(parsed.cookie_count, 2);
        assert_eq!(parsed.expires_at, Some(1_900_000_000));
        assert!(format!("{parsed:?}").contains("<redacted>"));
        assert!(!format!("{parsed:?}").contains("secret_sap"));

        let dest = dir.join("cookies.txt");
        atomic_write_0600(&dest, parsed.netscape_text.as_bytes()).unwrap();
        let mode = fs::metadata(&dest).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let _ = fs::remove_dir_all(&dir);

        let raw = parse_raw_cookie_header("Cookie: __Secure-3PAPISID=abc123; PREF=tz=UTC").unwrap();
        assert_eq!(raw.sapisid, "abc123");
        assert!(raw.netscape_text.contains(".youtube.com\tTRUE\t/\tTRUE"));
        assert_eq!(raw.cookie_count, 2);
        assert_eq!(raw.expires_at, None);

        let ctx = YtmAuthContext {
            cookies_file: None,
            cookie_header: Some("SAPISID=topsecret".into()),
            sapisid: Some("topsecret".into()),
            auth_user: Some("0".into()),
            account_hint: Some("Test".into()),
            auth_epoch: 1,
        };
        let dbg = format!("{ctx:?}");
        assert!(!dbg.contains("topsecret"));
        assert!(dbg.contains("<redacted>"));
    }

    #[test]
    fn parse_netscape_expiry_handles_firefox_142_floats_and_chromium_timestamps() {
        assert_eq!(parse_netscape_expiry("1798765432.512"), 1_798_765_432);
        assert_eq!(parse_netscape_expiry("1798765432.0"), 1_798_765_432);
        assert_eq!(parse_netscape_expiry(" 13400000000000001 "), 13_400_000_000_000_001);
        assert_eq!(parse_netscape_expiry("0"), 0);
        assert_eq!(parse_netscape_expiry(""), 0);
        assert_eq!(parse_netscape_expiry("-1"), 0);
        assert_eq!(parse_netscape_expiry("1.2.3"), 0);

        let ff142_jar = "# Netscape HTTP Cookie File\n\
            .youtube.com\tTRUE\t/\tTRUE\t1798765432.512\tSAPISID\tff_sap\n";
        let parsed = parse_netscape_cookies(ff142_jar).unwrap();
        assert!(parsed.netscape_text.contains("\t1798765432\tSAPISID\tff_sap"));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn jar_has_any_cookies_and_classify_attempt_failure_work_accurately() {
        assert!(!jar_has_any_cookies("# Netscape HTTP Cookie File\n# comment\n\n"));
        assert!(jar_has_any_cookies(
            "# Netscape HTTP Cookie File\n#HttpOnly_.google.com\tTRUE\t/\tTRUE\t0\tNID\tval\n"
        ));
        assert!(jar_has_any_cookies(
            ".youtube.com\tTRUE\t/\tTRUE\t1900000000\tPREF\tval\n"
        ));

        let about = "ERROR: Unable to handle request: Unsupported url scheme: \"about\"";
        let jar_with_cookies = Some(".youtube.com\tTRUE\t/\tTRUE\t1900\tPREF\tv\n");

        assert!(matches!(
            classify_attempt_failure("Brave", about, jar_with_cookies),
            AttemptFailure::NoSession(_)
        ));
        // Even if some unencrypted cookies were written, a decrypt warning forces keyring fallback.
        assert!(matches!(
            classify_attempt_failure(
                "Brave",
                "WARNING: failed to decrypt cookie (AES-CBC)\n",
                jar_with_cookies,
            ),
            AttemptFailure::KeyringOrDecrypt { unsupported_keyring: false, .. }
        ));
        assert!(matches!(
            classify_attempt_failure(
                "Brave",
                "yt-dlp: error: unsupported keyring specified for cookies: \"KWALLET6\"",
                None,
            ),
            AttemptFailure::KeyringOrDecrypt { unsupported_keyring: true, .. }
        ));
        assert!(matches!(
            classify_attempt_failure(
                "Firefox",
                "ERROR: could not find firefox cookies database in \"/tmp/missing\"",
                None,
            ),
            AttemptFailure::MissingDb(_)
        ));
        assert!(matches!(
            classify_attempt_failure("Brave", "ERROR: failed to load cookies", None),
            AttemptFailure::OtherPermanent(_)
        ));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn distro_specific_error_messages_and_argparse_lines() {
        assert_eq!(
            real_error_line("yt-dlp: error: unsupported keyring specified for cookies: \"KWALLET6\""),
            Some(" unsupported keyring specified for cookies: \"KWALLET6\"")
        );
        assert_eq!(
            real_error_line("ERROR: Unable to handle request: Unsupported url scheme: \"about\""),
            None
        );

        let missing_kwallet = "ERROR: kwallet-query command not found. KWallet and kwallet-query must be installed";
        let msg = browser_import_error("Chrome", missing_kwallet);
        assert!(msg.contains("kwallet-query") && msg.contains("kwallet6") && !msg.contains("Unlock"), "{msg}");

        let locked_kwallet = "ERROR: kwallet-query failed with return code -6";
        let msg = browser_import_error("Chrome", locked_kwallet);
        assert!(msg.contains("Unlock KWallet"), "{msg}");

        let init_secret = "ERROR: secretstorage not available as the `secretstorage` module could not be initialized. DBus error";
        let msg = browser_import_error("Brave", init_secret);
        assert!(msg.contains("could not be initialized"), "{msg}");

        let no_sqlite = "ERROR: Cannot extract cookies from firefox without sqlite3 support.";
        let msg = browser_import_error("Firefox", no_sqlite);
        assert!(msg.contains("sqlite3 support"), "{msg}");

        let perm = "ERROR: [Errno 13] Permission denied: '/home/u/.config/chromium/Default/Cookies'";
        let msg = browser_import_error("Chromium", perm);
        assert!(msg.contains("permission denied") && msg.contains("Snap"), "{msg}");

        let failed_dec = "WARNING: failed to decrypt cookie (AES-CBC) because UTF-8 decoding failed.\n";
        let msg = browser_import_error("Brave", failed_dec);
        assert!(msg.contains("could not open") && msg.contains("Unlock"), "{msg}");

        let unsup = "yt-dlp: error: unsupported keyring specified for cookies: \"KWALLET6\"";
        let msg = browser_import_error("Brave", unsup);
        assert!(msg.contains("unsupported keyring") && !msg.contains("Unlock"), "{msg}");
    }
    #[test]
    fn sapisidhash_authorization_is_the_sapisidhash_header_value() {
        assert_eq!(
            sapisidhash_authorization("my_sapisid", "https://music.youtube.com", 1_700_000_000),
            sapisidhash_header("my_sapisid", "https://music.youtube.com", 1_700_000_000)
        );
        assert!(
            sapisidhash_authorization("s", "https://music.youtube.com", 42)
                .starts_with("SAPISIDHASH 42_")
        );
    }

    #[test]
    fn parse_cookies_auto_detects_netscape_with_httponly_lines() {
        let netscape = "\
#HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t1900000000\tSAPISID\thttp_sap
.youtube.com\tTRUE\t/\tTRUE\t1800000000\tSID\tyt_sid
";
        let parsed = parse_cookies_auto(netscape).unwrap();
        assert_eq!(parsed.sapisid, "http_sap");
        assert!(parsed.cookie_header.contains("SAPISID=http_sap"));
        assert!(parsed.netscape_text.contains("#HttpOnly_.youtube.com"));
        assert_eq!(parsed.cookie_count, 2);
        assert_eq!(parsed.expires_at, Some(1_800_000_000));
    }

    #[test]
    fn parse_cookies_auto_detects_netscape_by_header_line_alone() {
        let netscape = "# Netscape HTTP Cookie File\n\
            .youtube.com\tTRUE\t/\tTRUE\t1900000000\tSAPISID\theader_sap\n";
        let parsed = parse_cookies_auto(netscape).unwrap();
        assert_eq!(parsed.sapisid, "header_sap");
    }

    #[test]
    fn parse_cookies_auto_raw_header_with_cookie_prefix() {
        let parsed = parse_cookies_auto("Cookie: SAPISID=raw_sap; PREF=tz=UTC").unwrap();
        assert_eq!(parsed.sapisid, "raw_sap");
        assert_eq!(parsed.cookie_header, "SAPISID=raw_sap; PREF=tz=UTC");
        assert_eq!(parsed.cookie_count, 2);
        assert_eq!(parsed.expires_at, None);
    }

    #[test]
    fn parse_cookies_auto_webview_cookie_manager_form() {
        let parsed =
            parse_cookies_auto("a=b; SAPISID=webview_sap; __Secure-3PAPISID=webview_3p").unwrap();
        assert_eq!(parsed.sapisid, "webview_sap");
        assert_eq!(parsed.cookie_count, 3);
        assert!(parsed.cookie_header.contains("__Secure-3PAPISID=webview_3p"));
    }

    #[test]
    fn parse_cookies_auto_rejects_non_youtube_domains() {
        let evil_only = "\
# Netscape HTTP Cookie File
.evil.com\tTRUE\t/\tTRUE\t1900000000\tSAPISID\tevil_sap
.example.org\tTRUE\t/\tTRUE\t1900000000\tSID\tevil_sid
";
        assert_eq!(
            parse_cookies_auto(evil_only),
            Err(YtmAuthError::NoYoutubeCookies)
        );

        let youtube_without_sapisid = "\
.youtube.com\tTRUE\t/\tTRUE\t1900000000\tPREF\ttz=UTC
";
        assert_eq!(
            parse_cookies_auto(youtube_without_sapisid),
            Err(YtmAuthError::MissingSapisid)
        );
    }

    #[test]
    fn parse_cookies_auto_rejects_oversize_input() {
        let oversize_raw = format!("SAPISID={}", "x".repeat(MAX_COOKIE_HEADER_BYTES));
        assert_eq!(
            parse_cookies_auto(&oversize_raw),
            Err(YtmAuthError::TooLarge)
        );

        let oversize_file = format!(
            "# Netscape HTTP Cookie File\n.youtube.com\tTRUE\t/\tTRUE\t1900000000\tSAPISID\t{}",
            "x".repeat(MAX_COOKIES_FILE_BYTES)
        );
        assert_eq!(
            parse_cookies_auto(&oversize_file),
            Err(YtmAuthError::TooLarge)
        );
    }

    #[test]
    fn session_cookies_report_no_expiry() {
        let netscape = ".youtube.com\tTRUE\t/\tTRUE\t0\tSAPISID\tsession_sap\n";
        let parsed = parse_cookies_auto(netscape).unwrap();
        assert_eq!(parsed.sapisid, "session_sap");
        assert_eq!(parsed.expires_at, None);
    }

    #[test]
    fn debug_output_never_contains_cookie_values() {
        let raw = parse_raw_cookie_header("SAPISID=topsecret_sap; SID=topsecret_sid").unwrap();
        let dbg = format!("{raw:?}");
        assert!(dbg.contains("<redacted>"));
        assert!(!dbg.contains("topsecret_sap"));
        assert!(!dbg.contains("topsecret_sid"));
    }

    #[test]
    fn error_messages_never_contain_cookie_values() {
        let oversize = format!("SAPISID={}", "s3cr3t".repeat(MAX_COOKIE_HEADER_BYTES));
        let err = parse_cookies_auto(&oversize).unwrap_err();
        assert!(!err.to_string().contains("s3cr3t"), "{err}");

        let err = parse_raw_cookie_header("SAPISID=s3cr3t; bad(name=s3cr3t").unwrap_err();
        assert!(!err.to_string().contains("s3cr3t"), "{err}");
        assert!(!format!("{err:?}").contains("s3cr3t"), "{err:?}");

        let err = parse_raw_cookie_header("PREF=tz=UTC").unwrap_err();
        assert_eq!(err, YtmAuthError::MissingSapisid);
    }

    #[test]
    fn valid_cookie_name_and_value_checks() {
        assert!(is_valid_cookie_name("SAPISID"));
        assert!(is_valid_cookie_name("__Secure-3PAPISID"));
        assert!(!is_valid_cookie_name(""));
        assert!(!is_valid_cookie_name("a;b"));
        assert!(!is_valid_cookie_name("a=b"));
        assert!(is_valid_cookie_value("tz=UTC"));
        assert!(!is_valid_cookie_value("a\tb"));
        assert!(!is_valid_cookie_value("a\nb"));
    }

    #[test]
    fn pick_sapisid_prefers_sapisid_then_3p_then_1p_last_wins() {
        let pairs = vec![
            ("__Secure-1PAPISID".to_owned(), "one_p".to_owned()),
            ("__Secure-3PAPISID".to_owned(), "three_p".to_owned()),
        ];
        assert_eq!(pick_sapisid(&pairs).as_deref(), Some("three_p"));

        let pairs = vec![
            ("SAPISID".to_owned(), "old".to_owned()),
            ("SAPISID".to_owned(), "new".to_owned()),
            ("SAPISID".to_owned(), "  ".to_owned()),
        ];
        assert_eq!(pick_sapisid(&pairs).as_deref(), Some("new"));

        let pairs = vec![
            ("SAPISID".to_owned(), "old".to_owned()),
            ("SID".to_owned(), "sid".to_owned()),
            ("SAPISID".to_owned(), "new".to_owned()),
        ];
        assert_eq!(format_cookie_header(&pairs), "SID=sid; SAPISID=new");
    }

    #[test]
    fn netscape_and_raw_parsers_filter_domains_and_signout() {
        let netscape = "\
# Netscape HTTP Cookie File
.evil.com\tTRUE\t/\tTRUE\t1900000000\tevil\t1
.youtube.com\tTRUE\t/\tTRUE\t1900000000\tSAPISID\tsecret_sap
.youtube.com\tTRUE\t/\tTRUE\t1900000000\tSID\tyt_sid
#HttpOnly_.google.com\tTRUE\t/\tTRUE\t1900000000\tSID\tgoogle_sid
";
        let parsed = parse_netscape_cookies(netscape).unwrap();
        assert!(!parsed.cookie_header.contains("evil="));
        assert!(parsed.cookie_header.contains("SAPISID=secret_sap"));
        assert!(parsed.cookie_header.contains("SID=yt_sid"));
        assert!(!parsed.cookie_header.contains("google_sid"));
        assert!(parsed.netscape_text.contains("google_sid"));
        assert_eq!(parsed.sapisid, "secret_sap");
        assert!(format!("{parsed:?}").contains("<redacted>"));
        assert!(!format!("{parsed:?}").contains("secret_sap"));
        assert_eq!(parsed.cookie_count, 2);
        assert_eq!(parsed.expires_at, Some(1_900_000_000));

        let raw = parse_raw_cookie_header("Cookie: __Secure-3PAPISID=abc123; PREF=tz=UTC").unwrap();
        assert_eq!(raw.sapisid, "abc123");
        assert!(raw.netscape_text.contains(".youtube.com\tTRUE\t/\tTRUE"));
        assert_eq!(raw.cookie_count, 2);
        assert_eq!(raw.expires_at, None);
    }

}
