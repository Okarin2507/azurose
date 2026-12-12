//! The PipeWire volume bridge under Direct ALSA: connect, event handling, crash recovery.
//!
//! Ported from `legacy/desktop-iced/src/controller/audio.rs:367-854` (via the P3 engine
//! `handlers/audio/direct.rs` and `housekeeping.rs`). The bridge's event receiver is handed to the
//! backend worker, which forwards its events to the engine as they arrive.

use std::path::PathBuf;
use std::time::Duration;

use azurose_audio_linux::{BridgeEvent, PipeWireBridge, restore_default_sink};
use azurose_core::CoverPaths;
use tracing::{info, warn};

use super::DirectOutput;

/// After leaving direct, how long to wait for PipeWire's sink for the DAC to come back.
pub(super) const LEAVE_DIRECT_SETTLE: Duration = Duration::from_millis(1000);

/// Crash-recovery record of the user's default sink while the bridge holds the default.
/// Empty content means the key was unset before Azurose pinned it.
fn pinned_default_file() -> PathBuf {
    CoverPaths::app_dir().join("direct-default-sink.json")
}

fn read_pinned_default(path: &std::path::Path) -> Option<Option<String>> {
    let raw = std::fs::read_to_string(path).ok()?;
    let raw = raw.trim();
    Some((!raw.is_empty()).then(|| raw.to_owned()))
}

/// What one drained bridge event changed.
#[derive(Debug, Default)]
pub(crate) struct BridgeOutcome {
    pub(crate) status_changed: bool,
    pub(crate) app_volume: Option<f64>,
    pub(crate) app_muted: Option<bool>,
}

impl DirectOutput {
    /// Creates the bridge sink for the DAC `card` and returns its handle and event channel.
    pub(super) async fn connect_bridge(
        &mut self,
        card: i32,
        desc: &str,
        sink_vol: f64,
        sink_muted: bool,
    ) -> Option<(
        PipeWireBridge,
        tokio::sync::mpsc::UnboundedReceiver<BridgeEvent>,
    )> {
        let label = format!("{desc} (Direct)");
        let _ = card;
        let res = tokio::task::spawn_blocking(move || {
            PipeWireBridge::connect(label, sink_vol, sink_muted, true)
        })
        .await
        .unwrap_or_else(|e| Err(format!("PipeWire connect task failed: {e}")));
        match res {
            Ok((bridge, mut rx)) => {
                // Handle what the bridge already reported (notably `DefaultSinkPinned`) now, so
                // the recovery file exists before the card is taken.
                let mut early = Vec::new();
                while let Ok(evt) = rx.try_recv() {
                    early.push(evt);
                }
                for evt in early {
                    match evt {
                        BridgeEvent::Ready { node_id, .. } => self.bridge_node_id = Some(node_id),
                        BridgeEvent::DefaultSinkPinned { previous } => {
                            self.record_pinned_default(previous).await;
                        }
                        other => self.early.push(other),
                    }
                }
                Some((bridge, rx))
            }
            Err(err) => {
                warn!(error = %err, "PipeWire bridge unavailable; staying hardware-only");
                None
            }
        }
    }

    pub(super) async fn record_pinned_default(&mut self, previous: Option<String>) {
        self.default_sink_pinned = true;
        let _ = tokio::task::spawn_blocking(move || {
            let path = pinned_default_file();
            if let Err(err) = std::fs::write(&path, previous.unwrap_or_default()) {
                warn!(error = %err, "Could not save the default-sink recovery file");
            }
        })
        .await;
    }

    /// Installs the bridge and hands its event receiver back to the worker.
    pub(super) fn install_bridge(
        &mut self,
        bridge: Option<(
            PipeWireBridge,
            tokio::sync::mpsc::UnboundedReceiver<BridgeEvent>,
        )>,
    ) -> Option<tokio::sync::mpsc::UnboundedReceiver<BridgeEvent>> {
        match bridge {
            Some((bridge, rx)) => {
                self.bridge = Some(bridge);
                Some(rx)
            }
            None => {
                self.bridge = None;
                self.bridge_node_id = None;
                self.early.clear();
                None
            }
        }
    }

    /// Replays bridge events that arrived while `connect_bridge` was still settling.
    pub(super) fn replay_early_bridge_events(&mut self) -> BridgeOutcome {
        let mut outcome = BridgeOutcome::default();
        let early = std::mem::take(&mut self.early);
        for evt in early {
            merge(&mut outcome, self.on_bridge_event(evt));
        }
        outcome
    }

