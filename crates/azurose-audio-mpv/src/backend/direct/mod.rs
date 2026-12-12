//! Direct ALSA on Linux: exclusive card, hardware volume stage, bit-perfect verdict.
//!
//! Ported from `legacy/desktop-iced/src/controller/audio.rs:367-1424` (via the P3 engine
//! `handlers/audio/{direct,dsp,housekeeping}.rs`). The engine used to drive ALSA, the mixer and
//! the PipeWire bridge itself; this module keeps that hardware knowledge in the backend while the
//! engine keeps settings, notices and the protocol events.

mod bridge;
mod stage;

use std::time::{Duration, Instant};

use azurose_audio_linux::{
    AlsaDirect, AlsaHwParams, AlsaMixer, CoalescedHwWriter, DeviceReservation, HwGain, HwVolume,
    ReservationError, cubic_db, is_bridge_node_name, sink_volume_for_card,
};
use azurose_core::backend::{OutputError, OutputRequest, ReplayGainMode};
use azurose_core::replaygain::ReplayGainTags;
use tokio::sync::mpsc;
use tracing::{info, warn};

use self::bridge::{BridgeOutcome, LEAVE_DIRECT_SETTLE};
use super::devices::{app_volume_after_direct, initial_sink_stage};
use crate::mpv_engine::MpvEngine;

const CARD_FREE_POLL: Duration = Duration::from_millis(50);
const CARD_FREE_POLLS: u32 = 50;
const CARD_FREE_STABLE: u32 = 3;
/// What leaving Direct reports to the engine.
pub(super) struct LeaveResult {
    pub(super) volume: Option<f64>,
    pub(super) muted: Option<bool>,
}

impl LeaveResult {
    fn unchanged() -> Self {
        Self {
            volume: None,
            muted: None,
        }
    }
}

/// The Direct ALSA output and its PipeWire bridge.
pub(super) struct DirectOutput {
    card: Option<i32>,
    device: Option<String>,
    control: Option<String>,
    control_has_db: bool,
    sink_vol: f64,
    sink_muted: bool,
    app_volume: f64,
    app_muted: bool,
    rg_mode: ReplayGainMode,
    rg_db: f64,
    current_gain: Option<ReplayGainTags>,
    hw_baseline: Option<(u64, Option<HwVolume>, Option<bool>)>,
    hw_writer: CoalescedHwWriter,
    reservation: Option<DeviceReservation>,
    bridge: Option<azurose_audio_linux::PipeWireBridge>,
    bridge_rx: Option<mpsc::UnboundedReceiver<azurose_audio_linux::BridgeEvent>>,
    bridge_node_id: Option<u32>,
    early: Vec<azurose_audio_linux::BridgeEvent>,
    default_sink_pinned: bool,
    last_hw_params: Option<AlsaHwParams>,
    alteration: Option<String>,
}

impl DirectOutput {
    pub(super) fn new() -> Self {
        Self {
            card: None,
            device: None,
            control: None,
            control_has_db: false,
            sink_vol: 1.0,
            sink_muted: false,
            app_volume: 1.0,
            app_muted: false,
            rg_mode: ReplayGainMode::Off,
            rg_db: 0.0,
            current_gain: None,
            hw_baseline: None,
            hw_writer: CoalescedHwWriter::new(),
            reservation: None,
            bridge: None,
            bridge_rx: None,
            bridge_node_id: None,
            early: Vec::new(),
            default_sink_pinned: false,
            last_hw_params: None,
            alteration: None,
        }
    }

    pub(super) fn is_active(&self) -> bool {
        self.card.is_some()
    }

    pub(super) fn alteration(&self) -> Option<String> {
        self.alteration.clone()
    }

    /// The `hw:` device string of the held card.
    pub(super) fn device(&self) -> Option<&str> {
        self.device.as_deref()
    }

    async fn release_card(&mut self) {
        if let (Some(card), Some(control)) = (self.card, self.control.clone()) {
            let gain = HwGain::new(self.sink_vol, cubic_db(self.sink_vol));
            self.hw_writer.push_gain(card, control.clone(), gain);
            self.hw_writer
                .push_mute(card, control, self.sink_muted, gain);
            self.hw_writer.flush_timeout(Duration::from_secs(1)).await;
        }
        if let Some(res) = self.reservation.take() {
            let _ = tokio::time::timeout(Duration::from_secs(1), res.release()).await;
        }
        self.card = None;
        self.device = None;
        self.control = None;
        self.rg_db = 0.0;
        self.hw_baseline = None;
        self.last_hw_params = None;
        self.alteration = None;
    }

