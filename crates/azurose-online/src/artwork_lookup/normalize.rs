use std::time::{SystemTime, UNIX_EPOCH};

const MAX_DISCORD_IMAGE_LEN: usize = 256;
const MAX_DOWNLOAD_URL_LEN: usize = 2048;

const ALLOWED_ARTWORK_HOSTS: &[&str] = &[
    "mzstatic.com",
    "coverartarchive.org",
    "archive.org",
    "dzcdn.net",
    "discogs.com",
    // Artist pictures only.
    "music.126.net",
    "theaudiodb.com",
    "fanart.tv",
];

const YTM_ARTWORK_HOSTS: &[&str] = &[
    "lh3.googleusercontent.com",
    "yt3.googleusercontent.com",
    "yt3.ggpht.com",
    "lh3.ggpht.com",
    "ytimg.com",
];

const YTM_RESIZABLE_HOSTS: &[&str] = &[
    "lh3.googleusercontent.com",
    "yt3.googleusercontent.com",
    "yt3.ggpht.com",
    "lh3.ggpht.com",
];

const SINGLE_WORD_EDITION_KEYWORDS: &[&str] = &[
    "disc",
    "cd",
    "deluxe",
    "edition",
    "remaster",
    "remastered",
    "version",
    "flac",
    "mp3",
    "aac",
    "wav",
    "alac",
    "bit",
    "khz",
    "explicit",
    "clean",
    "bonus",
    "complete",
    "expanded",
    "special",
    "limited",
    "anniversary",
    "standard",
];

const AMBIGUOUS_ALBUM_ONLY_TITLES: &[&str] = &[
    "greatest hits",
    "best of",
    "soundtrack",
    "original soundtrack",
    "ost",
    "anthology",
    "collection",
    "compilation",
    "live",
    "unplugged",
    "demos",
    "b sides",
];

pub fn now_unix_u64() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub fn is_generic_album(s: &str) -> bool {
    let lower = collapse_spaces(s).to_lowercase();
    lower.is_empty()
        || lower.starts_with("unknown album")
        || matches!(
            lower.as_str(),
            "unknown"
                | "singles"
                | "single"
                | "misc"
                | "various"
                | "none"
                | "n/a"
                | "untitled"
                | "no album"
                | "downloads"
                | "download"
                | "music"
        )
}

pub fn is_generic_artist(s: &str) -> bool {
    let lower = collapse_spaces(s).to_lowercase();
    lower.is_empty()
        || matches!(
            lower.as_str(),
            "unknown artist"
                | "unknown"
                | "various artists"
                | "various"
                | "v.a."
                | "va"
                | "v/a"
                | "compilation"
                | "none"
                | "n/a"
        )
}

pub(super) fn is_ambiguous_album_only(album: &str) -> bool {
    let norm = normalize_for_match(album);
    norm.chars().count() < 4 || AMBIGUOUS_ALBUM_ONLY_TITLES.contains(&norm.as_str())
}

/// Extracts the leading artist name when tags list multiple collaborations or features.
pub fn primary_artist(artist: &str) -> &str {
    azurose_core::split_artists(artist)
        .into_iter()
        .next()
        .unwrap_or_else(|| artist.trim())
}

/// Strips trailing edition/disc/format annotations for fallback album searches.
pub fn clean_album_title(album: &str) -> String {
    let mut current = collapse_spaces(album);
    loop {
        let trimmed = current.trim_end();
        if let Some(stripped) = strip_trailing_bracket_edition(trimmed, '(', ')')
            .or_else(|| strip_trailing_bracket_edition(trimmed, '[', ']'))
            .or_else(|| strip_trailing_disc_suffix(trimmed))
        {
            let next = stripped.trim().to_owned();
            if !next.is_empty() && next != current {
                current = next;
                continue;
            }
        }
        break;
    }
    current
}

/// Keywords that mark a bracketed track annotation (`(feat. X)`, `[Remastered]`, …) for
/// removal by [`clean_track_title`]. Compared against the lowercased inner text.
const TRACK_BRACKET_KEYWORDS: &[&str] = &[
    "tv size",
    "tvsize",
    "short ver",
    "shortver",
    "feat.",
    "feat",
    "ft.",
    "ft",
    "featuring",
    "remastered",
    "remaster",
    "official",
    "audio",
    "lyrics",
    "lyric",
    "ver.",
    "ver",
    "version",
    "live",
];

