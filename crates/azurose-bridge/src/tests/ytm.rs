//! WP10.2b bridge tests: YouTube Music DTO conversions, error/event/snapshot projection and the
//! validation-before-engine behaviour of the bridge API.

use std::path::PathBuf;

use azurose_core::backend::SilentBackend;
use azurose_core::{AppSettings, YtmBrowser, YtmBrowserSource, YtmTrack};
use azurose_engine::engine_start_in_dir;
use azurose_engine::protocol::event::ytm as engine_ytm_event;
use azurose_engine::protocol::event::EventKind as EngineEventKind;
use azurose_engine::protocol::query_ytm as engine_ytm;
use azurose_engine::protocol::types::{YtmAuthUiState, YtmVideoState};

use super::{APP_DIR_LOCK, TempDir, block_on};
use crate::api::engine::{BridgeError, BridgeErrorCode};
use crate::api::event::BridgeEvent;
use crate::api::snapshot::SnapshotDto;
use crate::api::ytm;

#[test]
fn ytm_query_errors_map_to_stable_bridge_codes() {
    use engine_ytm::YtmQueryError;

    assert_eq!(
        BridgeError::from(YtmQueryError::Closed).code,
        BridgeErrorCode::EngineClosed
    );
    assert_eq!(
        BridgeError::from(YtmQueryError::Failed).code,
        BridgeErrorCode::QueryFailed
    );
    assert_eq!(
        BridgeError::from(YtmQueryError::Cancelled).code,
        BridgeErrorCode::QueryCancelled
    );
    assert_eq!(
        BridgeError::from(YtmQueryError::InvalidArgument("bad".to_owned())).code,
        BridgeErrorCode::InvalidArgument
    );

    for (err, expected) in [
        (YtmQueryError::Disabled, BridgeErrorCode::YtmDisabled),
        (YtmQueryError::NotSignedIn, BridgeErrorCode::YtmNotSignedIn),
        (YtmQueryError::AuthExpired, BridgeErrorCode::YtmAuthExpired),
        (
            YtmQueryError::Offline("offline".to_owned()),
            BridgeErrorCode::YtmOffline,
        ),
        (YtmQueryError::Unsupported, BridgeErrorCode::YtmUnsupported),
        (
            YtmQueryError::Transient("429".to_owned()),
            BridgeErrorCode::OnlineFailed,
        ),
        (
            YtmQueryError::Permanent("private".to_owned()),
            BridgeErrorCode::OnlineFailed,
        ),
        (
            YtmQueryError::Parse("bad json".to_owned()),
            BridgeErrorCode::OnlineFailed,
        ),
    ] {
        let mapped = BridgeError::from(err.clone());
        assert_eq!(mapped.code, expected, "{err:?}");
        assert_eq!(mapped.message, err.to_string());
    }
}

