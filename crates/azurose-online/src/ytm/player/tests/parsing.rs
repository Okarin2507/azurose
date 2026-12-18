use super::*;

// --- Desktop stream.rs: parse_direct_player_json, expiry, validation ---

#[test]
fn parse_direct_player_json_selects_quality_excludes_drc_and_detects_live() {
    let exp = 1_700_000_000u64 + 3600;
    let json = format!(
        r#"{{
            "playabilityStatus": {{ "status": "OK" }},
            "videoDetails": {{ "lengthSeconds": "240" }},
            "streamingData": {{
                "adaptiveFormats": [
                    {{
                        "itag": 139,
                        "mimeType": "audio/mp4; codecs=\"mp4a.40.5\"",
                        "bitrate": 58000,
                        "averageBitrate": 49000,
                        "audioSampleRate": "22050",
                        "approxDurationMs": "240100",
                        "url": "https://rr1.googlevideo.com/videoplayback?itag=139&expire={exp}"
                    }},
                    {{
                        "itag": 250,
                        "mimeType": "audio/webm; codecs=\"opus\"",
                        "bitrate": 74000,
                        "averageBitrate": 68000,
                        "audioSampleRate": "48000",
                        "approxDurationMs": "240100",
                        "url": "https://rr1.googlevideo.com/videoplayback?itag=250&expire={exp}"
                    }},
                    {{
                        "itag": 140,
                        "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                        "bitrate": 148000,
                        "averageBitrate": 130000,
                        "audioSampleRate": "44100",
                        "approxDurationMs": "240100",
                        "url": "https://rr1.googlevideo.com/videoplayback?itag=140&expire={exp}"
                    }},
                    {{
                        "itag": 251,
                        "mimeType": "audio/webm; codecs=\"opus\"",
                        "bitrate": 145000,
                        "averageBitrate": 134000,
                        "audioSampleRate": "48000",
                        "approxDurationMs": "240100",
                        "url": "https://rr1.googlevideo.com/videoplayback?itag=251&expire={exp}"
                    }},
                    {{
                        "itag": 251,
                        "mimeType": "audio/webm; codecs=\"opus\"",
                        "bitrate": 220000,
                        "averageBitrate": 210000,
                        "audioSampleRate": "48000",
                        "isDrc": true,
                        "url": "https://rr1.googlevideo.com/videoplayback?itag=251&drc=1&expire={exp}"
                    }}
                ]
            }}
        }}"#
    );

    let low = analyze_player_response(&json, VID, YtmQuality::Low, false)
        .audio
        .expect("low pick");
    assert_eq!(low.itag, 250);
    assert_eq!(low.codec, "opus");
    assert_eq!(low.abr_kbps, 68);
    assert_eq!(low.duration_s, Some(240.1));
    assert_eq!(low.expires_at_unix, Some(exp));

    let normal = analyze_player_response(&json, VID, YtmQuality::Normal, false)
        .audio
        .expect("normal pick");
    assert_eq!(normal.itag, 251);
    assert_eq!(normal.abr_kbps, 134);

    let high = analyze_player_response(&json, VID, YtmQuality::High, false)
        .audio
        .expect("high pick");
    // DRC 210k format must be skipped.
    assert_eq!(high.itag, 251);
    assert_eq!(high.abr_kbps, 134);

    // Live stream detection.
    let live_json = r#"{"playabilityStatus":{"status":"OK"},"videoDetails":{"isLive":true}}"#;
    let live = analyze_player_response(live_json, VID, YtmQuality::High, false);
    assert_eq!(live.playability, Playability::Live);
    assert!(live.audio.is_none());
    let live_streamability = r#"{"playabilityStatus":{"status":"OK","liveStreamability":{}}}"#;
    assert_eq!(
        analyze_player_response(live_streamability, VID, YtmQuality::High, false).playability,
        Playability::Live
    );

    // Non-OK status: no audio, classified (desktop fell back).
    let err_json =
        r#"{"playabilityStatus":{"status":"LOGIN_REQUIRED","reason":"Please sign in"}}"#;
    let err = analyze_player_response(err_json, VID, YtmQuality::High, false);
    assert_eq!(
        err.playability,
        Playability::LoginRequired("Please sign in".into())
    );
    assert!(err.audio.is_none());

    // Cipher-only (no `url`) or untrusted host: nothing usable.
    let cipher_json = r#"{
        "playabilityStatus":{"status":"OK"},
        "streamingData":{"adaptiveFormats":[
            {"itag":251,"mimeType":"audio/webm; codecs=\"opus\"","signatureCipher":"s=..."},
            {"itag":140,"mimeType":"audio/mp4; codecs=\"mp4a.40.2\"","url":"https://evil.example.com/a"}
        ]}
    }"#;
    assert!(
        analyze_player_response(cipher_json, VID, YtmQuality::High, false)
            .audio
            .is_none()
    );
    // Even with cipher allowed, that cipher carries no url to split.
    assert!(
        analyze_player_response(cipher_json, VID, YtmQuality::High, true)
            .audio
            .is_none()
    );

    // Default audioTrack preference over dubbed track even with higher bitrate.
    let dubbed_json = format!(
        r#"{{
            "playabilityStatus":{{"status":"OK"}},
            "streamingData":{{"adaptiveFormats":[
                {{"itag":251,"mimeType":"audio/webm; codecs=\"opus\"","averageBitrate":160000,"audioTrack":{{"audioIsDefault":false}},"url":"https://rr1.googlevideo.com/vp?dub=1&expire={exp}"}},
                {{"itag":140,"mimeType":"audio/mp4; codecs=\"mp4a.40.2\"","averageBitrate":128000,"audioTrack":{{"audioIsDefault":true}},"url":"https://rr1.googlevideo.com/vp?orig=1&expire={exp}"}}
            ]}}
        }}"#
    );
    let picked = analyze_player_response(&dubbed_json, VID, YtmQuality::High, false)
        .audio
        .expect("dubbed pick");
    assert_eq!(picked.itag, 140);
    assert!(picked.url.expect("plain url").contains("orig=1"));
}