fn bracket_is_track_noise(inner: &str) -> bool {
    let lower = inner.trim().to_lowercase();
    // `ver2`/`ver.2` version tags (Kotlin `ver\.?`): a digit right after `ver`/`ver.` is
    // noise. Intentional divergence from Kotlin: `(Very …)` is kept — the Kotlin prefix
    // match would strip it, the stricter digit requirement here does not.
    if let Some(rest) = lower
        .strip_prefix("ver.")
        .or_else(|| lower.strip_prefix("ver"))
        && rest.starts_with(|c: char| c.is_ascii_digit())
    {
        return true;
    }
    TRACK_BRACKET_KEYWORDS.iter().any(|kw| {
        lower == *kw
            || lower
                .strip_prefix(kw)
                .is_some_and(|rest| !rest.is_empty() && !rest.starts_with(|c: char| c.is_alphanumeric()))
    })
}

/// Strips feat./remaster/live annotations from a song title for broader lyric and cover
/// search recall (the Android `LookupNormalize.cleanTrackTitle` port, WP6.6): bracketed
/// annotations anywhere in the title go first, then a trailing `- remaster…`/`- live at…`
/// suffix. Falls back to the collapsed title when nothing would remain.
///
/// Intentional divergence from the Kotlin regexes (review r1): `(Very …)` is kept — the
/// Kotlin `ver\.?` prefix would strip it; here only `ver`/`ver.` followed by a digit
/// (`ver2`) counts as a version tag.
pub fn clean_track_title(title: &str) -> String {
    let collapsed = collapse_spaces(title);
    let mut current = collapsed.clone();
    loop {
        let mut next: Option<String> = None;
        let bytes: Vec<(usize, char)> = current.char_indices().collect();
        for &(pos, ch) in &bytes {
            let close = match ch {
                '(' => ')',
                '[' => ']',
                _ => continue,
            };
            let Some(end) = current[pos..].find(close) else {
                continue;
            };
            let end = pos + end;
            let inner = &current[pos + ch.len_utf8()..end];
            if bracket_is_track_noise(inner) {
                let mut stripped = String::with_capacity(current.len());
                stripped.push_str(&current[..pos]);
                stripped.push_str(&current[end + close.len_utf8()..]);
                next = Some(collapse_spaces(&stripped));
                break;
            }
        }
        match next {
            Some(stripped) if !stripped.is_empty() && stripped != current => {
                current = stripped;
            }
            _ => break,
        }
    }
    if let Some(idx) = trailing_track_dash_suffix(&current) {
        let stripped = collapse_spaces(&current[..idx]);
        if !stripped.is_empty() {
            current = stripped;
        }
    }
    if current.is_empty() {
        collapsed
    } else {
        current
    }
}

/// Byte index of the last trailing dash suffix (`-`/`–`/`—`, surrounding spaces optional
/// per the Kotlin `\s*[-–—]\s*` pattern, so `Song-Remastered` counts) whose tail only
/// carries a track-noise keyword (`remastered 2011`, `single version`, `radio edit`,
/// `live at Wembley`).
fn trailing_track_dash_suffix(s: &str) -> Option<usize> {
    let mut best = None;
    for (pos, ch) in s.char_indices() {
        if !matches!(ch, '-' | '–' | '—') {
            continue;
        }
        let tail = s[pos + ch.len_utf8()..].trim().to_lowercase();
        let words: Vec<&str> = tail.split_whitespace().collect();
        let is_noise = (!words.is_empty()
            && (words[0] == "remaster" || words[0] == "remastered")
            && words.len() <= 2)
            || tail == "single version"
            || tail == "radio edit"
            || words.first() == Some(&"live")
                && (words.len() == 1 || words.get(1) == Some(&"at"));
        if is_noise {
            best = Some(pos);
        }
    }
    best
}

fn strip_trailing_bracket_edition(s: &str, open: char, close: char) -> Option<&str> {
    if !s.ends_with(close) {
        return None;
    }
    let start = s.rfind(open)?;
    let inner = s[start + open.len_utf8()..s.len() - close.len_utf8()].to_lowercase();
    let words: Vec<&str> = inner
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let has_edition_word = words
        .iter()
        .any(|w| SINGLE_WORD_EDITION_KEYWORDS.contains(w))
        || words
            .windows(2)
            .any(|w| w == ["live", "at"] || w == ["hi", "res"]);
    has_edition_word.then_some(&s[..start])
}

