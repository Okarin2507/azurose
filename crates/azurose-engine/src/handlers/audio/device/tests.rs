//! Pure conversion tests for the audio device/DSP helpers.

use azurose_core::backend::{
    AudioFormatInfo, AudioPathInfo, BitPerfectKind as BackendBitPerfectKind, BitPerfectStatus,
    OutputInfo, OutputStatus,
};
use azurose_core::{DirectVolumeBridge, PeqFilterType, PeqProfile};

use super::*;

fn profile() -> PeqProfile {
    PeqProfile {
        name: "TEST".to_owned(),
        preamp: -3.0,
        auto_preamp: false,
        bands: vec![
            azurose_core::PeqBand {
                enabled: true,
                filter_type: PeqFilterType::Pk,
                freq: 100.0,
                gain: 4.0,
                q: 1.41,
                extra: Default::default(),
            },
            azurose_core::PeqBand {
                enabled: false,
                filter_type: PeqFilterType::Hsq,
                freq: 10_000.0,
                gain: -2.0,
                q: 0.71,
                extra: Default::default(),
            },
        ],
        extra: Default::default(),
    }
}

#[test]
fn peq_chain_keeps_every_band_and_the_preamp() {
    let chain = peq_chain(&profile(), Some(48_000));
    assert_eq!(chain.preamp_db, -3.0);
    assert_eq!(chain.sample_rate_hz, Some(48_000));
    assert_eq!(chain.bands.len(), 2);
    assert_eq!(chain.bands[0].filter_type, PeqFilterType::Pk);
    assert!(!chain.bands[1].enabled);
}

#[test]
fn dsp_chain_follows_eq_and_replaygain_settings() {
    let mut settings = azurose_core::AppSettings {
        eq_enabled: false,
        replay_gain: "album".to_owned(),
        ..azurose_core::AppSettings::default()
    };
    let chain = dsp_chain(&settings, Some(44_100), false);
    assert!(chain.peq.is_none());
    assert_eq!(chain.replay_gain, ReplayGainMode::Album);
    assert!(!chain.live);

    settings.eq_enabled = true;
    settings.peq_profile = profile();
    let chain = dsp_chain(&settings, Some(44_100), true);
    assert!(chain.peq.is_some());
    assert!(chain.live);
    assert_eq!(chain.peq.unwrap().bands.len(), 2);
}

#[test]
fn output_request_maps_direct_ids_and_the_bridge_setting() {
    let mut settings = azurose_core::AppSettings {
        direct_volume_bridge: DirectVolumeBridge::VirtualSink,
        ..azurose_core::AppSettings::default()
    };
    let direct = output_request(
        &settings,
        OutputId::DirectAlsa("alsa/hw:CARD=Pro,DEV=0".to_owned()),
        true,
        true,
        0.7,
        false,
    );
    assert_eq!(direct.mode, OutputMode::Direct);
    assert!(direct.follow_system_volume);
    assert!(direct.live && direct.playing);
    assert_eq!(direct.volume, 0.7);

    settings.direct_volume_bridge = DirectVolumeBridge::HardwareOnly;
    let shared = output_request(
        &settings,
        OutputId::Named("pipewire/alsa_output.x".to_owned()),
        false,
        false,
        0.5,
        true,
    );
    assert_eq!(shared.mode, OutputMode::Shared);
    assert!(!shared.follow_system_volume);
    assert!(shared.muted);
}

#[test]
fn device_options_and_direct_status_map_one_to_one() {
    let info = OutputInfo {
        id: "alsa/hw:CARD=Pro,DEV=0".to_owned(),
        label: "TP35 Pro".to_owned(),
        is_direct: true,
    };
    let option = device_option(&info);
    assert_eq!(option.id, "alsa/hw:CARD=Pro,DEV=0");
    assert_eq!(option.label, "TP35 Pro");
    assert!(option.is_direct);

    let settings = azurose_core::AppSettings {
        audio_device: "alsa/hw:CARD=Pro,DEV=0".to_owned(),
        ..azurose_core::AppSettings::default()
    };
    let status = OutputStatus {
        direct_active: true,
        bit_perfect: BitPerfectStatus::new(BackendBitPerfectKind::Perfect, "Bit-perfect"),
        volume_hint: "Volume sets the card's own PCM control".to_owned(),
        mixer_control: Some("PCM".to_owned()),
        bridge_node_id: Some(42),
        audio_path: AudioPathInfo {
            input: Some(AudioFormatInfo {
                format: "s24".to_owned(),
                rate: 44_100,
                channels: 2,
            }),
            output: Some(AudioFormatInfo {
                format: "S32".to_owned(),
                rate: 44_100,
                channels: 2,
            }),
        },
    };
    let direct = direct_status(&settings, &status);
    assert!(direct.direct_active);
    assert_eq!(direct.bit_perfect_kind, crate::protocol::types::BitPerfectKind::Perfect);
    assert_eq!(direct.bit_perfect_status, "Bit-perfect");
    assert_eq!(direct.direct_mixer_control.as_deref(), Some("PCM"));
    assert_eq!(direct.pw_bridge_node_id, Some(42));
    assert_eq!(direct.audio_path.input.unwrap().rate, 44_100);
}

#[test]
fn direct_failure_messages_name_the_holders() {
    assert!(direct_failure_message(&[]).contains("could not be opened"));
    let busy = direct_failure_message(&["Rhythmbox".to_owned()]);
    assert!(busy.contains("in use by Rhythmbox"));
}

/// Finding 11: a saved Direct device that is not held reports "Not active. Playing through
/// PipeWire." instead of an empty Unknown status after the startup fallback.
#[test]
fn an_unavailable_saved_direct_device_reports_the_pipewire_fallback() {
    let settings = azurose_core::AppSettings {
        audio_device: "alsa/hw:CARD=Pro,DEV=0".to_owned(),
        ..azurose_core::AppSettings::default()
    };
    let status = direct_status(&settings, &OutputStatus::default());
    assert!(!status.direct_active);
    assert_eq!(
        status.bit_perfect_kind,
        crate::protocol::types::BitPerfectKind::Inactive
    );
    assert_eq!(status.bit_perfect_status, "Not active. Playing through PipeWire.");

    // A shared output keeps the backend's own (empty) verdict.
    let settings = azurose_core::AppSettings {
        audio_device: "auto".to_owned(),
        ..azurose_core::AppSettings::default()
    };
    let status = direct_status(&settings, &OutputStatus::default());
    assert_eq!(
        status.bit_perfect_kind,
        crate::protocol::types::BitPerfectKind::Unknown
    );
    assert!(status.bit_perfect_status.is_empty());
}
