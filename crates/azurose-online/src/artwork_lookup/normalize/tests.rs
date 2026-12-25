use super::*;
use crate::artwork_lookup::ArtworkQuery;

#[test]
fn normalizes_metadata_keys_editions_and_primary_artist() {
    assert!(
        is_generic_album("")
            && is_generic_album("Unknown Album (Ado)")
            && !is_generic_album("Kyougen")
    );
    assert!(is_generic_artist("Various Artists") && !is_generic_artist("Ado"));

    let q_album = ArtworkQuery::from_metadata("Ado", "  Kyougen ", "Usseewa").unwrap();
    assert!(q_album.use_album);
    assert_eq!(q_album.cache_key, "album::ado::kyougen");
    let q_track = ArtworkQuery::from_metadata("Ado", "Unknown Album (Ado)", "Usseewa").unwrap();
    assert!(!q_track.use_album);
    assert_eq!(q_track.cache_key, "track::ado::usseewa");
    let q_va = ArtworkQuery::from_metadata("Various Artists", "Arcane OST", "Enemy").unwrap();
    assert_eq!(q_va.cache_key, "album_only::arcane ost");
    assert!(ArtworkQuery::from_metadata("Unknown Artist", "Unknown Album", "Intro").is_none());
    assert!(ArtworkQuery::from_metadata("Various Artists", "Greatest Hits", "Track 1").is_none());

    assert_eq!(primary_artist("Ado; B'z"), "Ado");
    assert_eq!(primary_artist("战双帕弥什/GhostFinal"), "战双帕弥什");
    assert_eq!(primary_artist("AC/DC"), "AC/DC");
    assert_eq!(
        primary_artist("Robert del Naja feat. Someone"),
        "Robert del Naja"
    );
    assert_eq!(primary_artist("Simon & Garfunkel"), "Simon & Garfunkel");

    assert_eq!(
        clean_album_title("Kyougen (Deluxe Edition) [FLAC]"),
        "Kyougen"
    );
    assert_eq!(clean_album_title("Hibana Disc 1"), "Hibana");
    assert_eq!(
        clean_album_title("Lone Trail (Part 2)"),
        "Lone Trail (Part 2)"
    );
}

