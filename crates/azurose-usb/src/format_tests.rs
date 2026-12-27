use super::*;
use crate::descriptors::parse_raw_descriptors;
use crate::descriptors::tests::{
    sample_uac1_dac_descriptors, sample_uac2_dac_descriptors, sample_uac2_dsd_dac_descriptors,
    sample_uac2_pure_dsd_dac_descriptors,
};

#[test]
fn exhaustive_i16_via_float32_is_bit_exact_for_16_24_32_wire() {
    let mut float_bytes = Vec::with_capacity(65536 * 4);
    for s in i16::MIN..=i16::MAX {
        let f = (s as f32) / 32768.0f32;
        float_bytes.extend_from_slice(&f.to_le_bytes());
    }

    let mut wire16 = Vec::new();
    assert_eq!(
        pack_pcm_to_wire(
            &float_bytes,
            InputPcmFormat::PcmFloat32Le,
            1,
            1,
            2,
            &mut wire16
        ),
        65536
    );
    let mut wire24 = Vec::new();
    assert_eq!(
        pack_pcm_to_wire(
            &float_bytes,
            InputPcmFormat::PcmFloat32Le,
            1,
            1,
            3,
            &mut wire24
        ),
        65536
    );
    let mut wire32 = Vec::new();
    assert_eq!(
        pack_pcm_to_wire(
            &float_bytes,
            InputPcmFormat::PcmFloat32Le,
            1,
            1,
            4,
            &mut wire32
        ),
        65536
    );

    for (idx, s) in (i16::MIN..=i16::MAX).enumerate() {
        let got16 = i16::from_le_bytes([wire16[idx * 2], wire16[idx * 2 + 1]]);
        assert_eq!(got16, s, "S16 mismatch at {s}");

        let exp_le = (i32::from(s) << 16).to_le_bytes();
        assert_eq!(
            &wire24[idx * 3..idx * 3 + 3],
            &exp_le[1..4],
            "S24_3LE mismatch at {s}"
        );
        assert_eq!(
            &wire32[idx * 4..idx * 4 + 4],
            &exp_le[0..4],
            "S32_LE mismatch at {s}"
        );
    }
}

#[test]
fn i24_boundaries_and_stride_via_float32_are_bit_exact() {
    let samples = [
        -8_388_608i32,
        -8_388_607,
        -4_194_304,
        -123_456,
        -1,
        0,
        1,
        123_456,
        4_194_304,
        8_388_606,
        8_388_607,
    ];
    let mut float_bytes = Vec::new();
    for s in samples {
        let f = (s as f32) / 8_388_608.0f32;
        float_bytes.extend_from_slice(&f.to_le_bytes());
    }
    let mut wire24 = Vec::new();
    pack_pcm_to_wire(
        &float_bytes,
        InputPcmFormat::PcmFloat32Le,
        1,
        1,
        3,
        &mut wire24,
    );
    let mut wire32 = Vec::new();
    pack_pcm_to_wire(
        &float_bytes,
        InputPcmFormat::PcmFloat32Le,
        1,
        1,
        4,
        &mut wire32,
    );

    for (i, &s) in samples.iter().enumerate() {
        let exp_msb = (s << 8).to_le_bytes();
        assert_eq!(
            &wire24[i * 3..i * 3 + 3],
            &exp_msb[1..4],
            "24-bit wire mismatch for {s}"
        );
        assert_eq!(
            &wire32[i * 4..i * 4 + 4],
            &exp_msb[0..4],
            "32-bit wire mismatch for {s}"
        );
    }
}

#[test]
fn direct_integer_packing_preserves_every_bit_and_duplicates_mono() {
    // 24-bit packed LE input: [0x11, 0x22, 0x33] (0x332211)
    let in24 = [0x11u8, 0x22, 0x33];
    let mut out32_stereo = Vec::new();
    assert_eq!(
        pack_pcm_to_wire(&in24, InputPcmFormat::Pcm24Le, 1, 2, 4, &mut out32_stereo),
        1
    );
    assert_eq!(
        out32_stereo,
        vec![0x00, 0x11, 0x22, 0x33, 0x00, 0x11, 0x22, 0x33]
    );

    // 32-bit LE passthrough
    let in32 = [0x78u8, 0x56, 0x34, 0x12, 0xF0, 0xDE, 0xBC, 0x9A];
    let mut out32 = Vec::new();
    assert_eq!(
        pack_pcm_to_wire(&in32, InputPcmFormat::Pcm32Le, 2, 2, 4, &mut out32),
        1
    );
    assert_eq!(out32, in32);
}

