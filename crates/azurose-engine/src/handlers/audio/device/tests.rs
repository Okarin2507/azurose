//! Ported from `legacy/desktop-iced/src/controller/audio.rs:1426-1602`.

use super::*;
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
    let direct = vec![DirectDevice {
        name: "alsa/hw:CARD=Pro,DEV=0".to_owned(),
        description: "TP35 Pro, USB Audio".to_owned(),
        card: 0,
    }];
    let opts = build_device_options(&mpv, &direct, "alsa/hw:CARD=Pro,DEV=0");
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

    let opts = build_device_options(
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
    let labels: Vec<String> = build_device_options(&twins, &[], "auto")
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
fn direct_gain_keeps_shared_loudness_and_adds_replaygain() {
    // Shared: sink 40 % on the DAC (-23.9 dB) + mpv 47 % (-19.7 dB) + RG -8 dB.
    let g = direct_gain(0.40, 0.47, -8.0);
    assert!((g.db - (cubic_db(0.40) + cubic_db(0.47) - 8.0)).abs() < 1e-9);
    assert!((g.db + 51.55).abs() < 0.05);
    assert!((g.level - 0.188).abs() < 1e-9);
    assert_eq!(direct_gain(0.40, 0.0, 0.0).db, f64::NEG_INFINITY);
}

#[test]
fn external_mixer_change_moves_the_system_stage_by_the_same_step() {
    let db = |cur| HwVolume::Db {
        cur,
        min: -60.0,
        max: 0.0,
    };
    // Target was clamped at the floor (-73 dB wanted, -60 written); one step up is +0.5 dB.
    // Unclamped: the same dB step moves the system stage.
    let sink = sink_stage_after_external_change(0.40, -30.0, db(-30.0), db(-29.5)).unwrap();
    assert!((cubic_db(sink) - (cubic_db(0.40) + 0.5)).abs() < 1e-9);
    // Clamped at the floor (-73 dB asked, -60 written): the knob now sets -59.5 dB total.
    let sink = sink_stage_after_external_change(0.40, -73.0, db(-60.0), db(-59.5)).unwrap();
    assert!((cubic_db(sink) - (cubic_db(0.40) + 13.5)).abs() < 1e-9);
    // Clamped at the top (+3 dB asked, 0 written): turning down to -0.5 dB sticks.
    let sink = sink_stage_after_external_change(1.0, 3.0, db(0.0), db(-0.5)).unwrap();
    assert!((cubic_db(sink) + 3.5).abs() < 1e-9);
    // No change, mute position, or silent stage: nothing to infer.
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
    let raw = sink_stage_after_external_change(0.5, -12.0, HwVolume::Raw(0.4), HwVolume::Raw(0.2));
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
    // System volume lowered from 40 % to 20 % in direct; PipeWire restores 40 %.
    let v = app_volume_after_direct(0.5, 0.20, Some(0.40));
    assert!((v - 0.25).abs() < 1e-9);
    // Raised in direct, or unknown restore: leave the app volume alone.
    assert_eq!(app_volume_after_direct(0.5, 0.60, Some(0.40)), 0.5);
    assert_eq!(app_volume_after_direct(0.5, 0.40, Some(0.40)), 0.5);
    assert_eq!(app_volume_after_direct(0.5, 0.20, None), 0.5);
}

#[test]
fn pinned_default_file_round_trips_an_absent_key() {
    let dir = std::env::temp_dir().join(format!("rg_pinned_default_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("direct-default-sink.json");
    assert_eq!(read_pinned_default(&path), None);
    std::fs::write(&path, "").unwrap();
    assert_eq!(read_pinned_default(&path), Some(None));
    std::fs::write(&path, "{\"name\":\"bluez_output.x\"}\n").unwrap();
    assert_eq!(
        read_pinned_default(&path),
        Some(Some("{\"name\":\"bluez_output.x\"}".to_owned()))
    );
    let _ = std::fs::remove_dir_all(&dir);
}
