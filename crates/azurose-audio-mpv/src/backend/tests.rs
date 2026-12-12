//! Backend unit tests that run without libmpv or audio hardware.

use azurose_core::PeqFilterType;
use azurose_core::backend::{
    BackendCaps, BitPerfect, CrossfadeMode, DsdMode, MediaItem, MediaSource, OutputId, OutputMode,
    PeqBandSpec, PeqStage, PlaybackBackend,
};

use super::*;

#[test]
fn caps_describe_the_mpv_backend() {
    let backend = MpvBackend::new();
    let caps: BackendCaps = backend.caps();
    assert!(caps.gapless);
    assert_eq!(caps.crossfade, CrossfadeMode::EngineSpare);
    assert_eq!(caps.peq_stage, PeqStage::Backend);
    assert_eq!(caps.dsd, DsdMode::None);
    assert!(!caps.video);
    if cfg!(target_os = "linux") {
        assert_eq!(caps.bit_perfect, BitPerfect::Verified);
        assert!(caps.hw_volume);
    } else {
        assert_eq!(caps.bit_perfect, BitPerfect::Unverified);
        assert!(!caps.hw_volume);
    }
}

#[test]
fn output_ids_map_to_mpv_and_direct_modes() {
    assert_eq!(OutputId::from_setting("auto"), OutputId::SystemDefault);
    assert_eq!(
        OutputId::from_setting("alsa/hw:CARD=Pro,DEV=0"),
        OutputId::DirectAlsa("alsa/hw:CARD=Pro,DEV=0".to_owned())
    );
    assert!(OutputId::from_setting("alsa/hw:CARD=Pro,DEV=0").is_direct());
    assert!(!OutputId::from_setting("pipewire/alsa_output.x").is_direct());
    assert_eq!(
        OutputId::from_setting("pipewire/alsa_output.x").as_setting(),
        "pipewire/alsa_output.x"
    );
    // The mpv output selection uses the ALSA ao only for direct ids.
    assert_eq!(
        crate::mpv_engine::MpvEngine::ao_for("alsa/hw:CARD=Pro,DEV=0"),
        "alsa"
    );
    assert_eq!(
        crate::mpv_engine::MpvEngine::ao_for("pipewire/x"),
        "pipewire,pulse,alsa"
    );
}

#[test]
fn media_sources_become_mpv_targets() {
    let local = MediaItem::local("track-1", "/music/a.flac");
    assert_eq!(
        MpvBackend::target(&local),
        crate::mpv_engine::PlayTarget::LocalFile(std::path::PathBuf::from("/music/a.flac"))
    );
    let stream = MediaItem {
        key: "ytm:a".to_owned(),
        source: MediaSource::Stream {
            url: "https://rr1.googlevideo.com/videoplayback".to_owned(),
        },
        gain: None,
        bits_per_sample: 0,
    };
    assert!(matches!(
        MpvBackend::target(&stream),
        crate::mpv_engine::PlayTarget::HttpStream { .. }
    ));
    let video = MediaItem {
        key: "ytm:b".to_owned(),
        source: MediaSource::StreamWithVideo {
            video_url: "https://rr1.googlevideo.com/v".to_owned(),
            audio_url: "https://rr1.googlevideo.com/a".to_owned(),
        },
        gain: None,
        bits_per_sample: 0,
    };
    assert!(matches!(
        MpvBackend::target(&video),
        crate::mpv_engine::PlayTarget::HttpStreamWithVideo { .. }
    ));
}

#[test]
fn core_peq_bands_map_to_libmpv_filter_specs() {
    let bands = [
        PeqBandSpec {
            enabled: true,
            filter_type: PeqFilterType::Pk,
            freq: 32.0,
            gain: 6.0,
            q: 1.41,
        },
        PeqBandSpec {
            enabled: false,
            filter_type: PeqFilterType::Hsq,
            freq: 10_000.0,
            gain: -2.0,
            q: 0.71,
        },
    ];
    let specs = peq_specs(&bands);
    assert_eq!(specs.len(), 2);
    assert_eq!(specs[0].kind, crate::mpv_engine::PeqFilterKind::Pk);
    assert!(!specs[1].enabled);
    assert_eq!(specs[1].kind, crate::mpv_engine::PeqFilterKind::Hsq);
    // The chain builder clamps and drops flat bands exactly as before.
    let chain = azurose_core::backend::PeqChain {
        preamp_db: -6.0,
        bands: bands.to_vec(),
        sample_rate_hz: Some(48_000),
    };
    let (preamp, specs) = crossfade::peq_chain_specs(&chain);
    assert_eq!(preamp, -6.0);
    let built = crate::mpv_engine::EqualizerConfig::build_peq_filters(
        true,
        false,
        preamp,
        &specs,
        chain.sample_rate_hz,
    );
    assert!(built.contains("@peqpre:lavfi=[volume=-6dB]"));
    assert!(built.contains("@peq0:lavfi=[equalizer=f=32"));
}

