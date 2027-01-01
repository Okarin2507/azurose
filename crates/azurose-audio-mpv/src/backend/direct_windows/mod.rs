//! Direct WASAPI Exclusive output on Windows: exclusive endpoint session via libmpv
//! (`ao=wasapi`, `audio-exclusive=yes`), optional `IAudioEndpointVolume` hardware volume/mute,
//! and bit-perfect status evaluation.

mod com;

use std::time::Duration;

use azurose_core::backend::{
    BitPerfectKind, BitPerfectReason, BitPerfectStatus, OutputError, OutputId, OutputRequest,
    OutputStatus, ReplayGainMode, VolumeApply, WASAPI_EXCLUSIVE_OUTPUT_PREFIX,
};
use azurose_core::replaygain::ReplayGainTags;
use tracing::{info, warn};

use self::com::{EndpointHwWriter, enumerate_wasapi_endpoints, inspect_endpoint};
use super::wasapi::{
    base_db_after_external_change, evaluate_wasapi_bit_perfect, target_endpoint_db,
    wasapi_reasons_for_alteration,
};
use crate::mpv_engine::{AudioPath, MpvEngine};

const HW_WRITE_WINDOW: Duration = Duration::from_millis(500);

/// Windows has no PipeWire volume bridge; kept as a channel type for the shared worker loop.
#[derive(Debug)]
pub(super) enum BridgeEvent {
    #[allow(dead_code)]
    Disconnected(String),
}

pub(super) type BridgeRx = tokio::sync::mpsc::UnboundedReceiver<BridgeEvent>;

#[derive(Debug, Default)]
pub(super) struct BridgeOutcome {
    pub(super) status_changed: bool,
    pub(super) app_muted: Option<bool>,
}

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

/// Active WASAPI Exclusive output state.
pub(super) struct DirectOutput {
    device: Option<String>,
    endpoint_id: Option<String>,
    has_hw_volume: bool,
    has_hw_mute: bool,
    min_db: f64,
    max_db: f64,
    saved_db: Option<f64>,
    saved_muted: Option<bool>,
    base_db: f64,
    app_volume: f64,
    app_muted: bool,
    rg_mode: ReplayGainMode,
    rg_db: f64,
    current_gain: Option<ReplayGainTags>,
    hw_baseline: Option<(u64, Option<f64>, Option<bool>)>,
    hw_writer: EndpointHwWriter,
    alteration: Option<String>,
}

impl DirectOutput {
    pub(super) fn new() -> Self {
        Self {
            device: None,
            endpoint_id: None,
            has_hw_volume: false,
            has_hw_mute: false,
            min_db: -60.0,
            max_db: 0.0,
            saved_db: None,
            saved_muted: None,
            base_db: 0.0,
            app_volume: 1.0,
            app_muted: false,
            rg_mode: ReplayGainMode::Off,
            rg_db: 0.0,
            current_gain: None,
            hw_baseline: None,
            hw_writer: EndpointHwWriter::new(),
            alteration: None,
        }
    }

    pub(super) fn is_active(&self) -> bool {
        self.endpoint_id.is_some()
    }

    pub(super) fn has_bridge(&self) -> bool {
        false
    }

    pub(super) fn alteration(&self) -> Option<String> {
        self.alteration.clone()
    }

    pub(super) fn bit_perfect_reasons(&self) -> Vec<BitPerfectReason> {
        match &self.alteration {
            Some(altered) => wasapi_reasons_for_alteration(altered),
            None => Vec::new(),
        }
    }

    pub(super) fn device(&self) -> Option<&str> {
        self.device.as_deref()
    }

    pub(super) fn needs_tags(&self) -> bool {
        self.is_active() && self.has_hw_volume && self.min_db < self.max_db
    }

    pub(super) fn set_item_gain(&mut self, gain: Option<ReplayGainTags>) {
        self.current_gain = gain;
        self.rg_db = self.rg_mode.gain_db(gain);
    }

    pub(super) fn set_replay_gain(&mut self, mode: ReplayGainMode) {
        self.rg_mode = mode;
        self.rg_db = mode.gain_db(self.current_gain);
        self.refresh_gain();
    }

    fn target_db(&self) -> f64 {
        target_endpoint_db(
            self.base_db,
            self.app_volume,
            self.rg_db,
            self.min_db,
            self.max_db,
        )
    }