#[test]
fn ytm_engine_dtos_convert_to_flat_bridge_dtos() {
    let track = YtmTrack::new(
        "dQw4w9WgXcQ",
        "Song",
        "Artist",
        "Album",
        180.0,
        Some("https://lh3.googleusercontent.com/art.jpg".to_owned()),
        Some("UCArtist12345".to_owned()),
        Some("MPREb_123456".to_owned()),
        Some("RDAMVMdQw4w9WgXcQ".to_owned()),
    );
    let track_dto = ytm::YtmTrackDto::from_core(&track);
    assert_eq!(track_dto.video_id, "dQw4w9WgXcQ");
    assert_eq!(track_dto.duration_s, 180.0);
    assert_eq!(track_dto.album_browse_id.as_deref(), Some("MPREb_123456"));

    let album = engine_ytm::YtmAlbumCard {
        browse_id: "MPREb_123456".to_owned(),
        title: "Album".to_owned(),
        artist: "Artist".to_owned(),
        year: Some("2020".to_owned()),
        artwork_url: None,
    };
    let artist = engine_ytm::YtmArtistCard {
        browse_id: "UCArtist12345".to_owned(),
        name: "Artist".to_owned(),
        subtitle: "1M subscribers".to_owned(),
        artwork_url: None,
    };
    let playlist = engine_ytm::YtmPlaylistCard {
        browse_id: "VLPL1234567890".to_owned(),
        title: "Mix".to_owned(),
        subtitle: "Playlist".to_owned(),
        artwork_url: None,
    };
    let feed = engine_ytm::YtmFeed {
        shelves: vec![engine_ytm::YtmShelf {
            title: "Home".to_owned(),
            items: vec![
                engine_ytm::YtmShelfItem::Track(track.clone()),
                engine_ytm::YtmShelfItem::Album(album.clone()),
                engine_ytm::YtmShelfItem::Artist(artist.clone()),
                engine_ytm::YtmShelfItem::Playlist(playlist.clone()),
            ],
        }],
        continuation: Some("next".to_owned()),
    };
    let dto = ytm::YtmFeedDto::from(feed);
    assert_eq!(dto.continuation.as_deref(), Some("next"));
    assert_eq!(dto.shelves[0].title, "Home");
    assert_eq!(dto.shelves[0].items.len(), 4);
    assert_eq!(dto.shelves[0].items[0].kind, ytm::YtmShelfItemKind::Track);
    assert_eq!(
        dto.shelves[0].items[0].track.as_ref().unwrap().title,
        "Song"
    );
    assert_eq!(dto.shelves[0].items[1].kind, ytm::YtmShelfItemKind::Album);
    assert_eq!(
        dto.shelves[0].items[1].album.as_ref().unwrap().year.as_deref(),
        Some("2020")
    );
    assert_eq!(dto.shelves[0].items[2].kind, ytm::YtmShelfItemKind::Artist);
    assert_eq!(dto.shelves[0].items[3].kind, ytm::YtmShelfItemKind::Playlist);

    let search = ytm::YtmSearchResultsDto::from(engine_ytm::YtmSearchResults {
        tracks: vec![track.clone()],
        albums: vec![album.clone()],
        artists: vec![artist.clone()],
        playlists: vec![playlist.clone()],
        continuation: Some("more".to_owned()),
    });
    assert_eq!(search.tracks.len(), 1);
    assert_eq!(search.albums.len(), 1);
    assert_eq!(search.artists.len(), 1);
    assert_eq!(search.playlists.len(), 1);
    assert_eq!(search.continuation.as_deref(), Some("more"));

    let collection = ytm::YtmCollectionDetailDto::from(engine_ytm::YtmCollectionDetail {
        browse_id: "MPREb_123456".to_owned(),
        title: "Album".to_owned(),
        subtitle: "Artist • 2020".to_owned(),
        description: String::new(),
        thumbnail_url: Some("https://lh3.googleusercontent.com/art.jpg".to_owned()),
        year: Some("2020".to_owned()),
        is_album: true,
        artist_browse_id: Some("UCArtist12345".to_owned()),
        tracks: vec![track.clone()],
        continuation: None,
    });
    assert_eq!(collection.browse_id, "MPREb_123456");
    assert_eq!(collection.tracks.len(), 1);
    assert_eq!(collection.year.as_deref(), Some("2020"));

    let artist_detail = ytm::YtmArtistDetailDto::from(engine_ytm::YtmArtistDetail {
        browse_id: "UCArtist12345".to_owned(),
        name: "Artist".to_owned(),
        description: "Bio".to_owned(),
        subscribers: Some("1M subscribers".to_owned()),
        thumbnail_url: None,
        songs: vec![track.clone()],
        albums: vec![album],
        singles: vec![engine_ytm::YtmAlbumCard {
            browse_id: "MPREb_single".to_owned(),
            title: "Single".to_owned(),
            artist: "Artist".to_owned(),
            year: None,
            artwork_url: None,
        }],
    });
    assert_eq!(artist_detail.songs.len(), 1);
    assert_eq!(artist_detail.albums.len(), 1);
    assert_eq!(artist_detail.singles.len(), 1);

    let library = ytm::YtmLibraryDto::from(engine_ytm::YtmLibrary {
        playlists: vec![playlist],
        albums: vec![engine_ytm::YtmAlbumCard {
            browse_id: "MPREb_123456".to_owned(),
            title: "Album".to_owned(),
            artist: "Artist".to_owned(),
            year: None,
            artwork_url: None,
        }],
        artists: vec![artist],
        liked_songs: vec![track],
        liked_continuation: Some("liked-next".to_owned()),
    });
    assert_eq!(library.playlists.len(), 1);
    assert_eq!(library.albums.len(), 1);
    assert_eq!(library.artists.len(), 1);
    assert_eq!(library.liked_songs.len(), 1);
    assert_eq!(library.liked_continuation.as_deref(), Some("liked-next"));
}