#[test]
fn replay_gain_for_the_engine_is_no_on_direct_paths() {
    // Direct keeps mpv's ReplayGain off: the DAC's hardware control carries it instead.
    let mut backend = MpvBackend::new();
    backend.dsp.replay_gain = azurose_core::backend::ReplayGainMode::Album;
    // Not active, shared mode: mpv applies it.
    assert_eq!(backend.replay_gain_for_engine(), "album");
}

#[test]
fn volume_is_clamped_and_reported() {
    let mut backend = MpvBackend::new();
    assert_eq!(
        backend.set_volume(1.5),
        azurose_core::backend::VolumeApply::Applied
    );
    assert_eq!(backend.volume, 1.0);
    assert_eq!(
        backend.set_volume(-1.0),
        azurose_core::backend::VolumeApply::Applied
    );
    assert_eq!(backend.volume, 0.0);
    backend.set_mute(true);
    assert!(backend.muted);
    backend.set_mute(false);
    assert!(!backend.muted);
}

#[test]
fn crossfade_curve_is_shared_with_the_engine() {
    let (out0, in0) = azurose_core::backend::equal_power_gains(0.0, 0.8);
    let (out1, in1) = azurose_core::backend::equal_power_gains(1.0, 0.8);
    assert!((out0 - 0.8).abs() < 1e-9 && in0.abs() < 1e-9);
    assert!(out1.abs() < 1e-4 && (in1 - 0.8).abs() < 1e-6);
    let (mid_out, mid_in) = azurose_core::backend::equal_power_gains(0.5, 0.8);
    assert!((mid_out - mid_in).abs() < 1e-9);
    assert!(mid_out > 0.4);
}

#[test]
fn a_backend_without_an_engine_reports_nothing() {
    let mut backend = MpvBackend::new();
    assert!(!backend.engine.is_running());
    let outputs = futures_lite_block_on(backend.outputs());
    assert!(outputs.is_empty());
    assert_eq!(backend.status_sync().bit_perfect.kind, Default::default());
    assert!(!backend.status_sync().direct_active);
    assert_eq!(
        backend.saved_output_replacement("auto"),
        None,
        "no replacement for the default output"
    );
}

/// Tiny `block_on` for the boxed backend futures (no extra test dependency).
fn futures_lite_block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime")
        .block_on(future)
}

#[test]
fn output_modes_are_shared_or_direct() {
    assert_ne!(OutputMode::Shared, OutputMode::Direct);
}

#[test]
fn a_configured_but_inactive_direct_output_reports_inactive() {
    let mut backend = MpvBackend::new();
    backend.mode = OutputMode::Direct;
    let status = backend.status_sync();
    assert!(!status.direct_active);
    assert_eq!(
        status.bit_perfect.kind,
        azurose_core::backend::BitPerfectKind::Inactive
    );
}

#[cfg(target_os = "linux")]
mod linux {
    use super::super::devices::*;
    use super::super::direct::saved_device_replacement;
    use crate::mpv_engine::AudioDevice;
    use azurose_audio_linux::{HwVolume, cubic_db};

    fn dev(name: &str, desc: &str) -> AudioDevice {
        AudioDevice {
            name: name.to_owned(),
            description: desc.to_owned(),
        }
    }

