    use super::*;


    #[test]
    fn coded_reasons_name_why_not_perfect() {
        let hw = AlsaHwParams {
            format: "S32_LE".to_owned(),
            rate: 48_000,
            channels: 2,
        };
        let src = AudioFormat {
            format: "s32".to_owned(),
            rate: 96_000,
            channels: 2,
        };
        let status = evaluate_bit_perfect(Some(&src), true, Some(&hw), 32, None);
        assert_eq!(status.kind, BitPerfectKind::NotPerfect);
        assert_eq!(status.reasons, vec![BitPerfectReason::Resampling]);

        let stereo = AudioFormat { rate: 48_000, ..src.clone() };
        let mono_hw = AlsaHwParams { channels: 1, ..hw.clone() };
        assert_eq!(
            evaluate_bit_perfect(Some(&stereo), true, Some(&mono_hw), 32, None).reasons,
            vec![BitPerfectReason::ChannelMixing]
        );

        let narrow_hw = AlsaHwParams {
            format: "S16_LE".to_owned(),
            ..hw.clone()
        };
        assert_eq!(
            evaluate_bit_perfect(Some(&stereo), true, Some(&narrow_hw), 32, None).reasons,
            vec![BitPerfectReason::BitDepthReduction]
        );

        let lossy = AudioFormat {
            format: "mp3".to_owned(),
            ..stereo.clone()
        };
        let status = evaluate_bit_perfect(Some(&lossy), true, Some(&hw), 0, None);
        assert_eq!(status.kind, BitPerfectKind::Direct);
        assert_eq!(status.reasons, vec![BitPerfectReason::LossyCodec]);

        for (alteration, reason) in [
            ("software volume is on", BitPerfectReason::Volume),
            ("an audio filter is on", BitPerfectReason::Equalizer),
            ("ReplayGain is on", BitPerfectReason::ReplayGain),
            ("playback speed is changed", BitPerfectReason::Resampling),
            ("mpv did not confirm its settings", BitPerfectReason::Other),
        ] {
            let status = evaluate_bit_perfect(Some(&stereo), true, Some(&hw), 32, Some(alteration));
            assert_eq!(status.reasons, vec![reason], "{alteration}");
        }

        let perfect = evaluate_bit_perfect(Some(&stereo), true, Some(&hw), 32, None);
        assert_eq!(perfect.kind, BitPerfectKind::Perfect);
        assert!(perfect.reasons.is_empty());
    }

    #[test]
    fn parses_hw_params_status_cards_and_evaluates_bit_perfect() {
        let raw = "\
access: MMAP_INTERLEAVED
format: S32_LE
subformat: STD
channels: 2
rate: 96000 (96000/1)
period_size: 4800
buffer_size: 19200
";
        let hw = parse_hw_params(raw).unwrap();
        assert_eq!(hw.format, "S32_LE");
        assert_eq!(hw.rate, 96000);
        assert_eq!(hw.channels, 2);

        let src = AudioFormat {
            format: "s32".to_owned(),
            rate: 96000,
            channels: 2,
        };
        assert_eq!(
            evaluate_bit_perfect(Some(&src), true, Some(&hw), 24, None).text,
            "Bit-perfect · 96 kHz · 24-bit · S32_LE"
        );
        assert_eq!(
            evaluate_bit_perfect(Some(&src), true, Some(&hw), 24, None).kind,
            BitPerfectKind::Perfect
        );
        assert_eq!(
            evaluate_bit_perfect(
                Some(&src),
                true,
                Some(&hw),
                24,
                Some("software volume is on")
            )
            .text,
            "Not bit-perfect · software volume is on"
        );
        assert_eq!(
            evaluate_bit_perfect(
                Some(&src),
                true,
                Some(&hw),
                24,
                Some("software volume is on")
            )
            .kind,
            BitPerfectKind::NotPerfect
        );
        assert_eq!(
            evaluate_bit_perfect(None, false, None, 0, None).kind,
            BitPerfectKind::Unknown
        );
        let lossy = AudioFormat {
            format: "mp3".to_owned(),
            rate: 96_000,
            channels: 2,
        };
        assert_eq!(
            evaluate_bit_perfect(Some(&lossy), true, Some(&hw), 0, None).kind,
            BitPerfectKind::Direct
        );
        assert!(parse_hw_params("  closed\n").is_none());
        assert!(status_is_closed("closed\n"));
        assert!(!status_is_closed("state: RUNNING\nowner_pid   : 1234\n"));

        assert_eq!(hw_bits("U24_3LE"), 24);
        assert_eq!(hw_bits("FLOAT_LE"), 24);
        assert_eq!(hw_bits("U32_LE"), 32);
        assert_eq!(AlsaDirect::device_number("alsa/hw:CARD=Pro,DEV=2"), 2);
        assert_eq!(AlsaDirect::device_number("alsa/hw:1,3"), 3);
        let card = parse_card_line(" 1 [Pro            ]: USB-Audio - Topping D10s").unwrap();
        assert_eq!(
            (card.index, card.id.as_str(), card.name.as_str()),
            (1, "Pro", "Topping D10s")
        );
    }

    #[test]
    fn list_devices_reads_proc_asound_without_panic() {
        for d in AlsaDirect::list_devices() {
            assert!(AlsaDirect::is_usb_card(d.card), "{d:?} is not a USB card");
        }
        let _ = AlsaDirect::pcm_is_open("alsa/hw:CARD=DoesNotExist,DEV=0");
        assert!(AlsaDirect::pcm_holders("pipewire/foo").is_empty());
    }