#[test]
fn validates_artwork_urls_hosts_ports_mbid_and_lucene() {
    let up = upgrade_itunes_artwork_url("http://is1-ssl.mzstatic.com/image/thumb/a/100x100bb.jpg")
        .unwrap();
    assert_eq!(
        up,
        "https://is1-ssl.mzstatic.com/image/thumb/a/512x512bb.jpg"
    );

    assert!(validate_artwork_url("https://archive.org/download/mbid-123/thumb500.jpg").is_some());
    assert!(validate_artwork_url("http://is1-ssl.mzstatic.com/a.jpg").is_none());
    assert!(validate_artwork_url("https://evil.example.com/cover.jpg").is_none());
    assert!(validate_artwork_url("https://user@is1-ssl.mzstatic.com/a.jpg").is_none());
    assert!(validate_artwork_url("https://is1-ssl.mzstatic.com:443/a.jpg").is_some());
    assert!(validate_artwork_url("https://is1-ssl.mzstatic.com:bad:1/a.jpg").is_none());
    assert!(
        validate_artwork_url(&format!(
            "https://is1-ssl.mzstatic.com/{}.jpg",
            "a".repeat(240)
        ))
        .is_none()
    );

    let dg_long = format!("https://i.discogs.com/{}/cover.jpeg", "x".repeat(260));
    assert!(validate_artwork_url(&dg_long).is_none());
    assert_eq!(
        validate_download_url(&dg_long).as_deref(),
        Some(dg_long.as_str())
    );

    assert!(is_valid_mbid("aa997ea0-2936-40bd-884d-3af8a0e064dc"));
    assert!(!is_valid_mbid("not-a-uuid"));
    assert_eq!(
        escape_lucene("Ado: (Live!) [2025]"),
        "Ado\\: \\(Live\\!\\) \\[2025\\]"
    );

    // YTM artwork hosts remain separate from general artwork provider hosts.
    let lh3 = "http://lh3.googleusercontent.com/abcDEF_12345=w60-h60-l90-rj";
    assert!(
        validate_artwork_url("https://lh3.googleusercontent.com/abc=w512-h512-l90-rj").is_none()
    );
    assert!(
        validate_artwork_url("https://yt3.googleusercontent.com/abc=w512-h512-l90-rj").is_none()
    );
    assert_eq!(
        normalize_ytm_artwork_url(lh3).as_deref(),
        Some("https://lh3.googleusercontent.com/abcDEF_12345=w512-h512-l90-rj")
    );
    assert_eq!(
        normalize_ytm_artwork_url("https://lh3.googleusercontent.com/noSuffix").as_deref(),
        Some("https://lh3.googleusercontent.com/noSuffix=w512-h512-l90-rj")
    );
    assert_eq!(
        normalize_ytm_artwork_url("https://yt3.googleusercontent.com/abcDEF_12345=w60-h60-l90-rj")
            .as_deref(),
        Some("https://yt3.googleusercontent.com/abcDEF_12345=w512-h512-l90-rj")
    );
    assert_eq!(
        validate_ytm_download_url("https://yt3.googleusercontent.com/noSuffix").as_deref(),
        Some("https://yt3.googleusercontent.com/noSuffix=w512-h512-l90-rj")
    );
    assert_eq!(
        normalize_ytm_artwork_url("https://yt3.ggpht.com/abc123=s900-c-k-c0x00ffffff-no-rj")
            .as_deref(),
        Some("https://yt3.ggpht.com/abc123=w512-h512-l90-rj")
    );
    assert_eq!(
        normalize_ytm_artwork_url("https://lh3.ggpht.com/abc123=w120-h120").as_deref(),
        Some("https://lh3.ggpht.com/abc123=w512-h512-l90-rj")
    );
    assert_eq!(
        normalize_ytm_artwork_url("https://i.ytimg.com/vi/dQw4w9WgXcQ/sddefault.jpg").as_deref(),
        Some("https://i.ytimg.com/vi/dQw4w9WgXcQ/sddefault.jpg")
    );
    assert_eq!(
        validate_ytm_download_url("https://music.youtube.com/image/mixart?r=abc123").as_deref(),
        Some("https://music.youtube.com/image/mixart?r=abc123")
    );
    assert!(validate_ytm_download_url("https://music.youtube.com/watch?v=dQw4w9WgXcQ").is_none());
    assert!(validate_ytm_download_url("https://music.youtube.com?x=/image/mixart").is_none());
    assert!(validate_ytm_download_url("https://music.youtube.com#/image/mixart").is_none());
    assert!(
        validate_ytm_download_url("https://music.youtube.com/image/../watch?v=dQw4w9WgXcQ")
            .is_none()
    );
    assert!(
        validate_ytm_download_url("https://music.youtube.com/image/%2e%2e/watch").is_none()
    );
    assert_eq!(
        validate_ytm_download_url(
            "https://www.gstatic.com/youtube/media/ytm/images/pbg/liked-songs-delhi-576.png"
        )
        .as_deref(),
        Some("https://www.gstatic.com/youtube/media/ytm/images/pbg/liked-songs-delhi-576.png")
    );
    assert_eq!(
        validate_ytm_download_url("https://www.gstatic.com/music/listening_review/recap.png")
            .as_deref(),
        Some("https://www.gstatic.com/music/listening_review/recap.png")
    );
    assert!(validate_ytm_download_url("https://www.gstatic.com/other/file.png").is_none());
    assert!(validate_ytm_download_url("https://www.gstatic.com?x=/music/recap.png").is_none());
    assert!(validate_ytm_download_url("https://www.gstatic.com/music/../other.png").is_none());
    assert!(normalize_ytm_artwork_url("https://evil.example.com/a=w60-h60").is_none());
    assert!(normalize_ytm_artwork_url("https://evil.googleusercontent.com/a=w60-h60").is_none());
    assert!(normalize_ytm_artwork_url("https://www.youtube.com/img/a.jpg").is_none());
    assert!(normalize_ytm_artwork_url("https://yt3.ggpht.com.evil.com/abc=w60-h60").is_none());
    assert!(normalize_ytm_artwork_url("https://yt3.ggpht.com@evil.com/abc=w60-h60").is_none());
    assert_eq!(
        normalize_ytm_artwork_url("https://YT3.GGPHT.COM/abc123=w60-h60").as_deref(),
        Some("https://YT3.GGPHT.COM/abc123=w512-h512-l90-rj")
    );
    assert_eq!(
        normalize_ytm_artwork_url("https://yt3.googleusercontent.com/abc=w60-h60?foo=1").as_deref(),
        Some("https://yt3.googleusercontent.com/abc=w512-h512-l90-rj?foo=1")
    );
    let already_norm = "https://yt3.googleusercontent.com/abcDEF_12345=w512-h512-l90-rj";
    assert_eq!(
        normalize_ytm_artwork_url(already_norm).as_deref(),
        Some(already_norm)
    );
    assert_eq!(
        validate_ytm_download_url(already_norm).as_deref(),
        Some(already_norm)
    );
    // Post-normalization length limit (> 256) rejects overly long Google URLs for Discord.
    let near_limit = format!("https://yt3.googleusercontent.com/{}=w60", "x".repeat(215));
    assert!(near_limit.len() <= 256);
    assert!(normalize_ytm_artwork_url(&near_limit).is_none());
    assert!(validate_ytm_download_url(&near_limit).is_some());
}

