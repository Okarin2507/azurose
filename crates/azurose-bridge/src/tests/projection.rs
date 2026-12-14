//! DTO conversions and the per-domain event projection.

use std::path::PathBuf;

use azurose_engine::protocol::query::QueryError;

use super::EngineEventKind;
use crate::api::engine::{self, BridgeErrorCode};
use crate::api::event::{
    BridgeEvent, BridgeEventKind, LibraryEventKind, SettingsEventKind, TransportEventKind,
};
use crate::api::{peq, theme};

#[test]
fn bridge_dto_conversions() {
    // `QueryError::Cancelled` must be distinguishable from a real failure: a superseded page is
    // not an error the UI shows.
    let cancelled = engine::BridgeError::from(QueryError::Cancelled);
    assert_eq!(cancelled.code, BridgeErrorCode::QueryCancelled);
    assert_eq!(
        engine::BridgeError::from(QueryError::Closed).code,
        BridgeErrorCode::EngineClosed
    );
    assert_eq!(
        engine::BridgeError::from(QueryError::Failed).code,
        BridgeErrorCode::QueryFailed
    );

    // The default palette and the scheme seed are always valid, whatever the cover path.
    let seed = theme::cover_seed(None, true);
    assert_eq!(seed.accent, 0xFF6B35);
    assert_eq!(seed.seed, 0xFF6B35);
    assert!(seed.vivid);
    let muted = theme::cover_seed(Some("/nonexistent/cover.jpg".to_owned()), false);
    assert_eq!(muted.seed, 0xFF6B35);

    // A flat profile is 0 dB across the whole band, and the graph gets the requested points.
    let curve = peq::response_curve(peq::flat_profile(), 64, 20.0, 20_000.0).expect("curve");
    assert_eq!(curve.points.len(), 64);
    assert!(curve.points.iter().all(|point| point.db.abs() < 0.001));
    assert!(curve.points[0].freq_hz < curve.points[63].freq_hz);
    assert_eq!(curve.effective_preamp, 0.0);
    let clamped = peq::response_curve(peq::flat_profile(), 0, -1.0, f64::NAN).expect("curve");
    assert_eq!(clamped.points.len(), 2);

    // Auto preamp is computed from the summed curve, not the largest single band:
    // two overlapping +3 dB peaks at 1 kHz sum to ≈ +6 dB, so the effective
    // preamp is ≈ −6 dB while the points themselves exclude the preamp.
    let band = peq::PeqBandDto {
        enabled: true,
        filter_type: peq::PeqFilterType::Pk,
        freq: 1000.0,
        gain: 3.0,
        q: 1.41,
    };
    let boosted = peq::PeqProfileDto {
        name: "OVERLAP".to_owned(),
        preamp: 0.0,
        auto_preamp: true,
        effective_preamp: 0.0,
        bands: vec![band.clone(), band],
    };
    let curve = peq::response_curve(boosted, 64, 20.0, 20_000.0).expect("curve");
    let peak = curve
        .points
        .iter()
        .map(|point| point.db)
        .fold(f64::MIN, f64::max);
    assert!((peak - 6.0).abs() < 0.2, "summed peak is {peak}");
    assert!(
        (curve.effective_preamp + 6.0).abs() < 0.15,
        "auto preamp is {}",
        curve.effective_preamp
    );
}