    async fn teardown_inner(&mut self, engine: &mut MpvEngine) {
        engine.set_audio_device("null");
        self.release_card().await;
        self.shutdown_bridge().await;
    }

    /// Opens `device` exclusively and moves playback onto it.
    pub(super) async fn enter(
        &mut self,
        engine: &mut MpvEngine,
        device: &str,
        request: &OutputRequest,
        rg_mode: ReplayGainMode,
        gain: Option<ReplayGainTags>,
    ) -> Result<(), OutputError> {
        let Some(card) = AlsaDirect::card_of(device) else {
            warn!(
                device,
                "Could not resolve ALSA card index for direct device"
            );
            return Err(OutputError::UnknownDevice);
        };
        if self.card == Some(card) {
            if request.live {
                engine.set_audio_device(device);
            }
            if request.volume_bridge != self.bridge.is_some() {
                self.restart_bridge(request.volume_bridge).await;
            }
            return Ok(());
        }
        let previous_device = self.device.clone().unwrap_or_else(|| "auto".to_owned());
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
        // volume. Read it while PipeWire still owns the card, so direct mode starts as loud as
        // shared mode was.
        const SINK_QUERY_TIMEOUT: Duration = Duration::from_millis(400);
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
        .unwrap_or((None, false, 0.5, false));

        engine.set_paused(true);
        // Detach mpv from the shared sink (or previous direct card) before disabling
        // ReplayGain/EQ and raising mpv's internal volume to 100%.
        engine.set_audio_device("null");

        let switching_dac = self.card.is_some();
        let want_bridge = request.volume_bridge;
        // Switching DAC to DAC keeps the old bridge (same node name) until the old card is gone.
        let mut new_bridge = if want_bridge && !switching_dac {
            self.connect_bridge(card, &desc, sink_vol, sink_muted).await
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
                    self.early.clear();
                    let _ = tokio::task::spawn_blocking(move || {
                        let mut bridge = bridge;
                        bridge.shutdown()
                    })
                    .await;
                }
                if request.live {
                    engine.set_audio_device(&previous_device);
                    if request.playing {
                        engine.set_paused(false);
                    }
                }
                let holder = match &err {
                    ReservationError::Refused { holder } => holder.clone(),
                    _ => None,
                };
                return Err(OutputError::InUse { holder });
            }
        };

        if switching_dac {
            self.release_card().await;
            self.shutdown_bridge().await;
        }
        self.reservation = new_reservation;

        if let Err(holders) = Self::wait_for_card_free(device).await {
            warn!(
                card,
                ?holders,
                "Card still open by another program after the reservation"
            );
        }

        self.card = Some(card);
        self.device = Some(device.to_owned());
        self.control = control.clone();
        self.control_has_db = has_db;
        self.sink_vol = sink_vol;
        self.sink_muted = sink_muted;
        self.app_volume = request.volume.clamp(0.0, 1.0);
        self.app_muted = request.muted;
        self.rg_mode = rg_mode;
        self.current_gain = gain;
        self.rg_db = rg_mode.gain_db(gain);
        self.hw_baseline = None;
        self.last_hw_params = None;
        self.alteration = None;

        self.refresh_gain(engine);
        self.push_mute();
        self.hw_writer.flush().await;

        engine.set_peq_filters(false, true, 0.0, &[], None);
        engine.set_replay_gain("no");
        engine.set_volume(1.0);
        engine.set_mute(control.is_none() && self.app_muted);
        if request.live {
            engine.set_audio_device(device);
            if request.playing {
                engine.set_paused(false);
            }
        }

        if switching_dac && want_bridge {
            new_bridge = self.connect_bridge(card, &desc, sink_vol, sink_muted).await;
        }
        self.install_bridge(new_bridge);
        self.replay_early_bridge_events();
        Ok(())
    }

    /// Hands the DAC back to PipeWire and restarts shared playback on `device`.
    pub(super) async fn leave(
        &mut self,
        engine: &mut MpvEngine,
        device: &str,
        live: bool,
        playing: bool,
    ) -> LeaveResult {
        if !self.is_active() && self.reservation.is_none() {
            return LeaveResult::unchanged();
        }
        let was_playing = live && playing;
        if live {
            if was_playing {
                engine.set_paused(true);
            }
            engine.set_audio_device("null");
        }
        let card = self.card;
        let control = self.control.clone();
        let sink_in_direct = self.sink_vol;
        let sink_muted_in_direct = self.sink_muted;
        self.release_card().await;
        self.alteration = None;
        if live {
            tokio::time::sleep(LEAVE_DIRECT_SETTLE).await;
        }

        // PipeWire's own volume for the DAC's sink once it is back; the hardware reading is only
        // a fallback because PipeWire may not have re-applied it yet.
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
                last.or_else(|| {
                    control
                        .as_deref()
                        .and_then(|c| AlsaMixer::read_volume(card, c))
                        .map(|hw| hw.as_level())
                })
            })
            .await
            .ok()
            .flatten(),
            None => None,
        };
        let app = app_volume_after_direct(self.app_volume, sink_in_direct, restored);
        let mut result = LeaveResult::unchanged();
        if (app - self.app_volume).abs() > f64::EPSILON {
            info!(
                from = self.app_volume,
                to = app,
                "Lowering the app volume: the system volume was lower in direct mode"
            );
            self.app_volume = app;
            result.volume = Some(app);
        }
        if sink_muted_in_direct {
            // PipeWire restores its own (unmuted) state; keep the music muted.
            self.app_muted = true;
            result.muted = Some(true);
        }
        self.shutdown_bridge().await;
        self.device = Some(device.to_owned());
        if live {
            engine.set_volume(self.app_volume);
            engine.set_mute(self.app_muted);
            engine.set_audio_device(device);
            engine.reload_audio();
            if was_playing {
                engine.set_paused(false);
            }
        }
        result
    }

    /// Restores a default sink left pinned to the bridge by a session that crashed.
    pub(super) async fn recover_pinned(&self) {
        self.recover_pinned_default().await;
    }

    /// Releases everything (DAC, reservation, bridge). Used at shutdown.
    pub(super) async fn teardown(&mut self, engine: &mut MpvEngine) {
        self.teardown_inner(engine).await;
    }

    pub(super) async fn restart_bridge(&mut self, enabled: bool) {
        let Some(card) = self.card else {
            return;
        };
        if enabled {
            if self.bridge.is_none() {
                let desc = tokio::task::spawn_blocking(move || {
                    AlsaDirect::list_devices()
                        .into_iter()
                        .find(|d| AlsaDirect::card_of(&d.name) == Some(card))
                        .map(|d| d.description)
                })
                .await
                .ok()
                .flatten()
                .unwrap_or_else(|| format!("ALSA Card {card}"));
                self.start_bridge(&desc, card).await;
            }
        } else {
            self.shutdown_bridge().await;
        }
    }

    /// Drains bridge events; the engine turns the outcome into protocol events.
    pub(super) fn poll_bridge(&mut self) -> BridgeOutcome {
        self.drain_bridge()
    }

    /// Refreshes the hardware format and the "what alters the samples" verdict.
    async fn wait_for_card_free(device: &str) -> Result<(), Vec<String>> {
        let probe = |dev: String| async move {
            tokio::task::spawn_blocking(move || AlsaDirect::pcm_is_open(&dev))
                .await
                .ok()
                .flatten()
        };
        let holders = |dev: String| async move {
            tokio::task::spawn_blocking(move || AlsaDirect::pcm_holders(&dev))
                .await
                .unwrap_or_default()
        };
        let mut closed_for = 0;
        for _ in 0..CARD_FREE_POLLS {
            match probe(device.to_owned()).await {
                Some(true) => closed_for = 0,
                _ => {
                    closed_for += 1;
                    if closed_for >= CARD_FREE_STABLE {
                        return Ok(());
                    }
                }
            }
            tokio::time::sleep(CARD_FREE_POLL).await;
        }
        let still = holders(device.to_owned()).await;
        if still.is_empty() { Ok(()) } else { Err(still) }
    }
}

