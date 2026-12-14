//! PlatformServices integration: a `MockPlatform` records what the engine publishes and injects
//! the inbound events a Linux (or Windows/iOS) platform would send.

#[path = "support/mock.rs"]
mod mock;
#[path = "platform/support.rs"]
mod support;

use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;

use azurose_core::platform::{
    LoopStatus, MediaCommand, PlatformEvent, PowerProfile, TrayAction, TrayToggles, WindowAction,
};
use azurose_engine::backend::BackendEvent;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::{
    settings as settings_command, transport as transport_command,
};
use azurose_engine::protocol::event::platform as platform_event;
use azurose_engine::protocol::event::EventKind;
use azurose_engine::protocol::types as protocol_types;
use support::*;

#[test]
fn play_source_publishes_the_media_session_metadata() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("publish");
    let platform = MockPlatform::default();
    let (engine, backend) = start_engine_with_mock(&dir, &platform);
    let tracks = play_tracks(&engine, &dir, 2);
    let first = &tracks[0];

    wait_until(Duration::from_secs(15), "first media session", || {
        platform.0.session_with_track(track_id(first)).is_some()
    });
    let session = platform
        .0
        .session_with_track(track_id(first))
        .expect("first track session");
    assert_eq!(session.title.as_deref(), Some("Song 1"));
    assert_eq!(session.artist.as_deref(), Some("Artist 1"));
    assert_eq!(session.album.as_deref(), Some("Album 1"));
    assert!(session.can_go_next, "two tracks: Next must be available");
    assert!(!session.can_go_previous, "a fresh queue has no previous");
    assert!(session.can_seek);
    assert_eq!(session.loop_status, LoopStatus::None);
    assert!(!session.shuffle);

    // The backend reports its playhead and the engine forwards it to the media session; the tray
    // title names the same track.
    backend.emit(BackendEvent::Position(1.0));
    wait_until(Duration::from_secs(10), "a published position", || {
        !platform.0.positions.lock().expect("mock lock").is_empty()
    });
    wait_until(Duration::from_secs(10), "a tray title", || {
        !platform.0.tray_titles.lock().expect("mock lock").is_empty()
    });
    assert!(
        platform
            .0
            .tray_titles
            .lock()
            .expect("mock lock")
            .iter()
            .any(|title| title == "Azurose — Artist 1 - Song 1"),
        "the tray title names the playing track"
    );
    assert_eq!(
        *platform.0.tray_at_start.lock().expect("mock lock"),
        Some(false),
        "enable_tray=false is passed to PlatformServices::start"
    );

    shutdown(&engine);
    assert_eq!(platform.0.shutdowns.load(Ordering::Relaxed), 1);
}

#[test]
fn a_media_key_next_advances_like_the_transport_command() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("media-next");
    let platform = MockPlatform::default();
    let engine = start_engine(&dir, &platform);
    let tracks = play_tracks(&engine, &dir, 3);
    wait_until(Duration::from_secs(15), "first media session", || {
        platform
            .0
            .session_with_track(track_id(&tracks[0]))
            .is_some()
    });

    // A media key goes through the same `next_track()` as `Transport::Next`.
    platform
        .0
        .inject(PlatformEvent::MediaCommand(MediaCommand::Next));
    wait_until(Duration::from_secs(15), "the second track", || {
        platform
            .0
            .session_with_track(track_id(&tracks[1]))
            .is_some()
    });

    // And the transport command continues from the same state.
    assert!(engine.send(Command::Transport(transport_command::Command::Next)));
    wait_until(Duration::from_secs(15), "the third track", || {
        platform
            .0
            .session_with_track(track_id(&tracks[2]))
            .is_some()
    });

    shutdown(&engine);
}

