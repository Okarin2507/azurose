//! Pure Windows WASAPI output-menu, hardware-volume math, and bit-perfect evaluation helpers.
//!
//! Kept platform-independent so unit tests run on both Linux and Windows CI without audio hardware.

use azurose_core::backend::{
    AudioFormatInfo, AudioPathInfo, BitPerfectKind, BitPerfectReason, BitPerfectStatus, OutputInfo,
};

use crate::mpv_engine::AudioDevice;

/// Ignore external dB changes smaller than this to prevent rounding feedback loops.
pub(crate) const DB_CHANGE_EPSILON: f64 = 0.05;

/// PipeWire / mpv cubic volume curve in dB: `20 * log10(level^3)`. `0` is silence (`-inf`).
pub(crate) fn cubic_db(level: f64) -> f64 {
    if !level.is_finite() || level <= 0.0 {
        return f64::NEG_INFINITY;
    }
    60.0 * level.min(1.0).log10()
}

/// Computes the target hardware endpoint dB from the pre-direct endpoint baseline (`base_db`),
/// app volume (`0.0..=1.0`), and ReplayGain offset (`rg_db`), clamped to `[min_db, max_db]`.
pub(crate) fn target_endpoint_db(
    base_db: f64,
    app_vol: f64,
    rg_db: f64,
    min_db: f64,
    max_db: f64,
) -> f64 {
    let lo = min_db.min(max_db);
    let hi = min_db.max(max_db);
    if !app_vol.is_finite() || app_vol <= 0.0 {
        return lo;
    }
    let combined = base_db + cubic_db(app_vol) + if rg_db.is_finite() { rg_db } else { 0.0 };
    if !combined.is_finite() {
        lo
    } else {
        combined.clamp(lo, hi)
    }
}

/// Computes the updated endpoint baseline dB when the user changes hardware volume externally
/// (e.g., Windows volume keys or DAC physical buttons) from `prev_hw_db` to `now_hw_db`.
pub(crate) fn base_db_after_external_change(
    base_db: f64,
    target_db: f64,
    prev_hw_db: f64,
    now_hw_db: f64,
    min_db: f64,
    max_db: f64,
) -> Option<f64> {
    if !prev_hw_db.is_finite() || !now_hw_db.is_finite() {
        return None;
    }
    if (now_hw_db - prev_hw_db).abs() < DB_CHANGE_EPSILON {
        return None;
    }
    let lo = min_db.min(max_db);
    let hi = min_db.max(max_db);
    let clamped = (prev_hw_db - lo).abs() < 0.05 || (prev_hw_db - hi).abs() < 0.05;
    let from = if clamped && target_db.is_finite() {
        target_db
    } else {
        prev_hw_db
    };
    let next = (base_db + (now_hw_db - from)).clamp(lo, hi);
    ((next - base_db).abs() >= DB_CHANGE_EPSILON).then_some(next)
}

/// Builds deduplicated Windows output menu entries: System Default (`auto`), shared WASAPI
/// endpoints reported by mpv (`wasapi/...`), then WASAPI Exclusive endpoints (`wasapi-exclusive/...`).
pub(crate) fn build_wasapi_output_infos(
    mpv_devs: &[AudioDevice],
    direct_devs: &[(String, String)],
) -> Vec<OutputInfo> {
    let mut opts = vec![OutputInfo {
        id: "auto".to_owned(),
        label: "System Default".to_owned(),
        is_direct: false,
    }];
    let mut shared: Vec<OutputInfo> = Vec::new();
    for device in mpv_devs {
        let Some(endpoint) = device.name.strip_prefix("wasapi/") else {
            continue;
        };
        if endpoint.is_empty() || shared.iter().any(|o| o.id == device.name) {
            continue;
        }
        shared.push(OutputInfo {
            id: device.name.clone(),
            label: device.description.clone(),
            is_direct: false,
        });
    }
    push_disambiguated(&mut opts, shared);

    let mut direct: Vec<OutputInfo> = Vec::new();
    for (id, label) in direct_devs {
        if id.is_empty() || direct.iter().any(|o| &o.id == id) || opts.iter().any(|o| &o.id == id) {
            continue;
        }
        direct.push(OutputInfo {
            id: id.clone(),
            label: label.clone(),
            is_direct: true,
        });
    }
    push_disambiguated(&mut opts, direct);
    opts
}