fn strip_trailing_disc_suffix(s: &str) -> Option<&str> {
    let lower = s.to_ascii_lowercase();
    for prefix in [" disc ", " cd "] {
        if let Some(idx) = lower.rfind(prefix) {
            let tail = lower[idx + prefix.len()..].trim();
            if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) {
                return Some(&s[..idx]);
            }
        }
    }
    None
}

pub fn contains_cjk(s: &str) -> bool {
    s.chars().any(|ch| {
        matches!(
            ch,
            '\u{1100}'..='\u{11ff}'
                | '\u{3040}'..='\u{30ff}'
                | '\u{3400}'..='\u{4dbf}'
                | '\u{4e00}'..='\u{9fff}'
                | '\u{ac00}'..='\u{d7af}'
                | '\u{ff65}'..='\u{ff9f}'
        )
    })
}

pub(super) fn extract_https_host(url: &str) -> Option<&str> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") || !trimmed.bytes().all(|b| matches!(b, 0x21..=0x7e)) {
        return None;
    }
    let after_scheme = &trimmed["https://".len()..];
    let authority_end = after_scheme
        .find(['/', '?', '#'])
        .unwrap_or(after_scheme.len());
    let authority = &after_scheme[..authority_end];
    if authority.is_empty() || authority.contains(['@', '\\', '%']) {
        return None;
    }
    let (host, port) = match authority.split_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (authority, None),
    };
    if host.is_empty() {
        return None;
    }
    if let Some(p) = port
        && (p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    Some(host)
}

pub(crate) fn resolve_redirect_url(base_url: &str, location: &str) -> Option<String> {
    let loc = normalize_https(location);
    if loc.starts_with("https://") {
        return Some(loc);
    }
    if loc.starts_with('/') {
        let host = extract_https_host(base_url)?;
        return Some(format!("https://{host}{loc}"));
    }
    None
}

fn host_matches(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

fn validate_https_cdn_url(url: &str, max_len: usize) -> Option<String> {
    let trimmed = url.trim();
    if trimmed.len() > max_len {
        return None;
    }
    let host = extract_https_host(trimmed)?.to_ascii_lowercase();
    let allowed = ALLOWED_ARTWORK_HOSTS
        .iter()
        .any(|domain| host_matches(&host, domain));
    allowed.then(|| trimmed.to_owned())
}

/// Validates that a remote artwork URL is safe, HTTPS, within Discord's 256-char limit,
/// and hosted on one of the expected CDN domains.
pub fn validate_artwork_url(url: &str) -> Option<String> {
    validate_https_cdn_url(url, MAX_DISCORD_IMAGE_LEN)
}

pub(super) fn validate_download_url(url: &str) -> Option<String> {
    validate_https_cdn_url(url, MAX_DOWNLOAD_URL_LEN)
}

fn host_in_list(host: &str, domains: &[&str]) -> bool {
    domains.iter().any(|domain| host_matches(host, domain))
}

fn rewrite_googleusercontent_size(url: &str) -> String {
    let without_fragment = url.split('#').next().unwrap_or(url);
    let (base, query) = match without_fragment.split_once('?') {
        Some((b, q)) => (b, Some(q)),
        None => (without_fragment, None),
    };
    let stem = match base.rfind('=') {
        Some(eq) if !base[eq..].contains('/') => &base[..eq],
        _ => base,
    };
    let resized = format!("{stem}=w512-h512-l90-rj");
    match query {
        Some(q) => format!("{resized}?{q}"),
        None => resized,
    }
}

fn extract_https_path(url: &str) -> &str {
    let after_scheme = url.trim().strip_prefix("https://").unwrap_or("");
    let Some(delim) = after_scheme.find(['/', '?', '#']) else {
        return "";
    };
    if !after_scheme[delim..].starts_with('/') {
        return "";
    }
    let tail = &after_scheme[delim..];
    let end = tail.find(['?', '#']).unwrap_or(tail.len());
    &tail[..end]
}

fn has_disallowed_path_segment(path: &str) -> bool {
    if path.contains('\\') || path.split('/').any(|seg| seg == "..") {
        return true;
    }
    let lower = path.to_ascii_lowercase();
    lower.contains("%2e") || lower.contains("%2f") || lower.contains("%5c")
}

fn is_allowed_ytm_artwork_url(host: &str, url: &str) -> bool {
    if host_in_list(host, YTM_ARTWORK_HOSTS) {
        return true;
    }
    let path = extract_https_path(url);
    if has_disallowed_path_segment(path) {
        return false;
    }
    // Mix cards (Replay Mix, Archive Mix, Supermix) serve artwork from music.youtube.com/image/...
    if host == "music.youtube.com" && path.starts_with("/image/") {
        return true;
    }
    // Recap and Liked Music cards serve static artwork from www.gstatic.com.
    if host == "www.gstatic.com"
        && (path.starts_with("/youtube/media/ytm/") || path.starts_with("/music/"))
    {
        return true;
    }
    false
}

fn normalize_ytm_url(raw: &str, max_len: usize) -> Option<String> {
    let https = normalize_https(raw);
    if https.len() > MAX_DOWNLOAD_URL_LEN {
        return None;
    }
    let host = extract_https_host(&https)?.to_ascii_lowercase();
    if !is_allowed_ytm_artwork_url(&host, &https) {
        return None;
    }
    let normalized = if host_in_list(&host, YTM_RESIZABLE_HOSTS) {
        rewrite_googleusercontent_size(&https)
    } else {
        https
    };
    (normalized.len() <= max_len).then_some(normalized)
}

/// Validates and normalizes a YouTube Music thumbnail URL for Discord RPC (`<= 256` chars),
/// rewriting Google artwork CDN size suffixes to `=w512-h512-l90-rj`.
pub fn normalize_ytm_artwork_url(raw: &str) -> Option<String> {
    normalize_ytm_url(raw, MAX_DISCORD_IMAGE_LEN)
}

/// Validates a YouTube Music artwork download URL (up to `MAX_DOWNLOAD_URL_LEN` chars),
/// rewriting Google artwork CDN size suffixes to `=w512-h512-l90-rj`.
pub fn validate_ytm_download_url(raw: &str) -> Option<String> {
    normalize_ytm_url(raw, MAX_DOWNLOAD_URL_LEN)
}

pub(super) fn normalize_https(raw: &str) -> String {
    let trimmed = raw.trim();
    // `get(..7)`, not `[..7]`: byte 7 can sit inside a multibyte char (`"abcdef€x"`),
    // and slicing there panics (WP6.6 review r1).
    if trimmed
        .get(..7)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("http://"))
    {
        format!("https://{}", &trimmed[7..])
    } else {
        trimmed.to_owned()
    }
}

