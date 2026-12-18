use serde_json::Value;

use azurose_core::{YtmTrack, is_valid_video_id};

use crate::ytm::models::{YtmAlbumCard, YtmArtistCard, YtmPlaylistCard};
use super::{
    clean_artist, extract_thumbnail_url, extract_video_and_playlist_id, find_navigation_browse_id,
    has_live_or_podcast_run, is_non_song_badge, parse_mm_ss, runs_text,
};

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

pub(crate) fn parse_album_card_from_responsive(item: &Value) -> Option<YtmAlbumCard> {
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

pub(crate) fn parse_artist_card_from_responsive(item: &Value) -> Option<YtmArtistCard> {
    fn normalize_artist_id(id: &str) -> &str {
        id.strip_prefix("MPLA")
            .filter(|rest| rest.starts_with("UC"))
            .unwrap_or(id)
    }
    let browse_id = item
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .map(normalize_artist_id)
        .filter(|id| id.starts_with("UC"))
        .map(str::to_owned)
        .or_else(|| find_navigation_browse_id(item, "UC"))
        .or_else(|| {
            find_navigation_browse_id(item, "MPLAUC")
                .map(|id| id.strip_prefix("MPLA").unwrap_or(&id).to_owned())
        })?;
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

pub(crate) fn parse_playlist_card_from_responsive(item: &Value) -> Option<YtmPlaylistCard> {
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
