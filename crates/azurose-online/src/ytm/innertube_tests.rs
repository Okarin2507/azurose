use super::*;
use crate::ytm::models::YtmShelfItem;
use crate::ytm::parse::*;

#[test]
fn search_parser_extracts_songs_and_skips_live_podcast_and_zero_duration() {
    let json = json!({
        "contents": [{
            "musicResponsiveListItemRenderer": {
                "flexColumns": [
                    {
                        "musicResponsiveListItemFlexColumnRenderer": {
                            "text": {
                                "runs": [{
                                    "text": "Usseewa",
                                    "navigationEndpoint": {
                                        "watchEndpoint": {
                                            "videoId": "Qp3b-RXtz4w",
                                            "playlistId": "RDAMVMQp3b-RXtz4w"
                                        }
                                    }
                                }]
                            }
                        }
                    },
                    {
                        "musicResponsiveListItemFlexColumnRenderer": {
                            "text": {
                                "runs": [
                                    {
                                        "text": "Ado",
                                        "navigationEndpoint": { "browseEndpoint": { "browseId": "UCArtist12345" } }
                                    },
                                    { "text": " • " },
                                    {
                                        "text": "Kyougen",
                                        "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_123456" } }
                                    },
                                    { "text": " • " },
                                    { "text": "3:26" }
                                ]
                            }
                        }
                    }
                ],
                "thumbnail": {
                    "musicThumbnailRenderer": {
                        "thumbnail": {
                            "thumbnails": [
                                { "url": "https://lh3.googleusercontent.com/art=w60-h60-l90-rj", "width": 60 },
                                { "url": "https://lh3.googleusercontent.com/art=w226-h226-l90-rj", "width": 226 }
                            ]
                        }
                    }
                }
            }
        }, {
            "musicResponsiveListItemRenderer": {
                "flexColumns": [
                    { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Live Radio", "navigationEndpoint": { "watchEndpoint": { "videoId": "dQw4w9WgXcQ" } } }] } } },
                    { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Channel • 1.2K watching" }] } } }
                ]
            }
        }, {
            "musicResponsiveListItemRenderer": {
                "flexColumns": [
                    { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Podcast", "navigationEndpoint": { "watchEndpoint": { "videoId": "abcDEF_1234", "playlistId": "PL1" } } }] } } },
                    { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Show", "navigationEndpoint": { "browseEndpoint": { "browseId": "MPED123" } } }, { "text": " • 45:00" }] } } }
                ]
            }
        }]
    });

    let res = parse_search_response(&json, YtmSearchFilter::Songs);
    assert_eq!(res.tracks.len(), 1);
    assert_eq!(res.continuation, None);
    let t = &res.tracks[0];
    assert_eq!(t.video_id, "Qp3b-RXtz4w");
    assert_eq!(&*t.key, "ytm:Qp3b-RXtz4w");
    assert_eq!(t.title, "Usseewa");
    assert_eq!(t.artist, "Ado");
    assert_eq!(t.album, "Kyougen");
    assert_eq!(t.duration, 206.0);
    assert_eq!(
        t.artwork_url.as_deref(),
        Some("https://lh3.googleusercontent.com/art=w512-h512-l90-rj")
    );
    assert_eq!(t.artist_browse_id.as_deref(), Some("UCArtist12345"));
    assert_eq!(t.album_browse_id.as_deref(), Some("MPREb_123456"));
}

#[test]
fn next_parser_extracts_panel_tracks_and_lyrics_browse_id() {
    let json = json!({
        "contents": {
            "singleColumnMusicWatchNextResultsRenderer": {
                "tabbedRenderer": {
                    "watchNextTabbedResultsRenderer": {
                        "tabs": [
                            {
                                "tabRenderer": {
                                    "content": {
                                        "musicQueueRenderer": {
                                            "content": {
                                                "playlistPanelRenderer": {
                                                    "contents": [{
                                                        "playlistPanelVideoRenderer": {
                                                            "videoId": "dQw4w9WgXcQ",
                                                            "title": { "runs": [{ "text": "Never Gonna Give You Up" }] },
                                                            "longBylineText": {
                                                                "runs": [
                                                                    { "text": "Rick Astley", "navigationEndpoint": { "browseEndpoint": { "browseId": "UC123" } } },
                                                                    { "text": " • " },
                                                                    { "text": "Whenever You Need Somebody", "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_999" } } }
                                                                ]
                                                            },
                                                            "lengthText": { "runs": [{ "text": "3:33" }] },
                                                            "navigationEndpoint": { "watchEndpoint": { "videoId": "dQw4w9WgXcQ", "playlistId": "RDAMVMdQw4w9WgXcQ" } },
                                                            "thumbnail": { "thumbnails": [{ "url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/sddefault.jpg", "width": 640 }] }
                                                        }
                                                    }]
                                                }
                                            }
                                        }
                                    }
                                }
                            },
                            {
                                "tabRenderer": {
                                    "title": "Lyrics",
                                    "endpoint": { "browseEndpoint": { "browseId": "MPLYt123456" } }
                                }
                            }
                        ]
                    }
                }
            }
        }
    });
    let page = parse_next_response(&json);
    assert_eq!(page.tracks.len(), 1);
    assert_eq!(page.tracks[0].title, "Never Gonna Give You Up");
    assert_eq!(page.tracks[0].artist, "Rick Astley");
    assert_eq!(page.tracks[0].album, "Whenever You Need Somebody");
    assert_eq!(page.tracks[0].duration, 213.0);
    assert_eq!(page.lyrics_browse_id.as_deref(), Some("MPLYt123456"));
}

