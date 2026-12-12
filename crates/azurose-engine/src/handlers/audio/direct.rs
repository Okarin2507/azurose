//! Direct ALSA mode: card reservation, PipeWire bridge, switching in and out.
//!
//! Port of `legacy/desktop-iced/src/controller/audio.rs:367-854`.
//!
//! TEMPORARY(WP3.3): ALSA/PipeWire are driven directly; the backend trait replaces them.

use std::time::{Duration, Instant};

use azurose_audio_linux::{
    AlsaDirect, AlsaMixer, BridgeEvent, DeviceReservation, HwGain, HwVolume, PipeWireBridge,
    ReservationError, cubic_db, sink_volume_for_card,
};
use tracing::{info, warn};

use super::device::{
    app_volume_after_direct, initial_sink_stage, pinned_default_file, read_pinned_default,
};
use super::output::LEAVE_DIRECT_SETTLE;
use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::NoticeKind;

impl Coordinator {
    /// Acquires `device` exclusively (preserving any previously active direct card if the new
    /// reservation is refused) and moves mpv onto it when `switch_live_mpv` is set.
    ///
    /// Order matters for what other programs hear: the bridge sink is created and pinned as the
    /// system default BEFORE the card is taken from PipeWire, so notifications never fall back to
    /// the DAC (or another sink) while the switch is in progress.
    pub(crate) async fn enter_direct_mode(
        &mut self,
        device: &str,
        switch_live_mpv: bool,
        persist_setting: bool,
    ) -> bool {
        let Some(card) = AlsaDirect::card_of(device) else {
            warn!(
                device,
                "Could not resolve ALSA card index for direct device"
            );
            self.notice(NoticeKind::Warn, "Direct output · device not found");
            self.emit_direct_status();
            return false;
        };
        if self.direct_card == Some(card) {
            if switch_live_mpv {
                self.mpv.set_audio_device(device);
            }
            if persist_setting && self.settings.audio_device != device {
                self.settings.audio_device = device.to_owned();
                self.save_settings_async();
                self.emit(EventKind::Settings(event::settings::Event::Saved(
                    Box::new(self.settings.clone()),
                )));
            }
            self.emit_direct_status();
            return true;
        }

        let desc = tokio::task::spawn_blocking({
            let dev = device.to_owned();
            move || {
                AlsaDirect::list_devices()
                    .into_iter()
                    .find(|d| d.name == dev)
                    .map(|d| d.description)
            }
        })
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| format!("ALSA Card {card}"));

        // The level PipeWire's sink currently puts on this DAC is the "system stage" of the
        // volume. Read it while PipeWire still owns the card (the mixer does not need the PCM),
        // so direct mode starts exactly as loud as shared mode was.
        const SINK_QUERY_TIMEOUT: Duration = Duration::from_millis(400);
        const UNKNOWN_SINK_STAGE: f64 = 0.5;
        let (control, has_db, sink_vol, sink_muted) = tokio::task::spawn_blocking(move || {
            let control = AlsaMixer::find_control(card);
            let (hw, hw_muted) = match control.as_deref() {
                Some(ctrl) => (
                    AlsaMixer::read_volume(card, ctrl),
                    AlsaMixer::read_muted(card, ctrl),
                ),
                None => (None, None),
            };
            let has_db = matches!(hw, Some(HwVolume::Db { .. }));
            let pw = sink_volume_for_card(card, SINK_QUERY_TIMEOUT);
            let vol = initial_sink_stage(pw.map(|p| p.volume), hw.map(|h| h.as_level()));
            let muted = pw.is_some_and(|p| p.muted) || hw_muted.unwrap_or(false);
            (control, has_db, vol, muted)
        })
        .await
        .unwrap_or((None, false, UNKNOWN_SINK_STAGE, false));

        self.crossfade
            .cancel(&self.mpv, self.shared_vol, self.shared_muted);
        self.crossfade.shutdown_async().await;
        let was_playing = switch_live_mpv && self.is_playing;
        if switch_live_mpv {
            if was_playing {
                self.mpv.set_paused(true);
            }
            // Detach mpv from the shared sink (or previous direct card) before disabling
            // ReplayGain/EQ and raising mpv's internal volume to 100%.
            self.mpv.set_audio_device("null");
        }