#[test]
fn alt_setting_selection_matches_bit_depth_and_uac1_rates() {
    let uac2 = parse_raw_descriptors(&sample_uac2_dac_descriptors(), None).unwrap();
    // 16-bit track picks 16-bit alt 3
    let a16 = select_alt_setting(
        &uac2.alt_settings,
        UacVersion::Uac2,
        UsbSpeed::High,
        44_100,
        2,
        16,
    )
    .unwrap();
    assert_eq!(
        (a16.alt_setting, a16.bit_resolution, a16.subslot_bytes),
        (3, 16, 2)
    );
    // 24-bit track picks 24-bit alt 1
    let a24 = select_alt_setting(
        &uac2.alt_settings,
        UacVersion::Uac2,
        UsbSpeed::High,
        192_000,
        2,
        24,
    )
    .unwrap();
    assert_eq!(
        (a24.alt_setting, a24.bit_resolution, a24.subslot_bytes),
        (1, 24, 3)
    );
    // 32-bit track picks 32-bit alt 2
    let a32 = select_alt_setting(
        &uac2.alt_settings,
        UacVersion::Uac2,
        UsbSpeed::High,
        384_000,
        2,
        32,
    )
    .unwrap();
    assert_eq!(
        (a32.alt_setting, a32.bit_resolution, a32.subslot_bytes),
        (2, 32, 4)
    );

    let uac1 = parse_raw_descriptors(&sample_uac1_dac_descriptors(), None).unwrap();
    assert!(
        select_alt_setting(
            &uac1.alt_settings,
            UacVersion::Uac1,
            UsbSpeed::Full,
            96_000,
            2,
            24
        )
        .is_some()
    );
    // 192 kHz is NOT in the UAC1 discrete rate list -> rejected (no resampling!)
    assert!(
        select_alt_setting(
            &uac1.alt_settings,
            UacVersion::Uac1,
            UsbSpeed::Full,
            192_000,
            2,
            24
        )
        .is_none()
    );
}

#[test]
fn pcm_selection_ignores_native_dsd_alts_and_undersized_endpoints() {
    let uac2 = parse_raw_descriptors(&sample_uac2_dsd_dac_descriptors(), None).unwrap();
    for bits in [16, 24, 32] {
        let alt = select_alt_setting(
            &uac2.alt_settings,
            UacVersion::Uac2,
            UsbSpeed::High,
            96_000,
            2,
            bits,
        )
        .unwrap();
        assert!(alt.is_pcm(), "{bits}-bit picked a DSD alt");
    }
    // 768 kHz 24-bit stereo needs 96 frames * 6 B = 576 B per microframe: alt 1 (384 B) is too
    // small, so the 32-bit alt 2 (512 B) is too, and nothing fits.
    assert!(
        select_alt_setting(
            &uac2.alt_settings,
            UacVersion::Uac2,
            UsbSpeed::High,
            768_000,
            2,
            24
        )
        .is_none()
    );
    // 384 kHz 24-bit: alt 1 needs 48 * 6 = 288 B (fits with headroom).
    let a = select_alt_setting(
        &uac2.alt_settings,
        UacVersion::Uac2,
        UsbSpeed::High,
        384_000,
        2,
        24,
    )
    .unwrap();
    assert_eq!(a.alt_setting, 1);
}

#[test]
fn packet_fit_grades_headroom() {
    let uac2 = parse_raw_descriptors(&sample_uac2_dac_descriptors(), None).unwrap();
    let alt1 = &uac2.alt_settings[0]; // 24-bit stereo, 384 B per microframe
    assert_eq!(
        packet_fit(alt1, 384_000, UsbSpeed::High),
        PacketFit::Headroom
    ); // 48 -> 49 frames
    assert_eq!(packet_fit(alt1, 512_000, UsbSpeed::High), PacketFit::Tight); // 64 * 6 = 384, +2% does not fit
    assert_eq!(
        packet_fit(alt1, 520_000, UsbSpeed::High),
        PacketFit::TooSmall
    );
}