#[test]
fn next_parser_keeps_only_the_primary_of_a_song_video_pair() {
    let item = |id: &str, title: &str| {
        json!({
            "videoId": id,
            "title": { "runs": [{ "text": title }] },
            "longBylineText": { "runs": [{ "text": "Rick Astley" }] },
            "lengthText": { "runs": [{ "text": "3:33" }] },
            "navigationEndpoint": { "watchEndpoint": { "videoId": id } }
        })
    };
    let json = json!({ "contents": [
        { "playlistPanelVideoWrapperRenderer": {
            "primaryRenderer": { "playlistPanelVideoRenderer": item("lYBUbBu4W08", "Song") },
            "counterpart": [{ "counterpartRenderer": {
                "playlistPanelVideoRenderer": item("dQw4w9WgXcQ", "Video")
            } }]
        } },
        { "playlistPanelVideoRenderer": item("aaaaaaaaaaa", "Next") }
    ] });
    let page = parse_next_response(&json);
    let ids: Vec<&str> = page.tracks.iter().map(|t| t.video_id.as_str()).collect();
    assert_eq!(ids, ["lYBUbBu4W08", "aaaaaaaaaaa"]);
}

#[test]
fn home_explore_artist_and_lyrics_parsers_extract_expected_items() {
    let home = json!({
        "contents": {
            "singleColumnBrowseResultsRenderer": {
                "tabs": [{
                    "tabRenderer": {
                        "content": {
                            "sectionListRenderer": {
                                "contents": [{
                                    "musicCarouselShelfRenderer": {
                                        "header": { "musicCarouselShelfBasicHeaderRenderer": { "title": { "runs": [{ "text": "Quick picks" }] } } },
                                        "contents": [
                                            {
                                                "musicTwoRowItemRenderer": {
                                                    "title": { "runs": [{ "text": "Kyougen" }] },
                                                    "subtitle": { "runs": [{ "text": "Album • Ado • 2022" }] },
                                                    "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_123456" } },
                                                    "thumbnailRenderer": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [{ "url": "https://lh3.googleusercontent.com/cov=w226-h226-l90-rj", "width": 226 }] } } }
                                                }
                                            },
                                            {
                                                "musicResponsiveListItemRenderer": {
                                                    "flexColumns": [
                                                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Odo", "navigationEndpoint": { "watchEndpoint": { "videoId": "YnSW8ian29w" } } }] } } },
                                                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Ado • 3:30" }] } } }
                                                    ]
                                                }
                                            }
                                        ]
                                    }
                                }],
                                "continuations": [{ "nextContinuationData": { "continuation": "CONT_TOKEN_1" } }]
                            }
                        }
                    }
                }]
            }
        }
    });
    let feed = parse_home_or_explore_feed(&home);
    assert_eq!(feed.continuation.as_deref(), Some("CONT_TOKEN_1"));
    assert_eq!(feed.shelves.len(), 1);
    assert_eq!(feed.shelves[0].title, "Quick picks");
    assert_eq!(feed.shelves[0].items.len(), 2);

    let artist_json = json!({
        "header": {
            "musicImmersiveHeaderRenderer": {
                "title": { "runs": [{ "text": "Ado" }] },
                "description": { "runs": [{ "text": "Japanese singer" }] },
                "subscriptionButton": { "subscribeButtonRenderer": { "subscriberCountText": { "runs": [{ "text": "7.5M subscribers" }] } } }
            }
        },
        "contents": {
            "sectionListRenderer": {
                "contents": [
                    {
                        "musicShelfRenderer": {
                            "title": { "runs": [{ "text": "Songs" }] },
                            "contents": [{
                                "musicResponsiveListItemRenderer": {
                                    "flexColumns": [
                                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Show", "navigationEndpoint": { "watchEndpoint": { "videoId": "pgXpIfWbFX8" } } }] } } },
                                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Ado • 3:06" }] } } }
                                    ]
                                }
                            }]
                        }
                    },
                    {
                        "musicCarouselShelfRenderer": {
                            "header": { "musicCarouselShelfBasicHeaderRenderer": { "title": { "runs": [{ "text": "Singles" }] } } },
                            "contents": [{
                                "musicTwoRowItemRenderer": {
                                    "title": { "runs": [{ "text": "Mirror" }] },
                                    "subtitle": { "runs": [{ "text": "Single • 2024" }] },
                                    "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_single1" } }
                                }
                            }]
                        }
                    }
                ]
            }
        }
    });
    let artist = parse_artist_detail("UC12345", &artist_json);
    assert_eq!(artist.name, "Ado");
    assert_eq!(artist.subscribers.as_deref(), Some("7.5M subscribers"));
    assert_eq!(artist.top_songs.len(), 1);
    assert_eq!(artist.singles.len(), 1);
    assert_eq!(artist.singles[0].title, "Mirror");

    let lyrics_json = json!({
        "contents": {
            "sectionListRenderer": {
                "contents": [{
                    "musicDescriptionShelfRenderer": {
                        "description": { "runs": [{ "text": "Line 1\nLine 2\n\nVerse 2" }] }
                    }
                }]
            }
        }
    });
    assert_eq!(
        parse_lyrics_response(&lyrics_json).as_deref(),
        Some("Line 1\nLine 2\n\nVerse 2")
    );
    assert_eq!(
        ytm_watch_url("dQw4w9WgXcQ"),
        Ok("https://music.youtube.com/watch?v=dQw4w9WgXcQ".to_owned())
    );
    assert_eq!(ytm_watch_url("../bad"), Err(YtmError::InvalidVideoId));

    let lib_json = json!({
        "contents": {
            "singleColumnBrowseResultsRenderer": {
                "tabs": [{
                    "tabRenderer": {
                        "content": {
                            "sectionListRenderer": {
                                "contents": [{
                                    "gridRenderer": {
                                        "items": [{
                                            "musicTwoRowItemRenderer": {
                                                "title": { "runs": [{ "text": "Favorites Mix" }] },
                                                "subtitle": { "runs": [{ "text": "Playlist • 20 tracks" }] },
                                                "navigationEndpoint": { "browseEndpoint": { "browseId": "VLPLlib12345" } }
                                            }
                                        }]
                                    }
                                }]
                            }
                        }
                    }
                }]
            }
        }
    });
    let mut items = Vec::new();
    parse_shelf_items(&lib_json, &mut items);
    assert!(matches!(
        items.as_slice(),
        [YtmShelfItem::Playlist(p)] if p.browse_id == "VLPLlib12345" && p.title == "Favorites Mix"
    ));
}

