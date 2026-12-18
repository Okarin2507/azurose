use super::*;

// --- Kopuz player.rs: playability classification ---

#[test]
fn a_bot_check_is_reported_as_one() {
    let json = json!({ "playabilityStatus": {
        "status": "LOGIN_REQUIRED",
        "reason": "Sign in to confirm you're not a bot"
    }});
    assert_eq!(
        classify_playability(&json),
        Playability::BotCheck("Sign in to confirm you're not a bot".into())
    );
    // The markers are recognised in the subreason too.
    let json = json!({ "playabilityStatus": {
        "status": "LOGIN_REQUIRED", "reason": "Please sign in",
        "subreason": "confirm you're not a bot"
    }});
    assert!(matches!(
        classify_playability(&json),
        Playability::BotCheck(_)
    ));
}

#[test]
fn an_ordinary_login_required_is_reported_as_one() {
    // Single-response analogue of Kopuz's "only a signed-in
    // LOGIN_REQUIRED blames the session": the reason is carried so the
    // caller can tell a session expiry from a gated track.
    let json = json!({ "playabilityStatus": {
        "status": "LOGIN_REQUIRED", "reason": "Please sign in"
    }});
    assert_eq!(
        classify_playability(&json),
        Playability::LoginRequired("Please sign in".into())
    );
    // Age/content checks need a sign-in too.
    let json = json!({ "playabilityStatus": {
        "status": "AGE_CHECK_REQUIRED", "reason": "Sign in to confirm your age"
    }});
    assert!(matches!(
        classify_playability(&json),
        Playability::LoginRequired(_)
    ));
}

#[test]
fn unavailable_items_classify_by_status_with_the_reason_carried() {
    let err = json!({ "playabilityStatus": {
        "status": "ERROR", "reason": "Video unavailable"
    }});
    assert_eq!(
        classify_playability(&err),
        Playability::Error("Video unavailable".into())
    );
    let unplayable = json!({ "playabilityStatus": {
        "status": "UNPLAYABLE", "reason": "This video is private"
    }});
    assert_eq!(
        classify_playability(&unplayable),
        Playability::Unplayable("This video is private".into())
    );
    let again = json!({ "playabilityStatus": {
        "status": "UNPLAYABLE", "reason": "try again later"
    }});
    assert_eq!(
        classify_playability(&again),
        Playability::Unplayable("try again later".into())
    );
    // playability_reason is the raw Kopuz helper.
    assert_eq!(playability_reason(&unplayable), "This video is private");
    assert_eq!(playability_reason(&json!({})), "");
}

#[test]
fn a_missing_status_is_attemptable_and_unknown_statuses_are_errors() {
    // Kopuz Unknown: worth reading formats out of.
    assert_eq!(classify_playability(&json!({})), Playability::Ok);
    assert_eq!(
        classify_playability(&json!({ "playabilityStatus": { "status": "OK" } })),
        Playability::Ok
    );
    let future = json!({ "playabilityStatus": {
        "status": "SOME_FUTURE_STATUS", "reason": "mystery"
    }});
    assert_eq!(
        classify_playability(&future),
        Playability::Error("mystery".into())
    );
}

// --- Kopuz player.rs: format choice, premium, loudness ---

#[test]
fn pick_plain_format_carries_bitrate_and_itag() {
    let json = json!({
        "streamingData": { "adaptiveFormats": [
            { "itag": 251, "mimeType": "audio/webm; codecs=\"opus\"",
              "bitrate": 136544, "contentLength": "3433755",
              "url": "https://r.googlevideo.com/v?n=N" }
        ]},
        "videoDetails": { "lengthSeconds": "212" }
    });
    let choice =
        pick_plain_format(&json, YtmQuality::High).expect("should pick a plain format");
    assert_eq!(choice.itag, 251);
    // No averageBitrate: peak bitrate / 1000, rounded.
    assert_eq!(choice.abr_kbps, 137);
    assert_eq!(choice.content_length, Some(3_433_755));
    assert_eq!(choice.duration_s, Some(212.0));
    assert!(choice.needs_n);
    assert!(choice.url.is_some() && choice.cipher.is_none());
}