    /// Downgrades hardware volume/mute capabilities if the background writer observed driver errors.
    ///
    /// Hardware mute is only downgraded when `engine` is available so mpv can immediately take over
    /// the muted state; `set_app_volume` passes `None` and leaves mute fallback for `tick()` /
    /// `set_app_mute()` / `enter()`.
    fn reconcile_hw_failures(&mut self, engine: Option<&MpvEngine>) -> bool {
        let mut changed = false;
        if self.has_hw_volume && self.hw_writer.vol_failed() {
            warn!("Disabling WASAPI hardware volume control after endpoint write failure");
            self.has_hw_volume = false;
            changed = true;
        }
        if let Some(engine) = engine
            && self.has_hw_mute
            && self.hw_writer.mute_failed()
        {
            warn!("Disabling WASAPI hardware mute control after endpoint write failure");
            self.has_hw_mute = false;
            engine.set_mute(self.app_muted);
            changed = true;
        }
        changed
    }

    pub(super) fn refresh_gain(&self) {
        if self.is_active() && self.has_hw_volume && !self.app_muted {
            self.hw_writer.push_db(self.target_db());
        }
    }

    pub(super) fn set_app_volume(&mut self, app_volume: f64, muted: bool) -> VolumeApply {
        self.reconcile_hw_failures(None);
        self.app_muted = muted;
        if self.has_hw_volume {
            self.app_volume = app_volume.clamp(0.0, 1.0);
            self.refresh_gain();
            VolumeApply::Applied
        } else {
            VolumeApply::Locked
        }
    }

    pub(super) fn sync_engine_mute(&self, engine: &MpvEngine) {
        if self.is_active() && !self.has_hw_mute {
            engine.set_mute(self.app_muted);
        }
    }

    pub(super) fn set_app_mute(&mut self, muted: bool, engine: &MpvEngine) {
        self.app_muted = muted;
        self.reconcile_hw_failures(Some(engine));
        if !self.is_active() {
            return;
        }
        if self.has_hw_mute {
            if !muted && self.has_hw_volume {
                self.hw_writer.push_db(self.target_db());
            }
            self.hw_writer.push_mute(muted);
        } else {
            engine.set_mute(muted);
        }
    }

    async fn restore_endpoint(&mut self) {
        if self.is_active() {
            if self.has_hw_volume
                && let Some(db) = self.saved_db
            {
                self.hw_writer.push_db(db);
            }
            if self.has_hw_mute
                && let Some(muted) = self.saved_muted
            {
                self.hw_writer.push_mute(muted);
            }
            self.hw_writer.flush_timeout(Duration::from_secs(1)).await;
        }
        self.hw_writer.set_endpoint(None);
        self.device = None;
        self.endpoint_id = None;
        self.has_hw_volume = false;
        self.has_hw_mute = false;
        self.saved_db = None;
        self.saved_muted = None;
        self.rg_db = 0.0;
        self.hw_baseline = None;
        self.alteration = None;
    }

    pub(super) async fn enter(
        &mut self,
        engine: &mut MpvEngine,
        device: &str,
        request: &OutputRequest,
        rg_mode: ReplayGainMode,
        gain: Option<ReplayGainTags>,
    ) -> Result<Option<BridgeRx>, OutputError> {
        let Some(endpoint_id) = device
            .strip_prefix(WASAPI_EXCLUSIVE_OUTPUT_PREFIX)
            .filter(|id| !id.is_empty())
        else {
            return Err(OutputError::UnknownDevice);
        };

        if self.endpoint_id.as_deref() == Some(endpoint_id) {
            self.app_volume = request.volume.clamp(0.0, 1.0);
            self.app_muted = request.muted;
            self.rg_mode = rg_mode;
            self.current_gain = gain;
            self.rg_db = rg_mode.gain_db(gain);
            if self.has_hw_volume && !self.app_muted {
                self.hw_writer.push_db(self.target_db());
            }
            if self.has_hw_mute {
                self.hw_writer.push_mute(self.app_muted);
            }
            self.hw_writer.flush_timeout(Duration::from_secs(1)).await;
            self.reconcile_hw_failures(Some(engine));
            engine.set_mute(!self.has_hw_mute && self.app_muted);
            if request.live {
                engine.set_audio_device(device);
            }
            return Ok(None);
        }

        let ep_owned = endpoint_id.to_owned();
        let caps = tokio::task::spawn_blocking(move || inspect_endpoint(&ep_owned))
            .await
            .ok()
            .flatten()
            .ok_or(OutputError::UnknownDevice)?;

        if request.live && request.playing {
            engine.set_paused(true);
        }
        // Detach mpv before disabling DSP and setting software volume to 100%.
        engine.set_audio_device("null");

        if self.is_active() {
            self.restore_endpoint().await;
        }

        self.device = Some(device.to_owned());
        self.endpoint_id = Some(endpoint_id.to_owned());
        self.has_hw_volume = caps.has_hw_volume;
        self.has_hw_mute = caps.has_hw_mute;
        self.min_db = caps.min_db;
        self.max_db = caps.max_db;
        self.saved_db = caps.saved_db;
        self.saved_muted = caps.saved_muted;
        self.base_db = caps.saved_db.unwrap_or(0.0);
        self.app_volume = request.volume.clamp(0.0, 1.0);
        self.app_muted = request.muted;
        self.rg_mode = rg_mode;
        self.current_gain = gain;
        self.rg_db = rg_mode.gain_db(gain);
        self.hw_baseline = None;
        self.alteration = None;

        self.hw_writer.set_endpoint(Some(endpoint_id.to_owned()));
        if self.has_hw_volume && !self.app_muted {
            self.hw_writer.push_db(self.target_db());
        }
        if self.has_hw_mute {
            self.hw_writer.push_mute(self.app_muted);
        }
        self.hw_writer.flush_timeout(Duration::from_secs(1)).await;
        self.reconcile_hw_failures(Some(engine));

        engine.set_peq_filters(false, true, 0.0, &[], None);
        engine.set_replay_gain("no");
        engine.set_volume(1.0);
        engine.set_mute(!self.has_hw_mute && self.app_muted);
        if request.live {
            engine.set_audio_device(device);
            if request.playing {
                engine.set_paused(false);
            }
        }
        info!(
            endpoint = %caps.friendly_name,
            hw_volume = self.has_hw_volume,
            hw_mute = self.has_hw_mute,
            "Entered WASAPI Exclusive output"
        );
        Ok(None)
    }

