//! Shared waiters for the WP5.16a undo tests.
//!
//! `wait_for_event` consumes the test's single event receiver, so a waiter that scans past a
//! QueueChanged also uses it up. Each helper here waits for its own event; tests drain the
//! startup events before asserting on an edit.
#![allow(dead_code)]

use std::time::Duration;

use azurose_engine::Engine;
use azurose_engine::protocol::event::EventKind;
use azurose_engine::protocol::event::engine as engine_event;
use azurose_engine::protocol::query::QueueSection;
use azurose_engine::protocol::types::UndoKind;

use crate::harness::wait_for_event;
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