#[test]
fn the_video_is_the_tallest_h264_under_the_cap() {
    let json = json!({ "streamingData": { "adaptiveFormats": [
        { "itag": 137, "mimeType": "video/mp4; codecs=\"avc1.640028\"", "height": 1080,
          "bitrate": 4000000, "url": "https://r.googlevideo.com/137", "contentLength": "80911999" },
        { "itag": 401, "mimeType": "video/mp4; codecs=\"av01.0.12M.08\"", "height": 2160,
          "bitrate": 9000000, "url": "https://r.googlevideo.com/401" },
        { "itag": 248, "mimeType": "video/webm; codecs=\"vp9\"", "height": 1080,
          "bitrate": 2000000, "url": "https://r.googlevideo.com/248" },
        { "itag": 299, "mimeType": "video/mp4; codecs=\"avc1.64002a\"", "height": 1440,
          "bitrate": 6000000, "url": "https://r.googlevideo.com/299" },
        { "itag": 136, "mimeType": "video/mp4; codecs=\"avc1.4D401F\"", "height": 720,
          "bitrate": 1500000, "signatureCipher": "s=abc&sp=sig&url=https%3A%2F%2Fr.googlevideo.com%2F136" },
        { "itag": 251, "mimeType": "audio/webm; codecs=\"opus\"", "bitrate": 136544,
          "url": "https://r.googlevideo.com/251" }
    ]}});
    let format = pick_video_format(&json, true).expect("a plain H.264 format");
    assert_eq!(format["itag"], 137);
    // Kopuz's video_stream_from split the mime and parsed contentLength.
    let mime = format["mimeType"].as_str().unwrap();
    assert_eq!(mime.split(';').next().unwrap().trim(), "video/mp4");
    assert_eq!(
        format["contentLength"]
            .as_str()
            .and_then(|s| s.parse::<u64>().ok()),
        Some(80_911_999)
    );

    let mut ciphered = json.clone();
    ciphered["streamingData"]["adaptiveFormats"][0]["url"] = Value::Null;
    assert!(pick_video_format(&ciphered, true).is_none());
    assert_eq!(pick_video_format(&ciphered, false).unwrap()["itag"], 137);
}

#[test]
fn a_recorded_player_response_carries_its_loudness() {
    let json: Value = serde_json::from_str(PLAYER_WEB_REMIX).unwrap();
    let formats = json
        .pointer("/streamingData/adaptiveFormats")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    let fmt = choose_format(formats, YtmQuality::High, false).expect("an audio format");
    assert_eq!(itag_of(fmt), Some(251));
    let loudness = loudness_db(&json).expect("loudnessDb");
    assert!((loudness - -6.11).abs() < 1e-3, "{loudness}");

    // The recorded fixture was stripped of urls/ciphers upstream, so the
    // full analysis reports metadata but no usable audio.
    let analysis =
        analyze_player_response(PLAYER_WEB_REMIX, "IluRBvnYMoY", YtmQuality::High, true);
    assert_eq!(analysis.playability, Playability::Ok);
    assert_eq!(analysis.duration_s, Some(283.0));
    assert!((analysis.loudness_db.expect("loudness") - -6.11).abs() < 1e-3);
    assert!(!analysis.offers_premium);
    assert!(analysis.audio.is_none());
}

#[test]
fn visionos_loudness_is_rebased_onto_the_web_target() {
    let json = json!({ "playerConfig": { "audioConfig": {
        "perceptualLoudnessDb": -5.24,
        "trackAbsoluteLoudnessLkfs": -5.24,
        "loudnessTargetLkfs": -14
    }}});
    let loudness = loudness_db(&json).expect("loudness");
    assert!((loudness - 1.76).abs() < 1e-3, "{loudness}");

    let only_relative = json!({ "playerConfig": { "audioConfig": { "loudnessDb": 2.5 }}});
    assert_eq!(loudness_db(&only_relative), Some(2.5));
}

#[test]
fn a_response_without_loudness_carries_none() {
    let json = json!({ "videoDetails": { "lengthSeconds": "212" } });
    assert_eq!(loudness_db(&json), None);
}

fn fixture() -> Value {
    serde_json::from_str(PLAYER_FORMATS).expect("fixture parses")
}

fn chosen(json: &Value, quality: YtmQuality, plain: bool) -> Option<u32> {
    let formats = json
        .pointer("/streamingData/adaptiveFormats")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|f| !plain || f.get("url").is_some());
    choose_format(formats, quality, plain).and_then(itag_of)
}

