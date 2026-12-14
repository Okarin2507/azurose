//! WP5.16d: coded status end to end — coded notices (GAP-E6), coded not-bit-perfect reasons
//! (GAP-E8), the output-device-lost event (GAP-E9) and UI state under `ui.` (GAP-U1).

#[path = "support/mock.rs"]
mod mock;

#[path = "support/harness.rs"]
mod harness;

use std::time::Duration;

use azurose_engine::backend::{BackendEvent, BitPerfectKind, BitPerfectReason, BitPerfectStatus, OutputInfo, OutputStatus};
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::lyrics as lyrics_command;
use azurose_engine::protocol::command::settings as settings_command;
use azurose_engine::protocol::event::EventKind;
use azurose_engine::protocol::types::{LyricsSaveTarget, NoticeCode, NoticeKind};

use harness::*;

/// Collects events from an already-taken subscription until `pred` matches (10 s bound).
fn wait_on(stream: &mut azurose_engine::EventStream, pred: impl Fn(&EventKind) -> bool) -> EventKind {
    harness::block_on(async {
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let event = stream.recv().await.expect("event stream open");
                if pred(&event.kind) {
                    return event.kind;
                }
            }
        })
        .await
        .expect("matching event within 10 s")
    })
}

/// Subscribes first, then waits on that subscription.
fn next_matching(
    engine: &azurose_engine::Engine,
    pred: impl Fn(&EventKind) -> bool,
) -> EventKind {
    let mut stream = engine.subscribe();
    wait_on(&mut stream, pred)
}

#[test]
fn coded_notices_carry_code_and_params() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("wp516d-notices");
    let (engine, _handle) = start(&dir, base_settings());

    // Applying empty lyrics is refused locally with a coded notice (no network, no files).
    assert!(engine.send(Command::Lyrics(lyrics_command::Command::ApplyLyrics {
        track_id: "some-track".to_owned(),
        text: "   ".to_owned(),
        target: LyricsSaveTarget::Sidecar,
    })));
    let found = next_matching(&engine, |kind| {
        matches!(
            kind,
            EventKind::Engine(azurose_engine::protocol::event::engine::Event::Notice {
                code: Some(NoticeCode::LyricsNotSaved),
                ..
            })
        )
    });
    let EventKind::Engine(azurose_engine::protocol::event::engine::Event::Notice {
        kind,
        text,
        code,
        params,
    }) = found
    else {
        panic!("expected the coded lyrics notice, got {found:?}");
    };
    assert_eq!(kind, NoticeKind::Error);
    assert!(text.contains("Lyrics not saved"), "fallback text kept: {text}");
    assert_eq!(code, Some(NoticeCode::LyricsNotSaved));
    assert_eq!(code.map(|c| c.as_str()), Some("lyrics_not_saved"));
    assert!(
        params.iter().any(|p| p.key == "error"),
        "params carry the reason: {params:?}"
    );
}

#[test]
fn output_device_lost_emits_coded_event_and_notice() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("wp516d-device-lost");
    let mut settings = base_settings();
    settings.audio_device = "hw:USB_DAC".to_owned();
    let (engine, handle) = start(&dir, settings);
    let mut stream = engine.subscribe();

    let dac = OutputInfo {
        id: "hw:USB_DAC".to_owned(),
        label: "USB DAC".to_owned(),
        is_direct: true,
    };
    let system = OutputInfo {
        id: "auto".to_owned(),
        label: "System Default".to_owned(),
        is_direct: false,
    };
    handle.emit(BackendEvent::DevicesChanged(vec![dac.clone(), system.clone()]));
    wait_on(&mut stream, |kind| {
        matches!(kind, EventKind::Audio(azurose_engine::protocol::event::audio::Event::DevicesUpdated(devices)) if devices.iter().any(|d| d.id == "hw:USB_DAC"))
    });

    handle.emit(BackendEvent::DevicesChanged(vec![system]));
    let lost = wait_on(&mut stream, |kind| {
        matches!(
            kind,
            EventKind::Audio(azurose_engine::protocol::event::audio::Event::OutputDeviceLost { .. })
        )
    });
    let EventKind::Audio(azurose_engine::protocol::event::audio::Event::OutputDeviceLost {
        device_id,
        device_name,
    }) = lost
    else {
        panic!("expected OutputDeviceLost, got {lost:?}");
    };
    assert_eq!(device_id, "hw:USB_DAC");
    assert_eq!(device_name, "USB DAC");

    // The same update also produced the coded notice so text-only hosts still explain it.
    let notice = wait_on(&mut stream, |kind| {
        matches!(
            kind,
            EventKind::Engine(azurose_engine::protocol::event::engine::Event::Notice {
                code: Some(NoticeCode::OutputDeviceLost),
                ..
            })
        )
    });
    let EventKind::Engine(azurose_engine::protocol::event::engine::Event::Notice { params, .. }) = notice
    else {
        panic!("expected the coded notice, got {notice:?}");
    };
    assert!(params.iter().any(|p| p.key == "device_name" && p.value == "USB DAC"));
    assert!(params.iter().any(|p| p.key == "device_id" && p.value == "hw:USB_DAC"));

    // The selection is not silently changed (UX_SPEC §8.1): the user picks another output.
    let after = harness::block_on(engine.settings()).expect("settings");
    assert_eq!(after.audio_device, "hw:USB_DAC");
}