#[test]
fn parse_stream_expiry_supports_path_segment_expire_and_caps_like_desktop() {
    let now = 1_700_000_000u64;
    let hls = "https://manifest.googlevideo.com/api/manifest/hls_playlist/expire/1700001000/ei/abc/index.m3u8";
    assert_eq!(parse_expire_unix(hls), Some(1_700_001_000));
    assert_eq!(parse_stream_expiry(hls, now), now + 700);

    // Query param, near-term: expire - 300s margin.
    let near = "https://rr1.googlevideo.com/vp?expire=1700001000&itag=251";
    assert_eq!(parse_stream_expiry(near, now), now + 700);
    // Far-future expiry caps at now + 4h (desktop CACHE_MAX_TTL).
    let far = "https://rr1.googlevideo.com/vp?expire=1700021600";
    assert_eq!(parse_stream_expiry(far, now), now + CACHE_MAX_TTL_SECS);
    // No expire anywhere: default TTL.
    let none = "https://rr1.googlevideo.com/vp?itag=251";
    assert_eq!(parse_expire_unix(none), None);
    assert_eq!(parse_stream_expiry(none, now), now + CACHE_DEFAULT_TTL_SECS);
}

#[test]
fn validate_googlevideo_https_url_accepts_googlevideo_and_rejects_the_rest() {
    assert_eq!(
        validate_googlevideo_https_url("https://rr2---sn-4g5e6nsz.googlevideo.com/vp?x=1")
            .unwrap(),
        "https://rr2---sn-4g5e6nsz.googlevideo.com/vp?x=1"
    );
    assert!(validate_googlevideo_https_url("https://googlevideo.com/v").is_ok());
    assert!(validate_googlevideo_https_url("https://r1.googlevideo.com:443/v").is_ok());
    // Surrounding whitespace is trimmed (desktop behaviour).
    assert!(validate_googlevideo_https_url("  https://r1.googlevideo.com/v  ").is_ok());

    for bad in [
        "http://rr1.googlevideo.com/v",
        "https://evil.example.com/a",
        "https://googlevideo.com.evil.com/a",
        "https://evilgooglevideo.com/a",
        "https://user@rr1.googlevideo.com/a",
        "https://rr1.googlevideo.com:abc/a",
        "https://rr1.googlevideo.com:/a",
        "https:///a",
        "https://rr1.googlevideo.com/a b",
        "",
    ] {
        assert!(validate_googlevideo_https_url(bad).is_err(), "{bad}");
    }
    let too_long = format!("https://rr1.googlevideo.com/{}", "a".repeat(9000));
    assert!(validate_googlevideo_https_url(&too_long).is_err());
}

