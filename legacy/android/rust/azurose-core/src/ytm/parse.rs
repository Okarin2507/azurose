//! Ported from Azurose for Linux (`azurose-linux/src/ytm/innertube.rs`): pure YouTube
//! Music (Innertube) JSON response parsers. No HTTP lives here; the Kotlin layer sends
//! the requests and hands the raw JSON bodies to these parsers.

use std::collections::HashSet;

use serde_json::Value;

use crate::models::split_artists;

use super::models::{
    YtmAlbumCard, YtmArtistCard, YtmArtistDetail, YtmCollectionDetail, YtmHomeFeed,
    YtmPlaylistCard, YtmRadioPage, YtmSearchFilter, YtmSearchResults, YtmShelf, YtmShelfItem,
    YtmTimedLyrics, YtmTrack, is_valid_video_id,
};

const MAX_SEARCH_ITEMS: usize = 50;
const MAX_DOWNLOAD_URL_LEN: usize = 2048;

const YTM_ARTWORK_HOSTS: &[&str] = &[
    "lh3.googleusercontent.com",
    "yt3.googleusercontent.com",
    "yt3.ggpht.com",
    "lh3.ggpht.com",
    "i.ytimg.com",
];

const YTM_RESIZABLE_HOSTS: &[&str] = &[
    "lh3.googleusercontent.com",
    "yt3.googleusercontent.com",
    "yt3.ggpht.com",
    "lh3.ggpht.com",
];

fn collapse_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn host_matches(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

fn host_in_list(host: &str, domains: &[&str]) -> bool {
    domains.iter().any(|domain| host_matches(host, domain))
}

fn extract_https_host(url: &str) -> Option<&str> {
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

/// Validates a YouTube Music thumbnail URL (HTTPS, artwork host allowlist, length cap),
/// rewriting Google artwork CDN size suffixes to `=w512-h512-l90-rj`.
fn validate_thumbnail_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let https = match trimmed.strip_prefix("http://") {
        Some(rest) => format!("https://{rest}"),
        None => trimmed.to_owned(),
    };
    if https.len() > MAX_DOWNLOAD_URL_LEN {
        return None;
    }
    let host = extract_https_host(&https)?.to_ascii_lowercase();
    if !host_in_list(&host, YTM_ARTWORK_HOSTS) {
        return None;
    }
    let normalized = if host_in_list(&host, YTM_RESIZABLE_HOSTS) {
        rewrite_googleusercontent_size(&https)
    } else {
        https
    };
    (normalized.len() <= MAX_DOWNLOAD_URL_LEN).then_some(normalized)
}

fn clean_text(s: &str) -> String {
    collapse_spaces(&s.replace('\u{00a0}', " "))
}

pub fn runs_text(val: &Value) -> String {
    if let Some(simple) = val.get("simpleText").and_then(Value::as_str) {
        return clean_text(simple);
    }
    let Some(runs) = val.get("runs").and_then(Value::as_array) else {
        return String::new();
    };
    let mut out = String::new();
    for r in runs {
        if let Some(t) = r.get("text").and_then(Value::as_str) {
            out.push_str(t);
        }
    }
    clean_text(&out)
}

fn clean_artist(raw: &str) -> String {
    let trimmed = collapse_spaces(raw);
    let stripped = trimmed
        .strip_suffix(" - Topic")
        .or_else(|| trimmed.strip_suffix("-Topic"))
        .unwrap_or(&trimmed);
    let parts = split_artists(stripped);
    if parts.is_empty() {
        stripped.trim().to_owned()
    } else {
        parts.join(", ")
    }
}

pub fn parse_mm_ss(text: &str) -> Option<f64> {
    let trimmed = text.trim();
    if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_digit() || b == b':') {
        return None;
    }
    let mut parts = trimmed.rsplit(':');
    let secs = parts.next()?.parse::<u64>().ok()?;
    let mins = parts.next()?.parse::<u64>().ok()?;
    let hours = match parts.next() {
        Some(h) => h.parse::<u64>().ok()?,
        None => 0,
    };
    if parts.next().is_some() || secs >= 60 || (hours > 0 && mins >= 60) {
        return None;
    }
    let total = hours * 3600 + mins * 60 + secs;
    (total > 0).then_some(total as f64)
}

pub fn extract_thumbnail_url(val: &Value) -> Option<String> {
    let thumbs = val
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .or_else(|| val.pointer("/thumbnailRenderer/musicThumbnailRenderer/thumbnail/thumbnails"))
        .or_else(|| val.pointer("/thumbnail/musicThumbnailRenderer/thumbnails"))
        .or_else(|| val.pointer("/thumbnail/thumbnails"))
        .or_else(|| val.pointer("/croppedSquareThumbnailRenderer/thumbnail/thumbnails"))
        .and_then(Value::as_array)?;
    thumbs
        .iter()
        .filter_map(|t| {
            let url = t.get("url").and_then(Value::as_str)?;
            let valid = validate_thumbnail_url(url)?;
            let w = t.get("width").and_then(Value::as_u64).unwrap_or(0);
            Some((w, valid))
        })
        .max_by_key(|(w, _)| *w)
        .map(|(_, url)| url)
}

