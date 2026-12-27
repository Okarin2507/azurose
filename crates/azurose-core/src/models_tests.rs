use super::{
    ReplayGain, Track, needs_artist_split, normalize_codec, split_artists, split_artists_slow,
};

#[test]
fn codec_labels_keep_the_legacy_mapping() {
    assert_eq!(normalize_codec("flac", "/m/a.flac"), "FLAC");
    assert_eq!(normalize_codec("Apple Lossless", "/m/a.m4a"), "ALAC");
    assert_eq!(normalize_codec("M4A", "/m/a.m4a"), "AAC");
    assert_eq!(normalize_codec("mp4a.40.2", ""), "AAC");
    assert_eq!(normalize_codec("opus", ""), "OPUS");
    assert_eq!(normalize_codec("Ogg Vorbis", "/m/a.ogg"), "OGG");
    assert_eq!(normalize_codec("MPEG-1 Layer 3", "/m/a.mp3"), "MP3");
    assert_eq!(normalize_codec("", "/m/a.mp3"), "MP3");
    assert_eq!(normalize_codec("", "/m/a.m4a"), "AAC");
    assert_eq!(normalize_codec("weirdcodec", "/m/no-ext"), "WEIRDCOD");
    assert_eq!(normalize_codec("", "/m/no-ext"), "");
}

fn track(codec: &str, path: &str) -> Track {
    Track {
        id: path.to_owned(),
        title: "T".to_owned(),
        artist: "A".to_owned(),
        album: "B".to_owned(),
        duration: 1.0,
        file_path: path.to_owned(),
        track_number: 1,
        disc_number: 1,
        codec: codec.to_owned(),
        sample_rate: 44_100,
        bits_per_sample: 16,
        channels: 2,
        bitrate_kbps: 0,
        src: None,
        replay_gain: Default::default(),
        cover_thumb_path: None,
        cover_full_path: None,
    }
}

#[test]
fn quality_label_stays_identical_and_detects_mixed_codecs() {
    let same = [track("FLAC", "/m/a.flac"), track("flac", "/m/b.flac")];
    assert_eq!(
        Track::album_quality_label_iter(&same).as_deref(),
        Some("FLAC / 16BIT / 44.1KHZ")
    );
    let mixed = [track("FLAC", "/m/a.flac"), track("MP3", "/m/b.mp3")];
    assert_eq!(
        Track::album_quality_label_iter(&mixed).as_deref(),
        Some("MIXED / 16BIT / 44.1KHZ")
    );
}

#[test]
fn split_artists_handles_common_separators_and_exceptions() {
    assert_eq!(
        split_artists("アトラスサウンドチーム; ATLUS GAME MUSIC"),
        vec!["アトラスサウンドチーム", "ATLUS GAME MUSIC"]
    );
    assert_eq!(
        split_artists("战双帕弥什/GhostFinal"),
        vec!["战双帕弥什", "GhostFinal"]
    );
    assert_eq!(
        split_artists("战双帕弥什/Kinoko蘑菇/GhostFinal/Vanguard Sound"),
        vec!["战双帕弥什", "Kinoko蘑菇", "GhostFinal", "Vanguard Sound"]
    );
    assert_eq!(
        split_artists("梶浦由記、椎名豪；澤野弘之"),
        vec!["梶浦由記", "椎名豪", "澤野弘之"]
    );
    assert_eq!(
        split_artists("Robert del Naja feat. Someone"),
        vec!["Robert del Naja", "Someone"]
    );
    assert_eq!(
        split_artists("Ado (feat. B'z / C)"),
        vec!["Ado", "B'z", "C"]
    );
    assert_eq!(split_artists("Ado [ft. Someone]"), vec!["Ado", "Someone"]);
    assert_eq!(
        split_artists("Ado (feat. B'z) & C"),
        vec!["Ado", "B'z", "C"]
    );
    assert_eq!(split_artists("Ado (feat. B'z), C"), vec!["Ado", "B'z", "C"]);
    assert_eq!(
        split_artists("milet × Aimer × 幾田りら"),
        vec!["milet", "Aimer", "幾田りら"]
    );
    assert_eq!(
        split_artists("Wuthering Waves, Aurora Sky & Laura Shigihara"),
        vec!["Wuthering Waves", "Aurora Sky", "Laura Shigihara"]
    );
    assert_eq!(
        split_artists("HOYO-MiX，陈致逸"),
        vec!["HOYO-MiX", "陈致逸"]
    );
    assert_eq!(split_artists("Revo & 梶浦由記"), vec!["Revo", "梶浦由記"]);
    // Preserves whitelisted slash/comma/ampersand artists, "X & The Y" bands, and non-separator substrings.
    assert_eq!(split_artists("AC/DC"), vec!["AC/DC"]);
    assert_eq!(
        split_artists("AC/DC; Metallica"),
        vec!["AC/DC", "Metallica"]
    );
    assert_eq!(
        split_artists("AC/DC / Metallica"),
        vec!["AC/DC", "Metallica"]
    );
    assert_eq!(split_artists("22/7"), vec!["22/7"]);
    assert_eq!(
        split_artists("Simon & Garfunkel"),
        vec!["Simon & Garfunkel"]
    );
    assert_eq!(
        split_artists("Ado, Simon & Garfunkel"),
        vec!["Ado", "Simon & Garfunkel"]
    );
    assert_eq!(
        split_artists("Tyler, The Creator"),
        vec!["Tyler, The Creator"]
    );
    assert_eq!(
        split_artists("Earth, Wind & Fire"),
        vec!["Earth, Wind & Fire"]
    );
    assert_eq!(
        split_artists("Tom Petty & The Heartbreakers"),
        vec!["Tom Petty & The Heartbreakers"]
    );
    assert_eq!(split_artists("Kool & The Gang"), vec!["Kool & The Gang"]);
    assert_eq!(split_artists("R&B"), vec!["R&B"]);
    assert_eq!(split_artists("Daft Punk"), vec!["Daft Punk"]);
    assert_eq!(split_artists("Taylor Swift"), vec!["Taylor Swift"]);
    assert_eq!(split_artists("SPY×FAMILY"), vec!["SPY×FAMILY"]);
    // Deduplicates case-insensitively, handles NUL separators, and ignores empty segments.
    assert_eq!(split_artists("Ado\0B'z"), vec!["Ado", "B'z"]);
    assert_eq!(split_artists("Ado; ado / ADO"), vec!["Ado"]);
    assert!(split_artists("  / ; ").is_empty());
    assert!(split_artists("").is_empty());
}

