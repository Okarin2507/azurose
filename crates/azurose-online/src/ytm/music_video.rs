//! Finds the official music video (OMV) of a YouTube Music song.
//!
//! 1. The song itself is an OMV.
//! 2. `/next` (with video) lists the song inside a `playlistPanelVideoWrapperRenderer` whose
//!    `counterpart` is the OMV (seen for signed-in sessions).
//! 3. A "Videos" search for `artist title` returns an OMV with the same artist and title and a
//!    duration within 30% of the song.

use azurose_core::{is_valid_video_id, split_artists};
use serde_json::{Value, json};

use crate::artwork_lookup::normalize::normalize_for_match;

use super::innertube::InnertubeClient;
use super::parse::{parse_mm_ss, runs_text};
use super::models::{YtmAuthContext, YtmError};
use super::shared::YtmTrack;

/// Innertube `params` of the YouTube Music "Videos" search filter.
pub const VIDEO_SEARCH_PARAMS: &str = "EgWKAQIQAWoMEA4QChADEAQQCRAF";
/// Allowed relative duration difference between a song and its video.
const MAX_DURATION_DIFF: f64 = 0.30;

/// The official music video of a song.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtmMusicVideo {
    pub video_id: String,
}

fn music_video_type(item: &Value) -> Option<&str> {
    item.pointer("/navigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType")
        .or_else(|| {
            item.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType")
        })
        .and_then(Value::as_str)
}

fn panel_video_id(panel: &Value) -> Option<&str> {
    panel
        .pointer("/navigationEndpoint/watchEndpoint/videoId")
        .or_else(|| panel.get("videoId"))
        .and_then(Value::as_str)
}

fn is_omv(item: &Value) -> bool {
    music_video_type(item) == Some("MUSIC_VIDEO_TYPE_OMV")
}

/// Looks through a `/next` response for the OMV paired with `video_id` (or `video_id` itself
/// when it already is one).
pub fn find_counterpart_in_next(root: &Value, video_id: &str) -> Option<YtmMusicVideo> {
    fn walk(val: &Value, video_id: &str) -> Option<YtmMusicVideo> {
        match val {
            Value::Object(map) => {
                if let Some(wrapper) = map.get("playlistPanelVideoWrapperRenderer") {
                    let primary = wrapper.pointer("/primaryRenderer/playlistPanelVideoRenderer");
                    let counterparts = wrapper
                        .get("counterpart")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|c| {
                            c.pointer("/counterpartRenderer/playlistPanelVideoRenderer")
                        });
                    let mut pair: Vec<&Value> = primary.into_iter().collect();
                    pair.extend(counterparts);
                    if pair.iter().any(|p| panel_video_id(p) == Some(video_id))
                        && let Some(omv) = pair.iter().find(|p| is_omv(p))
                        && let Some(id) = panel_video_id(omv).filter(|id| is_valid_video_id(id))
                    {
                        return Some(YtmMusicVideo {
                            video_id: id.to_owned(),
                        });
                    }
                }
                if let Some(panel) = map.get("playlistPanelVideoRenderer")
                    && panel_video_id(panel) == Some(video_id)
                    && is_omv(panel)
                {
                    return Some(YtmMusicVideo {
                        video_id: video_id.to_owned(),
                    });
                }
                map.values().find_map(|child| walk(child, video_id))
            }
            Value::Array(arr) => arr.iter().find_map(|child| walk(child, video_id)),
            _ => None,
        }
    }
    walk(root, video_id)
}