#[test]
fn cleans_track_title_annotations() {
    // Bracketed annotations anywhere in the title (Android LookupNormalize parity, WP6.6).
    assert_eq!(clean_track_title("Usseewa (feat. Ado)"), "Usseewa");
    assert_eq!(clean_track_title("Song [Remastered 2011]"), "Song");
    assert_eq!(clean_track_title("Song (Official Audio)"), "Song");
    assert_eq!(clean_track_title("Song (TV Size)"), "Song");
    assert_eq!(clean_track_title("Song (Lyrics)"), "Song");
    assert_eq!(clean_track_title("Song [Lyrics]"), "Song");
    assert_eq!(clean_track_title("Song (TVsize)"), "Song");
    assert_eq!(clean_track_title("Song (shortver)"), "Song");
    assert_eq!(clean_track_title("Song (ver2)"), "Song");
    assert_eq!(clean_track_title("Song (Version 2)"), "Song");
    // Intentional divergence from Kotlin (review r1): `(Very …)` is not a version tag.
    assert_eq!(
        clean_track_title("Song (Very Best Of)"),
        "Song (Very Best Of)"
    );
    assert_eq!(clean_track_title("Song (Live at Budokan)"), "Song");
    assert_eq!(
        clean_track_title("Song (feat. X) [Official Lyric Video]"),
        "Song"
    );
    // Non-noise brackets and titles merely starting with a keyword stay intact.
    assert_eq!(clean_track_title("Song (Part 2)"), "Song (Part 2)");
    assert_eq!(
        clean_track_title("Liverpool Sessions"),
        "Liverpool Sessions"
    );
    assert_eq!(clean_track_title("Live Forever"), "Live Forever");
    // Trailing dash suffixes.
    assert_eq!(clean_track_title("Song-Remastered"), "Song");
    assert_eq!(clean_track_title("Song - Remastered 2011"), "Song");
    assert_eq!(clean_track_title("Song - Single Version"), "Song");
    assert_eq!(clean_track_title("Song - Radio Edit"), "Song");
    assert_eq!(clean_track_title("Song - Live at Wembley"), "Song");
    assert_eq!(clean_track_title("Song – Remaster"), "Song");
    assert_eq!(
        clean_track_title("Song - Live Forever Now"),
        "Song - Live Forever Now"
    );
    // A title that is only an annotation falls back to the collapsed original.
    assert_eq!(clean_track_title("(feat. X)"), "(feat. X)");
    assert_eq!(clean_track_title("  Plain   Title "), "Plain Title");
}

#[test]
fn generic_titles_and_uppercase_http() {
    assert!(is_generic_album("Untitled"));
    assert!(is_generic_album("No Album"));
    assert!(is_generic_album("Download"));
    assert!(!is_generic_album("Downloads of War"));
    assert!(is_generic_artist("V/A"));
    assert!(is_generic_artist("Compilation"));
    assert!(!is_generic_artist("Vandals"));
    // `http://` schemes upgrade case-insensitively; `https://` is untouched.
    assert_eq!(
        normalize_https("HTTP://example.com/a.jpg"),
        "https://example.com/a.jpg"
    );
    assert_eq!(
        normalize_https("Http://example.com/a.jpg"),
        "https://example.com/a.jpg"
    );
    assert_eq!(
        normalize_https("https://example.com/a.jpg"),
        "https://example.com/a.jpg"
    );
    assert_eq!(
        normalize_https("ftp://example.com/a.jpg"),
        "ftp://example.com/a.jpg"
    );
}

#[test]
fn normalize_https_never_panics_on_multibyte_prefix() {
    // Regression (WP6.6 review r1): slicing `[..7]` panics when byte 7 falls inside a
    // multibyte char; these inputs must come back unchanged instead.
    for raw in [
        "abcdef€x",
        "/coverあ.jpg",
        "https:é",
        "あいうえお",
        "http:/€",
        "€http://example.com/a.jpg",
    ] {
        assert_eq!(normalize_https(raw), raw);
    }
    assert_eq!(
        normalize_https("http://example.com/あ.jpg"),
        "https://example.com/あ.jpg"
    );
}