#[test]
fn bit_perfect_reasons_reach_snapshot_and_direct_status_event() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("wp516d-reasons");
    let (engine, handle) = start(&dir, base_settings());
    let mut stream = engine.subscribe();

    let status = OutputStatus {
        direct_active: false,
        bit_perfect: BitPerfectStatus::with_reasons(
            BitPerfectKind::NotPerfect,
            "Not bit-perfect · software volume is on",
            vec![BitPerfectReason::Volume, BitPerfectReason::Equalizer],
        ),
        volume_hint: String::new(),
        mixer_control: None,
        bridge_node_id: None,
        audio_path: Default::default(),
    };
    handle.emit(BackendEvent::Status(status));

    let event = wait_on(&mut stream, |kind| {
        matches!(
            kind,
            EventKind::Audio(azurose_engine::protocol::event::audio::Event::DirectStatus(status))
                if status.bit_perfect_kind == azurose_engine::protocol::types::BitPerfectKind::NotPerfect
                    && !status.bit_perfect_reasons.is_empty()
        )
    });
    let EventKind::Audio(azurose_engine::protocol::event::audio::Event::DirectStatus(status)) = event
    else {
        panic!("expected a DirectStatus event, got {event:?}");
    };
    assert_eq!(
        status.bit_perfect_reasons,
        vec![
            azurose_engine::protocol::types::BitPerfectReason::Volume,
            azurose_engine::protocol::types::BitPerfectReason::Equalizer,
        ]
    );

    let snapshot = harness::block_on(engine.snapshot()).expect("snapshot");
    assert_eq!(snapshot.audio.bit_perfect_reasons.len(), 2);
    assert_eq!(snapshot.direct_status.bit_perfect_reasons.len(), 2);
}

#[test]
fn ui_state_patch_round_trips_and_rejects_non_ui_keys() {
    let _guard = lock_app_dir();
    let dir = TempDir::new("wp516d-ui-state");
    let (engine, _handle) = start(&dir, base_settings());

    let mut stream = engine.subscribe();
    // One valid patch, one with a non-`ui.` key and one with invalid JSON: only the valid
    // entries land (actor order is FIFO, so the final state proves the drops).
    assert!(engine.send(Command::Settings(settings_command::Command::UpdateUiState(vec![
        ("ui.locale".to_owned(), Some("\"vi\"".to_owned())),
        ("ui.window.size".to_owned(), Some("{\"h\":600,\"w\":800}".to_owned())),
        ("Volume".to_owned(), Some("0.9".to_owned())),
        ("ui.broken".to_owned(), Some("not json".to_owned())),
        ("ui.".to_owned(), Some("1".to_owned())),
    ]))));
    // Commands and queries race in the actor's select!, so synchronize on the Saved events:
    // one per applied patch, in order.
    let _ = wait_on(&mut stream, |kind| {
        matches!(kind, EventKind::Settings(_))
    });
    assert!(engine.send(Command::Settings(settings_command::Command::UpdateUiState(vec![
        ("ui.locale".to_owned(), None),
    ]))));
    let _ = wait_on(&mut stream, |kind| {
        matches!(kind, EventKind::Settings(_))
    });

    let entries = harness::block_on(engine.ui_state()).expect("ui state");
    assert_eq!(
        entries,
        vec![("ui.window.size".to_owned(), "{\"h\":600,\"w\":800}".to_owned())],
        "stored entry survives, deleted entry is gone, invalid entries never landed"
    );

    let settings = harness::block_on(engine.settings()).expect("settings");
    let locale = settings.extra.get("ui.locale");
    assert!(locale.is_none(), "deleted ui.locale left extra");
    assert_eq!(
        settings.extra.get("ui.window.size").map(|v| v.to_string()),
        Some("{\"h\":600,\"w\":800}".to_owned())
    );
    assert!(
        !settings.extra.contains_key("ui.broken"),
        "invalid JSON never entered extra"
    );
    assert!(
        !settings.extra.contains_key("ui."),
        "a bare prefix is not a UI-state key"
    );
}
