use super::*;
use crate::test_util::TestEnv;
use std::fs;

#[test]
fn parses_partial_settings_with_new_defaults() {
    let json = r#"{
        "Volume": 0.6,
        "AudioDevice": "alsa/hw:CARD=Pro,DEV=0",
        "LibrarySort": "added_desc",
        "MinimizeToTray": false
    }"#;
    let s: AppSettings = serde_json::from_str(json).unwrap();
    let def = AppSettings::default();
    assert_eq!(s.volume, 0.6);
    assert_eq!(s.audio_device, "alsa/hw:CARD=Pro,DEV=0");
    assert_eq!(s.minimize_to_tray, Some(false));
    assert!(s.show_titlebar);
    assert_eq!(s.gpu_preference, def.gpu_preference);
    assert_eq!(s.direct_volume_bridge, def.direct_volume_bridge);
    assert_eq!(s.enable_animations, def.enable_animations);
    assert_eq!(s.enable_discord_rpc, def.enable_discord_rpc);
    assert!(!s.scan_on_startup);
    assert!(!s.auto_replay_gain);
    assert!(s.listening_stats);
    assert!(s.recap_popups);
    assert!(s.recap_seen_month.is_empty());
    assert_eq!(s.recap_seen_year, 0);
}

#[test]
fn color_scheme_round_trips_and_falls_back_on_invalid() {
    let old = AppSettings::parse_lenient(r#"{"Volume":0.4}"#).unwrap();
    assert_eq!(old.color_scheme, ColorSchemePref::System);

    let set = AppSettings {
        color_scheme: ColorSchemePref::Light,
        ..AppSettings::default()
    };
    let json = serde_json::to_string(&set).unwrap();
    assert!(json.contains(r#""ColorScheme":"light""#));
    let back = AppSettings::parse_lenient(&json).unwrap();
    assert_eq!(back.color_scheme, ColorSchemePref::Light);

    let odd = AppSettings::parse_lenient(r#"{"ColorScheme":"sepia","Volume":0.4}"#).unwrap();
    assert_eq!(odd.color_scheme, ColorSchemePref::System);
    assert_eq!(odd.volume, 0.4);
}

#[test]
fn one_bad_field_falls_back_without_resetting_the_rest() {
    let json = r#"{
        "Volume": 0.3,
        "GpuPreference": "quantum",
        "EnableAnimations": "nope",
        "ArtworkDeezer": "yes",
        "CrossfadeSeconds": "six",
        "LibraryFolders": ["/music"],
        "LibrarySort": "played_desc",
        "SomethingNew": {"a": 1}
    }"#;
    let s = AppSettings::parse_lenient(json).expect("lenient parse");
    assert_eq!(s.volume, 0.3);
    assert_eq!(s.gpu_preference, GpuPreference::Igpu);
    assert!(s.enable_animations);
    assert!(s.artwork_deezer);
    assert_eq!(s.crossfade_seconds, 0);
    assert_eq!(s.library_folders, vec!["/music".to_owned()]);
    assert_eq!(s.library_sort, "played_desc");
    assert!(s.extra.contains_key("SomethingNew"));
    assert!(AppSettings::parse_lenient("not json").is_none());
    assert!(AppSettings::parse_lenient("[1, 2]").is_none());
}

#[test]
fn library_sort_keys_roundtrip_unchanged() {
    assert_eq!(canonical_library_sort("title_asc"), "name_asc");
    assert_eq!(canonical_library_sort("name_asc"), "name_asc");
    assert_eq!(canonical_library_sort("played_desc"), "played_desc");
    assert_eq!(canonical_library_sort("bogus"), "added_desc");
    let s = AppSettings::parse_lenient(r#"{"LibrarySort":"played_desc"}"#).unwrap();
    assert_eq!(s.library_sort, "played_desc");
}

#[test]
fn roundtrips_custom_linux_options() {
    let s = AppSettings {
        show_titlebar: false,
        auto_replay_gain: true,
        listening_stats: false,
        recap_popups: false,
        recap_seen_month: "2026-11".to_owned(),
        recap_seen_year: 2025,
        gpu_preference: GpuPreference::Dgpu,
        display_backend: DisplayBackend::Wayland,
        enable_animations: false,
        direct_volume_bridge: DirectVolumeBridge::HardwareOnly,
        enable_tray: false,
        enable_discord_rpc: true,
        discord_client_id: "123456789012345678".to_owned(),
        discord_fetch_artwork: false,
        artwork_itunes: false,
        artwork_deezer: true,
        artwork_musicbrainz: false,
        artwork_discogs: true,
        discogs_token: "pat_test_123".to_owned(),
        artist_netease: false,
        fanart_key: "abc".to_owned(),
        artist_discogs: true,
        lyrics_lrclib: true,
        lyrics_netease: false,
        lyrics_kugou: false,
        lyrics_ovh: true,
        ..Default::default()
    };

    let raw = serde_json::to_string_pretty(&s).unwrap();
    let back: AppSettings = serde_json::from_str(&raw).unwrap();
    assert!(!back.show_titlebar);
    assert!(back.auto_replay_gain);
    assert!(!back.listening_stats);
    assert!(!back.recap_popups);
    assert_eq!(back.recap_seen_month, "2026-11");
    assert_eq!(back.recap_seen_year, 2025);
    assert_eq!(back.gpu_preference, GpuPreference::Dgpu);
    assert_eq!(back.display_backend, DisplayBackend::Wayland);
    assert!(!back.enable_animations);
    assert_eq!(back.direct_volume_bridge, DirectVolumeBridge::HardwareOnly);
    assert!(!back.enable_tray);
    assert!(back.enable_discord_rpc);
    assert_eq!(back.discord_client_id, "123456789012345678");
    assert!(!back.discord_fetch_artwork);
    assert!(!back.artwork_itunes);
    assert!(back.artwork_deezer);
    assert!(!back.artwork_musicbrainz);
    assert!(back.artwork_discogs);
    assert_eq!(back.discogs_token, "pat_test_123");
    assert!(back.artist_deezer && !back.artist_netease && back.artist_discogs);
    assert_eq!(back.fanart_key, "abc");
    assert!(
        back.lyrics_lrclib && !back.lyrics_netease && !back.lyrics_kugou && back.lyrics_ovh
    );
    assert!(raw.contains("\"ArtistNetease\": false") && raw.contains("\"FanartKey\""));
    assert!(raw.contains("\"LyricsNetease\": false") && raw.contains("\"LyricsKugou\": false"));
}

#[test]
fn ytm_settings_roundtrip_and_lenient_fallback() {
    let def = AppSettings::default();
    assert!(!def.ytm_enabled);
    assert_eq!(def.ytm_quality, YtmQuality::High);
    assert!(def.ytm_autoplay_radio);
    assert!(def.ytm_discord_button);

    let custom = AppSettings {
        ytm_enabled: true,
        ytm_quality: YtmQuality::Normal,
        ytm_autoplay_radio: false,
        ytm_discord_button: false,
        ..Default::default()
    };
    let json = serde_json::to_string(&custom).unwrap();
    assert!(json.contains(r#""YtmEnabled":true"#));
    assert!(json.contains(r#""YtmQuality":"normal""#));
    assert!(json.contains(r#""YtmAutoplayRadio":false"#));
    assert!(json.contains(r#""YtmDiscordButton":false"#));

    let back = AppSettings::parse_lenient(&json).unwrap();
    assert!(back.ytm_enabled);
    assert_eq!(back.ytm_quality, YtmQuality::Normal);
    assert!(!back.ytm_autoplay_radio);
    assert!(!back.ytm_discord_button);

    let bad = AppSettings::parse_lenient(
        r#"{"YtmEnabled":"yes","YtmQuality":"lossless","YtmAutoplayRadio":false}"#,
    )
    .unwrap();
    assert!(!bad.ytm_enabled);
    assert_eq!(bad.ytm_quality, YtmQuality::High);
    assert!(!bad.ytm_autoplay_radio);
}

#[test]
fn ytm_video_settings_default_roundtrip_and_fallback() {
    let def = AppSettings::default();
    assert_eq!(def.ytm_video_max_height, YtmVideoMaxHeight::P1080);
    assert!(!def.ytm_connect_banner_dismissed);
    assert!(!def.ytm_video_panel_hidden);

    let custom = AppSettings {
        ytm_video_max_height: YtmVideoMaxHeight::P720,
        ytm_connect_banner_dismissed: true,
        ytm_video_panel_hidden: true,
        ..Default::default()
    };
    let json = serde_json::to_string(&custom).unwrap();
    assert!(json.contains(r#""YtmVideoPanelHidden":true"#));
    assert!(json.contains(r#""YtmVideoMaxHeight":"720p""#));
    assert!(json.contains(r#""YtmConnectBannerDismissed":true"#));
    let back = AppSettings::parse_lenient(&json).unwrap();
    assert_eq!(back.ytm_video_max_height, YtmVideoMaxHeight::P720);
    assert!(back.ytm_connect_banner_dismissed);

    let bad = AppSettings::parse_lenient(r#"{"YtmVideoMaxHeight":"4k"}"#).unwrap();
    assert_eq!(bad.ytm_video_max_height, YtmVideoMaxHeight::P1080);
}

#[test]
fn ytm_video_autoplay_defaults_false_for_existing_settings_and_round_trips() {
    let def = AppSettings::default();
    assert!(!def.ytm_video_autoplay);
    // An existing native-settings.json without the field upgrades with autoplay off.
    let upgraded =
        AppSettings::parse_lenient(r#"{"YtmEnabled":true,"Volume":0.4}"#).unwrap();
    assert!(upgraded.ytm_enabled);
    assert!(!upgraded.ytm_video_autoplay);

    let custom = AppSettings {
        ytm_video_autoplay: true,
        ..Default::default()
    };
    let json = serde_json::to_string(&custom).unwrap();
    assert!(json.contains(r#""YtmVideoAutoplay":true"#));
    let back = AppSettings::parse_lenient(&json).unwrap();
    assert!(back.ytm_video_autoplay);

    let bad = AppSettings::parse_lenient(r#"{"YtmVideoAutoplay":"yes"}"#).unwrap();
    assert!(!bad.ytm_video_autoplay);
    assert!(!bad.extra.contains_key("YtmVideoAutoplay"));
}

#[test]
fn unknown_extra_keys_from_older_configs_round_trip_untouched() {
    let parsed = AppSettings::parse_lenient(
        r#"{"UiTheme":"legacy-dark","ColorScheme":"light","Volume":0.5}"#,
    )
    .unwrap();
    assert_eq!(parsed.color_scheme, ColorSchemePref::Light);
    assert_eq!(
        parsed.extra.get("UiTheme"),
        Some(&Value::String("legacy-dark".to_owned()))
    );
    let reserialized = serde_json::to_string(&parsed).unwrap();
    assert!(reserialized.contains(r#""UiTheme":"legacy-dark""#));
    assert!(reserialized.contains(r#""ColorScheme":"light""#));
}

#[test]
fn artist_picture_settings_round_trip_with_pascal_case_keys() {
    let set = AppSettings {
        artist_netease: false,
        theaudiodb_key: "adb123".to_owned(),
        fanart_key: "fan456".to_owned(),
        artist_discogs: true,
        discogs_token: "pat_test_123".to_owned(),
        ..AppSettings::default()
    };
    let raw = serde_json::to_string_pretty(&set).unwrap();
    assert!(raw.contains("\"ArtistNetease\": false"));
    assert!(raw.contains("\"TheaudiodbKey\": \"adb123\""));
    assert!(raw.contains("\"FanartKey\": \"fan456\""));
    assert!(raw.contains("\"ArtistDiscogs\": true"));
    assert!(raw.contains("\"DiscogsToken\": \"pat_test_123\""));
    let back = AppSettings::parse_lenient(&raw).unwrap();
    assert!(back.artist_deezer && !back.artist_netease && back.artist_theaudiodb);
    assert!(back.artist_fanart && back.artist_discogs);
    assert_eq!(back.theaudiodb_key, "adb123");
    assert_eq!(back.fanart_key, "fan456");
    assert_eq!(back.discogs_token, "pat_test_123");
}

#[test]
fn lenient_parse_with_many_keys_keeps_valid_fields() {
    // One wrongly typed known field + 1_000 unknown keys.
    let mut obj = serde_json::Map::new();
    for i in 0..1_000 {
        obj.insert(
            format!("Unknown{i}"),
            serde_json::json!({"n": i, "pad": "x".repeat(20)}),
        );
    }
    obj.insert("Volume".to_owned(), serde_json::json!("loud"));
    obj.insert("LibrarySort".to_owned(), serde_json::json!("plays_desc"));
    obj.insert("EqGains".to_owned(), serde_json::json!([1.5, "bad"]));
    let text = serde_json::to_string(&obj).unwrap();
    let s = AppSettings::parse_lenient(&text).expect("lenient");
    assert_eq!(s.volume, 0.5, "the bad field falls back to its default");
    assert_eq!(s.library_sort, "plays_desc");
    assert!(
        s.eq_gains.is_empty(),
        "a field with a bad element is dropped as a whole"
    );
    assert_eq!(s.extra.len(), 1_000);
}

#[test]
fn lyrics_provider_settings_round_trip_with_pascal_case_keys() {
    let defaults = AppSettings::default();
    assert!(
        defaults.lyrics_lrclib
            && defaults.lyrics_netease
            && defaults.lyrics_kugou
            && defaults.lyrics_ovh
    );
    let set = AppSettings {
        lyrics_netease: false,
        lyrics_kugou: false,
        ..AppSettings::default()
    };
    let raw = serde_json::to_string_pretty(&set).unwrap();
    for (key, value) in [
        ("LyricsLrclib", "true"),
        ("LyricsNetease", "false"),
        ("LyricsKugou", "false"),
        ("LyricsOvh", "true"),
    ] {
        assert!(raw.contains(&format!("\"{key}\": {value}")), "{key}: {raw}");
    }
    let back = AppSettings::parse_lenient(&raw).unwrap();
    assert!(back.lyrics_lrclib && !back.lyrics_netease);
    assert!(!back.lyrics_kugou && back.lyrics_ovh);
    // An older file without the keys uses the defaults.
    let old = AppSettings::parse_lenient(r#"{"Volume":0.4}"#).unwrap();
    assert!(old.lyrics_lrclib && old.lyrics_netease && old.lyrics_kugou && old.lyrics_ovh);
}

#[test]
fn lenient_parse_keeps_valid_fields_in_any_key_order() {
    let a = AppSettings::parse_lenient(
        r#"{"CrossfadeSeconds":"x","SomethingNew":1,"Volume":0.9,"EqEnabled":true,"MiniX":"no"}"#,
    )
    .unwrap();
    let b = AppSettings::parse_lenient(
        r#"{"MiniX":"no","EqEnabled":true,"Volume":0.9,"SomethingNew":1,"CrossfadeSeconds":"x"}"#,
    )
    .unwrap();
    for s in [a, b] {
        assert_eq!(
            (s.volume, s.eq_enabled, s.crossfade_seconds),
            (0.9, true, 0)
        );
        // `MiniX` is typed on the merged struct: a bad value falls back to `None` instead of
        // becoming an extra key (the Android struct kept it untyped).
        assert!(s.mini_x.is_none());
        assert_eq!(s.extra.get("SomethingNew"), Some(&Value::from(1)));
    }
}

#[test]
fn listening_history_settings_default_on_and_round_trip_with_linux_keys() {
    let s = AppSettings::parse_lenient(r#"{"Volume":0.4}"#).unwrap();
    assert!(s.listening_stats && s.recap_popups);
    assert!(s.recap_seen_month.is_empty());
    assert_eq!(s.recap_seen_year, 0);

    let s = AppSettings {
        listening_stats: false,
        recap_popups: false,
        recap_seen_month: "2026-11".to_owned(),
        recap_seen_year: 2025,
        ..Default::default()
    };
    let v = serde_json::to_value(&s).unwrap();
    assert_eq!(v["ListeningStats"], false);
    assert_eq!(v["RecapPopups"], false);
    assert_eq!(v["RecapSeenMonth"], "2026-11");
    assert_eq!(v["RecapSeenYear"], 2025);
    let back: AppSettings = serde_json::from_value(v).unwrap();
    assert!(!back.listening_stats && !back.recap_popups);
    assert_eq!(
        (back.recap_seen_month.as_str(), back.recap_seen_year),
        ("2026-11", 2025)
    );
    assert!(
        !back.extra.contains_key("ListeningStats"),
        "typed, not an extra key"
    );
}

#[test]
fn settings_sanitizers() {
    assert_eq!(
        sanitize_eq_gains([f64::NAN, f64::INFINITY, -99.0, 5.5, 99.0]),
        vec![0.0, 0.0, -12.0, 5.5, 12.0]
    );
    assert_eq!(normalize_replay_gain("track"), "track");
    assert_eq!(normalize_replay_gain("album"), "album");
    assert_eq!(normalize_replay_gain("TRACK"), "no");
    assert_eq!(normalize_library_view("artists"), "artists");
    assert_eq!(normalize_library_view("grid"), "albums");
}

#[test]
fn damaged_settings_are_recovered_from_backup_and_save_keeps_a_backup() {
    let _env = TestEnv::new("settings-recover");
    let mut s = AppSettings {
        volume: 0.2,
        ..Default::default()
    };
    s.try_save().unwrap();
    s.volume = 0.7;
    s.try_save().unwrap();
    fs::write(AppSettings::file_path(), "{ broken").unwrap();
    assert_eq!(
        AppSettings::load().volume,
        0.2,
        "the backup is the previous save"
    );
    assert!(AppSettings::corrupt_path().exists());
    assert_eq!(
        AppSettings::load().volume,
        0.2,
        "and it was put back as the live file"
    );
    // A missing live file (not just a damaged one) also recovers from the backup.
    fs::remove_file(AppSettings::file_path()).unwrap();
    assert_eq!(
        AppSettings::load().volume,
        0.2,
        "the missing file is restored"
    );
    assert!(AppSettings::file_path().exists());
    fs::remove_file(AppSettings::backup_path()).unwrap();
    fs::write(AppSettings::file_path(), "[]").unwrap();
    assert_eq!(AppSettings::load().volume, 0.5, "nothing usable: defaults");
}

/// Android 1.0.1 settings file: its five flat PEQ keys and Android-shaped profile are dropped
/// (ADR 0001 C1), while the volume/EQ keys it shares with the desktop still load and sanitise.
const ANDROID_PEQ_SETTINGS: &str = r#"{
    "Volume": 0.8,
    "EqEnabled": true,
    "EqPreset": "BASS",
    "EqGains": [3, 99, -99],
    "PeqEnabled": true,
    "PeqPreampDb": -4.5,
    "PeqAutoPreamp": false,
    "PeqActiveProfile": "HD600",
    "PeqBands": [
        {"Enabled": true, "FilterType": "LSQ", "Freq": 105.0, "Gain": 4.5, "Q": 0.71}
    ],
    "PeqProfiles": [
        {
            "Name": "A",
            "PreampDb": -3,
            "Bands": [{"FreqHz": 100, "GainDb": 3, "Q": 1, "Type": "Pk"}]
        }
    ]
}"#;

#[test]
fn android_peq_keys_are_dropped_and_other_keys_survive() {
    let s = AppSettings::parse_lenient(ANDROID_PEQ_SETTINGS).expect("lenient parse");
    for key in ANDROID_PEQ_KEYS {
        assert!(!s.extra.contains_key(key), "extra still has {key}");
    }
    assert!(
        s.peq_profiles.is_empty(),
        "the Android-shaped profile is dropped"
    );
    assert_eq!(s.peq_profile, PeqProfile::flat());
    assert_eq!(s.volume, 0.8);
    assert!(s.eq_enabled);
    assert_eq!(s.eq_preset, "BASS");
    assert_eq!(s.eq_gains, vec![3.0, 12.0, -12.0]);

    let json = serde_json::to_string(&s).unwrap();
    for key in ANDROID_PEQ_KEYS {
        assert!(
            !json.contains(&format!("\"{key}\"")),
            "{key} was written back: {json}"
        );
    }
}

#[test]
fn ui_state_patch_validates_prefix_and_deletes() {
    assert!(is_ui_state_key("ui.locale"));
    assert!(!is_ui_state_key("ui."));
    assert!(!is_ui_state_key("Volume"));
    assert!(!is_ui_state_key("ui"));

    let mut settings = AppSettings::default();
    settings
        .apply_ui_state_patch(&[
            ("ui.locale".to_owned(), Some(Value::from("vi"))),
            ("ui.recent".to_owned(), Some(serde_json::json!(["a", "b"]))),
        ])
        .unwrap();
    assert_eq!(
        settings.ui_state_entries(),
        vec![
            ("ui.locale".to_owned(), Value::from("vi")),
            (
                "ui.recent".to_owned(),
                serde_json::json!(["a", "b"])
            ),
        ]
    );

    // One bad key rejects the whole patch without touching extra.
    let rejected = settings.apply_ui_state_patch(&[
        ("ui.locale".to_owned(), Some(Value::from("en"))),
        ("AudioDevice".to_owned(), Some(Value::from("hw:evil"))),
    ]);
    assert!(rejected.is_err());
    assert_eq!(settings.extra.get("ui.locale"), Some(&Value::from("vi")));
    assert!(!settings.extra.contains_key("AudioDevice"));

    // None deletes; deleting an absent key is a no-op.
    settings
        .apply_ui_state_patch(&[
            ("ui.locale".to_owned(), None),
            ("ui.missing".to_owned(), None),
        ])
        .unwrap();
    assert!(!settings.extra.contains_key("ui.locale"));

    // The JSON-text wire form drops invalid JSON and non-ui keys.
    let parsed = AppSettings::parse_ui_state_patch(&[
        ("ui.locale".to_owned(), Some("\"en\"".to_owned())),
        ("ui.broken".to_owned(), Some("nope".to_owned())),
        ("Volume".to_owned(), Some("0.9".to_owned())),
        ("ui.recent".to_owned(), None),
    ]);
    assert_eq!(
        parsed,
        vec![
            ("ui.locale".to_owned(), Some(Value::from("en"))),
            ("ui.recent".to_owned(), None),
        ]
    );
}

#[test]
fn android_peq_drop_is_reported_in_the_error_log_on_load() {
    let env = TestEnv::new("settings-peq-log");
    fs::write(AppSettings::file_path(), ANDROID_PEQ_SETTINGS).unwrap();
    assert_eq!(AppSettings::load().volume, 0.8);
    let log = fs::read_to_string(env.app_dir.join("native-error.log")).unwrap();
    let notes = log
        .lines()
        .filter(|line| line.contains("[settings] ignored Android 1.0.1 PEQ data"))
        .count();
    assert_eq!(notes, 1, "{log}");
}
