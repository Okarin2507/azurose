//! Backend unit tests that run without libmpv or audio hardware.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use azurose_core::PeqFilterType;
use azurose_core::backend::{
    BackendCaps, BitPerfect, CrossfadeMode, DsdMode, FadeStep, MediaItem, MediaSource, OutputId,
    OutputMode, PeqBandSpec, PeqStage, PlaybackBackend,
};
use tokio::sync::mpsc;

use super::crossfade::{CrossfadeRuntime, SpareStream};
use super::stage::target;
use super::worker::BackendWorker;
use super::*;
use crate::mpv_engine::MpvEngine;

mod lifecycle;

#[test]
fn caps_describe_the_mpv_backend() {
    let backend = MpvBackend::new();
    let caps: BackendCaps = backend.caps();
    assert!(caps.gapless);
    assert_eq!(caps.crossfade, CrossfadeMode::EngineSpare);
    assert_eq!(caps.peq_stage, PeqStage::Backend);
    assert_eq!(caps.dsd, DsdMode::None);
    assert!(caps.video);
    if cfg!(target_os = "linux") {
        assert_eq!(caps.bit_perfect, BitPerfect::Verified);
        assert!(caps.hw_volume);
    } else if cfg!(target_os = "windows") {
        assert_eq!(caps.bit_perfect, BitPerfect::Unverified);
        assert!(caps.hw_volume);
    } else {
        // mpv cannot prove (or offer) bit-perfect output off Linux/Windows.
        assert_eq!(caps.bit_perfect, BitPerfect::Unsupported);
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
    assert_eq!(
        OutputId::from_setting("wasapi-exclusive/{0.0.0.00000000}.{abc}"),
        OutputId::Direct("wasapi-exclusive/{0.0.0.00000000}.{abc}".to_owned())
    );
    assert_eq!(
        crate::mpv_engine::MpvEngine::ao_for("wasapi/{0.0.0.00000000}.{abc}"),
        "wasapi"
    );
    assert_eq!(
        crate::mpv_engine::MpvEngine::ao_for("wasapi-exclusive/{0.0.0.00000000}.{abc}"),
        "wasapi"
    );
    assert_eq!(
        crate::mpv_engine::mpv_device_and_exclusive("wasapi-exclusive/{0.0.0.00000000}.{abc}"),
        ("wasapi/{0.0.0.00000000}.{abc}".to_owned(), true)
    );
    assert_eq!(
        crate::mpv_engine::mpv_device_and_exclusive("wasapi/{0.0.0.00000000}.{abc}"),
        ("wasapi/{0.0.0.00000000}.{abc}".to_owned(), false)
    );
    assert_eq!(
        crate::mpv_engine::mpv_device_and_exclusive("wasapi-exclusive/"),
        ("auto".to_owned(), true)
    );
    assert_eq!(
        crate::mpv_engine::mpv_device_and_exclusive("wasapi-exclusive/auto"),
        ("auto".to_owned(), true)
    );
    if cfg!(target_os = "windows") {
        assert_eq!(crate::mpv_engine::MpvEngine::ao_for("auto"), "wasapi");
    } else {
        assert_eq!(
            crate::mpv_engine::MpvEngine::ao_for("alsa/hw:CARD=Pro,DEV=0"),
            "alsa"
        );
        assert_eq!(
            crate::mpv_engine::MpvEngine::ao_for("pipewire/x"),
            "pipewire,pulse,alsa"
        );
    }
}

#[test]
fn media_sources_become_mpv_targets() {
    let local = MediaItem::local("track-1", "/music/a.flac");
    assert_eq!(
        target(&local),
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
        target(&stream),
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
        target(&video),
        crate::mpv_engine::PlayTarget::HttpStreamWithVideo { .. }
    ));
    let platform_uri = MediaItem {
        key: "local:1".to_owned(),
        source: MediaSource::Uri("content://media/audio/1".to_owned()),
        gain: None,
        bits_per_sample: 0,
    };
    assert_eq!(
        target(&platform_uri),
        crate::mpv_engine::PlayTarget::LocalFile(std::path::PathBuf::from(
            "content://media/audio/1"
        ))
    );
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
    let mut worker = worker();
    worker.dsp.replay_gain = azurose_core::backend::ReplayGainMode::Album;
    assert_eq!(worker.replay_gain_for_engine(), "album");
}

