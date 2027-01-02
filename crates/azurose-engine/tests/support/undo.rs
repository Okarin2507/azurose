//! Shared waiters for the WP5.16a undo tests.
//!
//! `wait_for_event` consumes the test's single event receiver, so a waiter that scans past a
//! QueueChanged also uses it up. Each helper here waits for its own event; tests drain the
//! startup events before asserting on an edit.
#![allow(dead_code)]

use std::time::Duration;

use azurose_engine::Engine;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::transport;
use azurose_engine::protocol::event::EventKind;
use azurose_engine::protocol::event::engine as engine_event;
use azurose_engine::protocol::query::QueueSection;
use azurose_engine::protocol::types::QueueRef;
use azurose_engine::protocol::types::UndoKind;

use crate::harness::{play, track, wait_for_call, wait_for_event};
use crate::mock::{Call, MockHandle};

pub(crate) fn wait_undo_available(engine: &Engine) -> (u64, UndoKind) {
    match wait_for_event(
        engine,
        |kind| {
            matches!(
                kind,
                EventKind::Engine(engine_event::Event::UndoAvailable { .. })
            )
        },
        Duration::from_secs(10),
    ) {
        Some(EventKind::Engine(engine_event::Event::UndoAvailable { kind, token, .. })) => {
            (token, kind)
        }
        other => panic!("expected UndoAvailable, got {other:?}"),
    }
}

pub(crate) fn wait_undo_expired(engine: &Engine, token: u64) {
    let seen = wait_for_event(
        engine,
        |kind| {
            matches!(
                kind,
                EventKind::Engine(engine_event::Event::UndoExpired { token: expired })
                    if *expired == token
            )
        },
        Duration::from_secs(10),
    );
    assert!(seen.is_some(), "UndoExpired({token}) was not emitted");
}

pub(crate) fn wait_queue_changed(engine: &Engine) {
    let seen = wait_for_event(
        engine,
        |kind| {
            matches!(
                kind,
                EventKind::Transport(
                    azurose_engine::protocol::event::transport::Event::QueueChanged { .. }
                )
            )
        },
        Duration::from_secs(10),
    );
    assert!(seen.is_some(), "QueueChanged was not emitted");
}

pub(crate) fn wait_collections_updated(engine: &Engine) {
    let seen = wait_for_event(
        engine,
        |kind| matches!(kind, EventKind::Collections(_)),
        Duration::from_secs(10),
    );
    assert!(seen.is_some(), "Collections::Updated was not emitted");
}

pub(crate) fn queue_ids(engine: &Engine, section: QueueSection) -> Vec<String> {
    let page = crate::harness::block_on(engine.queue_page(section, 0, 50)).expect("queue page");
    page.items.into_iter().map(|item| item.track.key).collect()
}

/// Loads were recorded with a key: the queue edit must not have reloaded the audio.
pub(crate) fn loaded_keys(handle: &MockHandle) -> Vec<String> {
    handle
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            Call::Load { item, .. } => Some(item.key),
            _ => None,
        })
        .collect()
}

pub(crate) fn stopped(handle: &MockHandle) -> bool {
    handle.calls().iter().any(|call| matches!(call, Call::Stop))
}

/// Polls the actor snapshot until `pred` holds. Commands and events are independent channels, so
/// the state query is the race-free way to wait for a queue edit in these tests.
pub(crate) fn wait_snapshot(
    engine: &Engine,
    what: &str,
    pred: impl Fn(&azurose_engine::protocol::Snapshot) -> bool,
) {
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while std::time::Instant::now() < deadline {
        let snapshot = crate::harness::block_on(engine.snapshot()).expect("snapshot");
        if pred(&snapshot) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out waiting for {what}");
}

/// Like [`wait_undo_expired`] but bounded to two seconds, so a test using a long undo window
/// proves an active withdrawal rather than natural expiry.
pub(crate) fn wait_undo_expired_fast(engine: &Engine, token: u64) {
    let seen = wait_for_event(
        engine,
        |kind| {
            matches!(
                kind,
                EventKind::Engine(engine_event::Event::UndoExpired { token: expired })
                    if *expired == token
            )
        },
        Duration::from_secs(2),
    );
    assert!(
        seen.is_some(),
        "UndoExpired({token}) did not arrive within 2 s (natural expiry or no withdrawal)"
    );
}

/// Plays three local tracks in one source and waits for the first load.
pub(crate) fn play_three(engine: &Engine, handle: &MockHandle) {
    play(
        engine,
        vec![
            track("a", "Album A", 180.0),
            track("b", "Album B", 180.0),
            track("c", "Album C", 180.0),
        ],
    );
    assert!(
        wait_for_call(
            handle,
            |call| matches!(call, Call::Load { .. }),
            Duration::from_secs(10)
        )
        .is_some()
    );
}

/// Arms a slot by removing a row that is not the current one: the current stays `a`.
pub(crate) fn arm_slot(engine: &Engine) -> u64 {
    engine.send(Command::Transport(transport::Command::RemoveFromQueue(
        QueueRef::Source(2),
    )));
    wait_undo_available(engine).0
}