#[test]
fn ytm_browser_sources_round_trip_shape() {
    let source = YtmBrowserSource {
        browser: YtmBrowser::Brave,
        install: azurose_core::BrowserInstall::Flatpak,
        profile_root: Some(PathBuf::from("/home/u/.var/app/com.brave.Browser")),
    };
    let dto = ytm::YtmBrowserSourceDto::from(&source);
    assert_eq!(dto.id, "brave");
    assert_eq!(dto.label, "Brave (Flatpak)");
    assert_eq!(dto.install, "flatpak");
    assert_eq!(
        dto.profile_root.as_deref(),
        Some("/home/u/.var/app/com.brave.Browser")
    );

    // Validation runs before the engine is consulted: empty sources, unknown browser ids and
    // malformed video ids are rejected without touching global engine state.
    assert_eq!(
        ytm::ytm_import_cookies_browser(Vec::new())
            .expect_err("empty sources")
            .code,
        BridgeErrorCode::InvalidArgument
    );
    assert_eq!(
        ytm::ytm_import_cookies_browser(vec![ytm::YtmBrowserSourceDto {
            id: "not-a-browser".to_owned(),
            label: "Nope".to_owned(),
            install: "native".to_owned(),
            profile_root: None,
        }])
        .expect_err("unknown browser")
        .code,
        BridgeErrorCode::InvalidArgument
    );
    assert_eq!(
        ytm::ytm_import_cookies_browser(vec![ytm::YtmBrowserSourceDto {
            id: dto.id,
            label: dto.label,
            install: "nope".to_owned(),
            profile_root: None,
        }])
        .expect_err("unknown install")
        .code,
        BridgeErrorCode::InvalidArgument
    );
    let bad_track = ytm::YtmTrackDto {
        video_id: "bad".to_owned(),
        ..ytm::YtmTrackDto::default()
    };
    assert_eq!(
        block_on(ytm::ytm_play_tracks(vec![bad_track], 0, "Mix".to_owned()))
            .expect_err("invalid video id")
            .code,
        BridgeErrorCode::InvalidArgument
    );
    let bad_start = ytm::YtmTrackDto {
        video_id: "dQw4w9WgXcQ".to_owned(),
        title: "Song".to_owned(),
        ..ytm::YtmTrackDto::default()
    };
    assert_eq!(
        block_on(ytm::ytm_play_tracks(
            vec![bad_start],
            1,
            "Mix".to_owned()
        ))
        .expect_err("start past end")
        .code,
        BridgeErrorCode::InvalidArgument
    );
    let empty = block_on(ytm::ytm_play_tracks(Vec::new(), 0, "Mix".to_owned()))
        .expect_err("empty tracks");
    assert_eq!(empty.code, BridgeErrorCode::InvalidArgument);
    assert!(
        empty.message.contains("no YouTube Music tracks"),
        "empty tracks must report the empty list, not a past-end start index: {}",
        empty.message
    );
}

#[test]
fn ytm_event_projection_carries_auth_resolving_and_video_state() {
    let project = |seq, kind| BridgeEvent::from(azurose_engine::protocol::Event { seq, kind });

    let resolved = project(
        1,
        EngineEventKind::Ytm(engine_ytm_event::Event::Resolving(Some(
            "ytm:dQw4w9WgXcQ".to_owned(),
        ))),
    );
    let event = resolved.ytm.expect("ytm payload");
    assert_eq!(event.kind, crate::api::event::YtmEventKind::Resolving);
    assert_eq!(event.resolving.as_deref(), Some("ytm:dQw4w9WgXcQ"));

    let auth = project(
        2,
        EngineEventKind::Ytm(engine_ytm_event::Event::AuthUpdated {
            ui: YtmAuthUiState {
                signed_in: true,
                account_name: Some("Listener".to_owned()),
                needs_reauth: None,
                auth_epoch: 3,
            },
        }),
    );
    let event = auth.ytm.expect("ytm payload");
    assert_eq!(event.kind, crate::api::event::YtmEventKind::AuthUpdated);
    let ui = event.auth.expect("auth payload");
    assert!(ui.signed_in);
    assert_eq!(ui.account_name.as_deref(), Some("Listener"));
    assert_eq!(ui.auth_epoch, 3);

    let importing = project(
        3,
        EngineEventKind::Ytm(engine_ytm_event::Event::AuthImporting(true)),
    );
    assert_eq!(
        importing.ytm.expect("ytm payload").auth_importing,
        Some(true)
    );

    let video = project(
        4,
        EngineEventKind::Ytm(engine_ytm_event::Event::VideoState(YtmVideoState {
            key: Some("ytm:dQw4w9WgXcQ".to_owned()),
            available: true,
            loading: false,
            mv_audio: false,
            shown: true,
            aspect: Some(1.777),
        })),
    );
    let state = video.ytm.expect("ytm payload").video.expect("video state");
    assert_eq!(state.key.as_deref(), Some("ytm:dQw4w9WgXcQ"));
    assert!(state.available);
    assert!(state.shown);
}

#[test]
fn ytm_snapshot_fields_project_from_the_engine_snapshot() {
    let _guard = APP_DIR_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let dir = TempDir::new("ytm-snapshot");
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    AppSettings {
        enable_tray: false,
        enable_discord_rpc: false,
        watch_folders: false,
        scan_on_startup: false,
        ..AppSettings::default()
    }
    .save();
    let engine = engine_start_in_dir(dir.path().to_path_buf(), Box::new(SilentBackend::new()));
    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    let dto = SnapshotDto::from_engine(&snapshot);
    assert_eq!(
        dto.ytm_compiled,
        cfg!(not(target_os = "ios")) || cfg!(feature = "ytm")
    );
    assert!(!dto.ytm_auth.signed_in);
    assert!(dto.ytm_auth.account_name.is_none());
    assert!(dto.ytm_auth.needs_reauth.is_none());
    assert!(!dto.ytm_auth.auth_importing);
    assert!(dto.ytm_resolving.is_none());
    assert!(dto.ytm_video.key.is_none());
    let _ = engine.shutdown();
    // Wait for the coordinator to exit so the temp dir can be removed cleanly.
    let _ = block_on(async {
        tokio::time::timeout(std::time::Duration::from_secs(10), async {
            while engine.next_event().await.is_some() {}
        })
        .await
    });
}
