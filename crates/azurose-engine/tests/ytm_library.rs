//! WP10.2b engine tests: merging the four `Engine::ytm_library` branches without network.

#![cfg(feature = "ytm")]

use azurose_engine::merge_ytm_library_results;
use azurose_online::ytm::{YtmAlbumCard, YtmArtistCard, YtmError, YtmPlaylistCard};

#[test]
fn ytm_library_auth_expired_takes_precedence_over_other_failures() {
    // An AuthExpired from any of the four branches must win over every other failure so
    // ReportAuthExpired is never swallowed.
    assert_eq!(
        merge_ytm_library_results(
            Err(YtmError::Transient("429".to_owned())),
            Err(YtmError::AuthExpired),
            Ok(Vec::new()),
            Ok(Vec::new()),
        ),
        Err(YtmError::AuthExpired)
    );
    assert_eq!(
        merge_ytm_library_results(
            Err(YtmError::AuthExpired),
            Err(YtmError::Offline("dns".to_owned())),
            Ok(Vec::new()),
            Ok(Vec::new()),
        ),
        Err(YtmError::AuthExpired)
    );
    assert_eq!(
        merge_ytm_library_results(
            Ok((Vec::new(), None)),
            Ok(Vec::new()),
            Err(YtmError::AuthExpired),
            Err(YtmError::Transient("500".to_owned())),
        ),
        Err(YtmError::AuthExpired)
    );
    assert_eq!(
        merge_ytm_library_results(
            Ok((Vec::new(), None)),
            Ok(Vec::new()),
            Ok(Vec::new()),
            Err(YtmError::AuthExpired),
        ),
        Err(YtmError::AuthExpired)
    );
    assert_eq!(
        merge_ytm_library_results(
            Err(YtmError::Offline("dns".to_owned())),
            Err(YtmError::Transient("429".to_owned())),
            Ok(Vec::new()),
            Ok(Vec::new()),
        ),
        Err(YtmError::Offline("dns".to_owned()))
    );
    assert_eq!(
        merge_ytm_library_results(
            Err(YtmError::Transient("429".to_owned())),
            Err(YtmError::Offline("dns".to_owned())),
            Err(YtmError::AuthExpired),
            Ok(Vec::new()),
        ),
        Err(YtmError::AuthExpired)
    );
    assert_eq!(
        merge_ytm_library_results(
            Err(YtmError::Transient("429".to_owned())),
            Ok(Vec::new()),
            Ok(Vec::new()),
            Err(YtmError::AuthExpired),
        ),
        Err(YtmError::AuthExpired)
    );
    assert_eq!(
        merge_ytm_library_results(
            Ok((Vec::new(), None)),
            Err(YtmError::Transient("503".to_owned())),
            Ok(Vec::new()),
            Ok(Vec::new()),
        ),
        Err(YtmError::Transient("503".to_owned()))
    );
}

#[test]
fn ytm_library_degrades_shelf_failures_to_empty_and_converts_cards() {
    // Temporary album/artist endpoint failures do not blank the rest of the library.
    let merged = merge_ytm_library_results(
        Ok((Vec::new(), None)),
        Ok(Vec::new()),
        Err(YtmError::Transient("500".to_owned())),
        Err(YtmError::Offline("dns".to_owned())),
    )
    .expect("shelf failures degrade to empty");
    assert!(merged.playlists.is_empty());
    assert!(merged.albums.is_empty());
    assert!(merged.artists.is_empty());
    assert!(merged.liked_songs.is_empty());
    assert!(merged.liked_continuation.is_none());

    let merged = merge_ytm_library_results(
        Ok((Vec::new(), Some("liked-next".to_owned()))),
        Ok(vec![YtmPlaylistCard {
            browse_id: "VLPL123".to_owned(),
            title: "Mix".to_owned(),
            subtitle: "Playlist".to_owned(),
            artwork_url: None,
        }]),
        Ok(vec![YtmAlbumCard {
            browse_id: "MPREb_123456".to_owned(),
            title: "Kyougen".to_owned(),
            artist: "Ado".to_owned(),
            year: Some("2022".to_owned()),
            artwork_url: None,
        }]),
        Ok(vec![YtmArtistCard {
            browse_id: "UCArtist12345".to_owned(),
            name: "Ado".to_owned(),
            subtitle: "Artist".to_owned(),
            artwork_url: None,
        }]),
    )
    .expect("library with albums and artists");
    assert_eq!(merged.playlists.len(), 1);
    assert_eq!(merged.playlists[0].browse_id, "VLPL123");
    assert_eq!(merged.albums.len(), 1);
    assert_eq!(merged.albums[0].browse_id, "MPREb_123456");
    assert_eq!(merged.albums[0].title, "Kyougen");
    assert_eq!(merged.albums[0].artist, "Ado");
    assert_eq!(merged.albums[0].year.as_deref(), Some("2022"));
    assert_eq!(merged.artists.len(), 1);
    assert_eq!(merged.artists[0].browse_id, "UCArtist12345");
    assert_eq!(merged.artists[0].name, "Ado");
    assert_eq!(merged.liked_continuation.as_deref(), Some("liked-next"));
}