#[test]
fn pure_dsd_dac_selects_native_dsd_but_never_pcm() {
    let parsed = parse_raw_descriptors(&sample_uac2_pure_dsd_dac_descriptors(), None).unwrap();
    // No PCM alternate setting exists: PCM configuration returns None (and `configure` maps
    // that to a clean error instead of panicking).
    assert!(
        select_alt_setting(
            &parsed.alt_settings,
            UacVersion::Uac2,
            UsbSpeed::High,
            96_000,
            2,
            24
        )
        .is_none()
    );
    let any = |_: &StreamAltSetting, _: u32| true;
    let (alt, rate) = select_dsd_alt_setting(
        &parsed.alt_settings,
        DsdTransport::Native,
        UsbSpeed::High,
        2_822_400,
        2,
        any,
    )
    .unwrap();
    assert_eq!((alt.alt_setting, alt.subslot_bytes, rate), (1, 4, 88_200));
}

#[test]
fn dsd_alt_selection_native_and_dop() {
    let uac2 = parse_raw_descriptors(&sample_uac2_dsd_dac_descriptors(), None).unwrap();
    let any = |_: &StreamAltSetting, _: u32| true;
    let (n, rate) = select_dsd_alt_setting(
        &uac2.alt_settings,
        DsdTransport::Native,
        UsbSpeed::High,
        2_822_400,
        2,
        any,
    )
    .unwrap();
    assert_eq!((n.alt_setting, rate), (4, 88_200));
    let (d, rate) = select_dsd_alt_setting(
        &uac2.alt_settings,
        DsdTransport::Dop,
        UsbSpeed::High,
        2_822_400,
        2,
        any,
    )
    .unwrap();
    assert_eq!((d.alt_setting, d.subslot_bytes, rate), (1, 3, 176_400));
    // No native DSD alt on a PCM-only DAC; a rejected clock rate is never chosen.
    let pcm_only = parse_raw_descriptors(&sample_uac2_dac_descriptors(), None).unwrap();
    assert!(
        select_dsd_alt_setting(
            &pcm_only.alt_settings,
            DsdTransport::Native,
            UsbSpeed::High,
            2_822_400,
            2,
            any
        )
        .is_none()
    );
    assert!(
        select_dsd_alt_setting(
            &uac2.alt_settings,
            DsdTransport::Dop,
            UsbSpeed::High,
            2_822_400,
            2,
            |_, r| r != 176_400
        )
        .is_none()
    );
    // DoP DSD256 at 705.6 kHz needs 89 frames * 6 B per microframe: too much for alt 1 (384 B).
    assert!(
        select_dsd_alt_setting(
            &uac2.alt_settings,
            DsdTransport::Dop,
            UsbSpeed::High,
            11_289_600,
            2,
            any
        )
        .is_none()
    );
}

#[test]
fn native_dsd_packs_time_ordered_bytes_per_channel() {
    // 4 byte frames of stereo: L0 R0 L1 R1 L2 R2 L3 R3, plus a stray partial frame.
    let input = [0x10, 0x20, 0x11, 0x21, 0x12, 0x22, 0x13, 0x23, 0x14, 0x24];
    let mut out = Vec::new();
    assert_eq!(pack_dsd_native(&input, 2, 4, &mut out), 4);
    assert_eq!(out, [0x10, 0x11, 0x12, 0x13, 0x20, 0x21, 0x22, 0x23]);
}

#[test]
fn dop_packs_two_dsd_bytes_under_a_marker_slot() {
    let input = [0xA0, 0xB0, 0xA1, 0xB1, 0xA2]; // L0 R0 L1 R1 + a partial frame
    let mut out24 = Vec::new();
    assert_eq!(pack_dop(&input, 2, 3, &mut out24), 2);
    assert_eq!(out24, [0xA1, 0xA0, 0, 0xB1, 0xB0, 0]);
    let mut out32 = Vec::new();
    assert_eq!(pack_dop(&input, 2, 4, &mut out32), 2);
    assert_eq!(out32, [0, 0xA1, 0xA0, 0, 0, 0xB1, 0xB0, 0]);
}
