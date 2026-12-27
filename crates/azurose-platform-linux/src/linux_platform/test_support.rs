//! Test doubles for the platform message loop: no D-Bus, no StatusNotifier host.
//!
//! The loop only sees [`TrayBackend`] / [`TrayLauncher`], so a fake tray can assert the
//! enable/disable/closed-channel paths and record the order of its shutdown against the events the
//! loop publishes.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use azurose_core::platform::{TrayAction, TrayToggles};
use tokio::sync::mpsc;

use super::{TrayBackend, TrayLauncher};

/// Ordered markers shared by the fakes and the test's event sink, to prove event/teardown order.
#[derive(Clone, Default)]
pub(super) struct Trace(Arc<Mutex<Vec<String>>>);

impl Trace {
    pub(super) fn push(&self, what: impl Into<String>) {
        self.0
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(what.into());
    }

    pub(super) fn snapshot(&self) -> Vec<String> {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }
}

#[derive(Default)]
struct FakeTrayState {
    trace: Trace,
    shutdowns: AtomicUsize,
    title: Mutex<Option<String>>,
    title_updates: AtomicUsize,
    toggles: Mutex<Option<TrayToggles>>,
    toggles_updates: AtomicUsize,
    actions: Mutex<Option<mpsc::UnboundedSender<TrayAction>>>,
}

/// A tray implementation without a StatusNotifier host.
#[derive(Clone)]
pub(super) struct FakeTray(Arc<FakeTrayState>);

impl FakeTray {
    pub(super) fn shutdowns(&self) -> usize {
        self.0.shutdowns.load(Ordering::Relaxed)
    }

    pub(super) fn title(&self) -> Option<String> {
        self.0
            .title
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub(super) fn title_updates(&self) -> usize {
        self.0.title_updates.load(Ordering::Relaxed)
    }

    pub(super) fn toggles(&self) -> Option<TrayToggles> {
        *self.0.toggles.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub(super) fn toggles_updates(&self) -> usize {
        self.0.toggles_updates.load(Ordering::Relaxed)
    }

    /// Drops the action sender, like a tray host that disappeared from the bus.
    pub(super) fn close_actions_channel(&self) {
        self.0
            .actions
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take();
    }

    pub(super) fn update_title(&mut self, title: String) {
        self.0.title_updates.fetch_add(1, Ordering::Relaxed);
        *self.0.title.lock().unwrap_or_else(|p| p.into_inner()) = Some(title);
    }

    pub(super) fn update_toggles(&mut self, toggles: TrayToggles) {
        self.0.toggles_updates.fetch_add(1, Ordering::Relaxed);
        *self.0.toggles.lock().unwrap_or_else(|p| p.into_inner()) = Some(toggles);
    }

    pub(super) fn shutdown(self) {
        self.0.shutdowns.fetch_add(1, Ordering::Relaxed);
        self.0.trace.push("tray-shutdown");
        self.0
            .actions
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take();
    }
}

/// Creates fake trays on demand, mirroring [`super::TrayService::start`].
#[derive(Clone, Default)]
pub(super) struct FakeTrayLauncher {
    trace: Trace,
    trays: Arc<Mutex<Vec<FakeTray>>>,
}

impl FakeTrayLauncher {
    pub(super) fn with_trace(trace: Trace) -> Self {
        Self {
            trace,
            trays: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub(super) fn start(&self) -> (TrayBackend, mpsc::UnboundedReceiver<TrayAction>) {
        let (tx, rx) = mpsc::unbounded_channel();
        let tray = FakeTray(Arc::new(FakeTrayState {
            trace: self.trace.clone(),
            actions: Mutex::new(Some(tx)),
            ..FakeTrayState::default()
        }));
        self.trays
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(tray.clone());
        (TrayBackend::Fake(tray), rx)
    }

    pub(super) fn last(&self) -> Option<FakeTray> {
        self.trays
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .last()
            .cloned()
    }

    pub(super) fn len(&self) -> usize {
        self.trays.lock().unwrap_or_else(|p| p.into_inner()).len()
    }
}

/// The launcher as the loop sees it.
pub(super) fn launcher(launcher: &FakeTrayLauncher) -> TrayLauncher {
    TrayLauncher::Fake(launcher.clone())
}