#[test]
fn library_album_parser_extracts_dedups_and_ignores_other_shelf_items() {
    let body = json!({
        "contents": {
            "singleColumnBrowseResultsRenderer": {
                "tabs": [{
                    "tabRenderer": {
                        "content": {
                            "sectionListRenderer": {
                                "contents": [{
                                    "gridRenderer": {
                                        "items": [
                                            {
                                                "musicTwoRowItemRenderer": {
                                                    "title": { "runs": [{ "text": "Kyougen" }] },
                                                    "subtitle": { "runs": [{ "text": "Album • Ado • 2022" }] },
                                                    "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_123456" } },
                                                    "thumbnailRenderer": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [{ "url": "https://lh3.googleusercontent.com/cov=w226-h226-l90-rj", "width": 226 }] } } }
                                                }
                                            },
                                            {
                                                "musicResponsiveListItemRenderer": {
                                                    "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_123456" } },
                                                    "flexColumns": [
                                                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Kyougen duplicate" }] } } },
                                                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Album • Ado • 2022" }] } } }
                                                    ]
                                                }
                                            },
                                            {
                                                "musicTwoRowItemRenderer": {
                                                    "title": { "runs": [{ "text": "Blue" }] },
                                                    "subtitle": { "runs": [{ "text": "Album • Miles • 1959" }] },
                                                    "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_654321" } }
                                                }
                                            },
                                            {
                                                "musicTwoRowItemRenderer": {
                                                    "title": { "runs": [{ "text": "Ado" }] },
                                                    "subtitle": { "runs": [{ "text": "Artist" }] },
                                                    "navigationEndpoint": { "browseEndpoint": { "browseId": "UCArtist12345" } }
                                                }
                                            },
                                            {
                                                "musicTwoRowItemRenderer": {
                                                    "title": { "runs": [{ "text": "Favorites Mix" }] },
                                                    "subtitle": { "runs": [{ "text": "Playlist" }] },
                                                    "navigationEndpoint": { "browseEndpoint": { "browseId": "VLPLlib12345" } }
                                                }
                                            }
                                        ]
                                    }
                                }]
                            }
                        }
                    }
                }]
            }
        }
    });
    let albums = parse_library_albums(&body);
    let ids: Vec<&str> = albums.iter().map(|a| a.browse_id.as_str()).collect();
    assert_eq!(ids, ["MPREb_123456", "MPREb_654321"]);
    assert_eq!(albums[0].title, "Kyougen");
    assert_eq!(albums[0].artist, "Ado");
    assert_eq!(albums[0].year.as_deref(), Some("2022"));
    assert_eq!(
        albums[0].artwork_url.as_deref(),
        Some("https://lh3.googleusercontent.com/cov=w512-h512-l90-rj")
    );
    assert_eq!(albums[1].title, "Blue");
    assert_eq!(albums[1].year.as_deref(), Some("1959"));

    assert!(parse_library_albums(&json!({})).is_empty());
    assert!(parse_library_albums(&json!({ "contents": {} })).is_empty());
}