#[test]
fn the_signed_in_path_picks_by_quality() {
    let json = fixture();
    assert!(offers_premium(&json));
    assert_eq!(chosen(&json, YtmQuality::High, false), Some(774));
    // Normal stays on 251: its peak bitrate is over the cap, but the cap
    // is on the average.
    assert_eq!(chosen(&json, YtmQuality::Normal, false), Some(251));
    // Merged Low cap is 80 kbps (desktop/models.rs), so 250 (~68 kbps)
    // is in-cap and wins; Kopuz's 64 kbps cap picked 249 here.
    assert_eq!(chosen(&json, YtmQuality::Low, false), Some(250));
}

#[test]
fn the_anonymous_path_picks_by_quality() {
    let json = fixture();
    for (quality, itag) in [
        (YtmQuality::High, 251),
        (YtmQuality::Normal, 251),
        // 250, not Kopuz's 249: see the Low-cap note above.
        (YtmQuality::Low, 250),
    ] {
        assert_eq!(chosen(&json, quality, true), Some(itag), "{quality:?}");
        let info = pick_plain_format(&json, quality).expect("a plain format");
        assert_eq!(info.itag, itag, "{quality:?}");
    }
}

#[test]
fn quality_falls_back_to_aac_and_then_to_the_smallest_format() {
    let mut json = fixture();
    let formats = json
        .pointer_mut("/streamingData/adaptiveFormats")
        .and_then(Value::as_array_mut)
        .expect("formats");
    formats.retain(|f| !f["mimeType"].as_str().unwrap_or("").contains("webm"));
    assert!(offers_premium(&json), "141 is still offered");
    assert_eq!(chosen(&json, YtmQuality::High, false), Some(141));
    assert_eq!(chosen(&json, YtmQuality::Normal, false), Some(140));
    assert_eq!(chosen(&json, YtmQuality::Low, false), Some(139));

    let only_large = serde_json::json!([
        { "itag": 140, "mimeType": "audio/mp4", "averageBitrate": 129478 },
        { "itag": 251, "mimeType": "audio/webm", "averageBitrate": 131468 },
    ]);
    let pick = choose_format(only_large.as_array().unwrap(), YtmQuality::Low, true);
    assert_eq!(pick.and_then(itag_of), Some(140));
}

#[test]
fn premium_itags_and_helpers_match_kopuz() {
    for itag in [774, 141, 256, 258] {
        assert!(is_premium_itag(Some(itag)), "{itag}");
    }
    for itag in [251, 140, 249, 139] {
        assert!(!is_premium_itag(Some(itag)), "{itag}");
    }
    assert!(!is_premium_itag(None));

    let fmt = json!({ "itag": 251, "averageBitrate": 131468, "bitrate": 163474 });
    assert_eq!(itag_of(&fmt), Some(251));
    assert_eq!(average_bitrate(&fmt), 131_468);
    let peak_only = json!({ "bitrate": 163474 });
    assert_eq!(average_bitrate(&peak_only), 163_474);
    assert_eq!(itag_of(&peak_only), None);
    assert_eq!(average_bitrate(&json!({})), 0);
}

// --- analyze_player_response on the fixtures ---

#[test]
fn visionos_plain_fixture_picks_by_quality_without_cipher() {
    for (quality, itag) in [
        (YtmQuality::High, 251),
        (YtmQuality::Normal, 251),
        (YtmQuality::Low, 250),
    ] {
        let analysis = analyze_player_response(PLAYER_FORMATS, "fixture0001", quality, false);
        assert_eq!(analysis.playability, Playability::Ok);
        assert_eq!(analysis.duration_s, Some(212.0));
        // Premium formats are offered even when not decipherable here.
        assert!(analysis.offers_premium, "{quality:?}");
        let audio = analysis.audio.expect("plain pick");
        assert_eq!(audio.itag, itag, "{quality:?}");
        assert!(audio.url.is_some() && audio.cipher.is_none(), "{quality:?}");
        assert!(!audio.is_premium, "{quality:?}");
    }
}

