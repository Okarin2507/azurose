//! Pure YouTube Music (Innertube) JSON response parsers.
//!
//! No HTTP lives here: the transport layer sends the requests and hands the raw JSON bodies to
//! these parsers.

use std::collections::HashSet;

use azurose_core::{YtmTrack, is_valid_video_id, split_artists};
use serde_json::Value;

use crate::artwork_lookup::normalize::{collapse_spaces, validate_ytm_download_url};

use super::models::{YtmAlbumCard, YtmArtistCard, YtmPlaylistCard, YtmShelfItem};

const MAX_SEARCH_ITEMS: usize = 50;

pub(crate) fn clean_text(s: &str) -> String {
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

pub(crate) fn clean_artist(raw: &str) -> String {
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
            let valid = validate_ytm_download_url(url)?;
            let w = t.get("width").and_then(Value::as_u64).unwrap_or(0);
            Some((w, valid))
        })
        .max_by_key(|(w, _)| *w)
        .map(|(_, url)| url)
}

pub(crate) fn is_non_song_badge(item: &Value) -> bool {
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

pub(crate) fn find_navigation_browse_id(val: &Value, prefix: &str) -> Option<String> {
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

pub(crate) fn extract_video_and_playlist_id(item: &Value) -> Option<(String, Option<String>)> {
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

pub(crate) fn has_live_or_podcast_run(raw_col: &str) -> bool {
    let lc = raw_col.to_ascii_lowercase();
    lc.contains("watching") || lc == "podcast" || lc.contains("episode") || lc == "live"
}

pub(crate) fn extract_continuation_token(val: &Value) -> Option<String> {
    val.pointer("/nextContinuationData/continuation")
        .or_else(|| val.pointer("/continuationCommand/token"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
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

/// Saved albums from `FEmusic_liked_albums`, deduplicated by browse id.
pub fn parse_library_albums(root: &Value) -> Vec<YtmAlbumCard> {
    let mut items = Vec::new();
    parse_shelf_items(root, &mut items);
    let mut seen = HashSet::new();
    let mut albums = Vec::new();
    for item in items {
        if let YtmShelfItem::Album(album) = item
            && seen.insert(album.browse_id.clone())
        {
            albums.push(album);
        }
    }
    albums
}

/// Saved/library artists from `FEmusic_library_corpus_track_artists`, deduplicated by normalized
/// `UC…` browse id.
pub fn parse_library_artists(root: &Value) -> Vec<YtmArtistCard> {
    let mut items = Vec::new();
    parse_shelf_items(root, &mut items);
    let mut seen = HashSet::new();
    let mut artists = Vec::new();
    for item in items {
        if let YtmShelfItem::Artist(artist) = item
            && seen.insert(artist.browse_id.clone())
        {
            artists.push(artist);
        }
    }
    artists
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

mod artist_lyrics;
mod feeds;
mod tracks;

pub use artist_lyrics::{parse_artist_detail, parse_lyrics_response, parse_timed_lyrics_response};
pub use feeds::{
    parse_collection_detail, parse_home_or_explore_feed, parse_next_response,
    parse_search_response,
};
pub use tracks::{parse_panel_track, parse_responsive_track};
pub(crate) use feeds::parse_shelf_items;

#[cfg(test)]
mod tests;