#[test]
fn a_media_key_seek_is_published_as_a_seek() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("seek");
    let platform = MockPlatform::default();
    let engine = start_engine(&dir, &platform);
    let tracks = play_tracks(&engine, &dir, 2);
    wait_until(Duration::from_secs(15), "first media session", || {
        platform
            .0
            .session_with_track(track_id(&tracks[0]))
            .is_some()
    });

    platform
        .0
        .inject(PlatformEvent::MediaCommand(MediaCommand::SeekBy(5_000_000)));
    wait_until(Duration::from_secs(15), "the seek publish", || {
        !platform.0.seeks.lock().expect("mock lock").is_empty()
    });
    assert_eq!(platform.0.seeks.lock().expect("mock lock")[0], 5_000_000);

    shutdown(&engine);
}

#[test]
fn a_tray_toggle_updates_settings_and_the_published_toggles() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("tray-toggle");
    let platform = MockPlatform::default();
    let engine = start_engine(&dir, &platform);
    wait_until(Duration::from_secs(15), "startup tray toggles", || {
        platform.0.last_tray_toggles().is_some()
    });
    let settings = test_settings();
    assert_eq!(
        platform.0.last_tray_toggles(),
        Some(TrayToggles {
            minimize_to_tray: settings.minimize_to_tray != Some(false),
            watch_folders: settings.watch_folders,
            accent_from_cover: settings.accent_from_cover,
        })
    );

    platform
        .0
        .inject(PlatformEvent::TrayAction(TrayAction::ToggleMinimizeToTray));
    let kind = wait_event(
        &engine,
        Duration::from_secs(15),
        "Settings::Saved after the tray toggle",
        |kind| {
            matches!(
                kind,
                EventKind::Settings(azurose_engine::protocol::event::settings::Event::Saved(
                    saved
                )) if saved.minimize_to_tray == Some(false)
            )
        },
    );
    let EventKind::Settings(azurose_engine::protocol::event::settings::Event::Saved(saved)) = kind
    else {
        unreachable!()
    };
    assert_eq!(saved.minimize_to_tray, Some(false));
    wait_until(Duration::from_secs(10), "the toggled tray state", || {
        platform
            .0
            .last_tray_toggles()
            .is_some_and(|t| !t.minimize_to_tray)
    });

    // The enable_tray setting starts/stops the tray through the platform, not the engine.
    assert!(
        engine.send(Command::Settings(settings_command::Command::Update(
            Box::new(azurose_core::AppSettings {
                enable_tray: true,
                ..saved.as_ref().clone()
            })
        )))
    );
    wait_until(Duration::from_secs(10), "set_tray_enabled(true)", || {
        platform
            .0
            .tray_enabled
            .lock()
            .expect("mock lock")
            .contains(&true)
    });

    shutdown(&engine);
}

#[test]
fn a_power_profile_change_updates_the_poll_policy() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("power");
    let platform = MockPlatform::default();
    let engine = start_engine(&dir, &platform);

    platform
        .0
        .inject(PlatformEvent::PowerProfileChanged(PowerProfile::PowerSaver));
    let kind = wait_event(
        &engine,
        Duration::from_secs(15),
        "PowerTierChanged(PowerSaver)",
        |kind| {
            matches!(
                kind,
                EventKind::Platform(
                    azurose_engine::protocol::event::platform::Event::PowerTierChanged {
                        profile: azurose_engine::protocol::types::PowerProfile::PowerSaver,
                        ..
                    }
                )
            )
        },
    );
    let EventKind::Platform(azurose_engine::protocol::event::platform::Event::PowerTierChanged {
        tier,
        ..
    }) = kind
    else {
        unreachable!()
    };
    assert_eq!(tier.poll_interval_ms, 1000);
    assert!(!tier.enable_animations);
    assert_eq!(tier.scan_threads, 2);

    // The announced tier is part of the attach snapshot.
    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    let power = snapshot.power.expect("the announced tier");
    assert_eq!(
        power.profile,
        azurose_engine::protocol::types::PowerProfile::PowerSaver
    );
    assert_eq!(power.tier.poll_interval_ms, 1000);
    assert_eq!(power.tier.scan_threads, 2);

    shutdown(&engine);
}

