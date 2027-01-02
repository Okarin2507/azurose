//! Direct output on platforms without ALSA: everything is unavailable, and the engine reports
//! Direct mode as unsupported instead of failing at runtime.

use azurose_core::backend::{
    BitPerfectKind, BitPerfectReason, BitPerfectStatus, OutputError, OutputRequest, OutputStatus,
    ReplayGainMode,
    VolumeApply,
};
use azurose_core::replaygain::ReplayGainTags;

use crate::mpv_engine::{AudioPath, MpvEngine};

/// No bridge exists off Linux; the worker still has one receiver slot to keep the select loop
/// platform-independent.
#[derive(Debug)]
pub(super) enum BridgeEvent {
    /// Only constructed when the worker's receiver closes; the empty stub ignores it.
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

/// A Direct output that never opens.
pub(super) struct DirectOutput;

impl DirectOutput {
    pub(super) fn new() -> Self {
        Self
    }

    pub(super) fn is_active(&self) -> bool {
        false
    }

    pub(super) fn has_bridge(&self) -> bool {
        false
    }

    pub(super) fn alteration(&self) -> Option<String> {
        None
    }

    /// Coded bit-perfect reasons (GAP-E8); the stub never alters samples, so always empty.
    pub(super) fn bit_perfect_reasons(&self) -> Vec<BitPerfectReason> {
        Vec::new()
    }

    pub(super) fn device(&self) -> Option<&str> {
        None
    }

    pub(super) fn needs_tags(&self) -> bool {
        false
    }

    pub(super) fn set_item_gain(&mut self, _gain: Option<ReplayGainTags>) {}

    pub(super) fn set_replay_gain(&mut self, _mode: ReplayGainMode) {}

    pub(super) fn refresh_gain(&self) {}

    pub(super) fn set_app_volume(&mut self, _app_volume: f64, _muted: bool) -> VolumeApply {
        VolumeApply::Applied
    }

    pub(super) fn sync_engine_mute(&self, _engine: &MpvEngine) {}

    pub(super) fn set_app_mute(&mut self, _muted: bool, _engine: &MpvEngine) {}

    pub(super) async fn enter(
        &mut self,
        _engine: &mut MpvEngine,
        _device: &str,
        _request: &OutputRequest,
        _rg_mode: ReplayGainMode,
        _gain: Option<ReplayGainTags>,
    ) -> Result<Option<BridgeRx>, OutputError> {
        Err(OutputError::Unsupported("Direct ALSA output is Linux-only"))
    }

    pub(super) async fn leave(
        &mut self,
        _engine: &mut MpvEngine,
        _device: &str,
        _live: bool,
        _playing: bool,
    ) -> LeaveResult {
        LeaveResult {
            volume: None,
            muted: None,
        }
    }

    pub(super) async fn teardown(&mut self, _engine: &mut MpvEngine) {}

    /// Only the Linux backend can have a bridge to restart.
    #[allow(dead_code)]
    pub(super) async fn restart_bridge(&mut self, _enabled: bool) -> Option<BridgeRx> {
        None
    }

    pub(super) async fn recover_pinned(&self) {}

    pub(super) fn status(
        &self,
        path: &AudioPath,
        _track_bits: i32,
        _rg_mode: ReplayGainMode,
        _is_stream: bool,
    ) -> OutputStatus {
        OutputStatus {
            direct_active: false,
            bit_perfect: BitPerfectStatus::new(BitPerfectKind::Unknown, String::new()),
            volume_hint: String::new(),
            mixer_control: None,
            bridge_node_id: None,
            audio_path: path.clone(),
        }
    }

    pub(super) fn inactive_status(&self) -> BitPerfectStatus {
        BitPerfectStatus::with_reasons(
            BitPerfectKind::Inactive,
            "Direct output is not supported on this platform.",
            vec![BitPerfectReason::HardwareUnavailable],
        )
    }

    pub(super) fn on_bridge_event(&mut self, _evt: BridgeEvent) -> BridgeOutcome {
        BridgeOutcome::default()
    }

    pub(super) async fn refresh(&mut self, _engine: &MpvEngine) {}

    pub(super) async fn tick(
        &mut self,
        _engine: &MpvEngine,
        _app_volume: f64,
        _app_muted: bool,
    ) -> (bool, Option<bool>) {
        (false, None)
    }
}

pub(super) fn accepts_output_id(_id: &azurose_core::backend::OutputId) -> Option<&str> {
    None
}

pub(super) async fn list_direct_devices() -> Vec<(String, String)> {
    Vec::new()
}

pub(super) fn saved_device_replacement(_saved: &str) -> Option<String> {
    None
}

pub(super) fn pcm_holders(_device: &str) -> Vec<String> {
    Vec::new()
}

pub(super) async fn wait_for_card_free(_device: &str) -> Result<(), Vec<String>> {
    Ok(())
}
