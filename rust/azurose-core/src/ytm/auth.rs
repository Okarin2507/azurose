//! Ported from Azurose for Linux `azurose-linux/src/ytm/auth.rs`.
//!
//! Pure YouTube Music cookie/auth helpers only: SHA-1, the SAPISIDHASH
//! Authorization header, and parsing/validation of Netscape `cookies.txt`
//! files and raw `Cookie:` headers. No files, processes, browsers or
//! network access live here; the desktop browser-import and storage code
//! was intentionally not ported.

use std::collections::{HashMap, HashSet};
use std::fmt::{self, Write as _};
use std::time::{SystemTime, UNIX_EPOCH};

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha1_matches_nist_vectors() {
        assert_eq!(sha1_hex(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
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
    fn sapisidhash_authorization_is_the_sapisidhash_header_value() {
        // The desktop sends a single SAPISIDHASH value (no 1P/3P variants).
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
    fn cookie_domain_allow_list_rejects_foreign_hosts() {
        assert!(is_youtube_cookie_domain(".youtube.com"));
        assert!(is_youtube_cookie_domain("music.youtube.com"));
        assert!(!is_youtube_cookie_domain(".google.com"));
        assert!(is_allowed_cookie_domain(".youtube.com"));
        assert!(is_allowed_cookie_domain("music.youtube.com"));
        assert!(is_allowed_cookie_domain(".google.com"));
        assert!(!is_allowed_cookie_domain(".youtube.com.evil.com"));
        assert!(!is_allowed_cookie_domain("notyoutube.com"));
        assert!(!is_allowed_cookie_domain("example.org"));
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

    #[test]
    fn parse_netscape_expiry_handles_firefox_142_floats_and_chromium_timestamps() {
        assert_eq!(parse_netscape_expiry("1798765432.512"), 1_798_765_432);
        assert_eq!(parse_netscape_expiry("1798765432.0"), 1_798_765_432);
        assert_eq!(
            parse_netscape_expiry(" 13400000000000001 "),
            13_400_000_000_000_001
        );
        assert_eq!(parse_netscape_expiry("0"), 0);
        assert_eq!(parse_netscape_expiry(""), 0);
        assert_eq!(parse_netscape_expiry("-1"), 0);
        assert_eq!(parse_netscape_expiry("1.2.3"), 0);

        let ff142_jar = "# Netscape HTTP Cookie File\n\
            .youtube.com\tTRUE\t/\tTRUE\t1798765432.512\tSAPISID\tff_sap\n";
        let parsed = parse_netscape_cookies(ff142_jar).unwrap();
        assert!(
            parsed
                .netscape_text
                .contains("\t1798765432\tSAPISID\tff_sap")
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
        // Earliest non-zero expiry among the header cookies.
        assert_eq!(parsed.expires_at, Some(1_800_000_000));
    }

    #[test]
    fn parse_cookies_auto_detects_netscape_by_header_line_alone() {
        // Only the header marks this as Netscape; it must not be treated as
        // a (malformed) raw cookie header.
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
        // Android WebView CookieManager.getCookie("https://music.youtube.com")
        let parsed =
            parse_cookies_auto("a=b; SAPISID=webview_sap; __Secure-3PAPISID=webview_3p").unwrap();
        // SAPISID itself wins over the 3P fallback, as on the desktop.
        assert_eq!(parsed.sapisid, "webview_sap");
        assert_eq!(parsed.cookie_count, 3);
        assert!(
            parsed
                .cookie_header
                .contains("__Secure-3PAPISID=webview_3p")
        );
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

        // Invalid entry name carrying a secret value must not be echoed.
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

        // format_cookie_header deduplicates by name (last wins) without
        // skipping empty values, exactly as on the desktop.
        let pairs = vec![
            ("SAPISID".to_owned(), "old".to_owned()),
            ("SID".to_owned(), "sid".to_owned()),
            ("SAPISID".to_owned(), "new".to_owned()),
        ];
        assert_eq!(format_cookie_header(&pairs), "SID=sid; SAPISID=new");
    }
}