#[test]
fn every_event_domain_has_a_projection() {
    use azurose_engine::protocol::event as engine_event;

    let project = |seq, kind| BridgeEvent::from(azurose_engine::protocol::Event { seq, kind });

    let transport = project(
        1,
        EngineEventKind::Transport(engine_event::transport::Event::Position {
            position_s: 12.5,
            rate: 1.0,
            at_mono_ms: 99,
        }),
    );
    assert_eq!(transport.kind, BridgeEventKind::Event);
    assert_eq!(transport.seq, 1);
    let event = transport.transport.expect("transport payload");
    assert_eq!(event.kind, TransportEventKind::Position);
    assert_eq!(event.position.expect("position").position_s, 12.5);

    let audio = project(
        2,
        EngineEventKind::Audio(engine_event::audio::Event::VolumeChanged {
            volume: 0.3,
            muted: true,
        }),
    );
    let event = audio.audio.expect("audio payload");
    assert_eq!(event.volume.expect("volume").volume, 0.3);

    let collections = project(
        3,
        EngineEventKind::Collections(engine_event::collections::Event::LikedChanged {
            added: vec!["a".to_owned()],
            removed: Vec::new(),
        }),
    );
    assert_eq!(
        collections
            .collections
            .expect("collections payload")
            .liked
            .expect("liked")
            .added,
        ["a"]
    );

    let library = project(
        4,
        EngineEventKind::Library(engine_event::library::Event::CoversResynced(vec![
            PathBuf::from("/covers/one.jpg"),
        ])),
    );
    let event = library.library_events.expect("library payload");
    assert_eq!(event.kind, LibraryEventKind::CoversResynced);
    assert_eq!(event.covers.expect("covers"), ["/covers/one.jpg"]);
    assert_eq!(event.covers_all, Some(false));

    // Above the cap the event carries no list and asks the UI to reload everything.
    let paths: Vec<PathBuf> = (0..=crate::api::event::library::MAX_COVER_PATHS)
        .map(|i| PathBuf::from(format!("/covers/{i}.jpg")))
        .collect();
    let capped = project(
        5,
        EngineEventKind::Library(engine_event::library::Event::CoversInvalidated(paths)),
    );
    let event = capped.library_events.expect("library payload");
    assert!(event.covers.expect("covers").is_empty());
    assert_eq!(event.covers_all, Some(true));

    let tags = project(
        6,
        EngineEventKind::Tags(engine_event::tags::Event::Saved {
            first_path: None,
            written: 2,
            failed: Vec::new(),
        }),
    );
    assert_eq!(
        tags
            .tags
            .expect("tags payload")
            .saved
            .expect("saved")
            .written,
        2
    );

    let lyrics = project(
        7,
        EngineEventKind::Lyrics(engine_event::lyrics::Event::Updated {
            track_id: None,
            lyrics: None,
        }),
    );
    assert!(lyrics.lyrics.expect("lyrics payload").updated.is_some());

    let history = project(
        8,
        EngineEventKind::History(engine_event::history::Event::ListensChanged {
            version: 3,
            count: 9,
        }),
    );
    assert_eq!(
        history
            .history
            .expect("history payload")
            .listens_changed
            .expect("listens")
            .count,
        9
    );

    let settings = project(
        9,
        EngineEventKind::Settings(engine_event::settings::Event::Saved(Box::default())),
    );
    let event = settings.settings.expect("settings payload");
    assert_eq!(event.kind, SettingsEventKind::Saved);
    assert_eq!(event.settings.expect("saved values").volume, 0.5);

    let ytm = project(
        10,
        EngineEventKind::Ytm(engine_event::ytm::Event::Resolving(Some("ytm:x".to_owned()))),
    );
    assert_eq!(
        ytm.ytm.expect("ytm payload").resolving.as_deref(),
        Some("ytm:x")
    );

    let engine_wide = project(
        11,
        EngineEventKind::Engine(engine_event::engine::Event::ShutdownComplete),
    );
    assert_eq!(
        engine_wide.engine.expect("engine payload").kind,
        crate::api::event::EngineEventKind::ShutdownComplete
    );

    // WP5.16a: the undo slot reaches Dart with its kind, token and expiry; the withdrawal carries
    // the token so a stale snackbar button can be removed.
    let undo = project(
        14,
        EngineEventKind::Engine(engine_event::engine::Event::UndoAvailable {
            kind: azurose_engine::protocol::types::UndoKind::DeletePlaylist,
            token: 7,
            expires_at_ms: 12_345,
        }),
    );
    let payload = undo.engine.expect("engine payload");
    assert_eq!(payload.kind, crate::api::event::EngineEventKind::UndoAvailable);
    let available = payload.undo.expect("undo payload");
    assert_eq!(
        available.kind,
        azurose_engine::protocol::types::UndoKind::DeletePlaylist
    );
    assert_eq!(available.token, 7);
    assert_eq!(available.expires_at_ms, 12_345);
    let expired = project(
        15,
        EngineEventKind::Engine(engine_event::engine::Event::UndoExpired { token: 7 }),
    );
    let payload = expired.engine.expect("engine payload");
    assert_eq!(payload.kind, crate::api::event::EngineEventKind::UndoExpired);
    assert_eq!(payload.expired_token, Some(7));

    let platform = project(
        12,
        EngineEventKind::Platform(engine_event::platform::Event::SystemColorScheme {
            dark: true,
        }),
    );
    let event = platform.platform.expect("platform payload");
    assert_eq!(event.dark, Some(true));

    // B1: `WindowCommand(Quit)` is the signal-handler trigger. It must reach the platform DTO
    // with its action intact, or Dart never starts the shutdown.
    let quit = project(
        13,
        EngineEventKind::Platform(engine_event::platform::Event::WindowCommand(
            azurose_engine::protocol::types::WindowAction::Quit,
        )),
    );
    let event = quit.platform.expect("quit payload");
    assert_eq!(
        event.kind,
        crate::api::event::platform::PlatformEventKind::WindowCommand
    );
    assert_eq!(
        event.window,
        Some(azurose_engine::protocol::types::WindowAction::Quit)
    );
}
