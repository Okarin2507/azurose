    use serde_json::json;

    use super::*;

    #[test]
    fn the_inheritance_patch_still_finds_its_filter() {
        // A refreshed solver that moved this line would silently drop the fix.
        assert_eq!(CORE.matches(PLAYER_FILTER).count(), 1);
        let core = patched_core();
        assert!(!core.contains(PLAYER_FILTER));
        assert_eq!(core.matches(KEEP_INHERITS).count(), 1);
        // The location write is renamed away (would navigate in a WebView).
        assert!(!core.contains("globalThis.location ="));
        assert!(core.contains("globalThis.__kopuz_loc ="));
    }

    #[test]
    fn pct_roundtrip() {
        assert_eq!(pct_decode("a%3Db%2Fc"), "a=b/c");
        assert_eq!(pct_decode("hello%20world"), "hello world");
        assert_eq!(pct_encode("a=b/c+d"), "a%3Db%2Fc%2Bd");

        assert_eq!(pct_encode("Ab9-_.~"), "Ab9-_.~");
        // '+' decodes to space; malformed escapes pass through literally.
        assert_eq!(pct_decode("a+b"), "a b");
        assert_eq!(pct_decode("%zz"), "%zz");
        assert_eq!(pct_decode("100%"), "100%");
        assert_eq!(pct_decode("%2"), "%2");
    }

    #[test]
    fn extract_signature_cipher() {
        let f = json!({
            "signatureCipher": "s=SCRAMBLED&sp=sig&url=https%3A%2F%2Fr1.googlevideo.com%2Fvideoplayback%3Fn%3DTOKEN"
        });
        let (url, sig, sp) = extract_cipher(&f).unwrap();
        assert_eq!(sig.as_deref(), Some("SCRAMBLED"));
        assert_eq!(sp, "sig");
        assert_eq!(url, "https://r1.googlevideo.com/videoplayback?n=TOKEN");
        assert_eq!(query_param(&url, "n").as_deref(), Some("TOKEN"));

        let cipher = split_signature_cipher(&f).unwrap();
        assert_eq!(cipher.s, "SCRAMBLED");
        assert_eq!(cipher.sp, "sig");
        assert_eq!(cipher.url, url);
        assert!(cipher.has_signature());
        assert!(cipher.needs_n());
    }

    #[test]
    fn extract_plain_url() {
        let f = json!({ "url": "https://r1.googlevideo.com/videoplayback?n=TOKEN" });
        let (url, sig, _) = extract_cipher(&f).unwrap();
        assert!(sig.is_none());
        assert_eq!(query_param(&url, "n").as_deref(), Some("TOKEN"));

        let cipher = split_signature_cipher(&f).unwrap();
        assert_eq!(cipher.s, "");
        assert!(!cipher.has_signature());
        assert!(cipher.needs_n());
    }

    #[test]
    fn cipher_splitting_decodes_percent_encoded_values() {
        let f = json!({
            "signatureCipher": "s=a%3Db%26c&sp=signature&url=https%3A%2F%2Fr1.googlevideo.com%2Fv%3Fx%3D1%26n%3DN"
        });
        let cipher = split_signature_cipher(&f).unwrap();
        assert_eq!(cipher.s, "a=b&c");
        assert_eq!(cipher.sp, "signature");
        assert_eq!(cipher.url, "https://r1.googlevideo.com/v?x=1&n=N");
        assert_eq!(query_param(&cipher.url, "n").as_deref(), Some("N"));
    }

    #[test]
    fn split_signature_cipher_rejects_missing_url_and_missing_fields() {
        let no_url = json!({ "signatureCipher": "s=abc&sp=sig" });
        assert_eq!(
            split_signature_cipher(&no_url).unwrap_err(),
            "signatureCipher missing url"
        );
        let neither = json!({ "itag": 251 });
        assert_eq!(
            split_signature_cipher(&neither).unwrap_err(),
            "format has neither signatureCipher nor url"
        );
    }

    #[test]
    fn replace_n_and_lookup() {
        let url = "https://r1.googlevideo.com/videoplayback?n=OLD&mime=audio";
        assert_eq!(
            replace_query_value(url, "n", "OLD", "NEW"),
            "https://r1.googlevideo.com/videoplayback?n=NEW&mime=audio"
        );
        let responses = json!([
            { "type": "result", "data": { "OLD": "NEW" } },
            { "type": "result", "data": { "SCRAMBLED": "UNSCRAMBLED" } }
        ]);
        assert_eq!(lookup(&responses, "OLD").as_deref(), Some("NEW"));
        assert_eq!(
            lookup(&responses, "SCRAMBLED").as_deref(),
            Some("UNSCRAMBLED")
        );
        assert_eq!(lookup(&responses, "MISSING"), None);
    }

    #[test]
    fn solver_requests_lists_n_then_sig() {
        let url = "https://r1.googlevideo.com/videoplayback?n=TOKEN&itag=251";
        assert_eq!(
            solver_requests(url, Some("SCRAMBLED")),
            vec![
                json!({ "type": "n", "challenges": ["TOKEN"] }),
                json!({ "type": "sig", "challenges": ["SCRAMBLED"] }),
            ]
        );
        // Plain URL with no throttle param: nothing to solve.
        assert!(solver_requests("https://r1.googlevideo.com/v?itag=251", None).is_empty());
        // Empty signature is not a challenge.
        assert_eq!(
            solver_requests(url, Some("")),
            vec![json!({ "type": "n", "challenges": ["TOKEN"] })]
        );
        // The SignatureCipher convenience method agrees.
        let cipher = SignatureCipher {
            url: url.to_owned(),
            s: "SCRAMBLED".to_owned(),
            sp: "sig".to_owned(),
        };
        assert_eq!(
            cipher.solver_requests(),
            solver_requests(url, Some("SCRAMBLED"))
        );
    }

    #[test]
    fn deciphered_url_replaces_n_and_appends_encoded_sig() {
        let cipher = SignatureCipher {
            url: "https://r1.googlevideo.com/videoplayback?n=OLDN&itag=251".to_owned(),
            s: "SCRAMBLED".to_owned(),
            sp: "sig".to_owned(),
        };
        let responses = json!([
            { "type": "result", "data": { "OLDN": "NEWN" } },
            { "type": "result", "data": { "SCRAMBLED": "UN+SCRAMBLED/with=" } }
        ]);
        assert_eq!(
            deciphered_url(&cipher, &responses).unwrap(),
            "https://r1.googlevideo.com/videoplayback?n=NEWN&itag=251&sig=UN%2BSCRAMBLED%2Fwith%3D"
        );

        // Custom sp name is honoured.
        let cipher = SignatureCipher {
            sp: "signature".into(),
            ..cipher
        };
        assert!(
            deciphered_url(&cipher, &responses)
                .unwrap()
                .ends_with("&signature=UN%2BSCRAMBLED%2Fwith%3D")
        );

        // For-format convenience splits first.
        let format = json!({
            "signatureCipher": "s=SCRAMBLED&sp=sig&url=https%3A%2F%2Fr1.googlevideo.com%2Fvideoplayback%3Fn%3DOLDN"
        });
        assert_eq!(
            deciphered_url_for_format(&format, &responses).unwrap(),
            "https://r1.googlevideo.com/videoplayback?n=NEWN&sig=UN%2BSCRAMBLED%2Fwith%3D"
        );
    }

    #[test]
    fn deciphered_url_plain_n_only_and_missing_sig_result() {
        // Plain format: solved n replaces, no sig is appended.
        let cipher = SignatureCipher {
            url: "https://r1.googlevideo.com/videoplayback?n=OLD&itag=140".to_owned(),
            s: String::new(),
            sp: "sig".to_owned(),
        };
        let responses = json!([{ "type": "result", "data": { "OLD": "NEW" } }]);
        assert_eq!(
            deciphered_url(&cipher, &responses).unwrap(),
            "https://r1.googlevideo.com/videoplayback?n=NEW&itag=140"
        );
        // Nothing to solve: URL untouched.
        let plain = SignatureCipher {
            url: "https://r1.googlevideo.com/videoplayback?itag=140".to_owned(),
            s: String::new(),
            sp: "sig".to_owned(),
        };
        assert_eq!(deciphered_url(&plain, &json!([])).unwrap(), plain.url);
        // A signature with no solved result is an error, never a bare append.
        let signed = SignatureCipher {
            s: "SCRAMBLED".into(),
            ..plain
        };
        assert_eq!(
            deciphered_url(&signed, &json!([])).unwrap_err(),
            "signature solve produced no result"
        );
    }

    #[test]
    fn programs_end_with_a_returning_expression_and_need_no_print() {
        let requests = vec![json!({ "type": "n", "challenges": ["TOKEN"] })];

        let install = install_program("var player;", "abc123").unwrap();
        assert!(install.trim_end().ends_with("})()"), "{install}");
        assert!(install.contains("return \"ok\""), "{install}");
        assert!(!install.contains("print("), "{install}");

        let fast = fast_program("abc123", &requests).unwrap();
        assert!(fast.trim_end().ends_with("})()"), "{fast}");
        assert!(fast.contains("return JSON.stringify(out)"), "{fast}");
        assert!(fast.contains(CACHE_MISS), "{fast}");
        assert!(!fast.contains("print("), "{fast}");
        assert!(!fast.contains("console.log"), "{fast}");

        let standalone = standalone_program("var player;", &requests).unwrap();
        assert!(standalone.trim_end().ends_with("})()"));
        assert!(standalone.contains("return JSON.stringify(o.responses)"));
        // The wrapper we append (after the bootstrap) needs no print/stdout.
        let wrapper = standalone
            .rsplit("\n(function(){")
            .next()
            .unwrap_or_default();
        assert!(!wrapper.contains("print("), "{wrapper}");
        assert!(wrapper.starts_with("var o=jsc("), "{wrapper}");
    }

    #[test]
    fn parse_responses_reads_completion_values() {
        let json_text = r#"[{"type":"result","data":{"OLD":"NEW"}}]"#;
        assert_eq!(
            lookup(&parse_responses(json_text).unwrap(), "OLD").as_deref(),
            Some("NEW")
        );
        // Stdout-style multi-line output: the last JSON-array line wins.
        let noisy = format!("solver log line\n{json_text}\n");
        assert_eq!(
            lookup(&parse_responses(&noisy).unwrap(), "OLD").as_deref(),
            Some("NEW")
        );
        // A JSON-encoded string wrapping the result unwraps once.
        let encoded = serde_json::to_string(json_text).unwrap();
        assert_eq!(
            lookup(&parse_responses(&encoded).unwrap(), "OLD").as_deref(),
            Some("NEW")
        );
        // Cache miss and garbage are errors, with the miss named.
        assert!(
            parse_responses(CACHE_MISS)
                .unwrap_err()
                .contains(CACHE_MISS)
        );
        assert!(
            parse_responses("not json")
                .unwrap_err()
                .contains("solver output parse")
        );
    }

    #[test]
    fn player_id_is_stable_and_input_sensitive() {
        assert_eq!(player_id("var a;"), player_id("var a;"));
        assert_ne!(player_id("var a;"), player_id("var b;"));
        let id = player_id("var a;");
        assert_eq!(id.len(), 16);
        assert!(id.bytes().all(|b| b.is_ascii_hexdigit()));
    }

    #[test]
    fn player_url_is_pinned_to_the_ias_variant() {
        let pinned = "https://www.youtube.com/s/player/6b3d0364/player_ias.vflset/en_US/base.js";
        assert_eq!(
            pinned_player_url("/s/player/6b3d0364/player_es6_tcl.vflset/en_US/base.js"),
            pinned
        );
        assert_eq!(
            pinned_player_url(
                "https://www.youtube.com/s/player/6b3d0364/player_es6.vflset/en_US/base.js"
            ),
            pinned
        );
        assert_eq!(
            pinned_player_url("/yts/jsbin/base.js"),
            "https://www.youtube.com/yts/jsbin/base.js"
        );
        assert_eq!(
            pinned_player_url("https://cdn.example.com/base.js"),
            "https://cdn.example.com/base.js"
        );
    }

    #[test]
    fn str_between_basic() {
        assert_eq!(
            str_between(r#"x"jsUrl":"/s/player/abc/base.js"y"#, "\"jsUrl\":\"", "\""),
            Some("/s/player/abc/base.js")
        );
        assert_eq!(str_between("nothing here", "\"jsUrl\":\"", "\""), None);
    }

    #[test]
    fn js_url_extraction_from_a_watch_page_pins_the_ias_variant() {
        let watch =
            r#"{"jsUrl":"\/s\/player\/6b3d0364\/player_es6_tcl.vflset\/en_US\/base.js","other":1}"#;
        assert_eq!(
            extract_player_js_url(watch).as_deref(),
            Some("https://www.youtube.com/s/player/6b3d0364/player_ias.vflset/en_US/base.js")
        );
        assert_eq!(extract_player_js_url("<html>no player</html>"), None);
    }

    #[test]
    fn signature_timestamp_extraction_from_base_js() {
        assert_eq!(
            extract_signature_timestamp("var x={signatureTimestamp:12345,foo:1};"),
            Some(12345)
        );
        assert_eq!(
            extract_signature_timestamp("signatureTimestamp: 98765}"),
            Some(98765)
        );
        assert_eq!(extract_signature_timestamp("var x={};"), None);
    }

    #[test]
    fn replace_query_value_respects_param_boundaries_and_percent_encodes() {
        let url = "https://r1.googlevideo.com/videoplayback?mn=abc&itag=251&n=a%2Bb#frag";
        let out = replace_query_value(url, "n", "a+b", "x+y/z=1");
        assert_eq!(
            out,
            "https://r1.googlevideo.com/videoplayback?mn=abc&itag=251&n=x%2By%2Fz%3D1#frag"
        );
    }
