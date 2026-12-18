use serde_json::Value;

use super::feeds::parse_home_or_explore_feed;
use crate::ytm::models::{YtmArtistDetail, YtmShelfItem, YtmTimedLyrics};
use super::{extract_thumbnail_url, runs_text};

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
