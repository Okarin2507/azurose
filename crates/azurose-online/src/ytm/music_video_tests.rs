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
fn combine_parallel_omv_prefers_next_and_falls_back_to_search() {
    let mv = |id: &str| YtmMusicVideo {
        video_id: id.to_owned(),
    };
    let err = || YtmError::Offline("offline".to_owned());

    // `/next` counterpart outranks `/search` when both succeed.
    assert_eq!(
        combine_parallel_omv_results(Ok(Some(mv("next0000001"))), Ok(Some(mv("srch0000001")))),
        Ok(Some(mv("next0000001")))
    );
    // `/search` wins when `/next` has no counterpart or fails transiently.
    assert_eq!(
        combine_parallel_omv_results(Ok(None), Ok(Some(mv("srch0000001")))),
        Ok(Some(mv("srch0000001")))
    );
    assert_eq!(
        combine_parallel_omv_results(Err(err()), Ok(Some(mv("srch0000001")))),
        Ok(Some(mv("srch0000001")))
    );
    // Both empty yields `Ok(None)`; a search error after empty `/next` propagates for retry backoff.
    assert_eq!(combine_parallel_omv_results(Ok(None), Ok(None)), Ok(None));
    assert_eq!(
        combine_parallel_omv_results(Ok(None), Err(err())),
        Err(err())
    );
    assert_eq!(
        combine_parallel_omv_results(Err(err()), Ok(None)),
        Err(err())
    );
}

#[test]
fn fixture_stripped_music_video_response_has_no_omv_metadata() {
    // Stripped-down fixture: panels carry videoId/title only, no musicVideoType,
    // so no counterpart can be identified. This documents the fixture limit.
    let root = fixture_next("music_video");
    assert_eq!(find_counterpart_in_next(&root, "kJQP7kiw5Fk"), None);
    assert_eq!(find_counterpart_in_next(&root, "FXovf5dsRTw"), None);
}
