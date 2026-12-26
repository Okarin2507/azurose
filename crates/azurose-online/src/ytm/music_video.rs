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

const ALTERNATE_SINGLE_TOKENS: &[&str] = &[
    "live",
    "acoustic",
    "remake",
    "session",
    "piano",
    "orchestral",
    "cover",
    "remix",
    "unplugged",
    "karaoke",
    "lyric",
    "lyrics",
    "instrumental",
    "visualizer",
    "teaser",
    "performance",
    "audio",
];

const ALTERNATE_PHRASES: &[&[&str]] = &[
    &["official", "audio"],
    &["lyric", "video"],
    &["dance", "practice"],
    &["short", "ver"],
    &["the", "first", "take"],
];

fn title_tokens(title: &str) -> Vec<String> {
    title
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|tok| !tok.is_empty())
        .map(str::to_owned)
        .collect()
}

fn contains_token(tokens: &[String], target: &str) -> bool {
    tokens.iter().any(|tok| tok == target)
}

fn contains_phrase(tokens: &[String], phrase: &[&str]) -> bool {
    if phrase.is_empty() || tokens.len() < phrase.len() {
        return false;
    }
    tokens
        .windows(phrase.len())
        .any(|win| win.iter().zip(phrase).all(|(tok, pat)| tok == pat))
}

fn strip_artist_prefix<'a>(video_title: &'a str, song_artist: &str) -> &'a str {
    let Some((prefix, tail)) = video_title.split_once(" - ") else {
        return video_title;
    };
    if !tail.trim().is_empty() && artists_match(song_artist, prefix) {
        tail.trim()
    } else {
        video_title
    }
}

fn has_alternate_version_marker(song_tokens: &[String], video_tokens: &[String]) -> bool {
    ALTERNATE_SINGLE_TOKENS
        .iter()
        .any(|tok| contains_token(video_tokens, tok) && !contains_token(song_tokens, tok))
        || ALTERNATE_PHRASES
            .iter()
            .any(|phrase| contains_phrase(video_tokens, phrase) && !contains_phrase(song_tokens, phrase))
}

fn has_official_mv_marker(video_tokens: &[String]) -> bool {
    contains_phrase(video_tokens, &["official", "music", "video"])
        || contains_phrase(video_tokens, &["official", "video"])
        || contains_phrase(video_tokens, &["music", "video"])
        || contains_phrase(video_tokens, &["m", "v"])
        || contains_token(video_tokens, "mv")
}

/// Picks the best-matching OMV for `track` from a "Videos" search response.
///
/// Candidates must match title, artist and duration (`<= 30%`). Among matching OMVs, clean
/// studio/official videos strictly outrank alternate versions (live, acoustic, remake, lyric
/// video, visualizer, etc. when not in the song title), followed by closest duration match,
/// explicit official-MV label within a 3-second bucket, and original search order.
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
    let song_tokens = title_tokens(&track.title);
    items
        .into_iter()
        .enumerate()
        .filter_map(|(idx, item)| {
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
            if !(titles_match(&track.title, &title)
                && artists_match(&track.artist, artists)
                && durations_match(track.duration, duration))
            {
                return None;
            }
            let full_video_tokens = title_tokens(&title);
            let title_without_artist = strip_artist_prefix(&title, &track.artist);
            let video_title_tokens = title_tokens(title_without_artist);
            let alternate_rank =
                u8::from(has_alternate_version_marker(&song_tokens, &video_title_tokens));
            let official_rank = u8::from(!has_official_mv_marker(&full_video_tokens));
            let duration_delta_s = if track.duration.is_finite()
                && duration.is_finite()
                && track.duration > 0.0
                && duration > 0.0
            {
                let delta = (duration - track.duration).abs().round();
                if delta >= u32::MAX as f64 {
                    u32::MAX
                } else {
                    delta as u32
                }
            } else {
                u32::MAX
            };
            let duration_bucket = duration_delta_s / 3;
            let score = (
                alternate_rank,
                duration_bucket,
                official_rank,
                duration_delta_s,
                idx,
            );
            Some((
                score,
                YtmMusicVideo {
                    video_id: video_id.to_owned(),
                },
            ))
        })
        .min_by_key(|(score, _)| *score)
        .map(|(_, mv)| mv)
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
    fn search_prefers_original_mv_over_studio_remake_and_lyric_video() {
        let root = json!({"contents": [
            search_item("remake12345", "MUSIC_VIDEO_TYPE_OMV", "Rick Astley - Never Gonna Give You Up (Abbey Road Session)", "Rick Astley • 20M views • 3:41"),
            search_item("lyric123456", "MUSIC_VIDEO_TYPE_OMV", "Rick Astley - Never Gonna Give You Up (Lyric Video)", "Rick Astley • 5M views • 3:34"),
            search_item("dQw4w9WgXcQ", "MUSIC_VIDEO_TYPE_OMV", "Rick Astley - Never Gonna Give You Up (Official Video) (4K Remaster)", "Rick Astley • 1.8B views • 3:33"),
        ]});
        let song = track("Never Gonna Give You Up", "Rick Astley", 214.0);
        assert_eq!(
            pick_omv_from_search(&root, &song).map(|v| v.video_id),
            Some("dQw4w9WgXcQ".to_owned())
        );

        // Clean official MV with a 15 s intro still outranks a 0 s-delta lyric video.
        let intro_root = json!({"contents": [
            search_item("lyric123456", "MUSIC_VIDEO_TYPE_OMV", "Rick Astley - Never Gonna Give You Up (Lyric Video)", "Rick Astley • 5M views • 3:34"),
            search_item("dQw4w9WgXcQ", "MUSIC_VIDEO_TYPE_OMV", "Rick Astley - Never Gonna Give You Up (Official Music Video)", "Rick Astley • 1.8B views • 3:49"),
        ]});
        assert_eq!(
            pick_omv_from_search(&intro_root, &song).map(|v| v.video_id),
            Some("dQw4w9WgXcQ".to_owned())
        );
    }

    #[test]
    fn omv_scoring_uses_word_boundaries_and_preserves_matching_alternate_songs() {
        // Substrings inside normal words ("Discover", "Alive", "AMV") must not trigger false matches.
        assert!(!has_alternate_version_marker(
            &title_tokens("Discover"),
            &title_tokens("Artist - Discover (Official Video)")
        ));
        assert!(!has_alternate_version_marker(
            &title_tokens("Alive"),
            &title_tokens("Artist - Alive (Official Video)")
        ));
        assert!(!has_official_mv_marker(&title_tokens("Song (AMV)")));
        assert!(has_official_mv_marker(&title_tokens("Song [MV]")));
        assert!(has_official_mv_marker(&title_tokens("Artist - Song [M/V]")));

        // Artist names prefixed as "Artist - Title" (e.g. band "Live") must not trigger penalties.
        let stripped = strip_artist_prefix("Live - I Alone (Official Video)", "Live");
        assert_eq!(stripped, "I Alone (Official Video)");
        assert!(!has_alternate_version_marker(
            &title_tokens("I Alone"),
            &title_tokens(stripped)
        ));

        // If the song itself is a live/acoustic track, do not penalize the matching live/acoustic OMV.
        assert!(!has_alternate_version_marker(
            &title_tokens("Hotel California (Live)"),
            &title_tokens("Eagles - Hotel California (Live) (Official Video)")
        ));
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
