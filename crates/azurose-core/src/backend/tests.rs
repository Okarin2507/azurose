//! Unit tests for the backend contract's data types.

use std::path::PathBuf;

use super::*;
use crate::peq::PeqFilterType;
use crate::replaygain::ReplayGainTags;

#[test]
fn output_ids_round_trip_settings_strings() {
    assert_eq!(OutputId::from_setting("auto"), OutputId::SystemDefault);
    assert_eq!(OutputId::from_setting(""), OutputId::SystemDefault);
    assert_eq!(
        OutputId::from_setting("pipewire/alsa_output.usb"),
        OutputId::Named("pipewire/alsa_output.usb".to_owned())
    );
    assert_eq!(
        OutputId::from_setting("alsa/hw:CARD=Pro,DEV=0"),
        OutputId::DirectAlsa("alsa/hw:CARD=Pro,DEV=0".to_owned())
    );
    assert!(OutputId::from_setting("alsa/hw:CARD=Pro,DEV=0").is_direct());
    assert!(!OutputId::from_setting("pulse/default").is_direct());
    assert_eq!(OutputId::SystemDefault.as_setting(), "auto");
    for setting in ["pipewire/x", "alsa/hw:CARD=P,DEV=0"] {
        assert_eq!(OutputId::from_setting(setting).as_setting(), setting);
    }
}

#[test]
fn usb_direct_is_a_direct_id_on_every_platform() {
    // WP6.3: the Android backend declares `usb-direct`; the engine must gate crossfade/DSP for
    // it exactly like a Direct ALSA id, while the ALSA spelling stays its own variant.
    let usb = OutputId::from_setting(USB_DIRECT_OUTPUT_ID);
    assert_eq!(usb, OutputId::Direct("usb-direct".to_owned()));
    assert!(usb.is_direct());
    assert_eq!(usb.as_setting(), "usb-direct");
    assert_eq!(OutputId::from_setting(usb.as_setting()), usb);
    // Lookalikes stay shared outputs.
    assert_eq!(
        OutputId::from_setting("usb-direct-2"),
        OutputId::Named("usb-direct-2".to_owned())
    );
    assert!(!OutputId::from_setting("usb").is_direct());
}

#[test]
fn wasapi_exclusive_is_a_direct_id_on_every_platform() {
    let raw = "wasapi-exclusive/{0.0.0.00000000}.{11111111-2222-3333-4444-555555555555}";
    let id = OutputId::from_setting(raw);
    assert_eq!(id, OutputId::Direct(raw.to_owned()));
    assert!(id.is_direct());
    assert_eq!(id.as_setting(), raw);
    assert_eq!(OutputId::from_setting(id.as_setting()), id);
    // Shared WASAPI endpoints stay Named (not Direct).
    let shared = OutputId::from_setting(
        "wasapi/{0.0.0.00000000}.{11111111-2222-3333-4444-555555555555}",
    );
    assert!(!shared.is_direct());
    assert!(matches!(shared, OutputId::Named(_)));
}

#[test]
fn replay_gain_mode_parses_settings_and_falls_back_to_the_track_tags() {
    assert_eq!(ReplayGainMode::from_setting("track"), ReplayGainMode::Track);
    assert_eq!(ReplayGainMode::from_setting("album"), ReplayGainMode::Album);
    assert_eq!(ReplayGainMode::from_setting("no"), ReplayGainMode::Off);
    assert_eq!(ReplayGainMode::from_setting("bogus"), ReplayGainMode::Off);
    assert_eq!(ReplayGainMode::Track.as_setting(), "track");
    assert_eq!(ReplayGainMode::Album.as_setting(), "album");
    assert_eq!(ReplayGainMode::Off.as_setting(), "no");

    let tags = ReplayGainTags {
        track_gain_db: Some(-6.0),
        track_peak: Some(0.9),
        album_gain_db: Some(-3.0),
        album_peak: Some(0.95),
    };
    assert_eq!(ReplayGainMode::Off.gain_db(Some(tags)), 0.0);
    assert_eq!(ReplayGainMode::Off.gain_db(None), 0.0);
    assert_eq!(ReplayGainMode::Track.gain_db(None), 0.0);
    assert!((ReplayGainMode::Track.gain_db(Some(tags)) - tags.gain_db("track")).abs() < 1e-9);
    assert!((ReplayGainMode::Album.gain_db(Some(tags)) - tags.gain_db("album")).abs() < 1e-9);
    // Album mode without album tags uses the track values, as mpv does.
    let track_only = ReplayGainTags {
        track_gain_db: Some(-6.0),
        ..ReplayGainTags::default()
    };
    assert!(ReplayGainMode::Album.gain_db(Some(track_only)).abs() > 0.0);
}

#[test]
fn media_item_helpers_keep_the_key_and_source() {
    let item = MediaItem::local("track-1", "/music/a.flac").with_gain(Some(ReplayGainTags {
        track_gain_db: Some(-2.0),
        ..ReplayGainTags::default()
    }));
    assert_eq!(item.key, "track-1");
    assert!(item.source.is_local());
    assert_eq!(
        item.source,
        MediaSource::LocalFile(PathBuf::from("/music/a.flac"))
    );
    assert!(item.gain.is_some());
    assert_eq!(item.bits_per_sample, 0);
    assert_eq!(item.with_bits(24).bits_per_sample, 24);
    assert!(
        !MediaSource::Stream {
            url: "https://example.com/a".to_owned()
        }
        .is_local()
    );
    assert!(
        !MediaSource::Uri("content://media/audio/1".to_owned()).is_local(),
        "a platform URI is not a local file path"
    );
}

#[test]
fn dsp_chain_flat_has_no_stages() {
    let flat = DspChain::flat();
    assert!(flat.peq.is_none());
    assert_eq!(flat.replay_gain, ReplayGainMode::Off);
    assert!(!flat.live);

    let chain = DspChain {
        peq: Some(PeqChain {
            preamp_db: -3.0,
            bands: vec![PeqBandSpec {
                enabled: true,
                filter_type: PeqFilterType::Pk,
                freq: 1000.0,
                gain: 2.0,
                q: 1.0,
            }],
            sample_rate_hz: Some(48_000),
        }),
        replay_gain: ReplayGainMode::Track,
        live: true,
    };
    assert_eq!(chain.peq.as_ref().unwrap().bands.len(), 1);
}

#[test]
fn silent_caps_report_no_features() {
    let caps = BackendCaps::SILENT;
    assert_eq!(caps.bit_perfect, BitPerfect::Unsupported);
    assert_eq!(caps.crossfade, CrossfadeMode::None);
    assert_eq!(caps.peq_stage, PeqStage::None);
    assert_eq!(caps.dsd, DsdMode::None);
    assert!(!caps.video);
    assert!(!caps.hw_volume);
}

#[test]
fn output_errors_have_human_readable_messages() {
    assert_eq!(OutputError::UnknownDevice.to_string(), "device not found");
    assert_eq!(
        OutputError::NotDirectCapable.to_string(),
        "only USB DACs can be opened directly"
    );
    assert_eq!(
        OutputError::Busy {
            holders: vec!["Rhythmbox".to_owned()]
        }
        .to_string(),
        "the card is busy (in use by Rhythmbox)"
    );
    assert_eq!(
        OutputError::InUse {
            holder: Some("mpv".to_owned())
        }
        .to_string(),
        "the card is in use by mpv"
    );
    assert_eq!(
        OutputError::Unsupported("no ALSA").to_string(),
        "not supported: no ALSA"
    );
}