fn is_non_song_badge(item: &Value) -> bool {
    let badges = item
        .get("badges")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    for b in badges {
        let txt = b
            .pointer("/musicInlineBadgeRenderer/accessibilityData/accessibilityData/label")
            .or_else(|| b.pointer("/liveBadgeRenderer/label/runs/0/text"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        if txt.contains("live") || txt.contains("podcast") || txt.contains("episode") {
            return true;
        }
    }
    false
}

fn find_navigation_browse_id(val: &Value, prefix: &str) -> Option<String> {
    let mut found = None;
    fn walk(v: &Value, prefix: &str, out: &mut Option<String>) {
        if out.is_some() {
            return;
        }
        match v {
            Value::Object(map) => {
                if let Some(id) = v
                    .pointer("/browseEndpoint/browseId")
                    .and_then(Value::as_str)
                    && id.starts_with(prefix)
                {
                    *out = Some(id.to_owned());
                    return;
                }
                for child in map.values() {
                    walk(child, prefix, out);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    walk(child, prefix, out);
                }
            }
            _ => {}
        }
    }
    walk(val, prefix, &mut found);
    found
}

fn extract_video_and_playlist_id(item: &Value) -> Option<(String, Option<String>)> {
    let watch_paths = [
        item.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint"),
        item.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint"),
        item.pointer("/navigationEndpoint/watchEndpoint"),
    ];
    for ep in watch_paths.into_iter().flatten() {
        if let Some(vid) = ep.get("videoId").and_then(Value::as_str).map(str::trim)
            && is_valid_video_id(vid)
        {
            let pid = ep
                .get("playlistId")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            return Some((vid.to_owned(), pid));
        }
    }
    if let Some(vid) = item
        .pointer("/playlistItemData/videoId")
        .and_then(Value::as_str)
        .map(str::trim)
        && is_valid_video_id(vid)
    {
        return Some((vid.to_owned(), None));
    }
    None
}

fn has_live_or_podcast_run(raw_col: &str) -> bool {
    let lc = raw_col.to_ascii_lowercase();
    lc.contains("watching") || lc == "podcast" || lc.contains("episode") || lc == "live"
}

pub fn parse_responsive_track(item: &Value, allow_zero_dur: bool) -> Option<YtmTrack> {
    if is_non_song_badge(item) {
        return None;
    }
    // Podcast items use a non-music pageType or MPED browseId; skip cleanly.
    if find_navigation_browse_id(item, "MPED").is_some()
        || find_navigation_browse_id(item, "MPSP").is_some()
    {
        return None;
    }
    let (video_id, playlist_id) = extract_video_and_playlist_id(item)?;
    let cols = item.get("flexColumns").and_then(Value::as_array)?;
    let col_text = |idx: usize| -> String {
        cols.get(idx)
            .and_then(|c| c.get("musicResponsiveListItemFlexColumnRenderer"))
            .and_then(|r| r.get("text"))
            .map(runs_text)
            .unwrap_or_default()
    };
    let title = col_text(0);
    if title.is_empty() {
        return None;
    }

    let mut artist = String::new();
    let mut album = String::new();
    let mut duration_s = None;
    for col in cols.iter().skip(1) {
        let Some(txt_val) = col.pointer("/musicResponsiveListItemFlexColumnRenderer/text") else {
            continue;
        };
        let raw = runs_text(txt_val);
        if raw.is_empty() {
            continue;
        }
        for seg in raw.split('•') {
            let s = seg.trim();
            if s.is_empty() {
                continue;
            }
            if has_live_or_podcast_run(s) {
                return None;
            }
            if let Some(d) = parse_mm_ss(s) {
                duration_s = Some(d);
                continue;
            }
            let lc = s.to_ascii_lowercase();
            if lc == "song" || lc == "video" || lc.ends_with("views") || lc.ends_with("plays") {
                continue;
            }
            if artist.is_empty() {
                artist = clean_artist(s);
            } else if album.is_empty() {
                album = s.to_owned();
            }
        }
        // Fallback: if col(2) had runs not containing bullet and album is still empty.
        if !raw.contains('•')
            && album.is_empty()
            && find_navigation_browse_id(txt_val, "MPREb_").is_some()
        {
            album = raw;
        }
    }

    if duration_s.is_none()
        && let Some(fixed) = item.get("fixedColumns").and_then(Value::as_array)
    {
        for fc in fixed {
            if let Some(t) = fc.pointer("/musicResponsiveListItemFixedColumnRenderer/text")
                && let Some(d) = parse_mm_ss(&runs_text(t))
            {
                duration_s = Some(d);
                break;
            }
        }
    }

    let dur = duration_s.unwrap_or(0.0);
    if !allow_zero_dur && dur <= 0.0 {
        return None;
    }

    let artwork_url = extract_thumbnail_url(item);
    let artist_browse_id = find_navigation_browse_id(item, "UC");
    let album_browse_id = find_navigation_browse_id(item, "MPREb_");
    Some(YtmTrack::new(
        video_id,
        title,
        artist,
        album,
        dur,
        artwork_url,
        artist_browse_id,
        album_browse_id,
        playlist_id,
    ))
}

pub fn parse_panel_track(item: &Value) -> Option<YtmTrack> {
    let ep = item
        .pointer("/navigationEndpoint/watchEndpoint")
        .unwrap_or(item);
    let video_id = ep
        .get("videoId")
        .or_else(|| item.get("videoId"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| is_valid_video_id(id))?
        .to_owned();
    let title = item.get("title").map(runs_text).unwrap_or_default();
    if title.is_empty() {
        return None;
    }
    let long_byline = item
        .get("longBylineText")
        .or_else(|| item.get("shortBylineText"))
        .map(runs_text)
        .unwrap_or_default();
    let mut artist = String::new();
    let mut album = String::new();
    for seg in long_byline.split('•') {
        let s = seg.trim();
        if s.is_empty() || parse_mm_ss(s).is_some() {
            continue;
        }
        if has_live_or_podcast_run(s) {
            return None;
        }
        if artist.is_empty() {
            artist = clean_artist(s);
        } else if album.is_empty() {
            album = s.to_owned();
        }
    }
    let dur = item
        .get("lengthText")
        .and_then(|l| parse_mm_ss(&runs_text(l)))
        .unwrap_or(0.0);
    if dur <= 0.0 {
        return None;
    }
    let playlist_id = ep
        .get("playlistId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let artist_browse_id = find_navigation_browse_id(item, "UC");
    let album_browse_id = find_navigation_browse_id(item, "MPREb_");
    let artwork_url = extract_thumbnail_url(item);
    Some(YtmTrack::new(
        video_id,
        title,
        artist,
        album,
        dur,
        artwork_url,
        artist_browse_id,
        album_browse_id,
        playlist_id,
    ))
}

fn parse_album_card_from_responsive(item: &Value) -> Option<YtmAlbumCard> {
    let browse_id = item
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .filter(|id| id.starts_with("MPREb_"))
        .map(str::to_owned)
        .or_else(|| find_navigation_browse_id(item, "MPREb_"))?;
    let cols = item.get("flexColumns").and_then(Value::as_array)?;
    let title = cols
        .first()
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .map(runs_text)
        .unwrap_or_default();
    if title.is_empty() {
        return None;
    }
    let sub = cols
        .get(1)
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .map(runs_text)
        .unwrap_or_default();
    let mut artist = String::new();
    let mut year = None;
    for seg in sub.split('•').map(str::trim).filter(|s| !s.is_empty()) {
        let lc = seg.to_ascii_lowercase();
        if matches!(lc.as_str(), "album" | "single" | "ep") {
            continue;
        }
        if seg.len() == 4 && seg.bytes().all(|b| b.is_ascii_digit()) {
            year = Some(seg.to_owned());
            continue;
        }
        if artist.is_empty() {
            artist = clean_artist(seg);
        }
    }
    Some(YtmAlbumCard {
        browse_id,
        title,
        artist,
        year,
        artwork_url: extract_thumbnail_url(item),
    })
}

fn parse_artist_card_from_responsive(item: &Value) -> Option<YtmArtistCard> {
    let browse_id = item
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .filter(|id| id.starts_with("UC"))
        .map(str::to_owned)
        .or_else(|| find_navigation_browse_id(item, "UC"))?;
    let cols = item.get("flexColumns").and_then(Value::as_array)?;
    let name = cols
        .first()
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .map(runs_text)
        .unwrap_or_default();
    if name.is_empty() {
        return None;
    }
    let subtitle = cols
        .get(1)
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .map(runs_text)
        .unwrap_or_default();
    Some(YtmArtistCard {
        browse_id,
        name,
        subtitle,
        artwork_url: extract_thumbnail_url(item),
    })
}

fn parse_playlist_card_from_responsive(item: &Value) -> Option<YtmPlaylistCard> {
    let browse_id = item
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .filter(|id| id.starts_with("VL"))
        .map(str::to_owned)
        .or_else(|| find_navigation_browse_id(item, "VL"))?;
    let cols = item.get("flexColumns").and_then(Value::as_array)?;
    let title = cols
        .first()
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .map(runs_text)
        .unwrap_or_default();
    if title.is_empty() {
        return None;
    }
    let subtitle = cols
        .get(1)
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .map(runs_text)
        .unwrap_or_default();
    Some(YtmPlaylistCard {
        browse_id,
        title,
        subtitle,
        artwork_url: extract_thumbnail_url(item),
    })
}

fn extract_continuation_token(val: &Value) -> Option<String> {
    val.pointer("/nextContinuationData/continuation")
        .or_else(|| val.pointer("/continuationCommand/token"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

pub fn parse_search_response(root: &Value, filter: YtmSearchFilter) -> YtmSearchResults {
    fn walk(val: &Value, filter: YtmSearchFilter, out: &mut YtmSearchResults) {
        match val {
            Value::Object(map) => {
                if out.continuation.is_none()
                    && let Some(token) = extract_continuation_token(val)
                {
                    out.continuation = Some(token);
                }
                if let Some(item) = map.get("musicResponsiveListItemRenderer") {
                    match filter {
                        YtmSearchFilter::Songs => {
                            if out.tracks.len() < MAX_SEARCH_ITEMS
                                && let Some(t) = parse_responsive_track(item, false)
                            {
                                out.tracks.push(t);
                            }
                        }
                        YtmSearchFilter::Albums => {
                            if out.albums.len() < MAX_SEARCH_ITEMS
                                && let Some(a) = parse_album_card_from_responsive(item)
                            {
                                out.albums.push(a);
                            }
                        }
                        YtmSearchFilter::Artists => {
                            if out.artists.len() < MAX_SEARCH_ITEMS
                                && let Some(a) = parse_artist_card_from_responsive(item)
                            {
                                out.artists.push(a);
                            }
                        }
                        YtmSearchFilter::Playlists => {
                            if out.playlists.len() < MAX_SEARCH_ITEMS
                                && let Some(p) = parse_playlist_card_from_responsive(item)
                            {
                                out.playlists.push(p);
                            }
                        }
                    }
                    return;
                }
                for child in map.values() {
                    walk(child, filter, out);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    walk(child, filter, out);
                }
            }
            _ => {}
        }
    }

    let mut out = YtmSearchResults::default();
    walk(root, filter, &mut out);
    out
}

pub fn parse_collection_detail(
    browse_id: &str,
    root: &Value,
) -> (YtmCollectionDetail, Option<String>) {
    fn walk(
        val: &Value,
        detail: &mut YtmCollectionDetail,
        cont: &mut Option<String>,
        fallback_album: &str,
        fallback_art: &Option<String>,
    ) {
        match val {
            Value::Object(map) => {
                for hdr_key in [
                    "musicResponsiveHeaderRenderer",
                    "musicDetailHeaderRenderer",
                    "musicEditablePlaylistDetailHeaderRenderer",
                ] {
                    if let Some(hdr) = map.get(hdr_key) {
                        if detail.title.is_empty()
                            && let Some(t) = hdr.get("title")
                        {
                            detail.title = runs_text(t);
                        }
                        if detail.subtitle.is_empty()
                            && let Some(s) = hdr.get("subtitle")
                        {
                            detail.subtitle = runs_text(s);
                        }
                        if detail.description.is_empty()
                            && let Some(d) = hdr.get("description")
                        {
                            detail.description = runs_text(d);
                        }
                        if detail.artwork_url.is_none() {
                            detail.artwork_url = extract_thumbnail_url(hdr);
                        }
                        if detail.artist_browse_id.is_none() {
                            detail.artist_browse_id = find_navigation_browse_id(hdr, "UC");
                        }
                    }
                }
                if let Some(item) = map.get("musicResponsiveListItemRenderer")
                    && let Some(mut t) = parse_responsive_track(item, false)
                {
                    if t.album.is_empty() && detail.is_album && !fallback_album.is_empty() {
                        t.album = fallback_album.to_owned();
                    }
                    if t.artwork_url.is_none() {
                        t.artwork_url = fallback_art.clone();
                    }
                    if t.artist_browse_id.is_none() {
                        t.artist_browse_id = detail.artist_browse_id.clone();
                    }
                    if t.album_browse_id.is_none() && detail.is_album {
                        t.album_browse_id = Some(detail.browse_id.clone());
                    }
                    detail.tracks.push(t);
                }
                if cont.is_none()
                    && let Some(token) = extract_continuation_token(val)
                {
                    *cont = Some(token);
                }
                for child in map.values() {
                    walk(child, detail, cont, fallback_album, fallback_art);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    walk(child, detail, cont, fallback_album, fallback_art);
                }
            }
            _ => {}
        }
    }

    let mut detail = YtmCollectionDetail {
        browse_id: browse_id.to_owned(),
        title: String::new(),
        subtitle: String::new(),
        description: String::new(),
        artwork_url: None,
        is_album: browse_id.starts_with("MPREb_"),
        artist_browse_id: None,
        tracks: Vec::new(),
        continuation: None,
    };
    let mut cont = None;
    walk(root, &mut detail, &mut cont, "", &None);
    detail.continuation = cont.clone();
    // Second pass fills album title / cover from header when header appeared after/beside items.
    if detail.is_album || detail.artwork_url.is_some() || detail.artist_browse_id.is_some() {
        for t in &mut detail.tracks {
            if t.album.is_empty() && detail.is_album && !detail.title.is_empty() {
                t.album = detail.title.clone();
            }
            if t.artwork_url.is_none() {
                t.artwork_url = detail.artwork_url.clone();
            }
            if t.artist_browse_id.is_none() {
                t.artist_browse_id = detail.artist_browse_id.clone();
            }
            if t.album_browse_id.is_none() && detail.is_album {
                t.album_browse_id = Some(detail.browse_id.clone());
            }
        }
    }
    (detail, cont)
}

pub fn parse_next_response(root: &Value) -> YtmRadioPage {
    fn walk(
        val: &Value,
        tracks: &mut Vec<YtmTrack>,
        seen: &mut HashSet<String>,
        lyrics_id: &mut Option<String>,
    ) {
        match val {
            Value::Object(map) => {
                if lyrics_id.is_none()
                    && let Some(id) = val
                        .pointer("/endpoint/browseEndpoint/browseId")
                        .and_then(Value::as_str)
                        .filter(|id| id.starts_with("MPLYt"))
                {
                    *lyrics_id = Some(id.to_owned());
                }
                // A song / video pair: only the primary entry is a queue item; its
                // counterpart (the other version) must not become a second track.
                if let Some(wrapper) = map.get("playlistPanelVideoWrapperRenderer") {
                    if let Some(panel) =
                        wrapper.pointer("/primaryRenderer/playlistPanelVideoRenderer")
                        && let Some(t) = parse_panel_track(panel)
                        && seen.insert(t.video_id.clone())
                    {
                        tracks.push(t);
                    }
                    return;
                }
                if let Some(panel) = map.get("playlistPanelVideoRenderer")
                    && let Some(t) = parse_panel_track(panel)
                    && seen.insert(t.video_id.clone())
                {
                    tracks.push(t);
                }
                for child in map.values() {
                    walk(child, tracks, seen, lyrics_id);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    walk(child, tracks, seen, lyrics_id);
                }
            }
            _ => {}
        }
    }

    let mut tracks = Vec::new();
    let mut seen = HashSet::new();
    let mut lyrics_browse_id = None;
    walk(root, &mut tracks, &mut seen, &mut lyrics_browse_id);
    YtmRadioPage {
        tracks,
        lyrics_browse_id,
    }
}

fn parse_two_row_track(item: &Value) -> Option<YtmTrack> {
    if is_non_song_badge(item)
        || find_navigation_browse_id(item, "MPED").is_some()
        || find_navigation_browse_id(item, "MPSP").is_some()
    {
        return None;
    }
    let ep = item
        .pointer("/navigationEndpoint/watchEndpoint")
        .or_else(|| item.pointer("/thumbnailOverlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint"))?;
    let video_id = ep
        .get("videoId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| is_valid_video_id(id))?
        .to_owned();
    let title = item.get("title").map(runs_text).unwrap_or_default();
    if title.is_empty() {
        return None;
    }
    let subtitle = item.get("subtitle").map(runs_text).unwrap_or_default();
    let mut artist = String::new();
    let mut album = String::new();
    let mut duration = 0.0;
    for seg in subtitle.split('•').map(str::trim).filter(|s| !s.is_empty()) {
        if has_live_or_podcast_run(seg) {
            return None;
        }
        if let Some(d) = parse_mm_ss(seg) {
            duration = d;
            continue;
        }
        let lc = seg.to_ascii_lowercase();
        if matches!(lc.as_str(), "song" | "video") || lc.ends_with("views") || lc.ends_with("plays")
        {
            continue;
        }
        if artist.is_empty() {
            artist = clean_artist(seg);
        } else if album.is_empty() {
            album = seg.to_owned();
        }
    }
    let playlist_id = ep
        .get("playlistId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    Some(YtmTrack::new(
        video_id,
        title,
        artist,
        album,
        duration,
        extract_thumbnail_url(item),
        find_navigation_browse_id(item, "UC"),
        find_navigation_browse_id(item, "MPREb_"),
        playlist_id,
    ))
}

fn parse_two_row_item(item: &Value) -> Option<YtmShelfItem> {
    if let Some(track) = parse_two_row_track(item) {
        return Some(YtmShelfItem::Track(track));
    }
    let bid = item
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .map(str::trim)?;
    let title = item.get("title").map(runs_text).unwrap_or_default();
    if title.is_empty() {
        return None;
    }
    let sub = item.get("subtitle").map(runs_text).unwrap_or_default();
    let art = extract_thumbnail_url(item);

    if bid.starts_with("MPREb_") {
        let mut artist = String::new();
        let mut year = None;
        for seg in sub.split('•').map(str::trim).filter(|s| !s.is_empty()) {
            let lc = seg.to_ascii_lowercase();
            if matches!(lc.as_str(), "album" | "single" | "ep") {
                continue;
            }
            if seg.len() == 4 && seg.bytes().all(|b| b.is_ascii_digit()) {
                year = Some(seg.to_owned());
                continue;
            }
            if artist.is_empty() {
                artist = clean_artist(seg);
            }
        }
        return Some(YtmShelfItem::Album(YtmAlbumCard {
            browse_id: bid.to_owned(),
            title,
            artist,
            year,
            artwork_url: art,
        }));
    }

    if bid.starts_with("UC") {
        return Some(YtmShelfItem::Artist(YtmArtistCard {
            browse_id: bid.to_owned(),
            name: title,
            subtitle: sub,
            artwork_url: art,
        }));
    }

    if bid.starts_with("VL")
        || bid.starts_with("PL")
        || bid.starts_with("RDCLAK")
        || bid.starts_with("OLAK")
    {
        return Some(YtmShelfItem::Playlist(YtmPlaylistCard {
            browse_id: if bid.starts_with("VL") {
                bid.to_owned()
            } else {
                format!("VL{bid}")
            },
            title,
            subtitle: sub,
            artwork_url: art,
        }));
    }

    None
}

fn parse_shelf_items(val: &Value, out: &mut Vec<YtmShelfItem>) {
    match val {
        Value::Object(map) => {
            if let Some(two) = map.get("musicTwoRowItemRenderer") {
                if let Some(item) = parse_two_row_item(two) {
                    out.push(item);
                }
                return;
            }
            if let Some(resp) = map.get("musicResponsiveListItemRenderer") {
                if let Some(t) = parse_responsive_track(resp, true) {
                    out.push(YtmShelfItem::Track(t));
                } else if let Some(a) = parse_album_card_from_responsive(resp) {
                    out.push(YtmShelfItem::Album(a));
                } else if let Some(a) = parse_artist_card_from_responsive(resp) {
                    out.push(YtmShelfItem::Artist(a));
                } else if let Some(p) = parse_playlist_card_from_responsive(resp) {
                    out.push(YtmShelfItem::Playlist(p));
                }
                return;
            }
            for child in map.values() {
                parse_shelf_items(child, out);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                parse_shelf_items(child, out);
            }
        }
        _ => {}
    }
}

pub fn parse_home_or_explore_feed(root: &Value) -> YtmHomeFeed {
    fn walk(val: &Value, shelves: &mut Vec<YtmShelf>, cont: &mut Option<String>) {
        match val {
            Value::Object(map) => {
                if cont.is_none()
                    && let Some(token) = extract_continuation_token(val)
                {
                    *cont = Some(token);
                }
                if let Some(carousel) = map.get("musicCarouselShelfRenderer") {
                    let title = carousel
                        .pointer("/header/musicCarouselShelfBasicHeaderRenderer/title")
                        .or_else(|| carousel.get("header"))
                        .map(runs_text)
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "Recommended".to_owned());
                    let mut items = Vec::new();
                    if let Some(contents) = carousel.get("contents") {
                        parse_shelf_items(contents, &mut items);
                    }
                    if !items.is_empty() {
                        shelves.push(YtmShelf { title, items });
                    }
                    return;
                }
                if let Some(shelf) = map.get("musicShelfRenderer") {
                    let title = shelf
                        .get("title")
                        .map(runs_text)
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "Tracks".to_owned());
                    let mut items = Vec::new();
                    if let Some(contents) = shelf.get("contents") {
                        parse_shelf_items(contents, &mut items);
                    }
                    if !items.is_empty() {
                        shelves.push(YtmShelf { title, items });
                    }
                    return;
                }
                for child in map.values() {
                    walk(child, shelves, cont);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    walk(child, shelves, cont);
                }
            }
            _ => {}
        }
    }

    let mut shelves = Vec::new();
    let mut continuation = None;
    walk(root, &mut shelves, &mut continuation);
    YtmHomeFeed {
        shelves,
        continuation,
    }
}

pub fn parse_artist_detail(browse_id: &str, root: &Value) -> YtmArtistDetail {
    fn walk_header(val: &Value, detail: &mut YtmArtistDetail) {
        match val {
            Value::Object(map) => {
                for key in [
                    "musicImmersiveHeaderRenderer",
                    "musicVisualHeaderRenderer",
                    "musicDetailHeaderRenderer",
                ] {
                    if let Some(hdr) = map.get(key) {
                        if detail.name.is_empty()
                            && let Some(t) = hdr.get("title")
                        {
                            detail.name = runs_text(t);
                        }
                        if detail.description.is_empty()
                            && let Some(d) = hdr.get("description")
                        {
                            detail.description = runs_text(d);
                        }
                        if detail.subscribers.is_none()
                            && let Some(s) = hdr
                                .pointer("/subscriptionButton/subscribeButtonRenderer/subscriberCountText")
                                .map(runs_text)
                                .filter(|s| !s.is_empty())
                        {
                            detail.subscribers = Some(s);
                        }
                        if detail.artwork_url.is_none() {
                            detail.artwork_url = extract_thumbnail_url(hdr);
                        }
                    }
                }
                for child in map.values() {
                    walk_header(child, detail);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    walk_header(child, detail);
                }
            }
            _ => {}
        }
    }

    let mut detail = YtmArtistDetail {
        browse_id: browse_id.to_owned(),
        name: String::new(),
        description: String::new(),
        subscribers: None,
        artwork_url: None,
        top_songs: Vec::new(),
        albums: Vec::new(),
        singles: Vec::new(),
    };
    walk_header(root, &mut detail);

    let feed = parse_home_or_explore_feed(root);
    for shelf in feed.shelves {
        let title_lc = shelf.title.to_ascii_lowercase();
        let is_singles = title_lc.contains("single") || title_lc.contains("ep");
        for item in shelf.items {
            match item {
                YtmShelfItem::Track(mut t) => {
                    if t.artist.is_empty() && !detail.name.is_empty() {
                        t.artist = detail.name.clone();
                    }
                    if t.artist_browse_id.is_none() {
                        t.artist_browse_id = Some(detail.browse_id.clone());
                    }
                    detail.top_songs.push(t);
                }
                YtmShelfItem::Album(mut a) => {
                    if a.artist.is_empty() && !detail.name.is_empty() {
                        a.artist = detail.name.clone();
                    }
                    if is_singles {
                        detail.singles.push(a);
                    } else {
                        detail.albums.push(a);
                    }
                }
                _ => {}
            }
        }
    }
    detail
}

pub fn parse_lyrics_response(root: &Value) -> Option<String> {
    fn raw_runs_preserving_newlines(val: &Value) -> Option<String> {
        if let Some(s) = val.get("simpleText").and_then(Value::as_str) {
            let trimmed = s.trim();
            return (!trimmed.is_empty()).then(|| trimmed.to_owned());
        }
        let runs = val.get("runs").and_then(Value::as_array)?;
        let mut out = String::new();
        for r in runs {
            if let Some(t) = r.get("text").and_then(Value::as_str) {
                out.push_str(t);
            }
        }
        let trimmed = out.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    }

    fn walk(val: &Value, out: &mut Option<String>) {
        if out.is_some() {
            return;
        }
        match val {
            Value::Object(map) => {
                if let Some(desc) = map
                    .get("musicDescriptionShelfRenderer")
                    .and_then(|s| s.get("description"))
                    .and_then(raw_runs_preserving_newlines)
                {
                    *out = Some(desc);
                    return;
                }
                for child in map.values() {
                    walk(child, out);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    walk(child, out);
                }
            }
            _ => {}
        }
    }

    let mut out = None;
    walk(root, &mut out);
    if out.is_none() {
        // Android timed-lyrics model without cue times (static layout): the plain
        // text is the cue lines joined by newlines.
        fn find<'a>(val: &'a Value, key: &str) -> Option<&'a Value> {
            match val {
                Value::Object(map) => map
                    .get(key)
                    .or_else(|| map.values().find_map(|c| find(c, key))),
                Value::Array(arr) => arr.iter().find_map(|c| find(c, key)),
                _ => None,
            }
        }
        if let Some(cues) = find(root, "timedLyricsData").and_then(Value::as_array) {
            let text = cues
                .iter()
                .filter_map(|c| c.get("lyricLine").and_then(Value::as_str))
                .map(str::trim)
                .filter(|s| !s.is_empty() && *s != "\u{266a}")
                .collect::<Vec<_>>()
                .join("\n");
            if !text.is_empty() {
                out = Some(text);
            }
        }
    }
    out
}

pub fn parse_timed_lyrics_response(root: &Value) -> Option<YtmTimedLyrics> {
    fn find<'a>(val: &'a Value, key: &str) -> Option<&'a Value> {
        match val {
            Value::Object(map) => map
                .get(key)
                .or_else(|| map.values().find_map(|c| find(c, key))),
            Value::Array(arr) => arr.iter().find_map(|c| find(c, key)),
            _ => None,
        }
    }
    let cues = find(root, "timedLyricsData")?.as_array()?;
    let mut lrc = String::new();
    let mut any_text = false;
    for cue in cues {
        let Some(ms) = cue
            .pointer("/cueRange/startTimeMilliseconds")
            .and_then(|v| {
                v.as_str()
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .or_else(|| v.as_u64())
            })
        else {
            continue;
        };
        // One LRC line per cue: an embedded line break would leave the rest untimed.
        let text = cue
            .get("lyricLine")
            .and_then(Value::as_str)
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let text = if text == "\u{266a}" {
            ""
        } else {
            text.as_str()
        };
        any_text |= !text.is_empty();
        let cs = ms / 10;
        lrc.push_str(&format!(
            "[{:02}:{:02}.{:02}]{}\n",
            cs / 6000,
            (cs / 100) % 60,
            cs % 100,
            text
        ));
    }
    if !any_text {
        return None;
    }
    let source = find(root, "sourceMessage")
        .and_then(Value::as_str)
        .map(|s| s.trim().trim_start_matches("Source:").trim().to_owned())
        .filter(|s| !s.is_empty());
    Some(YtmTimedLyrics { lrc, source })
}

/// Browse id for a collection: playlist ids (`PL…`, `RD…`, `OLAK…`) gain the `VL` prefix that
/// `browse` expects; albums (`MPREb_…`), `VL…` and feed ids (`FE…`) are kept.
pub fn normalize_collection_browse_id(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with("VL") || trimmed.starts_with("MPREb_") || trimmed.starts_with("FE") {
        trimmed.to_owned()
    } else {
        format!("VL{trimmed}")
    }
}

/// Playlists of the signed-in library landing page, deduplicated by browse id.
pub fn parse_library_playlists(root: &Value) -> Vec<YtmPlaylistCard> {
    let mut items = Vec::new();
    parse_shelf_items(root, &mut items);
    let mut seen = HashSet::new();
    let mut playlists = Vec::new();
    for item in items {
        if let YtmShelfItem::Playlist(pl) = item
            && seen.insert(pl.browse_id.clone())
        {
            playlists.push(pl);
        }
    }
    playlists
}

/// One page of the signed-in liked-songs playlist (`FEmusic_liked_videos`).
pub fn parse_liked_songs_page(root: &Value) -> (Vec<YtmTrack>, Option<String>) {
    let (detail, cont) = parse_collection_detail("FEmusic_liked_videos", root);
    (detail.tracks, cont)
}

/// The visitor id of an Innertube response: the header value wins, else `responseContext`.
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

/// Whether an error response body reports expired/absent authentication.
pub fn is_auth_expired_response(bytes: &[u8]) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn search_parser_extracts_songs_and_skips_live_podcast_and_zero_duration() {
        let json = json!({
            "contents": [{
                "musicResponsiveListItemRenderer": {
                    "flexColumns": [
                        {
                            "musicResponsiveListItemFlexColumnRenderer": {
                                "text": {
                                    "runs": [{
                                        "text": "Usseewa",
                                        "navigationEndpoint": {
                                            "watchEndpoint": {
                                                "videoId": "Qp3b-RXtz4w",
                                                "playlistId": "RDAMVMQp3b-RXtz4w"
                                            }
                                        }
                                    }]
                                }
                            }
                        },
                        {
                            "musicResponsiveListItemFlexColumnRenderer": {
                                "text": {
                                    "runs": [
                                        {
                                            "text": "Ado",
                                            "navigationEndpoint": { "browseEndpoint": { "browseId": "UCArtist12345" } }
                                        },
                                        { "text": " • " },
                                        {
                                            "text": "Kyougen",
                                            "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_123456" } }
                                        },
                                        { "text": " • " },
                                        { "text": "3:26" }
                                    ]
                                }
                            }
                        }
                    ],
                    "thumbnail": {
                        "musicThumbnailRenderer": {
                            "thumbnail": {
                                "thumbnails": [
                                    { "url": "https://lh3.googleusercontent.com/art=w60-h60-l90-rj", "width": 60 },
                                    { "url": "https://lh3.googleusercontent.com/art=w226-h226-l90-rj", "width": 226 }
                                ]
                            }
                        }
                    }
                }
            }, {
                "musicResponsiveListItemRenderer": {
                    "flexColumns": [
                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Live Radio", "navigationEndpoint": { "watchEndpoint": { "videoId": "dQw4w9WgXcQ" } } }] } } },
                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Channel • 1.2K watching" }] } } }
                    ]
                }
            }, {
                "musicResponsiveListItemRenderer": {
                    "flexColumns": [
                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Podcast", "navigationEndpoint": { "watchEndpoint": { "videoId": "abcDEF_1234", "playlistId": "PL1" } } }] } } },
                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Show", "navigationEndpoint": { "browseEndpoint": { "browseId": "MPED123" } } }, { "text": " • 45:00" }] } } }
                    ]
                }
            }]
        });

        let res = parse_search_response(&json, YtmSearchFilter::Songs);
        assert_eq!(res.tracks.len(), 1);
        assert_eq!(res.continuation, None);
        let t = &res.tracks[0];
        assert_eq!(t.video_id, "Qp3b-RXtz4w");
        assert_eq!(t.queue_id(), "ytm:Qp3b-RXtz4w");
        assert_eq!(t.title, "Usseewa");
        assert_eq!(t.artist, "Ado");
        assert_eq!(t.album, "Kyougen");
        assert_eq!(t.duration, 206.0);
        assert_eq!(
            t.artwork_url.as_deref(),
            Some("https://lh3.googleusercontent.com/art=w512-h512-l90-rj")
        );
        assert_eq!(t.artist_browse_id.as_deref(), Some("UCArtist12345"));
        assert_eq!(t.album_browse_id.as_deref(), Some("MPREb_123456"));
    }

    #[test]
    fn next_parser_extracts_panel_tracks_and_lyrics_browse_id() {
        let json = json!({
            "contents": {
                "singleColumnMusicWatchNextResultsRenderer": {
                    "tabbedRenderer": {
                        "watchNextTabbedResultsRenderer": {
                            "tabs": [
                                {
                                    "tabRenderer": {
                                        "content": {
                                            "musicQueueRenderer": {
                                                "content": {
                                                    "playlistPanelRenderer": {
                                                        "contents": [{
                                                            "playlistPanelVideoRenderer": {
                                                                "videoId": "dQw4w9WgXcQ",
                                                                "title": { "runs": [{ "text": "Never Gonna Give You Up" }] },
                                                                "longBylineText": {
                                                                    "runs": [
                                                                        { "text": "Rick Astley", "navigationEndpoint": { "browseEndpoint": { "browseId": "UC123" } } },
                                                                        { "text": " • " },
                                                                        { "text": "Whenever You Need Somebody", "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_999" } } }
                                                                    ]
                                                                },
                                                                "lengthText": { "runs": [{ "text": "3:33" }] },
                                                                "navigationEndpoint": { "watchEndpoint": { "videoId": "dQw4w9WgXcQ", "playlistId": "RDAMVMdQw4w9WgXcQ" } },
                                                                "thumbnail": { "thumbnails": [{ "url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/sddefault.jpg", "width": 640 }] }
                                                            }
                                                        }]
                                                    }
                                                }
                                            }
                                        }
                                    }
                                },
                                {
                                    "tabRenderer": {
                                        "title": "Lyrics",
                                        "endpoint": { "browseEndpoint": { "browseId": "MPLYt123456" } }
                                    }
                                }
                            ]
                        }
                    }
                }
            }
        });
        let page = parse_next_response(&json);
        assert_eq!(page.tracks.len(), 1);
        assert_eq!(page.tracks[0].title, "Never Gonna Give You Up");
        assert_eq!(page.tracks[0].artist, "Rick Astley");
        assert_eq!(page.tracks[0].album, "Whenever You Need Somebody");
        assert_eq!(page.tracks[0].duration, 213.0);
        assert_eq!(page.lyrics_browse_id.as_deref(), Some("MPLYt123456"));
    }

    #[test]
    fn next_parser_keeps_only_the_primary_of_a_song_video_pair() {
        let item = |id: &str, title: &str| {
            json!({
                "videoId": id,
                "title": { "runs": [{ "text": title }] },
                "longBylineText": { "runs": [{ "text": "Rick Astley" }] },
                "lengthText": { "runs": [{ "text": "3:33" }] },
                "navigationEndpoint": { "watchEndpoint": { "videoId": id } }
            })
        };
        let json = json!({ "contents": [
            { "playlistPanelVideoWrapperRenderer": {
                "primaryRenderer": { "playlistPanelVideoRenderer": item("lYBUbBu4W08", "Song") },
                "counterpart": [{ "counterpartRenderer": {
                    "playlistPanelVideoRenderer": item("dQw4w9WgXcQ", "Video")
                } }]
            } },
            { "playlistPanelVideoRenderer": item("aaaaaaaaaaa", "Next") }
        ] });
        let page = parse_next_response(&json);
        let ids: Vec<&str> = page.tracks.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(ids, ["lYBUbBu4W08", "aaaaaaaaaaa"]);
    }

    #[test]
    fn home_explore_artist_and_lyrics_parsers_extract_expected_items() {
        let home = json!({
            "contents": {
                "singleColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "musicCarouselShelfRenderer": {
                                            "header": { "musicCarouselShelfBasicHeaderRenderer": { "title": { "runs": [{ "text": "Quick picks" }] } } },
                                            "contents": [
                                                {
                                                    "musicTwoRowItemRenderer": {
                                                        "title": { "runs": [{ "text": "Kyougen" }] },
                                                        "subtitle": { "runs": [{ "text": "Album • Ado • 2022" }] },
                                                        "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_123456" } },
                                                        "thumbnailRenderer": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [{ "url": "https://lh3.googleusercontent.com/cov=w226-h226-l90-rj", "width": 226 }] } } }
                                                    }
                                                },
                                                {
                                                    "musicResponsiveListItemRenderer": {
                                                        "flexColumns": [
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Odo", "navigationEndpoint": { "watchEndpoint": { "videoId": "YnSW8ian29w" } } }] } } },
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Ado • 3:30" }] } } }
                                                        ]
                                                    }
                                                }
                                            ]
                                        }
                                    }],
                                    "continuations": [{ "nextContinuationData": { "continuation": "CONT_TOKEN_1" } }]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let feed = parse_home_or_explore_feed(&home);
        assert_eq!(feed.continuation.as_deref(), Some("CONT_TOKEN_1"));
        assert_eq!(feed.shelves.len(), 1);
        assert_eq!(feed.shelves[0].title, "Quick picks");
        assert_eq!(feed.shelves[0].items.len(), 2);

        let artist_json = json!({
            "header": {
                "musicImmersiveHeaderRenderer": {
                    "title": { "runs": [{ "text": "Ado" }] },
                    "description": { "runs": [{ "text": "Japanese singer" }] },
                    "subscriptionButton": { "subscribeButtonRenderer": { "subscriberCountText": { "runs": [{ "text": "7.5M subscribers" }] } } }
                }
            },
            "contents": {
                "sectionListRenderer": {
                    "contents": [
                        {
                            "musicShelfRenderer": {
                                "title": { "runs": [{ "text": "Songs" }] },
                                "contents": [{
                                    "musicResponsiveListItemRenderer": {
                                        "flexColumns": [
                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Show", "navigationEndpoint": { "watchEndpoint": { "videoId": "pgXpIfWbFX8" } } }] } } },
                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Ado • 3:06" }] } } }
                                        ]
                                    }
                                }]
                            }
                        },
                        {
                            "musicCarouselShelfRenderer": {
                                "header": { "musicCarouselShelfBasicHeaderRenderer": { "title": { "runs": [{ "text": "Singles" }] } } },
                                "contents": [{
                                    "musicTwoRowItemRenderer": {
                                        "title": { "runs": [{ "text": "Mirror" }] },
                                        "subtitle": { "runs": [{ "text": "Single • 2024" }] },
                                        "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_single1" } }
                                    }
                                }]
                            }
                        }
                    ]
                }
            }
        });
        let artist = parse_artist_detail("UC12345", &artist_json);
        assert_eq!(artist.name, "Ado");
        assert_eq!(artist.subscribers.as_deref(), Some("7.5M subscribers"));
        assert_eq!(artist.top_songs.len(), 1);
        assert_eq!(artist.singles.len(), 1);
        assert_eq!(artist.singles[0].title, "Mirror");

        let lyrics_json = json!({
            "contents": {
                "sectionListRenderer": {
                    "contents": [{
                        "musicDescriptionShelfRenderer": {
                            "description": { "runs": [{ "text": "Line 1\nLine 2\n\nVerse 2" }] }
                        }
                    }]
                }
            }
        });
        assert_eq!(
            parse_lyrics_response(&lyrics_json).as_deref(),
            Some("Line 1\nLine 2\n\nVerse 2")
        );

        let lib_json = json!({
            "contents": {
                "singleColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "gridRenderer": {
                                            "items": [{
                                                "musicTwoRowItemRenderer": {
                                                    "title": { "runs": [{ "text": "Favorites Mix" }] },
                                                    "subtitle": { "runs": [{ "text": "Playlist • 20 tracks" }] },
                                                    "navigationEndpoint": { "browseEndpoint": { "browseId": "VLPLlib12345" } }
                                                }
                                            }]
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let mut items = Vec::new();
        parse_shelf_items(&lib_json, &mut items);
        assert!(matches!(
            items.as_slice(),
            [YtmShelfItem::Playlist(p)] if p.browse_id == "VLPLlib12345" && p.title == "Favorites Mix"
        ));
    }

    #[test]
    fn extract_thumbnail_url_accepts_yt3_and_skips_unallowed_wider_hosts() {
        let val = json!({
            "thumbnail": {
                "musicThumbnailRenderer": {
                    "thumbnail": {
                        "thumbnails": [
                            { "url": "https://yt3.googleusercontent.com/small=w60-h60-l90-rj", "width": 60 },
                            { "url": "https://yt3.googleusercontent.com/large=w120-h120-l90-rj", "width": 120 },
                            { "url": "https://www.youtube.com/img/wider.jpg", "width": 1080 }
                        ]
                    }
                }
            }
        });
        assert_eq!(
            extract_thumbnail_url(&val).as_deref(),
            Some("https://yt3.googleusercontent.com/large=w512-h512-l90-rj")
        );
    }

    #[test]
    fn search_and_collection_parsers_extract_continuation_tokens() {
        let search_json = json!({
            "contents": {
                "tabbedSearchResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "musicShelfRenderer": {
                                            "contents": [],
                                            "continuations": [{
                                                "nextContinuationData": { "continuation": "SEARCH_CONT_1" }
                                            }]
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let sr = parse_search_response(&search_json, YtmSearchFilter::Songs);
        assert_eq!(sr.continuation.as_deref(), Some("SEARCH_CONT_1"));

        let col_json = json!({
            "continuationContents": {
                "musicPlaylistShelfContinuation": {
                    "contents": [],
                    "continuations": [{
                        "continuationCommand": { "token": "PL_CONT_2" }
                    }]
                }
            }
        });
        let (detail, cont) = parse_collection_detail("VLPL123", &col_json);
        assert_eq!(cont.as_deref(), Some("PL_CONT_2"));
        assert_eq!(detail.continuation.as_deref(), Some("PL_CONT_2"));
    }

    #[test]
    fn timed_lyrics_parser_builds_lrc_and_source() {
        let root = json!({"contents": {"elementRenderer": {"newElement": {"type": {"componentType": {"model": {"timedLyricsModel": {"lyricsData": {
            "timedLyricsData": [
                {"lyricLine": "\u{266a}", "cueRange": {"startTimeMilliseconds": "0", "endTimeMilliseconds": "18870"}},
                {"lyricLine": "We're no strangers", "cueRange": {"startTimeMilliseconds": "18870", "endTimeMilliseconds": "21000"}},
                {"lyricLine": "Late line", "cueRange": {"startTimeMilliseconds": "754321", "endTimeMilliseconds": "760000"}}
            ],
            "sourceMessage": "Source: Musixmatch"
        }}}}}}}}});
        let got = parse_timed_lyrics_response(&root).unwrap();
        assert_eq!(
            got.lrc,
            "[00:00.00]\n[00:18.87]We're no strangers\n[12:34.32]Late line\n"
        );
        assert_eq!(got.source.as_deref(), Some("Musixmatch"));
        let mid = json!({"timedLyricsData": [{"lyricLine": "x", "cueRange": {"startTimeMilliseconds": "75000"}}]});
        assert_eq!(
            parse_timed_lyrics_response(&mid).unwrap().lrc,
            "[01:15.00]x\n"
        );
        let multi = json!({"timedLyricsData": [{"lyricLine": " one\r\ntwo ", "cueRange": {"startTimeMilliseconds": "1000"}}]});
        assert_eq!(
            parse_timed_lyrics_response(&multi).unwrap().lrc,
            "[00:01.00]one two\n"
        );
    }

    #[test]
    fn timed_lyrics_parser_returns_none_without_data() {
        assert!(parse_timed_lyrics_response(&json!({"contents": {}})).is_none());
        assert!(parse_timed_lyrics_response(&json!({"timedLyricsData": []})).is_none());
        let only_note = json!({"timedLyricsData": [{"lyricLine": "\u{266a}", "cueRange": {"startTimeMilliseconds": "0"}}]});
        assert!(parse_timed_lyrics_response(&only_note).is_none());
    }

    fn fixture(name: &str) -> Value {
        let text = match name {
            "home" => include_str!("testdata/home.json"),
            "explore" => include_str!("testdata/explore.json"),
            "home_continuation" => include_str!("testdata/home_continuation.json"),
            "search_songs" => include_str!("testdata/search_songs.json"),
            "search_albums" => include_str!("testdata/search_albums.json"),
            "search_artists" => include_str!("testdata/search_artists.json"),
            "search_community" => include_str!("testdata/search_community_playlists.json"),
            "search_continuation" => include_str!("testdata/search_continuation.json"),
            "album" => include_str!("testdata/album.json"),
            "playlist" => include_str!("testdata/playlist.json"),
            "playlist_continuation" => include_str!("testdata/playlist_continuation.json"),
            "artist" => include_str!("testdata/artist.json"),
            "next_radio" => include_str!("testdata/next_radio.json"),
            "next_music_video" => include_str!("testdata/next_music_video.json"),
            "lyrics_synced" => include_str!("testdata/lyrics_android_synced.json"),
            "lyrics_static" => include_str!("testdata/lyrics_android_static.json"),
            "lyrics_web" => include_str!("testdata/lyrics_web.json"),
            _ => unreachable!("unknown fixture"),
        };
        serde_json::from_str(text).expect("fixture JSON")
    }

    fn assert_valid_track(t: &YtmTrack) {
        assert!(
            is_valid_video_id(&t.video_id),
            "bad video id: {}",
            t.video_id
        );
        assert!(!t.title.is_empty(), "empty title for {}", t.video_id);
    }

    fn assert_valid_card(browse_id: &str, title: &str) {
        assert!(!browse_id.is_empty(), "empty browse id");
        assert!(!title.is_empty(), "empty card title");
    }

    fn assert_feed_items_valid(feed: &YtmHomeFeed) {
        assert!(!feed.shelves.is_empty(), "no shelves");
        let mut total = 0usize;
        for shelf in &feed.shelves {
            assert!(!shelf.items.is_empty(), "empty shelf {:?}", shelf.title);
            for item in &shelf.items {
                total += 1;
                match item {
                    YtmShelfItem::Track(t) => assert_valid_track(t),
                    YtmShelfItem::Album(a) => assert_valid_card(&a.browse_id, &a.title),
                    YtmShelfItem::Artist(a) => assert_valid_card(&a.browse_id, &a.name),
                    YtmShelfItem::Playlist(p) => assert_valid_card(&p.browse_id, &p.title),
                }
            }
        }
        assert!(total > 0, "no shelf items");
    }

    #[test]
    fn fixture_home_feed() {
        let feed = parse_home_or_explore_feed(&fixture("home"));
        assert_feed_items_valid(&feed);
        assert!(
            feed.continuation.is_some(),
            "home fixture carries a continuation token"
        );
    }

    #[test]
    fn fixture_explore_feed() {
        // The captured explore page has no continuation token; shelves/items must parse.
        let feed = parse_home_or_explore_feed(&fixture("explore"));
        assert_feed_items_valid(&feed);
    }

    #[test]
    fn fixture_home_continuation_feed() {
        // Continuation page: sectionListContinuation shelves, no further token captured.
        let feed = parse_home_or_explore_feed(&fixture("home_continuation"));
        assert_feed_items_valid(&feed);
    }

    #[test]
    fn fixture_search_songs() {
        let res = parse_search_response(&fixture("search_songs"), YtmSearchFilter::Songs);
        assert!(!res.tracks.is_empty());
        for t in &res.tracks {
            assert_valid_track(t);
        }
        assert!(res.continuation.is_some());
    }

    #[test]
    fn fixture_search_albums() {
        let res = parse_search_response(&fixture("search_albums"), YtmSearchFilter::Albums);
        assert!(!res.albums.is_empty());
        for a in &res.albums {
            assert_valid_card(&a.browse_id, &a.title);
        }
        assert!(res.continuation.is_some());
    }

    #[test]
    fn fixture_search_artists() {
        let res = parse_search_response(&fixture("search_artists"), YtmSearchFilter::Artists);
        assert!(!res.artists.is_empty());
        for a in &res.artists {
            assert_valid_card(&a.browse_id, &a.name);
        }
    }

    #[test]
    fn fixture_search_community_playlists() {
        let res = parse_search_response(&fixture("search_community"), YtmSearchFilter::Playlists);
        assert!(!res.playlists.is_empty());
        for p in &res.playlists {
            assert_valid_card(&p.browse_id, &p.title);
        }
        assert!(res.continuation.is_some());
    }

    #[test]
    fn fixture_search_continuation() {
        let res = parse_search_response(&fixture("search_continuation"), YtmSearchFilter::Songs);
        assert!(!res.tracks.is_empty());
        for t in &res.tracks {
            assert_valid_track(t);
        }
        assert!(res.continuation.is_some());
    }

    #[test]
    fn fixture_album_detail() {
        let (detail, _) = parse_collection_detail("MPREb_K8qWMWVqXGi", &fixture("album"));
        assert!(detail.is_album);
        assert!(!detail.title.is_empty(), "album header title");
        assert!(!detail.tracks.is_empty());
        for t in &detail.tracks {
            assert_valid_track(t);
            assert!(
                t.duration > 0.0,
                "album track without duration: {}",
                t.title
            );
        }
    }

    #[test]
    fn fixture_playlist_detail() {
        let (detail, _) =
            parse_collection_detail("VLPL4fGSI1pDJn6O1LS0XSdF3RyO0Rq_LDeI", &fixture("playlist"));
        assert!(!detail.is_album);
        assert!(!detail.title.is_empty(), "playlist header title");
        assert!(!detail.tracks.is_empty());
        for t in &detail.tracks {
            assert_valid_track(t);
        }
    }

    #[test]
    fn fixture_playlist_continuation_detail() {
        let (detail, cont) = parse_collection_detail(
            "VLPL4fGSI1pDJn6O1LS0XSdF3RyO0Rq_LDeI",
            &fixture("playlist_continuation"),
        );
        assert!(!detail.tracks.is_empty());
        for t in &detail.tracks {
            assert_valid_track(t);
        }
        assert!(
            cont.is_some(),
            "continuation page carries continuationCommand token"
        );
        assert_eq!(detail.continuation, cont);
    }

    #[test]
    fn fixture_artist_detail() {
        let detail = parse_artist_detail("UCRr1xG_2WIDs18a6cIiCxeA", &fixture("artist"));
        assert!(!detail.name.is_empty(), "artist header name");
        assert!(!detail.top_songs.is_empty(), "artist top songs");
        assert!(
            !detail.albums.is_empty() || !detail.singles.is_empty(),
            "artist albums/singles"
        );
        for t in &detail.top_songs {
            assert_valid_track(t);
        }
        for a in detail.albums.iter().chain(&detail.singles) {
            assert_valid_card(&a.browse_id, &a.title);
        }
    }

    #[test]
    fn fixture_next_radio() {
        let page = parse_next_response(&fixture("next_radio"));
        assert!(!page.tracks.is_empty());
        for t in &page.tracks {
            assert_valid_track(t);
        }
        assert!(
            page.lyrics_browse_id.is_some(),
            "radio fixture has a lyrics tab"
        );
    }

    #[test]
    fn fixture_next_music_video_lyrics_tab() {
        // Stripped-down fixture: panels carry no length/musicVideoType metadata, so no
        // tracks parse; the lyrics tab browse id is the robust property.
        let page = parse_next_response(&fixture("next_music_video"));
        assert_eq!(page.lyrics_browse_id.as_deref(), Some("MPLYt_0XNX5s8uBvI"));
    }

    #[test]
    fn fixture_synced_lyrics() {
        let timed = parse_timed_lyrics_response(&fixture("lyrics_synced")).expect("synced lyrics");
        assert_eq!(timed.source.as_deref(), Some("Musixmatch"));
        let doc = crate::LyricsLoader::parse(&timed.lrc, "YouTube Music").expect("parses as LRC");
        assert!(doc.is_synced);
        assert!(doc.lines.iter().any(|l| !l.text.is_empty()));
        assert!(
            doc.lines.windows(2).all(|w| w[1].time >= w[0].time),
            "times not increasing"
        );
    }

    #[test]
    fn fixture_static_lyrics_have_no_cues_but_plain_text() {
        // Android static layout: timedLyricsData without cueRange. Timed parsing must
        // refuse it; the plain parser falls back to the cue lines.
        let root = fixture("lyrics_static");
        assert!(parse_timed_lyrics_response(&root).is_none());
        let plain = parse_lyrics_response(&root).expect("static plain lyrics");
        assert!(
            plain.starts_with("Let the music in tonight"),
            "got: {plain}"
        );
        assert!(plain.contains("\nJust turn on the music"));
    }

    #[test]
    fn fixture_web_lyrics() {
        let root = fixture("lyrics_web");
        assert!(parse_timed_lyrics_response(&root).is_none());
        let plain = parse_lyrics_response(&root).expect("web plain lyrics");
        assert!(plain.contains("Let the music in tonight"), "got: {plain}");
    }

    #[test]
    fn library_playlists_dedupes_by_browse_id() {
        let item = |bid: &str, title: &str| {
            json!({
                "musicTwoRowItemRenderer": {
                    "title": { "runs": [{ "text": title }] },
                    "subtitle": { "runs": [{ "text": "Playlist - 3 tracks" }] },
                    "navigationEndpoint": { "browseEndpoint": { "browseId": bid } }
                }
            })
        };
        let root = json!({"contents": [item("VLPL11111111", "One"), item("VLPL11111111", "One"), item("VLPL22222222", "Two")]});
        let playlists = parse_library_playlists(&root);
        assert_eq!(playlists.len(), 2);
        assert_eq!(playlists[0].browse_id, "VLPL11111111");
        assert_eq!(playlists[1].title, "Two");
    }

    #[test]
    fn liked_songs_page_reuses_collection_parser() {
        let (tracks, _) = parse_liked_songs_page(&fixture("search_songs"));
        assert!(!tracks.is_empty());
        for t in &tracks {
            assert_valid_track(t);
        }
    }

    #[test]
    fn visitor_id_and_auth_expiry_helpers() {
        let body = json!({"responseContext": {"visitorData": " body-visitor "}});
        assert_eq!(
            extract_visitor_id(&body, Some(" header-visitor ")).as_deref(),
            Some("header-visitor")
        );
        assert_eq!(
            extract_visitor_id(&body, Some("  ")).as_deref(),
            Some("body-visitor")
        );
        assert_eq!(
            extract_visitor_id(&body, None).as_deref(),
            Some("body-visitor")
        );
        assert_eq!(extract_visitor_id(&json!({}), None), None);

        assert!(is_auth_expired_response(
            br#"{"error":{"code":403,"status":"UNAUTHENTICATED","message":"Request is missing required authentication credential."}}"#
        ));
        assert!(!is_auth_expired_response(
            br#"{"error":{"code":403,"status":"PERMISSION_DENIED","message":"This video is private."}}"#
        ));
        assert!(!is_auth_expired_response(b"not json"));
    }
}
