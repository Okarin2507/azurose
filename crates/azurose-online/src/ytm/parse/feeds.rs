use std::collections::HashSet;

use azurose_core::{YtmTrack, is_valid_video_id};
use serde_json::Value;

use crate::ytm::models::{
    YtmAlbumCard, YtmArtistCard, YtmCollectionDetail, YtmHomeFeed, YtmPlaylistCard, YtmRadioPage,
    YtmSearchFilter, YtmSearchResults, YtmShelf, YtmShelfItem,
};
use super::tracks::{
    parse_album_card_from_responsive, parse_artist_card_from_responsive, parse_panel_track,
    parse_playlist_card_from_responsive, parse_responsive_track,
};
use super::{
    MAX_SEARCH_ITEMS, clean_artist, extract_continuation_token, extract_thumbnail_url,
    find_navigation_browse_id, has_live_or_podcast_run, is_non_song_badge, parse_mm_ss, runs_text,
};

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

pub(crate) fn parse_two_row_track(item: &Value) -> Option<YtmTrack> {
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

pub(crate) fn parse_two_row_item(item: &Value) -> Option<YtmShelfItem> {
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

    let artist_bid = bid
        .strip_prefix("MPLA")
        .filter(|rest| rest.starts_with("UC"))
        .unwrap_or(bid);
    if artist_bid.starts_with("UC") {
        return Some(YtmShelfItem::Artist(YtmArtistCard {
            browse_id: artist_bid.to_owned(),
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

pub(crate) fn parse_shelf_items(val: &Value, out: &mut Vec<YtmShelfItem>) {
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
