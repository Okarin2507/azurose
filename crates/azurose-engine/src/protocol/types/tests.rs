    use azurose_core::{Track, YtmTrack};

    use super::*;

    #[test]
    fn track_ref_carries_local_spec_fields() {
        let track = PlayableTrack::Local(Track {
            id: "/m/a.flac".to_owned(),
            title: "A".to_owned(),
            codec: "FLAC".to_owned(),
            sample_rate: 44_100,
            bits_per_sample: 16,
            bitrate_kbps: 1_000,
            ..Track::default()
        });
        let reference = TrackRef::from(&track);
        assert!(reference.is_local);
        assert_eq!(reference.codec, "FLAC");
        assert_eq!(reference.sample_rate, 44_100);
        assert_eq!(reference.bits_per_sample, 16);
        assert_eq!(reference.bitrate_kbps, 1_000);
    }

    #[test]
    fn track_ref_normalizes_local_codec_names_and_drops_unknown_audio() {
        for (raw, expected) in [
            ("MPEG 1 Layer 3", "MP3"),
            ("Vorbis I", "OGG"),
            ("PCM", "WAV"),
            ("Windows Media Audio", "WMA"),
            ("AUDIO", ""),
        ] {
            let track = PlayableTrack::Local(Track {
                id: format!("/m/{raw}.bin"),
                codec: raw.to_owned(),
                ..Track::default()
            });
            assert_eq!(TrackRef::from(&track).codec, expected, "raw={raw}");
        }
    }

    #[test]
    fn track_ref_carries_album_and_artist_keys_for_local_tracks() {
        let track = PlayableTrack::Local(Track {
            id: "/m/a.flac".to_owned(),
            artist: "Track Artist".to_owned(),
            album: "The Album".to_owned(),
            ..Track::default()
        });
        // An unvalidated reference has no album key: only the coordinator knows the album artist.
        let reference = TrackRef::from(&track);
        assert!(reference.album_key.is_none());
        assert_eq!(reference.artist_key.as_deref(), Some("track artist"));

        // The coordinator resolves the real album artist (compilations differ).
        let reference = TrackRef::from_playable(&track, Some("Various Artists"));
        assert_eq!(
            reference.album_key.as_deref(),
            Some("The Album\u{1f}Various Artists")
        );
    }

    #[test]
    fn track_ref_has_no_artist_key_for_collaboration_credits() {
        let track = PlayableTrack::Local(Track {
            id: "/m/a.flac".to_owned(),
            artist: "Miles Davis feat. John Coltrane".to_owned(),
            album: "The Album".to_owned(),
            ..Track::default()
        });
        // Artist pages use the single-artist key; a collaboration has no page of its own.
        assert!(TrackRef::from(&track).artist_key.is_none());
        assert_eq!(
            TrackRef::from_playable(&track, Some("Miles Davis"))
                .album_key
                .as_deref(),
            Some("The Album\u{1f}Miles Davis")
        );
    }

    #[test]
    fn track_ref_has_no_library_keys_for_streams() {
        let track = PlayableTrack::YouTubeMusic(YtmTrack::new(
            "dQw4w9WgXcQ",
            "Song",
            "Artist",
            "Album",
            213.0,
            None,
            None,
            None,
            None,
        ));
        let reference = TrackRef::from(&track);
        assert!(reference.album_key.is_none());
        assert!(reference.artist_key.is_none());
    }

    #[test]
    fn track_ref_zeroes_spec_fields_for_streams() {
        let track = PlayableTrack::YouTubeMusic(YtmTrack::new(
            "dQw4w9WgXcQ",
            "Song",
            "Artist",
            "Album",
            213.0,
            None,
            None,
            None,
            None,
        ));
        let reference = TrackRef::from(&track);
        assert!(!reference.is_local);
        assert_eq!(reference.codec, "");
        assert_eq!(reference.sample_rate, 0);
        assert_eq!(reference.bits_per_sample, 0);
        assert_eq!(reference.bitrate_kbps, 0);
    }
