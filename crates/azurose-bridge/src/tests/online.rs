//! WP5.16c bridge conversions: online error codes and the artist-picture event projection.
//! The live engine paths are covered by the engine integration tests; these pin the stable
//! `BridgeError` mapping (§8) and the additive event shape without starting an engine.

use std::path::PathBuf;

use azurose_engine::protocol::event::EventKind as EngineEventKind;
use azurose_engine::protocol::event::library as engine_library_event;
use azurose_engine::protocol::query::{OnlineLookupError, PlaylistLinkImportError};

use crate::api::engine::{BridgeError, BridgeErrorCode};
use crate::api::event::BridgeEvent;
use crate::api::event::library::LibraryEventKind;

fn projected_library(event: engine_library_event::Event) -> BridgeEvent {
    BridgeEvent::from(azurose_engine::protocol::Event {
        seq: 9,
        kind: EngineEventKind::Library(event),
    })
}

#[test]
fn online_lookup_errors_map_to_stable_bridge_codes() {
    let invalid: BridgeError = OnlineLookupError::InvalidQuery.into();
    assert_eq!(invalid.code, BridgeErrorCode::InvalidArgument);
    assert!(invalid.message.contains("required"));

    for err in [
        OnlineLookupError::Disabled,
        OnlineLookupError::Cancelled,
        OnlineLookupError::NotFound,
        OnlineLookupError::RateLimited,
        OnlineLookupError::Network,
    ] {
        let mapped: BridgeError = err.into();
        assert_eq!(mapped.code, BridgeErrorCode::OnlineFailed, "{err:?}");
        assert_eq!(mapped.message, err.to_string());
    }
}

#[test]
fn playlist_link_errors_map_to_stable_bridge_codes() {
    let invalid: BridgeError = PlaylistLinkImportError::InvalidUrl.into();
    assert_eq!(invalid.code, BridgeErrorCode::InvalidArgument);
    assert!(invalid.message.contains("Spotify"));

    for err in [
        PlaylistLinkImportError::NotFoundOrPrivate,
        PlaylistLinkImportError::EmptyPlaylist,
        PlaylistLinkImportError::Network,
        PlaylistLinkImportError::Parse,
    ] {
        let mapped: BridgeError = err.into();
        assert_eq!(mapped.code, BridgeErrorCode::OnlineFailed, "{err:?}");
        assert_eq!(mapped.message, err.to_string());
    }
}

#[test]
fn artist_picture_changed_projects_with_path_and_custom_flag() {
    let projected = projected_library(engine_library_event::Event::ArtistPictureChanged {
        artist_key: "beyoncé".to_owned(),
        path: Some(PathBuf::from("/app/artists/c_ab.jpg")),
        custom: true,
    });
    let event = projected.library_events.expect("library payload");
    assert_eq!(event.kind, LibraryEventKind::ArtistPictureChanged);
    let payload = event.artist_picture.expect("artist picture payload");
    assert_eq!(payload.artist_key, "beyoncé");
    assert_eq!(payload.path.as_deref(), Some("/app/artists/c_ab.jpg"));
    assert!(payload.custom);

    // Reset to "no picture": path is None and custom false.
    let projected = projected_library(engine_library_event::Event::ArtistPictureChanged {
        artist_key: "beyoncé".to_owned(),
        path: None,
        custom: false,
    });
    let payload = projected
        .library_events
        .expect("library payload")
        .artist_picture
        .expect("artist picture payload");
    assert_eq!(payload.path, None);
    assert!(!payload.custom);
}
