//! Pure conversions between engine settings and the backend contract.
//!
//! Ported from the free functions in `legacy/desktop-iced/src/controller/audio.rs:36-222`.

use azurose_core::{AppSettings, DirectVolumeBridge, PeqProfile};
use crate::backend::{
    AudioFormatInfo, AudioPathInfo, BitPerfectKind as BackendBitPerfectKind, DspChain, OutputId,
    OutputInfo, OutputMode, OutputRequest, OutputStatus, PeqBandSpec, PeqChain, ReplayGainMode,
};

use crate::protocol::types::{
    AudioFormat as ProtocolAudioFormat, AudioPath as ProtocolAudioPath,
    BitPerfectKind as ProtocolBitPerfectKind, BitPerfectReason, DeviceOption, DirectStatus,
};

/// Builds the enabled PEQ curve the backend should apply.
pub(crate) fn peq_chain(profile: &PeqProfile, sample_rate_hz: Option<i32>) -> PeqChain {
    PeqChain {
        preamp_db: profile.effective_preamp_db(),
        bands: profile
            .bands
            .iter()
            .map(|b| PeqBandSpec {
                enabled: b.enabled,
                filter_type: b.filter_type,
                freq: b.freq,
                gain: b.gain,
                q: b.q,
            })
            .collect(),
        sample_rate_hz,
    }
}

/// The full DSP chain for the current settings and sample rate.
pub(crate) fn dsp_chain(
    settings: &AppSettings,
    sample_rate_hz: Option<i32>,
    live: bool,
) -> DspChain {
    DspChain {
        peq: settings
            .eq_enabled
            .then(|| peq_chain(&settings.peq_profile, sample_rate_hz)),
        replay_gain: ReplayGainMode::from_setting(&settings.replay_gain),
        live,
    }
}

/// The output request for a settings device string.
pub(crate) fn output_request(
    settings: &AppSettings,
    id: OutputId,
    live: bool,
    playing: bool,
    volume: f64,
    muted: bool,
) -> OutputRequest {
    let mode = if id.is_direct() {
        OutputMode::Direct
    } else {
        OutputMode::Shared
    };
    OutputRequest {
        id,
        mode,
        live,
        playing,
        volume,
        muted,
        follow_system_volume: settings.direct_volume_bridge == DirectVolumeBridge::VirtualSink,
    }
}

/// The output menu entry as the protocol exposes it.
pub(crate) fn device_option(info: &OutputInfo) -> DeviceOption {
    DeviceOption {
        id: info.id.clone(),
        label: info.label.clone(),
        is_direct: info.is_direct,
    }
}

/// The backend status as the output chip expects it.
pub(crate) fn direct_status(settings: &AppSettings, status: &OutputStatus) -> DirectStatus {
    // A saved Direct device that could not be opened (or was released) still tells the user why
    // they hear music through the system mixer; the backend's own status says nothing then.
    let (bit_perfect_kind, bit_perfect_status, bit_perfect_reasons) =
        if !status.direct_active && OutputId::from_setting(&settings.audio_device).is_direct() {
            // The desktop wording names PipeWire (the shared sink Direct ALSA falls back to);
            // a backend-declared direct id (Android `usb-direct`) falls back to the system
            // output, which has no platform name worth printing.
            let text = match OutputId::from_setting(&settings.audio_device) {
                OutputId::DirectAlsa(_) => "Not active. Playing through PipeWire.",
                _ => "Not active. Playing through the system output.",
            };
            (
                ProtocolBitPerfectKind::Inactive,
                text.to_owned(),
                vec![BitPerfectReason::SharedOutput],
            )
        } else {
            (
                map_bit_perfect(status.bit_perfect.kind),
                status.bit_perfect.text.clone(),
                status
                    .bit_perfect
                    .reasons
                    .iter()
                    .map(|reason| BitPerfectReason::from_backend(*reason))
                    .collect(),
            )
        };
    DirectStatus {
        audio_device: settings.audio_device.clone(),
        bit_perfect_status,
        bit_perfect_kind,
        bit_perfect_reasons,
        direct_active: status.direct_active,
        direct_volume_hint: status.volume_hint.clone(),
        audio_path: protocol_audio_path(&status.audio_path),
        pw_bridge_node_id: status.bridge_node_id,
        direct_mixer_control: status.mixer_control.clone(),
    }
}

fn protocol_audio_path(path: &AudioPathInfo) -> ProtocolAudioPath {
    fn format(f: &AudioFormatInfo) -> ProtocolAudioFormat {
        ProtocolAudioFormat {
            format: f.format.clone(),
            rate: f.rate,
            channels: f.channels,
        }
    }
    ProtocolAudioPath {
        input: path.input.as_ref().map(format),
        output: path.output.as_ref().map(format),
    }
}

fn map_bit_perfect(kind: BackendBitPerfectKind) -> ProtocolBitPerfectKind {
    match kind {
        BackendBitPerfectKind::Unknown => ProtocolBitPerfectKind::Unknown,
        BackendBitPerfectKind::Perfect => ProtocolBitPerfectKind::Perfect,
        BackendBitPerfectKind::Direct => ProtocolBitPerfectKind::Direct,
        BackendBitPerfectKind::NotPerfect => ProtocolBitPerfectKind::NotPerfect,
        BackendBitPerfectKind::Inactive => ProtocolBitPerfectKind::Inactive,
    }
}

pub(crate) fn direct_failure_message(holders: &[String]) -> String {
    if holders.is_empty() {
        "Direct output · the card could not be opened. Press play to retry".to_owned()
    } else {
        format!(
            "Direct output · card busy: in use by {}. Press play to retry",
            holders.join(", ")
        )
    }
}

#[cfg(test)]
mod tests;