    /// Releases the exclusive endpoint and restores its saved hardware volume/mute.
    ///
    /// Leaves mpv paused on `"null"` when `live`; `BackendWorker::select_output_impl` switches to
    /// the new shared device, restores PEQ/ReplayGain and app volume, then unpauses so no audio
    /// leaks at stale DSP or volume.
    pub(super) async fn leave(
        &mut self,
        engine: &mut MpvEngine,
        _device: &str,
        live: bool,
        playing: bool,
    ) -> LeaveResult {
        if !self.is_active() {
            return LeaveResult::unchanged();
        }
        if live {
            if playing {
                engine.set_paused(true);
            }
            engine.set_audio_device("null");
        }
        self.restore_endpoint().await;
        LeaveResult::unchanged()
    }

    pub(super) async fn teardown(&mut self, engine: &mut MpvEngine) {
        engine.set_audio_device("null");
        self.restore_endpoint().await;
    }

    #[allow(dead_code)]
    pub(super) async fn restart_bridge(&mut self, _enabled: bool) -> Option<BridgeRx> {
        None
    }

    pub(super) async fn recover_pinned(&self) {}

    pub(super) fn status(
        &self,
        path: &AudioPath,
        track_bits: i32,
        rg_mode: ReplayGainMode,
        is_stream: bool,
    ) -> OutputStatus {
        let active = self.is_active();
        let (bit_perfect, volume_hint) = if active {
            let status = if is_stream {
                BitPerfectStatus::with_reasons(
                    BitPerfectKind::Direct,
                    "Lossy stream · WASAPI Exclusive",
                    vec![BitPerfectReason::LossyCodec],
                )
            } else {
                evaluate_wasapi_bit_perfect(path, track_bits, self.alteration.as_deref())
            };
            (status, self.volume_hint(rg_mode))
        } else {
            (
                BitPerfectStatus::new(BitPerfectKind::Unknown, String::new()),
                String::new(),
            )
        };
        OutputStatus {
            direct_active: active,
            bit_perfect,
            volume_hint,
            mixer_control: self
                .has_hw_volume
                .then(|| "Hardware Endpoint Volume".to_owned()),
            bridge_node_id: None,
            audio_path: path.clone(),
        }
    }

    pub(super) fn inactive_status(&self) -> BitPerfectStatus {
        BitPerfectStatus::with_reasons(
            BitPerfectKind::Inactive,
            "Not active. Playing through WASAPI Shared.",
            vec![BitPerfectReason::SharedOutput],
        )
    }