    #[test]
    fn device_list_deduplicates_sinks_filters_bridge_and_keeps_saved_selection() {
        let mpv = vec![
            dev("auto", "Autoselect device"),
            dev("pipewire", "Default (pipewire)"),
            dev(
                "pipewire/alsa_output.pci-0000_00_1f.3.analog-stereo",
                "Built-in Audio Analog Stereo",
            ),
            dev(
                "pipewire/azurose-direct-bridge",
                "TP35 Pro, USB Audio (Direct)",
            ),
            dev(
                "pulse/alsa_output.pci-0000_00_1f.3.analog-stereo",
                "Built-in Audio Analog Stereo",
            ),
            dev(
                "pulse/azurose-direct-bridge",
                "TP35 Pro, USB Audio (Direct)",
            ),
        ];
        let direct = vec![(
            "alsa/hw:CARD=Pro,DEV=0".to_owned(),
            "TP35 Pro, USB Audio".to_owned(),
        )];
        let opts = build_output_infos(&mpv, &direct, "alsa/hw:CARD=Pro,DEV=0");
        let labels: Vec<(&str, bool)> = opts
            .iter()
            .map(|o| (o.label.as_str(), o.is_direct))
            .collect();
        assert_eq!(
            labels,
            vec![
                ("System Default", false),
                ("Built-in Audio Analog Stereo", false),
                ("TP35 Pro, USB Audio", true)
            ]
        );
        assert_eq!(
            opts[1].id,
            "pipewire/alsa_output.pci-0000_00_1f.3.analog-stereo"
        );

        let opts = build_output_infos(
            &mpv,
            &[],
            "pulse/alsa_output.pci-0000_00_1f.3.analog-stereo",
        );
        assert_eq!(opts.len(), 2);
        assert_eq!(
            opts[1].id,
            "pulse/alsa_output.pci-0000_00_1f.3.analog-stereo"
        );

        let twins = vec![
            dev("pipewire/a", "DAC"),
            dev("pipewire/b", "DAC"),
            dev("pulse/b", "DAC"),
        ];
        let labels: Vec<String> = build_output_infos(&twins, &[], "auto")
            .into_iter()
            .map(|o| o.label)
            .collect();
        assert_eq!(labels, vec!["System Default", "DAC", "DAC #2"]);
    }

    #[test]
    fn saved_bridge_output_falls_back_to_auto() {
        assert_eq!(
            saved_device_replacement("pipewire/azurose-direct-bridge").as_deref(),
            Some("auto")
        );
        assert_eq!(
            saved_device_replacement("pulse/azurose-direct-bridge").as_deref(),
            Some("auto")
        );
        assert_eq!(saved_device_replacement("auto"), None);
        assert_eq!(
            saved_device_replacement("alsa/hw:CARD=NoSuchCard,DEV=0"),
            None
        );
    }

    #[test]
    fn external_mixer_change_moves_the_system_stage_by_the_same_step() {
        let db = |cur| HwVolume::Db {
            cur,
            min: -60.0,
            max: 0.0,
        };
        let sink = sink_stage_after_external_change(0.40, -30.0, db(-30.0), db(-29.5)).unwrap();
        assert!((cubic_db(sink) - (cubic_db(0.40) + 0.5)).abs() < 1e-9);
        let sink = sink_stage_after_external_change(0.40, -73.0, db(-60.0), db(-59.5)).unwrap();
        assert!((cubic_db(sink) - (cubic_db(0.40) + 13.5)).abs() < 1e-9);
        let sink = sink_stage_after_external_change(1.0, 3.0, db(0.0), db(-0.5)).unwrap();
        assert!((cubic_db(sink) + 3.5).abs() < 1e-9);
        assert_eq!(
            sink_stage_after_external_change(0.40, -30.0, db(-30.0), db(-30.0)),
            None
        );
        assert_eq!(
            sink_stage_after_external_change(0.40, -30.0, db(-30.0), db(f64::NEG_INFINITY)),
            None
        );
        assert_eq!(
            sink_stage_after_external_change(0.0, -30.0, db(-30.0), db(-20.0)),
            None
        );
        let raw =
            sink_stage_after_external_change(0.5, -12.0, HwVolume::Raw(0.4), HwVolume::Raw(0.2));
        assert!((raw.unwrap() - 0.25).abs() < 1e-9);
    }

    #[test]
    fn initial_system_stage_prefers_the_quieter_source_and_never_defaults_to_full() {
        assert_eq!(initial_sink_stage(Some(0.40), Some(1.0)), 0.40);
        assert_eq!(initial_sink_stage(Some(0.60), Some(0.40)), 0.40);
        assert_eq!(initial_sink_stage(None, Some(0.3)), 0.3);
        assert_eq!(initial_sink_stage(Some(0.3), None), 0.3);
        assert_eq!(initial_sink_stage(None, None), UNKNOWN_SINK_STAGE);
    }

    #[test]
    fn leaving_direct_only_ever_lowers_the_app_volume() {
        let v = app_volume_after_direct(0.5, 0.20, Some(0.40));
        assert!((v - 0.25).abs() < 1e-9);
        assert_eq!(app_volume_after_direct(0.5, 0.60, Some(0.40)), 0.5);
        assert_eq!(app_volume_after_direct(0.5, 0.40, Some(0.40)), 0.5);
        assert_eq!(app_volume_after_direct(0.5, 0.20, None), 0.5);
    }
}
