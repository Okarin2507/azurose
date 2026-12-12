//! Direct ALSA unit tests that run without hardware (the mixer writes go to a recording sink).

use std::sync::Arc;
use std::time::Duration;

use super::writer::Recording;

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

fn direct_with_sink() -> (DirectOutput, Arc<Recording>) {
    let sink = Arc::new(Recording::default());
    let mut direct = DirectOutput::new_with_recorder(sink.clone());
    direct.card = Some(0);
    direct.device = Some("alsa/hw:CARD=Pro,DEV=0".to_owned());
    direct.control = Some("PCM".to_owned());
    direct.control_has_db = true;
    direct.sink_vol = 0.8;
    direct.app_volume = 0.5;
    (direct, sink)
}

fn flush(direct: &DirectOutput) {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime")
        .block_on(direct.hw_writer.flush_timeout(Duration::from_secs(2)));
}

/// Finding 2: a bridge volume move with a mixer control re-writes the hardware gain on top of
/// the app volume, as the old `push_direct_gain` did.
#[test]
fn bridge_volume_with_a_mixer_pushes_the_hardware_gain() {
    let (mut direct, sink) = direct_with_sink();
    direct.on_bridge_event(BridgeEvent::VolumeChanged(0.3));
    assert!((direct.sink_vol - 0.3).abs() < 1e-9);
    flush(&direct);
    let gains = sink.gains.lock().unwrap_or_else(|p| p.into_inner()).clone();
    let (card, control, gain) = gains.last().expect("a hardware gain write");
    assert_eq!(*card, 0);
    assert_eq!(control, "PCM");
    // system stage 0.3 + app 0.5 on the same cubic curve.
    assert!((gain.db - (cubic_db(0.3) + cubic_db(0.5))).abs() < 1e-9);
}

/// Finding 2: a bridge mute with a mixer control pushes the hardware mute.
#[test]
fn bridge_mute_with_a_mixer_pushes_the_hardware_mute() {
    let (mut direct, sink) = direct_with_sink();
    direct.on_bridge_event(BridgeEvent::MuteChanged(true));
    assert!(direct.sink_muted);
    flush(&direct);
    let mutes = sink.mutes.lock().unwrap_or_else(|p| p.into_inner()).clone();
    assert_eq!(mutes, vec![(0, "PCM".to_owned(), true)]);
}

/// Findings 1/4: a mixerless card treats the bridge volume as the app's system stage, and the
/// external unmute is reported to the engine instead of being swallowed.
#[test]
fn bridge_mixerless_volume_and_unmute_are_reported() {
    let (mut direct, _sink) = direct_with_sink();
    direct.control = None;
    direct.control_has_db = false;
    let outcome = direct.on_bridge_event(BridgeEvent::MuteChanged(false));
    assert_eq!(outcome.app_muted, Some(false));
    let outcome = direct.on_bridge_event(BridgeEvent::VolumeChanged(0.25));
    assert!(!outcome.status_changed, "the app volume is pinned, not the sink");
}