    /// Applies one bridge event to the Direct state.
    ///
    /// With a mixer control the bridge sink is the system volume stage: an external move re-writes
    /// the hardware gain/mute on top of the app volume, exactly as the old `push_direct_gain` /
    /// `push_direct_mute` did. A mixerless DAC has no such stage: the system mute is the app mute
    /// and the sink volume is pinned to the app volume.
    pub(crate) fn on_bridge_event(&mut self, evt: BridgeEvent) -> BridgeOutcome {
        let mut outcome = BridgeOutcome::default();
        match evt {
            BridgeEvent::Ready { node_id, .. } => {
                self.bridge_node_id = Some(node_id);
                outcome.status_changed = true;
            }
            BridgeEvent::VolumeChanged(v) => {
                if self.control.is_some() {
                    self.sink_vol = v.clamp(0.0, 1.0);
                    self.refresh_gain();
                    outcome.status_changed = true;
                } else if let Some(bridge) = &self.bridge {
                    // Mixerless DAC: the system volume is pinned to the app volume.
                    bridge.set_volume(self.app_volume);
                }
            }
            BridgeEvent::MuteChanged(muted) => {
                if self.control.is_some() {
                    self.sink_muted = muted;
                    self.push_mute();
                    outcome.status_changed = true;
                } else {
                    outcome.app_muted = Some(muted);
                }
            }
            BridgeEvent::DefaultSinkPinned { previous } => {
                self.default_sink_pinned = true;
                let path = pinned_default_file();
                if let Err(err) = std::fs::write(&path, previous.unwrap_or_default()) {
                    warn!(error = %err, "Could not save the default-sink recovery file");
                }
            }
            BridgeEvent::Disconnected(reason) => {
                warn!(reason, "PipeWire bridge disconnected");
                self.stop_bridge();
                outcome.status_changed = true;
            }
        }
        outcome
    }

    /// Starts the bridge for an already active direct card; returns its receiver for the worker.
    pub(super) async fn start_bridge(
        &mut self,
        desc: &str,
        card: i32,
    ) -> Option<tokio::sync::mpsc::UnboundedReceiver<BridgeEvent>> {
        let bridge = self
            .connect_bridge(card, desc, self.sink_vol, self.sink_muted)
            .await;
        let rx = self.install_bridge(bridge);
        self.replay_early_bridge_events();
        rx
    }

    /// Stops the bridge without blocking the caller: a helper thread joins the bridge (which
    /// restores the user's default sink) and, when the bridge had pinned it, recovers the sink.
    pub(super) fn stop_bridge(&mut self) {
        self.bridge_node_id = None;
        self.early.clear();
        let Some(mut bridge) = self.bridge.take() else {
            return;
        };
        let pinned = self.default_sink_pinned;
        self.default_sink_pinned = false;
        std::thread::Builder::new()
            .name("azurose-bridge-off".to_owned())
            .spawn(move || {
                let joined = bridge.shutdown();
                if pinned {
                    if joined && std::fs::remove_file(pinned_default_file()).is_ok() {
                        return;
                    }
                    let path = pinned_default_file();
                    let Some(previous) = read_pinned_default(&path) else {
                        return;
                    };
                    match restore_default_sink(previous) {
                        Ok(restored) => {
                            info!(restored, "Recovered the default sink pinned by the bridge");
                            let _ = std::fs::remove_file(&path);
                        }
                        Err(err) => {
                            warn!(error = %err, "Could not recover the pinned default sink")
                        }
                    }
                }
            })
            .ok();
    }

    /// Shuts the bridge down off the async runtime; restores the user's default sink first.
    pub(super) async fn shutdown_bridge(&mut self) {
        self.bridge_node_id = None;
        self.early.clear();
        let Some(mut bridge) = self.bridge.take() else {
            return;
        };
        let joined = tokio::time::timeout(
            Duration::from_secs(2),
            tokio::task::spawn_blocking(move || bridge.shutdown()),
        )
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or(false);
        if self.default_sink_pinned {
            self.default_sink_pinned = false;
            if joined {
                let _ = tokio::time::timeout(
                    Duration::from_millis(500),
                    tokio::task::spawn_blocking(|| std::fs::remove_file(pinned_default_file())),
                )
                .await;
            } else {
                warn!(
                    "Keeping default-sink recovery file because PipeWire bridge shutdown did not finish cleanly"
                );
            }
        }
    }

    pub(super) async fn recover_pinned_default(&self) {
        let _ = tokio::task::spawn_blocking(|| {
            let path = pinned_default_file();
            let previous = read_pinned_default(&path)?;
            match restore_default_sink(previous) {
                Ok(restored) => {
                    info!(
                        restored,
                        "Recovered the default sink pinned by an earlier session"
                    );
                    let _ = std::fs::remove_file(&path);
                }
                Err(err) => warn!(error = %err, "Could not recover the pinned default sink"),
            }
            Some(())
        })
        .await;
    }
}

fn merge(a: &mut BridgeOutcome, b: BridgeOutcome) {
    a.status_changed |= b.status_changed;
    a.app_volume = b.app_volume.or(a.app_volume);
    a.app_muted = b.app_muted.or(a.app_muted);
}