fn push_disambiguated(opts: &mut Vec<OutputInfo>, incoming: Vec<OutputInfo>) {
    for opt in incoming {
        let prefix = format!("{} #", opt.label);
        let same = opts
            .iter()
            .filter(|o| {
                o.is_direct == opt.is_direct
                    && (o.label == opt.label || o.label.starts_with(&prefix))
            })
            .count();
        let label = if same > 0 {
            format!("{} #{}", opt.label, same + 1)
        } else {
            opt.label
        };
        opts.push(OutputInfo { label, ..opt });
    }
}

/// Effective integer bit precision of an mpv audio format string (`s16`, `s24`, `s32`, `float`, ...).
/// Returns 0 for unknown formats.
pub(crate) fn mpv_format_bits(format: &str) -> i32 {
    match format.strip_suffix('p').unwrap_or(format) {
        "u8" | "s8" => 8,
        "s16" | "u16" => 16,
        "s24" | "u24" => 24,
        // IEEE 754 f32 carries 24 bits of exact integer precision (23 mantissa + 1 implicit).
        "float" => 24,
        "s32" | "u32" => 32,
        "double" | "s64" | "u64" => 64,
        _ => 0,
    }
}

/// Integer bit depth of a decoded source format (`0` for float / lossy sources).
pub(crate) fn source_integer_bits(info: &AudioFormatInfo) -> i32 {
    match info.format.strip_suffix('p').unwrap_or(&info.format) {
        "u8" | "s8" => 8,
        "s16" | "u16" => 16,
        "s24" | "u24" => 24,
        "s32" | "u32" => 32,
        "s64" | "u64" => 64,
        _ => 0,
    }
}

/// Classifies one mpv sample-alteration string (`get_sample_alteration`) into coded reasons.
pub(crate) fn wasapi_reasons_for_alteration(alteration: &str) -> Vec<BitPerfectReason> {
    let lower = alteration.to_ascii_lowercase();
    if lower.contains("filter") {
        vec![BitPerfectReason::Equalizer]
    } else if lower.contains("volume") {
        vec![BitPerfectReason::Volume]
    } else if lower.contains("replaygain") {
        vec![BitPerfectReason::ReplayGain]
    } else if lower.contains("speed") {
        vec![BitPerfectReason::Resampling]
    } else {
        vec![BitPerfectReason::Other]
    }
}

/// Evaluates bit-perfect status for Windows WASAPI Exclusive output from mpv's reported
/// `audio-params` (`path.input`), `audio-out-params` (`path.output`), track bit depth, and
/// sample-alteration introspection (analogous to `azurose_audio_linux::evaluate_bit_perfect`).
pub(crate) fn evaluate_wasapi_bit_perfect(
    path: &AudioPathInfo,
    track_bits_per_sample: i32,
    sample_alteration: Option<&str>,
) -> BitPerfectStatus {
    let (Some(src), Some(out)) = (path.input.as_ref(), path.output.as_ref()) else {
        return BitPerfectStatus::new(
            BitPerfectKind::Unknown,
            "Active. Play a track to check what reaches the endpoint.",
        );
    };
    let src_int_bits = source_integer_bits(src);
    let lossy = src_int_bits == 0;
    let out_bits = mpv_format_bits(&out.format);
    let src_bits = if track_bits_per_sample > 0 && src_int_bits > 0 {
        track_bits_per_sample.min(src_int_bits)
    } else {
        src_int_bits
    };

    if out.rate != src.rate {
        return BitPerfectStatus::with_reasons(
            BitPerfectKind::NotPerfect,
            format!(
                "Not bit-perfect · resampled {} to {} kHz: the endpoint does not support this rate",
                khz(src.rate),
                khz(out.rate)
            ),
            vec![BitPerfectReason::Resampling],
        );
    }
    if out.channels != src.channels {
        return BitPerfectStatus::with_reasons(
            BitPerfectKind::NotPerfect,
            format!(
                "Not bit-perfect · {} channels mixed to {}",
                src.channels, out.channels
            ),
            vec![BitPerfectReason::ChannelMixing],
        );
    }
    if !lossy && out_bits == 0 {
        return BitPerfectStatus::new(
            BitPerfectKind::Unknown,
            format!(
                "Active. Could not verify WASAPI output sample format ({}).",
                out.format
            ),
        );
    }
    if !lossy && out_bits < src_bits {
        return BitPerfectStatus::with_reasons(
            BitPerfectKind::NotPerfect,
            format!(
                "Not bit-perfect · {src_bits}-bit source reduced to {}",
                out.format
            ),
            vec![BitPerfectReason::BitDepthReduction],
        );
    }
    if lossy {
        return BitPerfectStatus::with_reasons(
            BitPerfectKind::Direct,
            format!(
                "Direct · {} kHz · WASAPI Exclusive ({})",
                khz(out.rate),
                out.format
            ),
            vec![BitPerfectReason::LossyCodec],
        );
    }
    if let Some(altered) = sample_alteration {
        return BitPerfectStatus::with_reasons(
            BitPerfectKind::NotPerfect,
            format!("Not bit-perfect · {altered}"),
            wasapi_reasons_for_alteration(altered),
        );
    }
    BitPerfectStatus::new(
        BitPerfectKind::Perfect,
        format!(
            "Bit-perfect · {} kHz · {src_bits}-bit · WASAPI Exclusive ({})",
            khz(out.rate),
            out.format
        ),
    )
}