#[test]
fn web_remix_fixture_yields_a_cipher_choice_only_when_cipher_is_allowed() {
    // High + cipher allowed: the Premium 774 cipher wins.
    let analysis =
        analyze_player_response(PLAYER_FORMATS, "fixture0001", YtmQuality::High, true);
    let audio = analysis.audio.expect("cipher pick");
    assert_eq!(audio.itag, 774);
    assert!(audio.is_premium);
    assert!(audio.url.is_none());
    let cipher = audio.cipher.expect("cipher");
    assert_eq!(cipher.s, "SIG");
    assert_eq!(cipher.sp, "sig");
    assert!(cipher.url.contains("itag=774"));
    assert!(!audio.needs_n);

    // Normal/Low never take the Premium itag, cipher or not.
    for quality in [YtmQuality::Normal, YtmQuality::Low] {
        let analysis = analyze_player_response(PLAYER_FORMATS, "fixture0001", quality, true);
        let audio = analysis.audio.expect("pick");
        assert!(!audio.is_premium, "{quality:?}");
        assert!(audio.url.is_some(), "{quality:?}");
    }

    // All-cipher response: nothing without permission, a pick with it.
    let all_cipher = json!({
        "playabilityStatus": {"status": "OK"},
        "videoDetails": {"lengthSeconds": "283"},
        "streamingData": {"adaptiveFormats": [
            { "itag": 251, "mimeType": "audio/webm; codecs=\"opus\"",
              "averageBitrate": 134781, "audioSampleRate": "48000",
              "contentLength": "4773628",
              "signatureCipher": "s=SCRAMBLED&sp=sig&url=https%3A%2F%2Fr1.googlevideo.com%2Fvideoplayback%3Fn%3DTOKEN%26itag%3D251" }
        ]}
    })
    .to_string();
    assert!(
        analyze_player_response(&all_cipher, "IluRBvnYMoY", YtmQuality::High, false)
            .audio
            .is_none()
    );
    let audio = analyze_player_response(&all_cipher, "IluRBvnYMoY", YtmQuality::High, true)
        .audio
        .expect("cipher pick");
    assert_eq!(audio.itag, 251);
    assert_eq!(audio.sample_rate, 48000);
    assert_eq!(audio.content_length, Some(4_773_628));
    assert!(audio.needs_n);
    assert_eq!(audio.cipher.expect("cipher").s, "SCRAMBLED");
}

#[test]
fn analyze_rejects_invalid_ids_and_unparsable_json() {
    let bad_id = analyze_player_response(PLAYER_FORMATS, "short", YtmQuality::High, true);
    assert!(matches!(bad_id.playability, Playability::Error(_)));
    assert!(bad_id.audio.is_none());

    let garbage = analyze_player_response("not json", VID, YtmQuality::High, true);
    assert!(matches!(garbage.playability, Playability::Error(_)));
    assert!(garbage.audio.is_none());
    assert_eq!(garbage.duration_s, None);
}

#[test]
fn deciphered_cipher_format_picks_video_too() {
    // A ciphered H.264 picture is picked only when cipher is allowed.
    let raw = json!({
        "playabilityStatus": {"status": "OK"},
        "videoDetails": {"lengthSeconds": "100"},
        "streamingData": {"adaptiveFormats": [
            { "itag": 136, "mimeType": "video/mp4; codecs=\"avc1.4D401F\"",
              "height": 720, "width": 1280, "fps": 30, "bitrate": 1500000,
              "signatureCipher": "s=VSIG&sp=sig&url=https%3A%2F%2Fr1.googlevideo.com%2Fvideoplayback%3Fn%3DVN%26itag%3D136" },
            { "itag": 251, "mimeType": "audio/webm; codecs=\"opus\"",
              "averageBitrate": 130000,
              "url": "https://r1.googlevideo.com/videoplayback?itag=251" }
        ]}
    })
    .to_string();
    assert!(pick_video_stream(&raw, 1080, false).is_none());
    let video = pick_video_stream(&raw, 1080, true).expect("cipher video pick");
    assert_eq!(video.itag, 136);
    assert!(video.url.is_none());
    assert_eq!(video.cipher.expect("cipher").s, "VSIG");
    assert!(video.needs_n);

    let pair = parse_direct_video_json(&raw, VID, 1080, true).expect("pair");
    assert_eq!((pair.video.itag, pair.audio.itag), (136, 251));
    assert_eq!(pair.duration_s, Some(100.0));
}