#[test]
fn library_artist_parser_extracts_dedups_and_ignores_other_shelf_items() {
    let body = json!({
        "contents": {
            "singleColumnBrowseResultsRenderer": {
                "tabs": [{
                    "tabRenderer": {
                        "content": {
                            "sectionListRenderer": {
                                "contents": [{
                                    "gridRenderer": {
                                        "items": [
                                            {
                                                "musicTwoRowItemRenderer": {
                                                    "title": { "runs": [{ "text": "Ado" }] },
                                                    "subtitle": { "runs": [{ "text": "Artist" }] },
                                                    "navigationEndpoint": { "browseEndpoint": { "browseId": "UCArtist12345" } }
                                                }
                                            },
                                            {
                                                "musicResponsiveListItemRenderer": {
                                                    "navigationEndpoint": { "browseEndpoint": { "browseId": "UCArtist12345" } },
                                                    "flexColumns": [
                                                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Ado duplicate" }] } } },
                                                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Artist" }] } } }
                                                    ]
                                                }
                                            },
                                            {
                                                "musicTwoRowItemRenderer": {
                                                    "title": { "runs": [{ "text": "Miles" }] },
                                                    "subtitle": { "runs": [{ "text": "Artist" }] },
                                                    "navigationEndpoint": { "browseEndpoint": { "browseId": "MPLAUCArtist54321" } }
                                                }
                                            },
                                            {
                                                "musicResponsiveListItemRenderer": {
                                                    "navigationEndpoint": { "browseEndpoint": { "browseId": "MPLAUCArtist99999" } },
                                                    "flexColumns": [
                                                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Nujabes" }] } } },
                                                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "12 songs" }] } } }
                                                    ]
                                                }
                                            },
                                            {
                                                "musicTwoRowItemRenderer": {
                                                    "title": { "runs": [{ "text": "Kyougen" }] },
                                                    "subtitle": { "runs": [{ "text": "Album • Ado • 2022" }] },
                                                    "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_123456" } }
                                                }
                                            }
                                        ]
                                    }
                                }]
                            }
                        }
                    }
                }]
            }
        }
    });
    let artists = parse_library_artists(&body);
    let ids: Vec<&str> = artists.iter().map(|a| a.browse_id.as_str()).collect();
    assert_eq!(ids, ["UCArtist12345", "UCArtist54321", "UCArtist99999"]);
    assert_eq!(artists[0].name, "Ado");
    assert_eq!(artists[0].subtitle, "Artist");
    assert_eq!(artists[1].name, "Miles");
    assert_eq!(artists[2].name, "Nujabes");

    assert!(parse_library_artists(&json!({})).is_empty());
    assert!(parse_library_artists(&json!({ "contents": {} })).is_empty());
}