        let switching_dac = self.direct_card.is_some();
        let want_bridge =
            self.settings.direct_volume_bridge == azurose_core::DirectVolumeBridge::VirtualSink;
        // Switching DAC to DAC keeps the old bridge (same node name) until the old card is gone.
        let mut new_bridge = if want_bridge && !switching_dac {
            self.connect_pw_bridge(&desc, sink_vol, sink_muted).await
        } else {
            None
        };

        let new_reservation = match DeviceReservation::acquire(card, &desc).await {
            Ok(res) => Some(res),
            Err(ReservationError::NoBus(err)) => {
                warn!(card, error = %err, "No session bus for ReserveDevice1; trying the card anyway");
                None
            }
            Err(err) => {
                warn!(card, error = %err, "Could not reserve the card");
                if let Some((bridge, _rx)) = new_bridge.take() {
                    self.pw_early_events.clear();
                    self.shutdown_pw_bridge(bridge).await;
                }
                if switch_live_mpv {
                    let back = self.mpv_device();
                    self.mpv.set_audio_device(&back);
                    if was_playing {
                        self.mpv.set_paused(false);
                    }
                }
                let who = match &err {
                    ReservationError::Refused { holder: Some(h) } => h.clone(),
                    _ => "another program".to_owned(),
                };
                self.notice(
                    NoticeKind::Warn,
                    format!("Direct output · card in use by {who}"),
                );
                self.emit_direct_status();
                return false;
            }
        };

        if switching_dac {
            self.teardown_direct_resources().await;
        }
        self.reservation = new_reservation;

        if let Err(holders) = Self::wait_for_card_free(device).await {
            warn!(
                card,
                ?holders,
                "Card still open by another program after the reservation"
            );
        }

        self.direct_card = Some(card);
        self.direct_control = control.clone();
        self.direct_control_has_db = has_db;
        self.direct_sink_vol = sink_vol;
        self.direct_sink_muted = sink_muted;
        self.direct_hw_baseline = None;
        self.output_override = None;
        self.last_hw_params = None;
        self.output_retries = 0;

        if persist_setting {
            self.settings.audio_device = device.to_owned();
            self.save_settings_async();
            self.emit(EventKind::Settings(event::settings::Event::Saved(
                Box::new(self.settings.clone()),
            )));
        }

        // The app volume keeps its meaning (same cubic curve as mpv in shared mode); ReplayGain
        // moves from mpv onto the DAC's own control, so the samples stay untouched.
        self.current_vol = self.shared_vol;
        self.current_muted = self.shared_muted;
        self.direct_rg_db = self.direct_rg_for_current().await;
        self.push_direct_gain();
        self.push_direct_mute();
        self.hw_writer.flush().await;

        self.apply_mpv_filters_and_gain();
        self.mpv.set_volume(1.0);
        self.mpv.set_mute(control.is_none() && self.current_muted);
        if switch_live_mpv {
            self.mpv.set_audio_device(device);
            if was_playing {
                self.mpv.set_paused(false);
            }
        }

        if switching_dac && want_bridge {
            new_bridge = self.connect_pw_bridge(&desc, sink_vol, sink_muted).await;
        }
        self.install_pw_bridge(new_bridge);
        self.replay_early_bridge_events().await;