    fn volume_hint(&self, rg_mode: ReplayGainMode) -> String {
        if !self.is_active() {
            return String::new();
        }
        if self.has_hw_volume {
            let rg = if rg_mode == ReplayGainMode::Off || self.min_db >= self.max_db {
                String::new()
            } else {
                format!(
                    " ReplayGain ({}) {:+.1} dB is applied in hardware too.",
                    rg_mode.as_setting(),
                    self.rg_db
                )
            };
            format!(
                "Volume drives the endpoint's hardware volume control (IAudioEndpointVolume); mpv stays at 100% without touching PCM samples.{rg}"
            )
        } else {
            "This endpoint exposes no hardware volume control: output stays at 100% with DSP bypassed. Use the DAC's own volume.".to_owned()
        }
    }

    pub(super) fn on_bridge_event(&mut self, _evt: BridgeEvent) -> BridgeOutcome {
        BridgeOutcome::default()
    }

    pub(super) async fn refresh(&mut self, engine: &MpvEngine) {
        if !self.is_active() || !engine.is_running() {
            return;
        }
        self.alteration = engine.get_sample_alteration().await;
    }

    pub(super) async fn tick(
        &mut self,
        engine: &MpvEngine,
        app_volume: f64,
        app_muted: bool,
    ) -> (bool, Option<bool>) {
        self.app_volume = app_volume;
        self.app_muted = app_muted;
        if !self.is_active() {
            return (false, None);
        }

        let mut status_changed = self.reconcile_hw_failures(Some(engine));
        let mut app_muted_change = None;

        if engine.is_running() {
            let next_alteration = engine.get_sample_alteration().await;
            if next_alteration != self.alteration {
                self.alteration = next_alteration;
                status_changed = true;
            }
        }

        if (self.has_hw_volume || self.has_hw_mute)
            && !self.hw_writer.recently_wrote(HW_WRITE_WINDOW)
        {
            let gen_before = self.hw_writer.write_generation();
            let (hw_db, hw_mute) = self.hw_writer.read_state().await;
            let gen_after = self.hw_writer.write_generation();

            if gen_before == gen_after && (hw_db.is_some() || hw_mute.is_some()) {
                if let Some((base_gen, base_db, base_mute)) = self.hw_baseline
                    && base_gen == gen_after
                {
                    if let (Some(prev), Some(now)) = (base_db, hw_db)
                        && self.has_hw_volume
                        && !self.app_muted
                        && let Some(shifted) = base_db_after_external_change(
                            self.base_db,
                            self.target_db(),
                            prev,
                            now,
                            self.min_db,
                            self.max_db,
                        )
                    {
                        self.base_db = shifted;
                        status_changed = true;
                    }
                    if let (Some(prev_m), Some(now_m)) = (base_mute, hw_mute)
                        && self.has_hw_mute
                        && prev_m != now_m
                    {
                        self.app_muted = now_m;
                        if !now_m && self.has_hw_volume {
                            // Re-apply the current target dB in case volume/RG changed while muted.
                            self.hw_writer.push_db(self.target_db());
                        }
                        app_muted_change = Some(now_m);
                        status_changed = true;
                    }
                }
                self.hw_baseline = Some((gen_after, hw_db, hw_mute));
            }
        }
        (status_changed, app_muted_change)
    }
}

/// Returns the device string if this `OutputId` is a Windows WASAPI Exclusive output.
pub(super) fn accepts_output_id(id: &OutputId) -> Option<&str> {
    match id {
        OutputId::Direct(device) if device.starts_with(WASAPI_EXCLUSIVE_OUTPUT_PREFIX) => {
            Some(device.as_str())
        }
        _ => None,
    }
}

/// Enumerates active Windows WASAPI render endpoints as `(wasapi-exclusive/<id>, friendly_name)`.
pub(super) async fn list_direct_devices() -> Vec<(String, String)> {
    tokio::task::spawn_blocking(enumerate_wasapi_endpoints)
        .await
        .unwrap_or_default()
}

pub(super) fn saved_device_replacement(saved: &str) -> Option<String> {
    // Reject non-Windows output ids carried over from a restored backup.
    if saved.starts_with(azurose_core::backend::DIRECT_OUTPUT_PREFIX)
        || saved.starts_with("pipewire/")
        || saved.starts_with("pulse/")
        || saved.starts_with("openal/")
        || saved.starts_with("sdl/")
        || saved.starts_with("coreaudio/")
        || saved == azurose_core::backend::USB_DIRECT_OUTPUT_ID
    {
        return Some("auto".to_owned());
    }
    None
}

pub(super) fn pcm_holders(_device: &str) -> Vec<String> {
    Vec::new()
}

pub(super) async fn wait_for_card_free(_device: &str) -> Result<(), Vec<String>> {
    Ok(())
}
