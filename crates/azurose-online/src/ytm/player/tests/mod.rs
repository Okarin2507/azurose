
use serde_json::json;

use super::*;
use azurose_core::YtmQuality;

const PLAYER_FORMATS: &str = include_str!("../../testdata/player_formats.json");
const PLAYER_WEB_REMIX: &str = include_str!("../../testdata/player_web_remix.json");
const VID: &str = "dQw4w9WgXcQ";

fn fmt(itag: u32, mime: &str, height: Option<u32>, fps: u32) -> Value {
    let mut f = json!({
        "itag": itag,
        "mimeType": mime,
        "url": format!("https://rr1---sn-x.googlevideo.com/videoplayback?itag={itag}&expire=1700003600"),
        "bitrate": 130000,
        "averageBitrate": 128000,
        "audioSampleRate": "48000",
        "approxDurationMs": "212000",
        "fps": fps,
    });
    if let Some(h) = height {
        f["height"] = json!(h);
    }
    f
}

fn player(formats: Vec<Value>) -> String {
    json!({
        "playabilityStatus": {"status": "OK"},
        "videoDetails": {"lengthSeconds": "212"},
        "streamingData": {"adaptiveFormats": formats},
    })
    .to_string()
}


mod parsing;
mod analysis;