#[test]
fn colour_scheme_and_tray_availability_are_republished() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("scheme");
    let platform = MockPlatform::default();
    let (engine, _backend) = start_engine_with_mock(&dir, &platform);

    platform
        .0
        .inject(PlatformEvent::SystemColorScheme { dark: false });
    wait_event(
        &engine,
        Duration::from_secs(15),
        "SystemColorScheme(false)",
        |kind| {
            matches!(
                kind,
                EventKind::Platform(
                    azurose_engine::protocol::event::platform::Event::SystemColorScheme {
                        dark: false
                    }
                )
            )
        },
    );

    platform.0.inject(PlatformEvent::TrayAvailable(true));
    wait_event(
        &engine,
        Duration::from_secs(15),
        "TrayAvailable(true)",
        |kind| {
            matches!(
                kind,
                EventKind::Platform(
                    azurose_engine::protocol::event::platform::Event::TrayAvailable(true)
                )
            )
        },
    );

    // A late attach sees both values in the snapshot instead of waiting for the next change.
    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert_eq!(snapshot.system_dark, Some(false));
    assert_eq!(snapshot.tray_available, Some(true));
    // The audio slice is in the snapshot too: the startup device list and the Direct chip data.
    assert_eq!(snapshot.devices.len(), 1);
    assert_eq!(snapshot.devices[0].id, "auto");
    assert_eq!(snapshot.devices[0].label, "System Default");
    assert_eq!(snapshot.direct_status.audio_device, "null");
    assert!(!snapshot.direct_status.direct_active);
    // Neither sporadic payload has fired yet. The retention path — an accent and a stream info
    // followed by a late attach — is covered by `coordinator::snapshot::tests`.
    assert_eq!(snapshot.stream_info, None);
    assert_eq!(snapshot.accent, None);

    shutdown(&engine);
}

#[test]
fn a_second_launch_opens_its_uris_and_raises_the_window() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("open-uris");
    let platform = MockPlatform::default();
    let engine = start_engine(&dir, &platform);
    let imported = dir.path().join("imported");
    std::fs::create_dir_all(&imported).unwrap();

    platform.0.inject(PlatformEvent::OpenUris(vec![
        imported.to_string_lossy().into_owned(),
    ]));
    let kind = wait_event(
        &engine,
        Duration::from_secs(15),
        "Settings::Saved with the forwarded folder",
        |kind| {
            matches!(
                kind,
                EventKind::Settings(azurose_engine::protocol::event::settings::Event::Saved(
                    settings
                )) if settings.library_folders.iter().any(|f| Path::new(f) == imported)
            )
        },
    );
    let EventKind::Settings(azurose_engine::protocol::event::settings::Event::Saved(settings)) =
        kind
    else {
        unreachable!()
    };
    assert!(
        settings
            .library_folders
            .iter()
            .any(|f| Path::new(f) == imported),
        "the forwarded folder reached the open-URIs path"
    );
    wait_event(
        &engine,
        Duration::from_secs(15),
        "WindowCommand(Raise)",
        |kind| {
            matches!(
                kind,
                EventKind::Platform(
                    azurose_engine::protocol::event::platform::Event::WindowCommand(
                        azurose_engine::protocol::types::WindowAction::Raise
                    )
                )
            )
        },
    );

    shutdown(&engine);
}

#[test]
fn a_secondary_launch_window_action_is_forwarded() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("window-action");
    let platform = MockPlatform::default();
    let engine = start_engine(&dir, &platform);

    platform
        .0
        .inject(PlatformEvent::WindowAction(WindowAction::ToggleMiniPlayer));
    wait_event(
        &engine,
        Duration::from_secs(15),
        "WindowCommand(ToggleMiniPlayer)",
        |kind| {
            matches!(
                kind,
                EventKind::Platform(
                    azurose_engine::protocol::event::platform::Event::WindowCommand(
                        azurose_engine::protocol::types::WindowAction::ToggleMiniPlayer
                    )
                )
            )
        },
    );

    shutdown(&engine);
}

