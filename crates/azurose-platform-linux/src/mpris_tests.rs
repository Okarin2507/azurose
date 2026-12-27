use super::*;

fn trackid_of(id: &str) -> String {
    let state = MediaSession {
        track_id: Some(id.to_owned()),
        ..MediaSession::default()
    };
    let map = metadata_map(&state);
    let val = map.get("mpris:trackid").expect("trackid present");
    let path = ObjectPath::try_from(val.clone()).expect("trackid is an object path");
    path.as_str().to_owned()
}

#[test]
fn trackid_and_set_position_guards() {
    let ids = [
        "/music/Ado/01 唱.flac",
        "/music/Ado/01 踊.flac",
        "/music/Ado/01 __.flac",
        "/music/Ado/01 ..flac",
        "",
        "/music/a b/c#d?.flac",
    ];
    let mut seen = std::collections::HashSet::new();
    for id in ids {
        let path = trackid_of(id);
        assert!(path.starts_with("/org/azurose/track/"), "{path}");
        assert!(!path.starts_with("/org/mpris"));
        assert!(ObjectPath::try_from(path.as_str()).is_ok());
        assert_eq!(path, track_object_path(id), "stable across calls");
        assert!(seen.insert(path), "duplicate trackid for {id:?}");
    }
    assert!(metadata_map(&MediaSession::default()).is_empty());

    let state = RwLock::new(MediaSession {
        track_id: Some("/music/a.flac".to_owned()),
        length_us: 10_000_000,
        ..MediaSession::default()
    });
    let valid_obj = track_object_path("/music/a.flac");
    let wrong_obj = track_object_path("/music/b.flac");
    assert!(position_matches_track(&state, &valid_obj, 5_000_000));
    assert!(!position_matches_track(&state, &valid_obj, -1));
    assert!(!position_matches_track(&state, &valid_obj, 10_000_001));
    assert!(!position_matches_track(&state, &wrong_obj, 5_000_000));
}

#[tokio::test]
#[ignore = "requires a D-Bus session bus"]
async fn mpris_service_registers_on_the_session_bus() {
    let (service, _commands) = MprisService::start()
        .await
        .expect("MPRIS needs a session bus");
    service
        .update_state(MediaSession {
            status: PlaybackStatus::Playing,
            track_id: Some("/music/test.flac".to_owned()),
            title: Some("Test".to_owned()),
            ..MediaSession::default()
        })
        .await;
}

#[test]
fn a_media_session_maps_to_the_mpris_properties() {
    let session = MediaSession {
        status: PlaybackStatus::Playing,
        track_id: Some("/music/01.flac".to_owned()),
        title: Some("Title".to_owned()),
        artist: Some("Artist".to_owned()),
        album: Some("Album".to_owned()),
        art_url: Some("file:///covers/a.jpg".to_owned()),
        length_us: 10_000_000,
        position_us: 2_000_000,
        volume: 0.75,
        can_go_next: true,
        can_go_previous: false,
        can_play: true,
        can_pause: true,
        can_seek: true,
        loop_status: LoopStatus::Track,
        shuffle: true,
    };
    assert_eq!(playback_status_str(session.status), "Playing");
    assert_eq!(loop_status_str(session.loop_status), "Track");
    let map = metadata_map(&session);
    for key in [
        "mpris:trackid",
        "xesam:title",
        "xesam:artist",
        "xesam:album",
        "mpris:artUrl",
        "mpris:length",
    ] {
        assert!(map.contains_key(key), "missing {key}");
    }
    assert!(metadata_map(&MediaSession::default()).is_empty());
    assert_eq!(loop_status_from_str("Playlist"), LoopStatus::Playlist);
    assert_eq!(loop_status_from_str("Track"), LoopStatus::Track);
    assert_eq!(loop_status_from_str("None"), LoopStatus::None);
    assert_eq!(loop_status_from_str("garbage"), LoopStatus::None);
}

#[test]
fn state_diff_batches_only_changed_properties() {
    let base = MediaSession {
        status: PlaybackStatus::Paused,
        track_id: Some("/music/01.flac".to_owned()),
        title: Some("One".to_owned()),
        volume: 0.5,
        ..MediaSession::default()
    };
    assert!(
        StateDiff::between(&base, &base)
            .changed_properties(&base)
            .is_empty(),
        "identical session must emit no PropertiesChanged signal"
    );

    let position_only = MediaSession {
        position_us: 5_000_000,
        volume: 0.501,
        ..base.clone()
    };
    assert!(
        StateDiff::between(&base, &position_only)
            .changed_properties(&position_only)
            .is_empty(),
        "position-only or sub-threshold volume changes must emit nothing"
    );

    let next = MediaSession {
        status: PlaybackStatus::Playing,
        track_id: Some("/music/02.flac".to_owned()),
        title: Some("Two".to_owned()),
        volume: 0.8,
        shuffle: !base.shuffle,
        can_seek: !base.can_seek,
        ..base.clone()
    };
    let changed = StateDiff::between(&base, &next).changed_properties(&next);
    let mut keys: Vec<&str> = changed.keys().copied().collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![
            "CanSeek",
            "Metadata",
            "PlaybackStatus",
            "Shuffle",
            "Volume",
        ]
    );
}
