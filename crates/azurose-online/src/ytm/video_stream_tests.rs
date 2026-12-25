
    use super::*;
    use serde_json::json;
    use std::time::{Duration, UNIX_EPOCH};
    use crate::ytm::player::codec_rank;

    fn fmt(itag: u32, mime: &str, height: Option<u32>, fps: u32) -> Value {
        let mut f = json!({
            "itag": itag,
            "mimeType": mime,
            "url": format!("https://rr1---sn-x.googlevideo.com/videoplayback?itag={itag}&expire=1700003600"),
            "bitrate": 130000,
            "averageBitrate": 128000,
            "audioSampleRate": "48000",
            "approxDurationMs": "212000",
            "fps": fps,
        });
        if let Some(h) = height {
            f["height"] = json!(h);
        }
        f
    }

    fn player(formats: Vec<Value>) -> String {
        json!({
            "playabilityStatus": {"status": "OK"},
            "videoDetails": {"lengthSeconds": "212"},
            "streamingData": {"adaptiveFormats": formats},
        })
        .to_string()
    }

    /// `AZUROSE_TEST_NET=1 cargo test -p azurose-online -- --ignored resolves_a_real`
    #[test]
    #[ignore = "network"]
    fn resolves_a_real_music_video() {
        if std::env::var_os("AZUROSE_TEST_NET").is_none() {
            return;
        }
        let cancel = AtomicBool::new(false);
        let s = resolve_music_video("dQw4w9WgXcQ", 720, None, &cancel).expect("resolves");
        assert!(s.height <= 720 && s.height >= 360, "height {}", s.height);
        assert!(codec_rank(&s.vcodec).is_some());
        if let Some(out) = std::env::var_os("AZUROSE_TEST_VIDEO_OUT") {
            let _ = std::fs::write(out, format!("{}\n{}\n", s.video_url, s.audio_url));
        }
    }

    #[test]
    fn direct_pick_prefers_h264_within_the_height_cap_and_never_av1() {
        let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let raw = player(vec![
            fmt(401, "video/mp4; codecs=\"av01.0.12M.08\"", Some(2160), 30),
            fmt(248, "video/webm; codecs=\"vp9\"", Some(1080), 30),
            fmt(137, "video/mp4; codecs=\"avc1.640028\"", Some(1080), 30),
            fmt(299, "video/mp4; codecs=\"avc1.64002a\"", Some(1080), 60),
            fmt(136, "video/mp4; codecs=\"avc1.4D401F\"", Some(720), 30),
            fmt(251, "audio/webm; codecs=\"opus\"", None, 0),
        ]);
        let s = parse_direct_video_json(&raw, "dQw4w9WgXcQ", 1080, 3, now).unwrap();
        assert!(s.video_url.contains("itag=137"));
        assert!(s.audio_url.contains("itag=251"));
        assert_eq!((s.height, s.auth_epoch), (1080, 3));
        assert_eq!(s.acodec, "opus");

        let s = parse_direct_video_json(&raw, "dQw4w9WgXcQ", 720, 0, now).unwrap();
        assert!(s.video_url.contains("itag=136"));

        // Only AV1 / no audio: nothing usable.
        let av1_only = player(vec![
            fmt(401, "video/mp4; codecs=\"av01.0.12M.08\"", Some(1080), 30),
            fmt(251, "audio/webm; codecs=\"opus\"", None, 0),
        ]);
        assert!(parse_direct_video_json(&av1_only, "dQw4w9WgXcQ", 1080, 0, now).is_none());
        let no_audio = player(vec![fmt(137, "video/mp4; codecs=\"avc1\"", Some(1080), 30)]);
        assert!(parse_direct_video_json(&no_audio, "dQw4w9WgXcQ", 1080, 0, now).is_none());
    }

    #[test]
    fn vp9_is_used_when_no_h264_fits() {
        let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let raw = player(vec![
            fmt(247, "video/webm; codecs=\"vp9\"", Some(720), 30),
            fmt(140, "audio/mp4; codecs=\"mp4a.40.2\"", None, 0),
        ]);
        let s = parse_direct_video_json(&raw, "dQw4w9WgXcQ", 1080, 0, now).unwrap();
        assert_eq!((s.height, s.vcodec.as_str()), (720, "vp9"));
    }

    #[test]
    fn ytdlp_requested_formats_give_video_and_audio_urls() {
        let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let raw = json!({
            "duration": 213.0,
            "requested_formats": [
                {"format_id": "137", "vcodec": "avc1.640028", "acodec": "none", "height": 1080,
                 "url": "https://rr2---sn-y.googlevideo.com/videoplayback?itag=137&expire=1700007200"},
                {"format_id": "251", "vcodec": "none", "acodec": "opus", "abr": 129.5, "asr": 48000,
                 "url": "https://rr2---sn-y.googlevideo.com/videoplayback?itag=251&expire=1700003600"},
            ]
        })
        .to_string();
        let s = parse_ytdlp_video_json(&raw, "dQw4w9WgXcQ", 1, now).unwrap();
        assert!(s.video_url.contains("itag=137") && s.audio_url.contains("itag=251"));
        assert_eq!((s.height, s.abr_kbps, s.asr_hz), (1080, 130, 48000));
        assert_eq!(s.duration_s, Some(213.0));
        // The earlier expiry wins.
        assert!(s.expires_at < UNIX_EPOCH + Duration::from_secs(1_700_003_600));

        let bad_host = raw.replace("rr2---sn-y.googlevideo.com", "evil.example.com");
        assert!(parse_ytdlp_video_json(&bad_host, "dQw4w9WgXcQ", 1, now).is_err());
        assert!(video_format_selector(720).contains("height<=720"));
        assert!(!video_format_selector(720).contains("av01"));
    }
    // --- Pure-Rust music-video resolver offline tests (mock transport) ---

    use std::sync::{Arc, Mutex};

    use crate::ytm::models::{YtmAuthContext, YtmError};
    use crate::ytm::stream::{PlayerTransport, PureRustResolver};

    struct MockVideoTransport {
        visionos: Result<String, YtmError>,
        remix: Result<String, YtmError>,
        watch: Result<String, YtmError>,
        js: Result<String, YtmError>,
        calls: Mutex<Vec<String>>,
    }

    impl MockVideoTransport {
        fn record(&self, name: &str) {
            self.calls.lock().unwrap().push(name.to_owned());
        }
    }

    impl PlayerTransport for MockVideoTransport {
        fn visionos_player(
            &self,
            _video_id: &str,
            _cancel: &AtomicBool,
        ) -> Result<String, YtmError> {
            self.record("visionos");
            self.visionos.clone()
        }

        fn web_remix_player(
            &self,
            _video_id: &str,
            _auth: &YtmAuthContext,
            _signature_timestamp: u64,
            _cancel: &AtomicBool,
        ) -> Result<String, YtmError> {
            self.record("remix");
            self.remix.clone()
        }

        fn watch_page(&self, _video_id: &str, _cancel: &AtomicBool) -> Result<String, YtmError> {
            self.record("watch");
            self.watch.clone()
        }

        fn player_js(&self, _url: &str, _cancel: &AtomicBool) -> Result<String, YtmError> {
            self.record("js");
            self.js.clone()
        }
    }

    fn watch_html() -> String {
        r#"<html>{"jsUrl":"\/s\/player\/test1234\/player_es6_tcl.vflset\/en_US\/base.js"}</html>"#.to_owned()
    }

    fn video_player(formats: serde_json::Value) -> String {
        json!({
            "playabilityStatus": {"status": "OK"},
            "videoDetails": {"lengthSeconds": "212"},
            "streamingData": {"adaptiveFormats": formats},
        })
        .to_string()
    }

    #[test]
    fn pure_resolver_selects_music_video_plain_pair_within_height_cap() {
        let raw = video_player(json!([
            fmt(401, "video/mp4; codecs=\"av01.0.12M.08\"", Some(2160), 30),
            fmt(248, "video/webm; codecs=\"vp9\"", Some(1080), 30),
            fmt(299, "video/mp4; codecs=\"avc1.64002a\"", Some(1080), 60),
            fmt(137, "video/mp4; codecs=\"avc1.640028\"", Some(1080), 30),
            fmt(136, "video/mp4; codecs=\"avc1.4D401F\"", Some(720), 30),
            fmt(251, "audio/webm; codecs=\"opus\"", None, 0),
        ]));
        let mock = Arc::new(MockVideoTransport {
            visionos: Ok(raw),
            remix: Err(YtmError::Permanent("unused".to_owned())),
            watch: Err(YtmError::Permanent("unused".to_owned())),
            js: Err(YtmError::Permanent("unused".to_owned())),
            calls: Mutex::new(Vec::new()),
        });
        let resolver = PureRustResolver::with_transport(mock.clone());
        let cancel = AtomicBool::new(false);
        let stream = resolver
            .resolve_video("dQw4w9WgXcQ", 720, None, &cancel)
            .unwrap();
        assert_eq!(stream.video_id, "dQw4w9WgXcQ");
        assert_eq!(stream.height, 720);
        assert!(stream.vcodec.starts_with("avc1"), "{}", stream.vcodec);
        assert!(stream.video_url.contains("itag=136"), "{}", stream.video_url);
        assert!(stream.audio_url.contains("itag=251"), "{}", stream.audio_url);
        assert_eq!(stream.acodec, "opus");
        assert_eq!(mock.calls.lock().unwrap().as_slice(), ["visionos"]);

        // Invalid id never reaches the transport; live responses are permanent errors.
        assert_eq!(
            resolve_music_video("bad", 720, None, &cancel).unwrap_err(),
            YtmError::InvalidVideoId
        );
        let live = Arc::new(MockVideoTransport {
            visionos: Ok(json!({
                "playabilityStatus": {"status": "OK"},
                "videoDetails": {"isLive": true}
            })
            .to_string()),
            remix: Err(YtmError::Permanent("unused".to_owned())),
            watch: Err(YtmError::Permanent("unused".to_owned())),
            js: Err(YtmError::Permanent("unused".to_owned())),
            calls: Mutex::new(Vec::new()),
        });
        let resolver = PureRustResolver::with_transport(live);
        let err = resolver
            .resolve_video("dQw4w9WgXcQ", 720, None, &cancel)
            .unwrap_err();
        assert!(err.is_permanent());
    }

    #[test]
    fn pure_resolver_deciphers_music_video_from_signed_in_web_remix() {
        let video_cipher = "https%3A%2F%2Frr1.googlevideo.com%2Fvideoplayback%3Fitag%3D136%26n%3Dabc%26expire%3D4102444800";
        let audio_cipher = "https%3A%2F%2Frr1.googlevideo.com%2Fvideoplayback%3Fitag%3D251%26n%3Dabc%26expire%3D4102444800";
        let remix_raw = video_player(json!([
            {
                "itag": 136,
                "mimeType": "video/mp4; codecs=\"avc1.4D401F\"",
                "height": 720,
                "width": 1280,
                "fps": 30,
                "averageBitrate": 1500000,
                "signatureCipher": format!("s=SIGV&sp=sig&url={video_cipher}")
            },
            {
                "itag": 251,
                "mimeType": "audio/webm; codecs=\"opus\"",
                "averageBitrate": 134000,
                "audioSampleRate": "48000",
                "signatureCipher": format!("s=SIGA&sp=sig&url={audio_cipher}")
            }
        ]));
        let mock = Arc::new(MockVideoTransport {
            visionos: Err(YtmError::Transient("visionos failed".to_owned())),
            remix: Ok(remix_raw),
            watch: Ok(watch_html()),
            js: Ok(crate::ytm::solver::FAKE_PLAYER_JS.to_owned()),
            calls: Mutex::new(Vec::new()),
        });
        let resolver = PureRustResolver::with_transport(mock.clone());
        let auth = YtmAuthContext {
            cookies_file: None,
            cookie_header: Some("SAPISID=test".to_owned()),
            sapisid: Some("test".to_owned()),
            auth_user: Some("0".to_owned()),
            account_hint: None,
            auth_epoch: 5,
        };
        let cancel = AtomicBool::new(false);
        let stream = resolver
            .resolve_video("dQw4w9WgXcQ", 720, Some(&auth), &cancel)
            .unwrap();
        assert_eq!(stream.auth_epoch, 5);
        assert_eq!(stream.height, 720);
        assert!(stream.video_url.contains("n=Tcba"), "{}", stream.video_url);
        assert!(stream.video_url.ends_with("&sig=SIGV-S"), "{}", stream.video_url);
        assert!(stream.audio_url.contains("n=Tcba"), "{}", stream.audio_url);
        assert!(stream.audio_url.ends_with("&sig=SIGA-S"), "{}", stream.audio_url);
        let calls = mock.calls.lock().unwrap().clone();
        assert!(calls.contains(&"watch".to_owned()));
        assert!(calls.contains(&"js".to_owned()));
        assert!(calls.contains(&"remix".to_owned()));
    }

    #[test]
    fn video_fallback_prefers_signed_in_web_remix_ahead_of_visionos() {
        let raw = video_player(json!([
            fmt(136, "video/mp4; codecs=\"avc1.4D401F\"", Some(720), 30),
            fmt(251, "audio/webm; codecs=\"opus\"", None, 0),
        ]));
        let mock = Arc::new(MockVideoTransport {
            visionos: Ok(raw.clone()),
            remix: Ok(raw),
            watch: Ok(watch_html()),
            js: Ok(crate::ytm::solver::FAKE_PLAYER_JS.to_owned()),
            calls: Mutex::new(Vec::new()),
        });
        let resolver = PureRustResolver::with_transport(mock.clone());
        let auth = YtmAuthContext {
            cookies_file: None,
            cookie_header: Some("SAPISID=test".to_owned()),
            sapisid: Some("test".to_owned()),
            auth_user: Some("0".to_owned()),
            account_hint: None,
            auth_epoch: 2,
        };
        let cancel = AtomicBool::new(false);
        let stream = resolver
            .resolve_video_fallback("dQw4w9WgXcQ", 720, Some(&auth), &cancel)
            .unwrap();
        assert_eq!(stream.auth_epoch, 2);
        let calls = mock.calls.lock().unwrap().clone();
        assert!(calls.contains(&"remix".to_owned()));
        assert!(!calls.contains(&"visionos".to_owned()));
    }

