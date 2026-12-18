use super::*;
use serde_json::json;

fn fixture(name: &str) -> Value {
    let text = match name {
        "home" => include_str!("../../testdata/home.json"),
        "explore" => include_str!("../../testdata/explore.json"),
        "home_continuation" => include_str!("../../testdata/home_continuation.json"),
        "search_songs" => include_str!("../../testdata/search_songs.json"),
        "search_albums" => include_str!("../../testdata/search_albums.json"),
        "search_artists" => include_str!("../../testdata/search_artists.json"),
        "search_community" => include_str!("../../testdata/search_community_playlists.json"),
        "search_continuation" => include_str!("../../testdata/search_continuation.json"),
        "album" => include_str!("../../testdata/album.json"),
        "playlist" => include_str!("../../testdata/playlist.json"),
        "playlist_continuation" => include_str!("../../testdata/playlist_continuation.json"),
        "artist" => include_str!("../../testdata/artist.json"),
        "next_radio" => include_str!("../../testdata/next_radio.json"),
        "next_music_video" => include_str!("../../testdata/next_music_video.json"),
        "lyrics_synced" => include_str!("../../testdata/lyrics_android_synced.json"),
        "lyrics_static" => include_str!("../../testdata/lyrics_android_static.json"),
        "lyrics_web" => include_str!("../../testdata/lyrics_web.json"),
        _ => unreachable!("unknown fixture"),
    };
    serde_json::from_str(text).expect("fixture JSON")
}

fn assert_valid_track(t: &YtmTrack) {
    assert!(
        is_valid_video_id(&t.video_id),
        "bad video id: {}",
        t.video_id
    );
    assert!(!t.title.is_empty(), "empty title for {}", t.video_id);
}

fn assert_valid_card(browse_id: &str, title: &str) {
    assert!(!browse_id.is_empty(), "empty browse id");
    assert!(!title.is_empty(), "empty card title");
}

fn assert_feed_items_valid(feed: &YtmHomeFeed) {
    assert!(!feed.shelves.is_empty(), "no shelves");
    let mut total = 0usize;
    for shelf in &feed.shelves {
        assert!(!shelf.items.is_empty(), "empty shelf {:?}", shelf.title);
        for item in &shelf.items {
            total += 1;
            match item {
                YtmShelfItem::Track(t) => assert_valid_track(t),
                YtmShelfItem::Album(a) => assert_valid_card(&a.browse_id, &a.title),
                YtmShelfItem::Artist(a) => assert_valid_card(&a.browse_id, &a.name),
                YtmShelfItem::Playlist(p) => assert_valid_card(&p.browse_id, &p.title),
            }
        }
    }
    assert!(total > 0, "no shelf items");
}

#[test]
fn fixture_home_feed() {
    let feed = parse_home_or_explore_feed(&fixture("home"));
    assert_feed_items_valid(&feed);
    assert!(
        feed.continuation.is_some(),
        "home fixture carries a continuation token"
    );
}

#[test]
fn fixture_explore_feed() {
    // The captured explore page has no continuation token; shelves/items must parse.
    let feed = parse_home_or_explore_feed(&fixture("explore"));
    assert_feed_items_valid(&feed);
}

#[test]
fn fixture_home_continuation_feed() {
    // Continuation page: sectionListContinuation shelves, no further token captured.
    let feed = parse_home_or_explore_feed(&fixture("home_continuation"));
    assert_feed_items_valid(&feed);
}

#[test]
fn fixture_search_songs() {
    let res = parse_search_response(&fixture("search_songs"), YtmSearchFilter::Songs);
    assert!(!res.tracks.is_empty());
    for t in &res.tracks {
        assert_valid_track(t);
    }
    assert!(res.continuation.is_some());
}

#[test]
fn fixture_search_albums() {
    let res = parse_search_response(&fixture("search_albums"), YtmSearchFilter::Albums);
    assert!(!res.albums.is_empty());
    for a in &res.albums {
        assert_valid_card(&a.browse_id, &a.title);
    }
    assert!(res.continuation.is_some());
}

#[test]
fn fixture_search_artists() {
    let res = parse_search_response(&fixture("search_artists"), YtmSearchFilter::Artists);
    assert!(!res.artists.is_empty());
    for a in &res.artists {
        assert_valid_card(&a.browse_id, &a.name);
    }
}

#[test]
fn fixture_search_community_playlists() {
    let res = parse_search_response(&fixture("search_community"), YtmSearchFilter::Playlists);
    assert!(!res.playlists.is_empty());
    for p in &res.playlists {
        assert_valid_card(&p.browse_id, &p.title);
    }
    assert!(res.continuation.is_some());
}

#[test]
fn fixture_search_continuation() {
    let res = parse_search_response(&fixture("search_continuation"), YtmSearchFilter::Songs);
    assert!(!res.tracks.is_empty());
    for t in &res.tracks {
        assert_valid_track(t);
    }
    assert!(res.continuation.is_some());
}

#[test]
fn fixture_album_detail() {
    let (detail, _) = parse_collection_detail("MPREb_K8qWMWVqXGi", &fixture("album"));
    assert!(detail.is_album);
    assert!(!detail.title.is_empty(), "album header title");
    assert!(!detail.tracks.is_empty());
    for t in &detail.tracks {
        assert_valid_track(t);
        assert!(
            t.duration > 0.0,
            "album track without duration: {}",
            t.title
        );
    }
}