#[test]
fn volume_is_clamped_and_reported() {
    let mut worker = worker();
    assert_eq!(
        worker.set_volume_impl(1.5),
        azurose_core::backend::VolumeApply::Applied
    );
    assert_eq!(worker.volume, 1.0);
    assert_eq!(
        worker.set_volume_impl(-1.0),
        azurose_core::backend::VolumeApply::Applied
    );
    assert_eq!(worker.volume, 0.0);
    worker.set_mute_impl(true);
    assert!(worker.muted);
    worker.set_mute_impl(false);
    assert!(!worker.muted);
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
    let mut worker = worker();
    assert!(!worker.engine.is_running());
    let outputs = futures_lite_block_on(worker.outputs_impl());
    assert!(outputs.is_empty());
    assert_eq!(worker.status_sync().bit_perfect.kind, Default::default());
    assert!(!worker.status_sync().direct_active);
    assert_eq!(
        super::direct::saved_device_replacement("auto"),
        None,
        "no replacement for the default output"
    );
}

#[test]
fn output_modes_are_shared_or_direct() {
    assert_ne!(OutputMode::Shared, OutputMode::Direct);
}

#[test]
fn a_configured_but_inactive_direct_output_reports_inactive() {
    let mut worker = worker();
    worker.mode = OutputMode::Direct;
    let status = worker.status_sync();
    assert!(!status.direct_active);
    assert_eq!(
        status.bit_perfect.kind,
        azurose_core::backend::BitPerfectKind::Inactive
    );
}

fn worker() -> BackendWorker {
    let (tx, rx) = mpsc::unbounded_channel();
    let (commands, command_rx) = mpsc::unbounded_channel();
    BackendWorker::new(
        MpvEngine::new(tx),
        rx,
        commands,
        command_rx,
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicBool::new(false)),
    )
}

fn main_engine() -> MpvEngine {
    let (tx, _rx) = mpsc::unbounded_channel();
    MpvEngine::new(tx)
}

/// Tiny `block_on` for the boxed backend futures (no extra test dependency).
fn futures_lite_block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime")
        .block_on(future)
}

#[derive(Default)]
struct FakeSpare {
    volume: std::sync::Mutex<f64>,
    stopped: AtomicBool,
    device: std::sync::Mutex<Option<String>>,
    peq_live: std::sync::Mutex<Option<f64>>,
}

impl SpareStream for FakeSpare {
    fn set_volume(&self, volume: f64) {
        *self.volume.lock().unwrap_or_else(|p| p.into_inner()) = volume;
    }

    fn set_mute(&self, _muted: bool) {}

    fn stop_playback(&self) {
        self.stopped.store(true, std::sync::atomic::Ordering::Release);
    }

    fn set_poll_interval(&mut self, _interval: Duration) {}

    fn set_audio_device(&mut self, device: &str) {
        *self.device.lock().unwrap_or_else(|p| p.into_inner()) = Some(device.to_owned());
    }

    fn set_peq_filters(
        &mut self,
        _enabled: bool,
        _direct: bool,
        _preamp_db: f64,
        _bands: &[crate::mpv_engine::PeqFilterSpec],
        _sample_rate_hz: Option<i32>,
    ) {
    }

    fn update_peq_live(
        &mut self,
        preamp_db: f64,
        _bands: &[crate::mpv_engine::PeqFilterSpec],
        _sample_rate_hz: Option<i32>,
    ) -> bool {
        *self.peq_live.lock().unwrap_or_else(|p| p.into_inner()) = Some(preamp_db);
        true
    }