pub fn provider_for_url(url: &str) -> Option<&'static str> {
    let host = extract_https_host(url)?.to_ascii_lowercase();
    if host_matches(&host, "mzstatic.com") {
        Some("itunes")
    } else if host_matches(&host, "dzcdn.net") {
        Some("deezer")
    } else if host_matches(&host, "coverartarchive.org") || host_matches(&host, "archive.org") {
        Some("musicbrainz")
    } else if host_matches(&host, "discogs.com") {
        Some("discogs")
    } else {
        None
    }
}

pub fn upgrade_itunes_artwork_url(raw: &str) -> Option<String> {
    let normalized = normalize_https(raw);
    let upgraded = if normalized.contains("/100x100bb") {
        normalized.replacen("/100x100bb", "/512x512bb", 1)
    } else if normalized.contains("/60x60bb") {
        normalized.replacen("/60x60bb", "/512x512bb", 1)
    } else {
        normalized
    };
    validate_artwork_url(&upgraded)
}

pub fn is_valid_mbid(id: &str) -> bool {
    if id.len() != 36 {
        return false;
    }
    id.char_indices().all(|(idx, ch)| match idx {
        8 | 13 | 18 | 23 => ch == '-',
        _ => ch.is_ascii_hexdigit(),
    })
}

pub fn escape_lucene(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if matches!(
            ch,
            '+' | '-'
                | '&'
                | '|'
                | '!'
                | '('
                | ')'
                | '{'
                | '}'
                | '['
                | ']'
                | '^'
                | '"'
                | '~'
                | '*'
                | '?'
                | ':'
                | '\\'
                | '/'
        ) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

pub(crate) fn collapse_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn norm_key(s: &str) -> String {
    collapse_spaces(s).to_lowercase()
}

pub(crate) fn normalize_for_match(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_space = true;
    for ch in s.chars() {
        if matches!(ch, '\'' | '\u{2018}' | '\u{2019}') {
            continue;
        }
        for lc in ch.to_lowercase() {
            if lc.is_alphanumeric() {
                out.push(lc);
                last_space = false;
            } else if !last_space {
                out.push(' ');
                last_space = true;
            }
        }
    }
    out.trim().to_owned()
}

#[cfg(test)]
mod tests;