/// Lowercased title without bracketed suffixes (`(Official Video)`, `[MV]`, `(feat. X)`).
fn core_title(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut depth = 0usize;
    for ch in title.chars() {
        match ch {
            '(' | '[' | '【' | '「' => depth += 1,
            ')' | ']' | '】' | '」' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    let lower = out.to_lowercase();
    let cut = [" feat.", " ft.", " featuring "]
        .iter()
        .filter_map(|m| lower.find(m))
        .min()
        .unwrap_or(lower.len());
    normalize_for_match(&lower[..cut])
}

fn titles_match(song: &str, video: &str) -> bool {
    let song = core_title(song);
    let video = core_title(video);
    if song.is_empty() || video.is_empty() {
        return false;
    }
    // Videos are often titled "Artist - Title".
    let video_tail = video
        .split_once(" - ")
        .map_or(video.as_str(), |(_, tail)| tail.trim());
    song == video || song == core_title(video_tail) || video.ends_with(&format!(" {song}"))
}

fn artists_match(song_artist: &str, video_artists: &str) -> bool {
    let video = normalize_for_match(video_artists);
    split_artists(song_artist)
        .into_iter()
        .map(normalize_for_match)
        .any(|a| !a.is_empty() && video.contains(&a))
}

fn durations_match(song_s: f64, video_s: f64) -> bool {
    if song_s <= 0.0 || video_s <= 0.0 {
        return true;
    }
    ((video_s - song_s).abs() / song_s) <= MAX_DURATION_DIFF
}

/// Picks the OMV matching `track` from a "Videos" search response.
pub fn pick_omv_from_search(root: &Value, track: &YtmTrack) -> Option<YtmMusicVideo> {
    fn collect<'a>(val: &'a Value, out: &mut Vec<&'a Value>) {
        match val {
            Value::Object(map) => {
                if let Some(item) = map.get("musicResponsiveListItemRenderer") {
                    out.push(item);
                }
                for child in map.values() {
                    collect(child, out);
                }
            }
            Value::Array(arr) => arr.iter().for_each(|c| collect(c, out)),
            _ => {}
        }
    }
    let mut items = Vec::new();
    collect(root, &mut items);
    items.into_iter().find_map(|item| {
        if !is_omv(item) {
            return None;
        }
        let video_id = item
            .pointer("/playlistItemData/videoId")
            .or_else(|| item.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId"))
            .and_then(Value::as_str)
            .filter(|id| is_valid_video_id(id))?;
        let column = |i: usize| {
            item.pointer(&format!(
                "/flexColumns/{i}/musicResponsiveListItemFlexColumnRenderer/text"
            ))
            .map(runs_text)
            .unwrap_or_default()
        };
        let title = column(0);
        let byline = column(1);
        let mut parts: Vec<&str> = byline.split('•').map(str::trim).collect();
        let duration = parts
            .last()
            .and_then(|last| parse_mm_ss(last))
            .inspect(|_| {
                parts.pop();
            })
            .unwrap_or(0.0);
        let artists = parts.first().copied().unwrap_or_default();
        (titles_match(&track.title, &title)
            && artists_match(&track.artist, artists)
            && durations_match(track.duration, duration))
        .then(|| YtmMusicVideo {
            video_id: video_id.to_owned(),
        })
    })
}

impl InnertubeClient {
    /// Finds the official music video for `track`, or `None` when there is none. Blocking.
    pub fn find_music_video(
        &self,
        track: &YtmTrack,
        auth: Option<&YtmAuthContext>,
    ) -> Result<Option<YtmMusicVideo>, YtmError> {
        let video_id = track.video_id.as_str();
        if !is_valid_video_id(video_id) {
            return Err(YtmError::InvalidVideoId);
        }
        let next = self.post_remix(
            "next",
            json!({
                "videoId": video_id,
                "playlistId": format!("RDAMVM{video_id}"),
                "isAudioOnly": false,
            }),
            auth,
        )?;
        if let Some(found) = find_counterpart_in_next(&next, video_id) {
            return Ok(Some(found));
        }
        if track.title.trim().is_empty() {
            return Ok(None);
        }
        let query = format!("{} {}", track.artist, track.title);
        let results = self.post_remix(
            "search",
            json!({ "query": query.trim(), "params": VIDEO_SEARCH_PARAMS }),
            auth,
        )?;
        Ok(pick_omv_from_search(&results, track))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(id: &str, kind: &str) -> Value {
        json!({
            "videoId": id,
            "navigationEndpoint": {"watchEndpoint": {
                "videoId": id,
                "watchEndpointMusicSupportedConfigs": {"watchEndpointMusicConfig": {"musicVideoType": kind}}
            }}
        })
    }

    fn track(title: &str, artist: &str, duration: f64) -> YtmTrack {
        YtmTrack::new(
            "lYBUbBu4W08".to_owned(),
            title.to_owned(),
            artist.to_owned(),
            String::new(),
            duration,
            None,
            None,
            None,
            None,
        )
    }

    /// `AZUROSE_TEST_NET=1 cargo test -p azurose-online -- --ignored finds_a_real`
    #[test]
    #[ignore = "network"]
    fn finds_a_real_music_video_for_a_song() {
        if std::env::var_os("AZUROSE_TEST_NET").is_none() {
            return;
        }
        let song = track("Never Gonna Give You Up", "Rick Astley", 213.0);
        let found = InnertubeClient::shared()
            .find_music_video(&song, None)
            .unwrap();
        assert_eq!(found.map(|v| v.video_id), Some("dQw4w9WgXcQ".to_owned()));
    }

    #[test]
    fn counterpart_of_a_song_is_found_in_the_wrapper() {
        let root = json!({"contents": [{
            "playlistPanelVideoWrapperRenderer": {
                "primaryRenderer": {"playlistPanelVideoRenderer": panel("lYBUbBu4W08", "MUSIC_VIDEO_TYPE_ATV")},
                "counterpart": [{"counterpartRenderer": {"playlistPanelVideoRenderer": panel("dQw4w9WgXcQ", "MUSIC_VIDEO_TYPE_OMV")}}]
            }
        }]});
        assert_eq!(
            find_counterpart_in_next(&root, "lYBUbBu4W08"),
            Some(YtmMusicVideo {
                video_id: "dQw4w9WgXcQ".to_owned()
            })
        );
        // An unrelated wrapper does not match.
        assert_eq!(find_counterpart_in_next(&root, "aaaaaaaaaaa"), None);
        // A song that already is an OMV maps to itself.
        let omv =
            json!({"playlistPanelVideoRenderer": panel("dQw4w9WgXcQ", "MUSIC_VIDEO_TYPE_OMV")});
        assert_eq!(
            find_counterpart_in_next(&omv, "dQw4w9WgXcQ").map(|v| v.video_id),
            Some("dQw4w9WgXcQ".to_owned())
        );
    }

    fn search_item(id: &str, kind: &str, title: &str, byline: &str) -> Value {
        json!({"musicResponsiveListItemRenderer": {
            "playlistItemData": {"videoId": id},
            "overlay": {"musicItemThumbnailOverlayRenderer": {"content": {"musicPlayButtonRenderer": {
                "playNavigationEndpoint": {"watchEndpoint": {"videoId": id,
                    "watchEndpointMusicSupportedConfigs": {"watchEndpointMusicConfig": {"musicVideoType": kind}}}}}}}},
            "flexColumns": [
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": title}]}}},
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": byline}]}}}
            ]
        }})
    }

    #[test]
    fn search_picks_the_matching_official_video_only() {
        let root = json!({"contents": [
            search_item("j2bXq3Fadp0", "MUSIC_VIDEO_TYPE_UGC", "Rick Astley - Never Gonna Give You Up (Live)", "Fan • 1M views • 3:23"),
            search_item("aaaaaaaaaaa", "MUSIC_VIDEO_TYPE_OMV", "Together Forever", "Rick Astley • 90M views • 3:25"),
            search_item("dQw4w9WgXcQ", "MUSIC_VIDEO_TYPE_OMV", "Rick Astley - Never Gonna Give You Up (Official Video)", "Rick Astley • 1.8B views • 3:34"),
        ]});
        let song = track("Never Gonna Give You Up", "Rick Astley", 213.0);
        assert_eq!(
            pick_omv_from_search(&root, &song).map(|v| v.video_id),
            Some("dQw4w9WgXcQ".to_owned())
        );
        // Wrong artist or a far-off duration: no match.
        assert!(
            pick_omv_from_search(
                &root,
                &track("Never Gonna Give You Up", "Someone Else", 213.0)
            )
            .is_none()
        );
        assert!(
            pick_omv_from_search(
                &root,
                &track("Never Gonna Give You Up", "Rick Astley", 600.0)
            )
            .is_none()
        );
    }

    #[test]
    fn titles_ignore_brackets_features_and_artist_prefix() {
        assert!(titles_match("Usseewa", "Ado - Usseewa (Official MV)"));
        assert!(titles_match("Show (feat. X)", "Show [MV]"));
        assert!(titles_match("Kyougen", "【Ado】Kyougen"));
        assert!(!titles_match("Odo", "Usseewa"));
        assert!(artists_match("Ado & Someone", "Ado"));
        assert!(!artists_match("Ado", "Yoasobi"));
    }
    fn fixture_next(name: &str) -> Value {
        let text = match name {
            "counterpart" => include_str!("testdata/next_counterpart.json"),
            "music_video" => include_str!("testdata/next_music_video.json"),
            _ => unreachable!("unknown fixture"),
        };
        serde_json::from_str(text).expect("fixture JSON")
    }

    #[test]
    fn fixture_counterpart_in_next_response() {
        // Captured radio response: primary song lYBUbBu4W08 paired with its OMV counterpart.
        let root = fixture_next("counterpart");
        assert_eq!(
            find_counterpart_in_next(&root, "lYBUbBu4W08").map(|v| v.video_id),
            Some("LLFhKaqnWwk".to_owned())
        );
        assert_eq!(find_counterpart_in_next(&root, "aaaaaaaaaaa"), None);
    }

    #[test]
    fn fixture_stripped_music_video_response_has_no_omv_metadata() {
        // Stripped-down fixture: panels carry videoId/title only, no musicVideoType,
        // so no counterpart can be identified. This documents the fixture limit.
        let root = fixture_next("music_video");
        assert_eq!(find_counterpart_in_next(&root, "kJQP7kiw5Fk"), None);
        assert_eq!(find_counterpart_in_next(&root, "FXovf5dsRTw"), None);
    }

}