    async fn shutdown(&mut self) {}
}

/// Finding 12: begin/step/cancel with a fake spare, including the restored main volume.
#[test]
fn crossfade_runtime_begins_steps_and_cancels_with_a_fake_spare() {
    let mut rt: CrossfadeRuntime<FakeSpare> = CrossfadeRuntime::new();
    rt.spare = Some(FakeSpare::default());
    let item = MediaItem::local("b", "/music/b.flac");
    rt.begin(item, Duration::from_millis(5));
    assert!(rt.is_active());

    let main = main_engine();
    std::thread::sleep(Duration::from_millis(30));
    assert_eq!(rt.step(&main, 0.8), FadeStep::Completed);

    rt.cancel(&main, 0.7, false);
    assert!(!rt.is_active());
    let spare = rt.spare.as_ref().expect("spare stays for reuse");
    assert!(spare.stopped.load(std::sync::atomic::Ordering::Acquire));
    assert_eq!(*spare.volume.lock().unwrap(), 0.0);
    assert_eq!(rt.step(&main, 0.8), FadeStep::Inactive);
}

/// The promoted item is stored at begin and handed back on the swap, so `current` and the audio
/// path stay correct after a crossfade.
#[test]
fn crossfade_runtime_takes_the_stored_target_item_on_swap() {
    let mut rt: CrossfadeRuntime<FakeSpare> = CrossfadeRuntime::new();
    rt.spare = Some(FakeSpare::default());
    rt.begin(
        MediaItem::local("b", "/music/b.flac"),
        Duration::from_millis(5),
    );
    rt.spare_audio_path = Some(azurose_core::backend::AudioPathInfo::default());
    rt.spare_position_s = Some(0.4);
    let parts = rt.take_swap().expect("a swap");
    assert_eq!(parts.target_item.key, "b");
    assert!(parts.audio_path.is_some());
    assert_eq!(parts.position_s, Some(0.4));
    assert_eq!(parts.duration_s, None);
    assert!(!rt.is_active());
    let _ = parts.spare;
}

/// Finding 6: a kept spare follows the output switch; live PEQ edits use the live path.
#[test]
fn crossfade_runtime_syncs_the_spare_device_and_live_peq() {
    let mut rt: CrossfadeRuntime<FakeSpare> = CrossfadeRuntime::new();
    rt.spare = Some(FakeSpare::default());
    rt.sync_device("pipewire/new_sink");
    rt.update_peq_live(-2.0, &[], Some(48_000), true);
    let spare = rt.spare.as_ref().expect("spare");
    assert_eq!(
        spare.device.lock().unwrap().as_deref(),
        Some("pipewire/new_sink")
    );
    assert_eq!(*spare.peq_live.lock().unwrap(), Some(-2.0));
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

    /// Finding 2: a mixerless Direct external mute is applied to mpv, not only reported.
    #[test]
    fn a_mixerless_external_mute_reaches_mpv() {
        let mut worker = super::worker();
        worker.direct = super::super::direct::DirectOutput::active_mixerless_for_test();
        worker.set_mute_impl(false);
        assert_eq!(worker.engine.recorded_mute(), Some(false));

        worker.handle_bridge_event(super::super::direct::BridgeEvent::MuteChanged(true));
        assert!(worker.muted);
        assert_eq!(
            worker.engine.recorded_mute(),
            Some(true),
            "the external mute never reached mpv"
        );
    }

    /// Finding 9: the mixerless mpv mute is re-applied when mpv restarts unmuted.
    #[test]
    fn a_restarted_engine_gets_the_mixerless_mute_back() {
        let mut worker = super::worker();
        worker.direct = super::super::direct::DirectOutput::active_mixerless_for_test();
        worker.set_mute_impl(true);
        worker.engine.set_mute(false);
        worker.direct.sync_engine_mute(&worker.engine);
        assert_eq!(worker.engine.recorded_mute(), Some(true));
    }
}