#[test]
fn extract_thumbnail_url_accepts_yt3_and_skips_unallowed_wider_hosts() {
    let val = json!({
        "thumbnail": {
            "musicThumbnailRenderer": {
                "thumbnail": {
                    "thumbnails": [
                        { "url": "https://yt3.googleusercontent.com/small=w60-h60-l90-rj", "width": 60 },
                        { "url": "https://yt3.googleusercontent.com/large=w120-h120-l90-rj", "width": 120 },
                        { "url": "https://www.youtube.com/img/wider.jpg", "width": 1080 }
                    ]
                }
            }
        }
    });
    assert_eq!(
        extract_thumbnail_url(&val).as_deref(),
        Some("https://yt3.googleusercontent.com/large=w512-h512-l90-rj")
    );
}

#[test]
fn search_and_collection_parsers_extract_continuation_tokens() {
    let search_json = json!({
        "contents": {
            "tabbedSearchResultsRenderer": {
                "tabs": [{
                    "tabRenderer": {
                        "content": {
                            "sectionListRenderer": {
                                "contents": [{
                                    "musicShelfRenderer": {
                                        "contents": [],
                                        "continuations": [{
                                            "nextContinuationData": { "continuation": "SEARCH_CONT_1" }
                                        }]
                                    }
                                }]
                            }
                        }
                    }
                }]
            }
        }
    });
    let sr = parse_search_response(&search_json, YtmSearchFilter::Songs);
    assert_eq!(sr.continuation.as_deref(), Some("SEARCH_CONT_1"));

    let col_json = json!({
        "continuationContents": {
            "musicPlaylistShelfContinuation": {
                "contents": [],
                "continuations": [{
                    "continuationCommand": { "token": "PL_CONT_2" }
                }]
            }
        }
    });
    let (detail, cont) = parse_collection_detail("VLPL123", &col_json);
    assert_eq!(cont.as_deref(), Some("PL_CONT_2"));
    assert_eq!(detail.continuation.as_deref(), Some("PL_CONT_2"));
}

#[test]
fn timed_lyrics_parser_builds_lrc_and_source() {
    let root = json!({"contents": {"elementRenderer": {"newElement": {"type": {"componentType": {"model": {"timedLyricsModel": {"lyricsData": {
        "timedLyricsData": [
            {"lyricLine": "\u{266a}", "cueRange": {"startTimeMilliseconds": "0", "endTimeMilliseconds": "18870"}},
            {"lyricLine": "We're no strangers", "cueRange": {"startTimeMilliseconds": "18870", "endTimeMilliseconds": "21000"}},
            {"lyricLine": "Late line", "cueRange": {"startTimeMilliseconds": "754321", "endTimeMilliseconds": "760000"}}
        ],
        "sourceMessage": "Source: Musixmatch"
    }}}}}}}}});
    let got = parse_timed_lyrics_response(&root).unwrap();
    assert_eq!(
        got.lrc,
        "[00:00.00]\n[00:18.87]We're no strangers\n[12:34.32]Late line\n"
    );
    assert_eq!(got.source.as_deref(), Some("Musixmatch"));
    let mid = json!({"timedLyricsData": [{"lyricLine": "x", "cueRange": {"startTimeMilliseconds": "75000"}}]});
    assert_eq!(parse_timed_lyrics_response(&mid).unwrap().lrc, "[01:15.00]x\n");
    let multi = json!({"timedLyricsData": [{"lyricLine": " one\r\ntwo ", "cueRange": {"startTimeMilliseconds": "1000"}}]});
    assert_eq!(parse_timed_lyrics_response(&multi).unwrap().lrc, "[00:01.00]one two\n");
}

#[test]
fn timed_lyrics_parser_returns_none_without_data() {
    assert!(parse_timed_lyrics_response(&json!({"contents": {}})).is_none());
    assert!(parse_timed_lyrics_response(&json!({"timedLyricsData": []})).is_none());
    let only_note = json!({"timedLyricsData": [{"lyricLine": "\u{266a}", "cueRange": {"startTimeMilliseconds": "0"}}]});
    assert!(parse_timed_lyrics_response(&only_note).is_none());
}

#[test]
#[ignore = "network"]
fn live_timed_lyrics() {
    let c = InnertubeClient::new();
    let r = c.fetch_lyrics_bundle_for_video(
        "lYBUbBu4W08",
        None,
        &std::sync::atomic::AtomicBool::new(false),
    );
    assert!(r.timed.is_some());
}