        self.sync_mpv_next();
        self.emit_volume();
        self.emit_direct_status();
        self.sync_mpris().await;
        true
    }

    async fn connect_pw_bridge(
        &mut self,
        desc: &str,
        sink_vol: f64,
        sink_muted: bool,
    ) -> Option<(
        PipeWireBridge,
        tokio::sync::mpsc::UnboundedReceiver<BridgeEvent>,
    )> {
        let label = format!("{desc} (Direct)");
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
                        BridgeEvent::Ready { node_id, .. } => {
                            self.pw_bridge_node_id = Some(node_id)
                        }
                        BridgeEvent::DefaultSinkPinned { previous } => {
                            self.record_pinned_default(previous).await;
                        }
                        // Applied once the bridge is installed and the direct state is set.
                        other => self.pw_early_events.push(other),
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

    fn install_pw_bridge(
        &mut self,
        bridge: Option<(
            PipeWireBridge,
            tokio::sync::mpsc::UnboundedReceiver<BridgeEvent>,
        )>,
    ) {
        match bridge {
            Some((bridge, rx)) => {
                self.pw_bridge = Some(bridge);
                self.pw_rx = Some(rx);
            }
            None => {
                self.pw_bridge = None;
                self.pw_rx = None;
                self.pw_bridge_node_id = None;
                self.pw_early_events.clear();
            }
        }
    }

    /// Replays bridge events that arrived while `connect_pw_bridge` was still settling.
    async fn replay_early_bridge_events(&mut self) {
        for evt in std::mem::take(&mut self.pw_early_events) {
            Box::pin(self.handle_pw_bridge_event(evt)).await;
        }
    }

    /// Starts the bridge for an already active direct card (setting switched to VirtualSink).
    pub(crate) async fn start_pw_bridge(&mut self, desc: &str) {
        let bridge = self
            .connect_pw_bridge(desc, self.direct_sink_vol, self.direct_sink_muted)
            .await;
        self.install_pw_bridge(bridge);
        self.replay_early_bridge_events().await;
    }

    /// Shuts a bridge down (it restores the user's default sink first) and drops the recovery file
    /// only when the bridge thread exited cleanly (so a timed-out restore can still recover next start).
    async fn shutdown_pw_bridge(&mut self, mut bridge: PipeWireBridge) {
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

    pub(crate) async fn stop_pw_bridge(&mut self) {
        self.pw_rx = None;
        self.pw_bridge_node_id = None;
        if let Some(bridge) = self.pw_bridge.take() {
            self.shutdown_pw_bridge(bridge).await;
        }
    }

    /// Restores a default sink left pinned to the bridge by a session that crashed.
    pub(crate) async fn recover_pinned_default_sink(&mut self) {
        let _ = tokio::task::spawn_blocking(|| {
            let path = pinned_default_file();
            let previous = read_pinned_default(&path)?;
            match azurose_audio_linux::restore_default_sink(previous) {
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

    /// Hands the DAC back to PipeWire: the hardware control goes back to the system stage alone
    /// (what PipeWire's sink expects) and the reservation is released. The bridge stays up.
    async fn release_direct_card(&mut self) {
        if let (Some(card), Some(ctrl)) = (self.direct_card, self.direct_control.clone()) {
            let gain = HwGain::new(self.direct_sink_vol, cubic_db(self.direct_sink_vol));
            self.hw_writer.push_gain(card, ctrl.clone(), gain);
            self.hw_writer
                .push_mute(card, ctrl, self.direct_sink_muted, gain);
            self.hw_writer.flush_timeout(Duration::from_secs(1)).await;
        }
        if let Some(res) = self.reservation.take() {
            let _ = tokio::time::timeout(Duration::from_secs(1), res.release()).await;
        }
        self.direct_card = None;
        self.direct_control = None;
        self.direct_rg_db = 0.0;
        self.direct_hw_baseline = None;
        self.last_hw_params = None;
        self.volume_lock_told = false;
    }

    pub(crate) async fn teardown_direct_resources(&mut self) {
        self.release_direct_card().await;
        self.stop_pw_bridge().await;
    }

    pub(crate) async fn switch_output_device(&mut self, device: String) {
        if AlsaDirect::is_direct(&device) {
            let usb = tokio::task::spawn_blocking({
                let dev = device.clone();
                move || AlsaDirect::card_of(&dev).is_some_and(AlsaDirect::is_usb_card)
            })
            .await
            .unwrap_or(false);
            if !usb {
                self.notice(
                    NoticeKind::Warn,
                    "Direct output · only USB DACs can be opened directly",
                );
                self.emit_direct_status();
                return;
            }
            if !self.enter_direct_mode(&device, true, true).await {
                self.emit(EventKind::Settings(event::settings::Event::Saved(
                    Box::new(self.settings.clone()),
                )));
                self.emit_direct_status();
                return;
            }
            self.last_sample_alteration = self.mpv.get_sample_alteration().await;
            self.emit_direct_status();
            return;
        }

        let was_direct = self.direct_card.is_some() || self.reservation.is_some();
        self.settings.audio_device = device.clone();
        self.save_settings_async();
        self.emit(EventKind::Settings(event::settings::Event::Saved(
            Box::new(self.settings.clone()),
        )));
        self.output_override = None;
        self.output_retries = 0;
        self.current_vol = self.shared_vol;
        self.current_muted = self.shared_muted;
        self.last_sample_alteration = None;

        if was_direct {
            let was_playing = self.is_playing;
            if was_playing {
                self.mpv.set_paused(true);
            }
            // Drop the `hw:` handle and release reservation so PipeWire can reclaim the card.
            // The bridge keeps the system default while PipeWire brings the DAC's sink back, so
            // nothing plays on the DAC before its own volume is in place.
            self.mpv.set_audio_device("null");
            let card = self.direct_card;
            let ctrl = self.direct_control.clone();
            let sink_in_direct = self.direct_sink_vol;
            let sink_muted_in_direct = self.direct_sink_muted;
            self.release_direct_card().await;
            self.apply_mpv_filters_and_gain();
            self.emit_direct_status();
            tokio::time::sleep(LEAVE_DIRECT_SETTLE).await;

            // PipeWire's own volume for the DAC's sink once it is back; the hardware reading is
            // only a fallback because PipeWire may not have re-applied it yet.
            let restored = match card {
                Some(card) => tokio::task::spawn_blocking(move || {
                    // The sink may first report the level just left on the hardware before
                    // WirePlumber restores its saved route volume: wait for two readings to agree.
                    const SINK_QUERY_TIMEOUT: Duration = Duration::from_millis(400);
                    const SINK_RETURN_WAIT: Duration = Duration::from_millis(2000);
                    let started = Instant::now();
                    let mut last: Option<f64> = None;
                    loop {
                        if let Some(v) = sink_volume_for_card(card, SINK_QUERY_TIMEOUT) {
                            if last.is_some_and(|l| (l - v.volume).abs() < 0.002) {
                                return Some(v.volume);
                            }
                            last = Some(v.volume);
                        }
                        if started.elapsed() >= SINK_RETURN_WAIT {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(250));
                    }
                    if last.is_some() {
                        return last;
                    }
                    ctrl.as_deref()
                        .and_then(|c| AlsaMixer::read_volume(card, c))
                        .map(|hw| hw.as_level())
                })
                .await
                .ok()
                .flatten(),
                None => None,
            };
            let app = app_volume_after_direct(self.shared_vol, sink_in_direct, restored);
            if (app - self.shared_vol).abs() > f64::EPSILON {
                info!(
                    from = self.shared_vol,
                    to = app,
                    "Lowering the app volume: the system volume was lower in direct mode"
                );
                self.shared_vol = app;
                self.current_vol = app;
                self.settings.volume = app;
                self.settings_dirty_since = Some(Instant::now());
            }
            if sink_muted_in_direct {
                // PipeWire restores its own (unmuted) state; keep the music muted.
                self.shared_muted = true;
                self.current_muted = true;
            }
            self.stop_pw_bridge().await;

            self.mpv.set_volume(self.shared_vol);
            self.mpv.set_mute(self.shared_muted);
            self.mpv.set_audio_device(&device);
            self.mpv.reload_audio();
            if was_playing {
                self.mpv.set_paused(false);
            }
        } else {
            self.mpv.set_audio_device(&device);
            self.mpv.set_volume(self.shared_vol);
            self.mpv.set_mute(self.shared_muted);
            self.apply_mpv_filters_and_gain();
        }
        self.sync_mpv_next();
        self.emit_volume();
        self.sync_mpris().await;
        self.emit_direct_status();
    }
}
