//! GAP-B2/GAP-B4 online query helpers: fixture-only tests (no network). The live resolvers are
//! exercised by the manual/hardware runs; here the merge, ordering and preview matching rules are
//! pinned with synthetic candidates.

use azurose_core::{Album, Track};
use azurose_online::artwork_lookup::{CoverCandidate, FetchCoverError};
use azurose_online::lyrics_lookup::{FetchLyricsError, LyricCandidate};
use azurose_online::playlist_import::{
    LocalTrackRef, RemotePlaylist, RemotePlaylistSource, RemoteTrack,
};

use super::{
    LinkImportSource, OnlineLookupError, local_track_refs, merge_cover_candidates,
    merge_lyric_candidates, preview_from_remote,
};

fn lyric(id: &str, source: &'static str, synced: bool, best: bool) -> LyricCandidate {
    LyricCandidate {
        id: id.to_owned(),
        title: format!("Title {id}"),
        artist: "Artist".to_owned(),
        album: "Album".to_owned(),
        duration_s: Some(180.0),
        synced_lyrics: synced.then(|| "[00:01.00]line".to_owned()),
        plain_lyrics: (!synced).then(|| "plain line".to_owned()),
        instrumental: false,
        source,
        best,
    }
}

#[test]
fn lyric_merge_dedupes_sorts_synced_best_then_provider_and_maps_text() {
    let merged = merge_lyric_candidates(vec![
        Ok(vec![
            lyric("plain-best", "LRCLIB", false, true),
            lyric("synced", "LRCLIB", true, false),
        ]),
        Ok(vec![
            lyric("synced", "NetEase", true, true),
            lyric("netease-synced-best", "NetEase", true, true),
        ]),
        Err(FetchLyricsError::Network),
    ])
    .expect("candidates win over one provider failure");

    let ids: Vec<&str> = merged.iter().map(|c| c.id.as_str()).collect();
    // NetEase's duplicate of LRCLIB's "synced" is dropped (first provider wins). Order is the
    // iced picker's: synced first, then a provider's best, then provider order — so NetEase's
    // synced best leads LRCLIB's synced non-best, and both beat LRCLIB's plain best.
    assert_eq!(ids, ["netease-synced-best", "synced", "plain-best"]);
    assert_eq!(merged[1].source, "LRCLIB");
    assert!(merged[1].synced);
    assert_eq!(merged[1].text.as_deref(), Some("[00:01.00]line"));
    assert_eq!(merged[2].text.as_deref(), Some("plain line"));
    assert!(!merged[2].synced);
}

#[test]
fn lyric_merge_empty_outcomes() {
    // Every provider answered, none matched: an empty list the picker renders as "not found".
    let empty = merge_lyric_candidates(vec![
        Ok(Vec::new()),
        Err(FetchLyricsError::NotFound),
    ])
    .expect("answered-but-empty is Ok");
    assert!(empty.is_empty());

    // Nothing found but a provider failed: the failure explains the miss.
    assert_eq!(
        merge_lyric_candidates(vec![Err(FetchLyricsError::Network)]),
        Err(OnlineLookupError::Network)
    );
    assert_eq!(
        merge_lyric_candidates(vec![
            Err(FetchLyricsError::NotFound),
            Err(FetchLyricsError::RateLimited),
        ]),
        Err(OnlineLookupError::RateLimited)
    );
    assert_eq!(
        merge_lyric_candidates(vec![
            Err(FetchLyricsError::Network),
            Err(FetchLyricsError::Cancelled),
        ]),
        Err(OnlineLookupError::Cancelled)
    );
}

fn cover(thumb: &str, source: &'static str, best: bool) -> CoverCandidate {
    CoverCandidate {
        title: "Album".to_owned(),
        artist: "Artist".to_owned(),
        year: Some("2001".to_owned()),
        thumb_url: thumb.to_owned(),
        full_urls: vec![thumb.to_owned()],
        source,
        best,
    }
}