#[test]
fn fixture_playlist_detail() {
    let (detail, _) =
        parse_collection_detail("VLPL4fGSI1pDJn6O1LS0XSdF3RyO0Rq_LDeI", &fixture("playlist"));
    assert!(!detail.is_album);
    assert!(!detail.title.is_empty(), "playlist header title");
    assert!(!detail.tracks.is_empty());
    for t in &detail.tracks {
        assert_valid_track(t);
    }
}

#[test]
fn fixture_playlist_continuation_detail() {
    let (detail, cont) = parse_collection_detail(
        "VLPL4fGSI1pDJn6O1LS0XSdF3RyO0Rq_LDeI",
        &fixture("playlist_continuation"),
    );
    assert!(!detail.tracks.is_empty());
    for t in &detail.tracks {
        assert_valid_track(t);
    }
    assert!(
        cont.is_some(),
        "continuation page carries continuationCommand token"
    );
    assert_eq!(detail.continuation, cont);
}

#[test]
fn fixture_artist_detail() {
    let detail = parse_artist_detail("UCRr1xG_2WIDs18a6cIiCxeA", &fixture("artist"));
    assert!(!detail.name.is_empty(), "artist header name");
    assert!(!detail.top_songs.is_empty(), "artist top songs");
    assert!(
        !detail.albums.is_empty() || !detail.singles.is_empty(),
        "artist albums/singles"
    );
    for t in &detail.top_songs {
        assert_valid_track(t);
    }
    for a in detail.albums.iter().chain(&detail.singles) {
        assert_valid_card(&a.browse_id, &a.title);
    }
}

#[test]
fn fixture_next_radio() {
    let page = parse_next_response(&fixture("next_radio"));
    assert!(!page.tracks.is_empty());
    for t in &page.tracks {
        assert_valid_track(t);
    }
    assert!(
        page.lyrics_browse_id.is_some(),
        "radio fixture has a lyrics tab"
    );
}

#[test]
fn fixture_next_music_video_lyrics_tab() {
    // Stripped-down fixture: panels carry no length/musicVideoType metadata, so no
    // tracks parse; the lyrics tab browse id is the robust property.
    let page = parse_next_response(&fixture("next_music_video"));
    assert_eq!(page.lyrics_browse_id.as_deref(), Some("MPLYt_0XNX5s8uBvI"));
}

#[test]
fn fixture_synced_lyrics() {
    let timed = parse_timed_lyrics_response(&fixture("lyrics_synced")).expect("synced lyrics");
    assert_eq!(timed.source.as_deref(), Some("Musixmatch"));
    let doc = azurose_core::LyricsLoader::parse(&timed.lrc, "YouTube Music").expect("parses as LRC");
    assert!(doc.is_synced);
    assert!(doc.lines.iter().any(|l| !l.text.is_empty()));
    assert!(
        doc.lines.windows(2).all(|w| w[1].time >= w[0].time),
        "times not increasing"
    );
}

#[test]
fn fixture_static_lyrics_have_no_cues_but_plain_text() {
    // Android static layout: timedLyricsData without cueRange. Timed parsing must
    // refuse it; the plain parser falls back to the cue lines.
    let root = fixture("lyrics_static");
    assert!(parse_timed_lyrics_response(&root).is_none());
    let plain = parse_lyrics_response(&root).expect("static plain lyrics");
    assert!(
        plain.starts_with("Let the music in tonight"),
        "got: {plain}"
    );
    assert!(plain.contains("\nJust turn on the music"));
}

#[test]
fn fixture_web_lyrics() {
    let root = fixture("lyrics_web");
    assert!(parse_timed_lyrics_response(&root).is_none());
    let plain = parse_lyrics_response(&root).expect("web plain lyrics");
    assert!(plain.contains("Let the music in tonight"), "got: {plain}");
}

#[test]
fn library_playlists_dedupes_by_browse_id() {
    let item = |bid: &str, title: &str| {
        json!({
            "musicTwoRowItemRenderer": {
                "title": { "runs": [{ "text": title }] },
                "subtitle": { "runs": [{ "text": "Playlist - 3 tracks" }] },
                "navigationEndpoint": { "browseEndpoint": { "browseId": bid } }
            }
        })
    };
    let root = json!({"contents": [item("VLPL11111111", "One"), item("VLPL11111111", "One"), item("VLPL22222222", "Two")]});
    let playlists = parse_library_playlists(&root);
    assert_eq!(playlists.len(), 2);
    assert_eq!(playlists[0].browse_id, "VLPL11111111");
    assert_eq!(playlists[1].title, "Two");
}

#[test]
fn liked_songs_page_reuses_collection_parser() {
    let (tracks, _) = parse_liked_songs_page(&fixture("search_songs"));
    assert!(!tracks.is_empty());
    for t in &tracks {
        assert_valid_track(t);
    }
}

#[test]
fn visitor_id_and_auth_expiry_helpers() {
    let body = json!({"responseContext": {"visitorData": " body-visitor "}});
    assert_eq!(
        extract_visitor_id(&body, Some(" header-visitor ")).as_deref(),
        Some("header-visitor")
    );
    assert_eq!(
        extract_visitor_id(&body, Some("  ")).as_deref(),
        Some("body-visitor")
    );
    assert_eq!(
        extract_visitor_id(&body, None).as_deref(),
        Some("body-visitor")
    );
    assert_eq!(extract_visitor_id(&json!({}), None), None);

    assert!(is_auth_expired_response(
        br#"{"error":{"code":403,"status":"UNAUTHENTICATED","message":"Request is missing required authentication credential."}}"#
    ));
    assert!(!is_auth_expired_response(
        br#"{"error":{"code":403,"status":"PERMISSION_DENIED","message":"This video is private."}}"#
    ));
    assert!(!is_auth_expired_response(b"not json"));
}