fn khz(hz: i32) -> String {
    let v = hz as f64 / 1000.0;
    let s = format!("{v:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fmt(format: &str, rate: i32, channels: i32) -> AudioFormatInfo {
        AudioFormatInfo {
            format: format.to_owned(),
            rate,
            channels,
        }
    }

    #[test]
    fn wasapi_menu_builds_default_shared_and_exclusive_entries() {
        let mpv_devs = vec![
            AudioDevice {
                name: "auto".to_owned(),
                description: "Autoselect device".to_owned(),
            },
            AudioDevice {
                name: "wasapi/{id-1}".to_owned(),
                description: "USB DAC".to_owned(),
            },
            AudioDevice {
                name: "wasapi/{id-2}".to_owned(),
                description: "USB DAC".to_owned(),
            },
            AudioDevice {
                name: "wasapi/{id-1}".to_owned(),
                description: "USB DAC duplicate".to_owned(),
            },
            AudioDevice {
                name: "openal/ignored".to_owned(),
                description: "Ignored".to_owned(),
            },
        ];
        let direct_devs = vec![
            ("wasapi-exclusive/{id-1}".to_owned(), "USB DAC".to_owned()),
            ("wasapi-exclusive/{id-2}".to_owned(), "USB DAC".to_owned()),
        ];

        let menu = build_wasapi_output_infos(&mpv_devs, &direct_devs);
        assert_eq!(menu.len(), 5);
        assert_eq!(menu[0].id, "auto");
        assert!(!menu[0].is_direct);
        assert_eq!(menu[1].id, "wasapi/{id-1}");
        assert_eq!(menu[1].label, "USB DAC");
        assert_eq!(menu[2].id, "wasapi/{id-2}");
        assert_eq!(menu[2].label, "USB DAC #2");
        assert_eq!(menu[3].id, "wasapi-exclusive/{id-1}");
        assert!(menu[3].is_direct);
        assert_eq!(menu[3].label, "USB DAC");
        assert_eq!(menu[4].id, "wasapi-exclusive/{id-2}");
        assert!(menu[4].is_direct);
        assert_eq!(menu[4].label, "USB DAC #2");
    }

    #[test]
    fn wasapi_bit_perfect_reports_perfect_direct_and_degraded_paths() {
        // 24-bit FLAC padded in s32 container reaching s32 exclusive endpoint at same rate.
        let path = AudioPathInfo {
            input: Some(fmt("s32", 96_000, 2)),
            output: Some(fmt("s32", 96_000, 2)),
        };
        let status = evaluate_wasapi_bit_perfect(&path, 24, None);
        assert_eq!(status.kind, BitPerfectKind::Perfect);
        assert!(status.reasons.is_empty());
        assert!(status.text.contains("96 kHz"));
        assert!(status.text.contains("24-bit"));

        // Resampling detected.
        let resampled = AudioPathInfo {
            input: Some(fmt("s16", 44_100, 2)),
            output: Some(fmt("s16", 48_000, 2)),
        };
        let status = evaluate_wasapi_bit_perfect(&resampled, 16, None);
        assert_eq!(status.kind, BitPerfectKind::NotPerfect);
        assert_eq!(status.reasons, vec![BitPerfectReason::Resampling]);

        // Channel mixing detected.
        let mixed = AudioPathInfo {
            input: Some(fmt("s16", 44_100, 6)),
            output: Some(fmt("s16", 44_100, 2)),
        };
        let status = evaluate_wasapi_bit_perfect(&mixed, 16, None);
        assert_eq!(status.kind, BitPerfectKind::NotPerfect);
        assert_eq!(status.reasons, vec![BitPerfectReason::ChannelMixing]);

        // Bit depth reduction detected.
        let truncated = AudioPathInfo {
            input: Some(fmt("s24", 48_000, 2)),
            output: Some(fmt("s16", 48_000, 2)),
        };
        let status = evaluate_wasapi_bit_perfect(&truncated, 24, None);
        assert_eq!(status.kind, BitPerfectKind::NotPerfect);
        assert_eq!(status.reasons, vec![BitPerfectReason::BitDepthReduction]);

        // Lossy (floatp) decoded straight to endpoint.
        let lossy = AudioPathInfo {
            input: Some(fmt("floatp", 48_000, 2)),
            output: Some(fmt("s32", 48_000, 2)),
        };
        let status = evaluate_wasapi_bit_perfect(&lossy, 0, None);
        assert_eq!(status.kind, BitPerfectKind::Direct);
        assert_eq!(status.reasons, vec![BitPerfectReason::LossyCodec]);

        // Sample alteration inside mpv (e.g. software volume).
        let altered = evaluate_wasapi_bit_perfect(&path, 24, Some("software volume is on"));
        assert_eq!(altered.kind, BitPerfectKind::NotPerfect);
        assert_eq!(altered.reasons, vec![BitPerfectReason::Volume]);

        // Unknown output format -> Unknown (never falsely claim bit-depth reduction).
        let unknown_out = AudioPathInfo {
            input: Some(fmt("s24", 48_000, 2)),
            output: Some(fmt("spdif-ac3", 48_000, 2)),
        };
        assert_eq!(
            evaluate_wasapi_bit_perfect(&unknown_out, 24, None).kind,
            BitPerfectKind::Unknown
        );

        // Missing output params -> Unknown.
        let idle = AudioPathInfo {
            input: Some(fmt("s16", 44_100, 2)),
            output: None,
        };
        assert_eq!(
            evaluate_wasapi_bit_perfect(&idle, 16, None).kind,
            BitPerfectKind::Unknown
        );
    }

    #[test]
    fn endpoint_volume_math_preserves_baseline_and_tracks_external_steps() {
        // Baseline -12 dB + app volume 100% + RG 0 dB -> -12 dB.
        assert!((target_endpoint_db(-12.0, 1.0, 0.0, -60.0, 0.0) - (-12.0)).abs() < 1e-6);
        // Zero app volume floors at min_db.
        assert_eq!(target_endpoint_db(-12.0, 0.0, 0.0, -60.0, 0.0), -60.0);
        // ReplayGain +3 dB raises target within ceiling.
        assert!((target_endpoint_db(-12.0, 1.0, 3.0, -60.0, 0.0) - (-9.0)).abs() < 1e-6);
        // External +4 dB hardware adjustment shifts baseline from -12 dB to -8 dB.
        let next = base_db_after_external_change(-12.0, -18.0, -18.0, -14.0, -60.0, 0.0);
        assert!((next.expect("shifted baseline") - (-8.0)).abs() < 1e-6);
        // Tiny rounding noise is ignored.
        assert!(base_db_after_external_change(-12.0, -18.0, -18.0, -18.01, -60.0, 0.0).is_none());
    }
}