#[test]
fn parse_codec_and_num_helpers_match_desktop() {
    assert_eq!(parse_codec_from_mime("audio/webm; codecs=\"opus\""), "opus");
    assert_eq!(
        parse_codec_from_mime("audio/mp4; codecs=\"mp4a.40.2\""),
        "mp4a.40.2"
    );
    assert_eq!(parse_codec_from_mime("audio/webm"), "opus");
    assert_eq!(parse_codec_from_mime("audio/mp4"), "mp4a");
    assert_eq!(parse_codec_from_mime("video/mp4"), "audio");

    assert_eq!(parse_num_f64(Some(&json!(240))), Some(240.0));
    assert_eq!(parse_num_f64(Some(&json!("240.5"))), Some(240.5));
    assert_eq!(parse_num_f64(Some(&json!(0))), None);
    assert_eq!(parse_num_f64(Some(&json!(-3))), None);
    assert_eq!(parse_num_f64(None), None);
    assert_eq!(parse_num_i32(Some(&json!("48000"))), 48000);
    assert_eq!(parse_num_i32(Some(&json!(1080))), 1080);
    assert_eq!(parse_num_i32(None), 0);
}

// --- Desktop video_stream.rs ---

#[test]
fn codec_rank_prefers_h264_then_vp9_and_never_av1() {
    assert_eq!(codec_rank("avc1.640028"), Some(2));
    assert_eq!(codec_rank("avc3.640028"), Some(2));
    assert_eq!(codec_rank("vp9"), Some(1));
    assert_eq!(codec_rank("vp09.00.10.08"), Some(1));
    assert_eq!(codec_rank("av01.0.12M.08"), None);
    assert_eq!(codec_rank("opus"), None);
}

#[test]
fn direct_pick_prefers_h264_within_the_height_cap_and_never_av1() {
    let raw = player(vec![
        fmt(401, "video/mp4; codecs=\"av01.0.12M.08\"", Some(2160), 30),
        fmt(248, "video/webm; codecs=\"vp9\"", Some(1080), 30),
        fmt(137, "video/mp4; codecs=\"avc1.640028\"", Some(1080), 30),
        fmt(299, "video/mp4; codecs=\"avc1.64002a\"", Some(1080), 60),
        fmt(136, "video/mp4; codecs=\"avc1.4D401F\"", Some(720), 30),
        fmt(251, "audio/webm; codecs=\"opus\"", None, 0),
    ]);
    let s = parse_direct_video_json(&raw, VID, 1080, false).unwrap();
    assert_eq!(s.video.itag, 137);
    assert!(s.video.url.expect("plain").contains("itag=137"));
    assert_eq!(s.audio.itag, 251);
    assert_eq!((s.video.height, s.video_id.as_str()), (1080, VID));
    assert_eq!(s.audio.codec, "opus");

    let s = parse_direct_video_json(&raw, VID, 720, false).unwrap();
    assert_eq!(s.video.itag, 136);

    // Only AV1 / no audio: nothing usable.
    let av1_only = player(vec![
        fmt(401, "video/mp4; codecs=\"av01.0.12M.08\"", Some(1080), 30),
        fmt(251, "audio/webm; codecs=\"opus\"", None, 0),
    ]);
    assert!(parse_direct_video_json(&av1_only, VID, 1080, false).is_none());
    let no_audio = player(vec![fmt(137, "video/mp4; codecs=\"avc1\"", Some(1080), 30)]);
    assert!(parse_direct_video_json(&no_audio, VID, 1080, false).is_none());
}

#[test]
fn vp9_is_used_when_no_h264_fits() {
    let raw = player(vec![
        fmt(247, "video/webm; codecs=\"vp9\"", Some(720), 30),
        fmt(140, "audio/mp4; codecs=\"mp4a.40.2\"", None, 0),
    ]);
    let s = parse_direct_video_json(&raw, VID, 1080, false).unwrap();
    assert_eq!(s.video.height, 720);
    assert_eq!(s.video.itag, 247);
    assert_eq!(s.video.mime, "video/webm");
}

#[test]
fn pick_video_stream_reads_dimensions_fps_and_expiry() {
    let mut video = fmt(136, "video/mp4; codecs=\"avc1.4D401F\"", Some(720), 30);
    video["width"] = json!(1280);
    let raw = player(vec![
        video,
        fmt(251, "audio/webm; codecs=\"opus\"", None, 0),
    ]);
    let picked = pick_video_stream(&raw, 1080, false).expect("video pick");
    assert_eq!((picked.width, picked.height, picked.fps), (1280, 720, 30));
    assert_eq!(picked.expires_at_unix, Some(1_700_003_600));
    assert!(!picked.needs_n);
    // Over the cap: nothing.
    assert!(pick_video_stream(&raw, 360, false).is_none());
    // Unplayable response: nothing.
    let refused = r#"{"playabilityStatus":{"status":"UNPLAYABLE","reason":"nope"}}"#;
    assert!(pick_video_stream(refused, 1080, true).is_none());
}