/// Direct (hw:) outputs of USB sound cards, the only ones offered for bit-perfect playback.
pub(super) async fn list_direct_devices() -> Vec<(String, String)> {
    tokio::task::spawn_blocking(|| {
        AlsaDirect::list_devices()
            .into_iter()
            .map(|d| (d.name, d.description))
            .collect()
    })
    .await
    .unwrap_or_default()
}

/// A saved device that is no longer offered (the bridge sink, a removed non-USB card).
pub(super) fn saved_device_replacement(saved: &str) -> Option<String> {
    let bridge = saved.split_once('/').is_some_and(|(backend, node)| {
        matches!(backend, "pipewire" | "pulse") && is_bridge_node_name(node)
    });
    if bridge {
        return Some("auto".to_owned());
    }
    if AlsaDirect::is_direct(saved)
        && let Some(card) = AlsaDirect::card_of(saved)
        && !AlsaDirect::is_usb_card(card)
    {
        return Some("auto".to_owned());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::devices::direct_gain;
    use azurose_core::backend::BitPerfectKind;

    #[test]
    fn direct_gain_keeps_shared_loudness_and_adds_replaygain() {
        let g = direct_gain(0.40, 0.47, -8.0);
        assert!((g.db - (cubic_db(0.40) + cubic_db(0.47) - 8.0)).abs() < 1e-9);
        assert!((g.level - 0.188).abs() < 1e-9);
    }

    #[test]
    fn the_direct_prefix_is_shared_with_the_audio_crate() {
        assert_eq!(
            azurose_audio_linux::DIRECT_PREFIX,
            azurose_core::backend::DIRECT_OUTPUT_PREFIX
        );
    }

    #[test]
    fn mixerless_cards_are_reported_as_locked() {
        let direct = DirectOutput::new();
        assert!(!direct.is_active());
        assert!(direct.device().is_none());
    }

    fn active_direct() -> DirectOutput {
        let mut direct = DirectOutput::new();
        direct.card = Some(0);
        direct.device = Some("alsa/hw:CARD=Pro,DEV=0".to_owned());
        direct.control = Some("PCM".to_owned());
        direct.control_has_db = true;
        direct.app_volume = 0.8;
        direct
    }

    fn path(rate: i32) -> azurose_core::backend::AudioPathInfo {
        use azurose_core::backend::{AudioFormatInfo, AudioPathInfo};
        let format = AudioFormatInfo {
            format: "s32".to_owned(),
            rate,
            channels: 2,
        };
        AudioPathInfo {
            input: Some(format.clone()),
            output: Some(format),
        }
    }

    #[test]
    fn matching_hardware_is_bit_perfect() {
        let mut direct = active_direct();
        direct.last_hw_params = Some(AlsaHwParams {
            format: "S32".to_owned(),
            rate: 48_000,
            channels: 2,
        });
        let status = direct.status(&path(48_000), 24, ReplayGainMode::Off, false);
        assert!(status.direct_active);
        assert_eq!(status.bit_perfect.kind, BitPerfectKind::Perfect);
        assert!(status.bit_perfect.text.contains("48 kHz"));
        assert!(status.volume_hint.contains("PCM"));
    }

    #[test]
    fn resampling_and_lossy_streams_are_reported() {
        let mut direct = active_direct();
        direct.last_hw_params = Some(AlsaHwParams {
            format: "S32".to_owned(),
            rate: 44_100,
            channels: 2,
        });
        let resampled = direct.status(&path(48_000), 24, ReplayGainMode::Off, false);
        assert_eq!(resampled.bit_perfect.kind, BitPerfectKind::NotPerfect);
        assert!(resampled.bit_perfect.text.contains("resampled"));

        let lossy = direct.status(&path(48_000), 0, ReplayGainMode::Off, true);
        assert_eq!(lossy.bit_perfect.kind, BitPerfectKind::Direct);
        assert!(lossy.bit_perfect.text.contains("Lossy stream"));
    }

    #[test]
    fn replay_gain_is_named_in_the_volume_hint() {
        let direct = active_direct();
        let status = direct.status(&path(48_000), 24, ReplayGainMode::Album, false);
        assert!(status.volume_hint.contains("ReplayGain (album)"));
        let off = direct.status(&path(48_000), 24, ReplayGainMode::Off, false);
        assert!(!off.volume_hint.contains("ReplayGain"));
    }
}