#[test]
fn the_platforms_first_profile_is_the_first_power_tier() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("power-first");
    let platform = MockPlatform::default();
    // The platform reports its profile from inside `start`, like `LinuxPlatform`'s task does.
    platform
        .0
        .inject_at_start(PlatformEvent::PowerProfileChanged(PowerProfile::PowerSaver));
    let engine = start_engine(&dir, &platform);

    let kind = wait_event(
        &engine,
        Duration::from_secs(5),
        "the first PowerTierChanged",
        |kind| {
            matches!(
                kind,
                EventKind::Platform(platform_event::Event::PowerTierChanged { .. })
            )
        },
    );
    let EventKind::Platform(platform_event::Event::PowerTierChanged { profile, .. }) = kind else {
        unreachable!()
    };
    assert_eq!(
        profile,
        protocol_types::PowerProfile::PowerSaver,
        "the neutral tier must not be announced before the platform's first profile"
    );

    shutdown(&engine);
}

#[test]
fn the_neutral_tier_is_announced_when_the_platform_reports_no_profile() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("power-default");
    let platform = MockPlatform::default();
    let engine = start_engine(&dir, &platform);

    let kind = wait_event(
        &engine,
        Duration::from_secs(5),
        "PowerTierChanged(Unknown)",
        |kind| {
            matches!(
                kind,
                EventKind::Platform(platform_event::Event::PowerTierChanged {
                    profile: protocol_types::PowerProfile::Unknown,
                    ..
                })
            )
        },
    );
    let EventKind::Platform(platform_event::Event::PowerTierChanged { tier, .. }) = kind else {
        unreachable!()
    };
    assert_eq!(tier.poll_interval_ms, 250);

    shutdown(&engine);
}

#[test]
fn shutdown_complete_waits_for_the_platform_teardown() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("shutdown-order");
    let platform = MockPlatform::default();
    let engine = start_engine(&dir, &platform);
    // A slow teardown makes the ordering observable: an early `ShutdownComplete` would be seen
    // while this sleep still runs.
    platform.0.delay_shutdown(Duration::from_millis(300));

    assert!(engine.shutdown());
    wait_event(
        &engine,
        Duration::from_secs(20),
        "ShutdownComplete",
        |kind| {
            matches!(
                kind,
                EventKind::Engine(
                    azurose_engine::protocol::event::engine::Event::ShutdownComplete
                )
            )
        },
    );
    assert_eq!(
        platform.0.shutdowns.load(Ordering::Relaxed),
        1,
        "ShutdownComplete was emitted before PlatformServices::shutdown returned"
    );
}

#[test]
fn a_forwarded_launch_reaches_the_coordinator_through_engine_injection() {
    // WP5.8: the Flutter runner owns the single-instance socket in pre-init, so a second
    // launch's Raise/OpenUris arrives through `Engine::inject_platform_event` instead of the
    // platform's own listener. Both must take the platform arm: Raise becomes a WindowCommand
    // for the UI, and OpenUris becomes a window Raise as well (review r1: cover both, not
    // only Raise — an unknown path still raises, per the platform arm's contract).
    let _guard = lock_app_dir();
    let dir = TempDir::new("inject-forwarded");
    let platform = MockPlatform::default();
    let engine = start_engine(&dir, &platform);

    for event in [
        PlatformEvent::WindowAction(WindowAction::Raise),
        PlatformEvent::OpenUris(vec!["/music/not-there.flac".to_owned()]),
    ] {
        engine.inject_platform_event(event);
        let kind = wait_event(&engine, Duration::from_secs(5), "WindowCommand(Raise)", |kind| {
            matches!(
                kind,
                EventKind::Platform(platform_event::Event::WindowCommand(
                    protocol_types::WindowAction::Raise
                ))
            )
        });
        assert!(matches!(
            kind,
            EventKind::Platform(platform_event::Event::WindowCommand(
                protocol_types::WindowAction::Raise
            ))
        ));
    }

    shutdown(&engine);
}