#[test]
fn dsd_quality_labels_show_the_dsd_rate_not_one_bit() {
    // The DSD codec string is the label, not the `.dsf` extension.
    let mut dsd = track("DSD64", "/m/album-track.dsf");
    dsd.sample_rate = 2_822_400;
    dsd.bits_per_sample = 1;
    assert_eq!(
        Track::album_quality_label_iter([&dsd]).as_deref(),
        Some("DSD64 / 2.8MHZ")
    );

    let mut pcm = track("FLAC", "/m/a.flac");
    pcm.sample_rate = 96_000;
    pcm.bits_per_sample = 24;
    assert_eq!(
        Track::album_quality_label_iter([&pcm]).as_deref(),
        Some("FLAC / 24BIT / 96KHZ")
    );
}

#[test]
fn split_artists_fast_path_matches_the_full_parser() {
    for raw in [
        "Daft Punk",
        "Miles Davis",
        "SPY×FAMILY",
        "R&B",
        "AC/DC",
        "Tyler, The Creator",
        "Ado; B'z",
        "  Miles Davis  ",
        "",
    ] {
        let trimmed = raw.trim();
        let expected = if trimmed.is_empty() {
            Vec::new()
        } else {
            split_artists_slow(trimmed)
        };
        assert_eq!(split_artists(raw), expected, "{raw:?}");
    }
    // A plain credit really does take the fast path (no separator/feature marker).
    assert!(!needs_artist_split("Miles Davis"));
    assert!(needs_artist_split("Daft Punk feat. Pharrell"));
}

fn rg(
    track: Option<f32>,
    tpeak: Option<f32>,
    album: Option<f32>,
    apeak: Option<f32>,
) -> ReplayGain {
    ReplayGain {
        track_gain_db: track,
        track_peak: tpeak,
        album_gain_db: album,
        album_peak: apeak,
    }
}

#[test]
fn replay_gain_factor_follows_mode_fallbacks_and_peak() {
    let tags = rg(Some(-6.0), Some(0.9), Some(-3.0), Some(0.95));
    let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
    assert!(near(tags.factor("track"), 10f32.powf(-6.0 / 20.0)));
    assert!(near(tags.factor("album"), 10f32.powf(-3.0 / 20.0)));
    assert_eq!(tags.factor("no"), 1.0);
    assert_eq!(tags.factor("anything-else"), 1.0);
    // Album mode without album tags uses the track tags; no tags at all is unity.
    assert!(near(
        rg(Some(-6.0), None, None, None).factor("album"),
        10f32.powf(-6.0 / 20.0)
    ));
    assert_eq!(rg(None, Some(0.5), None, None).factor("track"), 1.0);
    // A boost that would clip is limited to 1 / peak.
    assert!(near(
        rg(Some(6.0), Some(0.8), None, None).factor("track"),
        1.25
    ));
    // Without a peak the boost is applied as is.
    assert!(near(
        rg(Some(6.0), None, None, None).factor("track"),
        10f32.powf(6.0 / 20.0)
    ));
    // Garbage never poisons the output: huge gains are clamped, not infinite.
    assert!(
        rg(Some(1000.0), None, None, None)
            .factor("track")
            .is_finite()
    );
    assert!(near(
        rg(Some(1000.0), None, None, None).factor("track"),
        10f32.powf(24.0 / 20.0)
    ));
    assert_eq!(rg(Some(f32::NAN), None, None, None).factor("track"), 1.0);

    // gain_db is the same curve in dB, with no boost/clip above 24 dB.
    assert!(near(tags.gain_db("track"), -6.0));
    assert!(near(tags.gain_db("album"), -3.0));
    assert_eq!(tags.gain_db("no"), 0.0);
    assert!(near(
        rg(Some(6.0), Some(0.8), None, None).gain_db("track"),
        20.0 * 1.25f32.log10()
    ));
    assert_eq!(rg(Some(f32::NAN), None, None, None).gain_db("track"), 0.0);
}

#[test]
fn replay_gain_converts_from_and_to_tags_round_trip() {
    let rg = ReplayGain {
        track_gain_db: Some(-6.5),
        track_peak: Some(0.9375),
        album_gain_db: Some(-3.25),
        album_peak: Some(0.75),
    };
    let tags: crate::replaygain::ReplayGainTags = rg.into();
    assert_eq!(tags.track_gain_db, Some(-6.5f64));
    assert_eq!(tags.track_peak, Some(0.9375f64));
    assert_eq!(tags.album_gain_db, Some(-3.25f64));
    assert_eq!(tags.album_peak, Some(0.75f64));

    let back: ReplayGain = tags.into();
    assert_eq!(back, rg);

    let empty: crate::replaygain::ReplayGainTags = ReplayGain::default().into();
    assert_eq!(empty, crate::replaygain::ReplayGainTags::default());
    assert_eq!(ReplayGain::from(empty), ReplayGain::default());
}