#[test]
fn cover_merge_dedupes_by_thumb_and_keeps_provider_order() {
    let merged = merge_cover_candidates(vec![
        Ok(vec![
            cover("https://cdn/a.jpg", "iTunes", true),
            cover("https://cdn/b.jpg", "iTunes", false),
        ]),
        Ok(vec![
            cover("https://cdn/b.jpg", "Deezer", true),
            cover("https://cdn/c.jpg", "Deezer", false),
        ]),
        Err(FetchCoverError::Busy),
    ])
    .expect("candidates win over one provider failure");

    let thumbs: Vec<&str> = merged.iter().map(|c| c.thumb_url.as_str()).collect();
    assert_eq!(
        thumbs,
        ["https://cdn/a.jpg", "https://cdn/b.jpg", "https://cdn/c.jpg"]
    );
    assert_eq!(merged[1].source, "iTunes", "first provider wins the dedupe");
    assert!(merged[0].best);
    assert_eq!(merged[0].year.as_deref(), Some("2001"));
}

#[test]
fn cover_merge_empty_outcomes() {
    let empty = merge_cover_candidates(vec![Ok(Vec::new()), Err(FetchCoverError::NotFound)])
        .expect("answered-but-empty is Ok");
    assert!(empty.is_empty());

    assert_eq!(
        merge_cover_candidates(vec![Err(FetchCoverError::Busy)]),
        Err(OnlineLookupError::RateLimited)
    );
    assert_eq!(
        merge_cover_candidates(vec![Err(FetchCoverError::Unauthorized)]),
        Err(OnlineLookupError::Disabled)
    );
    assert_eq!(
        merge_cover_candidates(vec![Err(FetchCoverError::Cancelled)]),
        Err(OnlineLookupError::Cancelled)
    );
}

fn local_track(id: &str, title: &str, artist: &str, album: &str) -> Track {
    Track {
        id: id.to_owned(),
        title: title.to_owned(),
        artist: artist.to_owned(),
        album: album.to_owned(),
        duration: 180.0,
        file_path: id.to_owned(),
        ..Track::default()
    }
}

#[test]
fn preview_matches_remote_tracks_against_the_local_library() {
    let albums = vec![Album {
        name: "Album A".to_owned(),
        artist: "Artist A".to_owned(),
        cover_thumb_path: None,
        cover_full_path: None,
        year: 2001,
        added_at: 1,
        tracks: vec![
            local_track("/m/a1.flac", "Song One", "Artist A", "Album A"),
            local_track("/m/a2.flac", "Song Two", "Artist A", "Album A"),
        ],
    }];
    let local: Vec<LocalTrackRef> = local_track_refs(&albums)
        .into_iter()
        .map(|r| LocalTrackRef {
            duration_s: 180.0,
            ..r
        })
        .collect();
    assert_eq!(local.len(), 2);
    assert_eq!(local[0].id, "/m/a1.flac");

    let remote = RemotePlaylist {
        source: RemotePlaylistSource::Spotify,
        name: "Road Trip".to_owned(),
        tracks: vec![
            RemoteTrack {
                title: "Song One".to_owned(),
                artist: "Artist A".to_owned(),
                album: "Album A".to_owned(),
                duration_s: Some(180.0),
                video_id: None,
            },
            RemoteTrack {
                title: "Not In Library".to_owned(),
                artist: "Someone Else".to_owned(),
                album: "Elsewhere".to_owned(),
                duration_s: Some(200.0),
                video_id: None,
            },
        ],
    };
    let preview = preview_from_remote(&remote, &local);
    assert_eq!(preview.source, LinkImportSource::Spotify);
    assert_eq!(preview.source.label(), "Spotify");
    assert_eq!(preview.name, "Road Trip");
    assert_eq!(preview.matched_count(), 1);
    assert_eq!(preview.unmatched_count(), 1);
    assert_eq!(preview.matched[0].local_track_id, "/m/a1.flac");
    assert_eq!(preview.matched[0].remote_title, "Song One");
    assert_eq!(preview.unmatched[0].title, "Not In Library");
    assert_eq!(preview.unmatched[0].duration_s, Some(200.0));
}
