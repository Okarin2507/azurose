//! Bit-exact PCM format selection and wire packing for USB Audio Class Type I streams.
//!
//! Per the UAC1 (Type I 2.2.2) and UAC2 (Formats 2.3.1.5) specifications, USB Audio Type I PCM
//! samples are ALWAYS little-endian signed two's complement, MSB-aligned (left-justified) inside
//! `bSubslotSize` bytes with unused LSBs zero-padded:
//! - 2-byte subslot: `S16_LE`
//! - 3-byte subslot: `S24_3LE` (16-bit input is shifted left by 8, LSB = 0x00)
//! - 4-byte subslot: `S32_LE` (16-bit shifted left by 16, 24-bit shifted left by 8 — 100% bit-exact)
//!
//! No dithering, no gain scaling, and no sample-rate conversion ever occur here.

use crate::descriptors::{StreamAltSetting, UacVersion};
use crate::timing::{UsbSpeed, packets_per_sec};

/// Input PCM encoding delivered by the player/decoder (matches Android/Media3 `C.ENCODING_PCM_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputPcmFormat {
    /// 16-bit signed little-endian integer.
    Pcm16Le,
    /// 24-bit signed little-endian packed (3 bytes/sample).
    Pcm24Le,
    /// 24-bit signed big-endian packed (3 bytes/sample).
    Pcm24Be,
    /// 32-bit signed little-endian integer (full 32-bit MSB-aligned).
    Pcm32Le,
    /// 32-bit signed big-endian integer.
    Pcm32Be,
    /// 32-bit IEEE-754 little-endian float (`[-1.0, 1.0)`).
    ///
    /// Android's `c2.android.flac.decoder` outputs 16-bit and 24-bit FLAC as `sample / 2^15` or
    /// `sample / 2^23` in IEEE-754 float32, which is a pure exponent shift (all 16 or 24 bits are
    /// preserved with zero rounding error and recovered bit-for-bit identically).
    PcmFloat32Le,
}

impl InputPcmFormat {
    /// Bytes per individual sample (one channel).
    pub const fn bytes_per_sample(self) -> usize {
        match self {
            Self::Pcm16Le => 2,
            Self::Pcm24Le | Self::Pcm24Be => 3,
            Self::Pcm32Le | Self::Pcm32Be | Self::PcmFloat32Le => 4,
        }
    }

    /// Significant bits carried by this PCM representation when `source_bits` is unknown (0).
    pub const fn default_bits(self) -> u8 {
        match self {
            Self::Pcm16Le => 16,
            Self::Pcm24Le | Self::Pcm24Be | Self::PcmFloat32Le => 24,
            Self::Pcm32Le | Self::Pcm32Be => 32,
        }
    }
}

/// How well an alternate setting's OUT endpoint carries `rate` frames per second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PacketFit {
    /// `wMaxPacketSize` cannot even hold the nominal frames per packet: the stream would run slow.
    TooSmall,
    /// Holds the nominal rate but not an asynchronous DAC asking for ~2% more.
    Tight,
    /// Holds the nominal rate plus the feedback headroom.
    Headroom,
}

/// Checks `alt`'s packet size against `rate` at `speed` (`frame_bytes` = wire bytes per frame).
pub fn packet_fit(alt: &StreamAltSetting, rate: u32, speed: UsbSpeed) -> PacketFit {
    let pps = u64::from(packets_per_sec(speed, alt.out_endpoint.interval).max(1));
    let frame_bytes = alt.frame_bytes().max(1) as u64;
    let mps = u64::from(alt.out_endpoint.max_packet_size);
    let nominal = u64::from(rate).div_ceil(pps);
    // The pacer emits floor(rate/pps) or +1 frames; a fast async DAC can ask for ~2% more.
    let fast = (u64::from(rate) * 102).div_ceil(100 * pps);
    if mps < nominal * frame_bytes {
        PacketFit::TooSmall
    } else if mps < fast * frame_bytes {
        PacketFit::Tight
    } else {
        PacketFit::Headroom
    }
}

fn alt_supports_uac1_rate(alt: &StreamAltSetting, uac_version: UacVersion, rate: u32) -> bool {
    uac_version != UacVersion::Uac1 || alt.uac1_rates.as_ref().is_some_and(|r| r.supports(rate))
}

/// Picks the best bit-perfect PCM alternate setting for a track's exact sample rate, channel
/// count, and bit depth.
///
/// Rules:
/// - Only PCM alternate settings; native-DSD (`RAW_DATA`) alts are never used for PCM.
/// - For UAC1, the altsetting MUST natively support `sample_rate` (zero resampling!).
/// - An endpoint too small for the nominal packet size is never used (it would play slow).
/// - Prefer exact channel match (`channels == wanted_channels`, or stereo fallback for mono input
///   when the DAC only offers stereo — duplicating L -> L+R is lossless).
/// - Prefer `bit_resolution >= wanted_bits` (so hi-res audio is NEVER truncated when a wider
///   altsetting exists), then endpoints with async-feedback packet headroom, and among those the
///   tightest bit depth / subslot size first (e.g., 16-bit track -> 16-bit if offered, else
///   24-bit zero-padded, else 32-bit zero-padded; 24-bit track -> 24-bit, else 32-bit).
/// - Prefer asynchronous endpoints with explicit feedback over adaptive/synchronous.
pub fn select_alt_setting(
    alts: &[StreamAltSetting],
    uac_version: UacVersion,
    speed: UsbSpeed,
    sample_rate: u32,
    input_channels: u8,
    wanted_bits: u8,
) -> Option<&StreamAltSetting> {
    let target_bits = if wanted_bits > 0 { wanted_bits } else { 16 };
    alts.iter()
        .filter(|alt| {
            // Channel compatibility: exact match, or mono duplicated to stereo.
            let ch_ok =
                alt.channels == input_channels || (input_channels == 1 && alt.channels == 2);
            alt.is_pcm()
                && ch_ok
                && alt_supports_uac1_rate(alt, uac_version, sample_rate)
                && packet_fit(alt, sample_rate, speed) != PacketFit::TooSmall
        })
        .min_by_key(|alt| {
            let ch_mismatch = u8::from(alt.channels != input_channels);
            // Strongly prefer not truncating bits (0 = preserves all source bits, 1 = truncates).
            let truncates = u8::from(alt.bit_resolution < target_bits);
            let tight = u8::from(packet_fit(alt, sample_rate, speed) != PacketFit::Headroom);
            // Among non-truncating alts, prefer closest bit_resolution >= target_bits;
            // among truncating alts (if DAC only has 16-bit for a 24-bit file), prefer highest resolution.
            let bit_distance = if alt.bit_resolution >= target_bits {
                alt.bit_resolution - target_bits
            } else {
                u8::MAX - alt.bit_resolution
            };
            let subslot_overhead = alt
                .subslot_bytes
                .saturating_mul(8)
                .saturating_sub(alt.bit_resolution);
            let no_feedback = u8::from(alt.feedback_endpoint.is_none());
            (
                ch_mismatch,
                truncates,
                tight,
                bit_distance,
                subslot_overhead,
                no_feedback,
                alt.alt_setting,
            )
        })
}

/// How a DSD stream travels to the DAC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DsdTransport {
    /// Native DSD on a `RAW_DATA` alt: `subslot_bytes` DSD bytes per channel per wire frame,
    /// earliest byte first (`DSD_U32_BE` for a 4-byte subslot, as Linux `snd-usb-audio` sends).
    Native,
    /// DSD over PCM v1.1: 16 DSD bits per 24-bit PCM sample under an alternating `0x05`/`0xFA`
    /// marker byte, at `dsd_rate / 16`. Only DACs that detect DoP play it as DSD.
    Dop,
}

/// Wire frame rate of `dsd_rate` (1-bit samples per channel per second) on `alt` via `transport`.
pub fn dsd_wire_rate(
    dsd_rate: u32,
    transport: DsdTransport,
    alt: &StreamAltSetting,
) -> Option<u32> {
    let bits_per_frame = match transport {
        DsdTransport::Native => 8 * u32::from(alt.subslot_bytes),
        DsdTransport::Dop => 16,
    };
    (bits_per_frame > 0 && dsd_rate.is_multiple_of(bits_per_frame))
        .then(|| dsd_rate / bits_per_frame)
}

/// Picks the alternate setting that carries `dsd_rate` / `channels` via `transport`, or `None`.
/// `rate_ok(alt, wire_rate)` answers whether the DAC clock runs `wire_rate` for that alt.
pub fn select_dsd_alt_setting(
    alts: &[StreamAltSetting],
    transport: DsdTransport,
    speed: UsbSpeed,
    dsd_rate: u32,
    channels: u8,
    rate_ok: impl Fn(&StreamAltSetting, u32) -> bool,
) -> Option<(&StreamAltSetting, u32)> {
    alts.iter()
        .filter(|alt| alt.channels == channels)
        .filter(|alt| match transport {
            DsdTransport::Native => alt.is_raw_dsd(),
            DsdTransport::Dop => alt.is_pcm() && alt.bit_resolution >= 24 && alt.subslot_bytes >= 3,
        })
        .filter_map(|alt| dsd_wire_rate(dsd_rate, transport, alt).map(|r| (alt, r)))
        .filter(|&(alt, rate)| {
            rate_ok(alt, rate) && packet_fit(alt, rate, speed) != PacketFit::TooSmall
        })
        .min_by_key(|&(alt, rate)| {
            let tight = u8::from(packet_fit(alt, rate, speed) != PacketFit::Headroom);
            // Native: the widest word (fewest wire frames). DoP: the tightest container.
            let size_pref = match transport {
                DsdTransport::Native => 4u8.saturating_sub(alt.subslot_bytes),
                DsdTransport::Dop => alt.subslot_bytes,
            };
            (
                tight,
                size_pref,
                u8::from(alt.feedback_endpoint.is_none()),
                alt.alt_setting,
            )
        })
}

/// Packs interleaved `DSD_U8` byte frames (one byte per channel, MSB = earliest bit) into native
/// DSD wire frames of `subslot_bytes` bytes per channel, earliest byte first. Appends to `out`
/// and returns the number of input **byte frames** consumed (always whole wire frames).
pub fn pack_dsd_native(input: &[u8], channels: u8, subslot_bytes: u8, out: &mut Vec<u8>) -> usize {
    let ch = usize::from(channels);
    let k = usize::from(subslot_bytes);
    if ch == 0 || k == 0 {
        return 0;
    }
    let wire_frames = input.len() / (ch * k);
    out.reserve(wire_frames * ch * k);
    for w in 0..wire_frames {
        let base = w * k * ch;
        for c in 0..ch {
            for i in 0..k {
                out.push(input[base + i * ch + c]);
            }
        }
    }
    wire_frames * k
}

/// Packs interleaved `DSD_U8` byte frames into DoP samples (`subslot_bytes` 3 or 4, little-endian
/// on the wire: `[pad,] later byte, earlier byte, marker`). The marker byte is left `0`: the iso
/// thread stamps the alternating markers as it sends, so they stay continuous across inserted
/// silence. Returns the number of input byte frames consumed (two per wire frame).
pub fn pack_dop(input: &[u8], channels: u8, subslot_bytes: u8, out: &mut Vec<u8>) -> usize {
    let ch = usize::from(channels);
    if ch == 0 || !matches!(subslot_bytes, 3 | 4) {
        return 0;
    }
    let wire_frames = input.len() / (2 * ch);
    out.reserve(wire_frames * ch * usize::from(subslot_bytes));
    for w in 0..wire_frames {
        let base = 2 * w * ch;
        for c in 0..ch {
            let earlier = input[base + c];
            let later = input[base + ch + c];
            if subslot_bytes == 4 {
                out.push(0);
            }
            out.extend_from_slice(&[later, earlier, 0]);
        }
    }
    wire_frames * 2
}

/// Packs input PCM bytes into USB Audio Type I wire bytes (little-endian, MSB-aligned in
/// `out_subslot_bytes` of 2, 3, or 4 bytes per sample).
///
/// Supports `in_channels == out_channels`, and mono (`1`) duplicated cleanly into stereo (`2`).
/// Appends packed bytes to `out` and returns the number of audio frames packed.
pub fn pack_pcm_to_wire(
    input: &[u8],
    in_format: InputPcmFormat,
    in_channels: u8,
    out_channels: u8,
    out_subslot_bytes: u8,
    out: &mut Vec<u8>,
) -> usize {
    let in_ch = in_channels as usize;
    let out_ch = out_channels as usize;
    let in_bps = in_format.bytes_per_sample();
    let in_frame_bytes = in_ch * in_bps;
    if in_frame_bytes == 0 || out_ch == 0 || !matches!(out_subslot_bytes, 2..=4) {
        return 0;
    }
    let frames = input.len() / in_frame_bytes;
    if frames == 0 {
        return 0;
    }
    let out_sub = out_subslot_bytes as usize;
    out.reserve(frames * out_ch * out_sub);

    // Fast exact-copy paths when wire format matches input format directly!
    if in_ch == out_ch {
        match (in_format, out_subslot_bytes) {
            (InputPcmFormat::Pcm16Le, 2)
            | (InputPcmFormat::Pcm24Le, 3)
            | (InputPcmFormat::Pcm32Le, 4) => {
                out.extend_from_slice(&input[..frames * in_frame_bytes]);
                return frames;
            }
            _ => {}
        }
    }

    let mono_to_stereo = in_ch == 1 && out_ch == 2;
    let channels_to_read = if mono_to_stereo { 1 } else { in_ch.min(out_ch) };

    // Size the output once, then write each sample directly into its slot: no per-sample
    // `extend_from_slice` capacity checks on the audio path.
    let out_bytes = frames * out_ch * out_sub;
    out.resize(out.len() + out_bytes, 0);
    let out_start = out.len() - out_bytes;
    let dst = &mut out[out_start..];
    let mut o = 0usize;
    for f in 0..frames {
        let frame_base = f * in_frame_bytes;
        for c in 0..channels_to_read {
            let s = read_sample_as_i32_msb(&input[frame_base + c * in_bps..], in_format);
            write_msb_sample(s, out_subslot_bytes, &mut dst[o..o + out_sub]);
            o += out_sub;
            if mono_to_stereo {
                write_msb_sample(s, out_subslot_bytes, &mut dst[o..o + out_sub]);
                o += out_sub;
            }
        }
        // If output has extra channels beyond input (not mono->stereo), zero-pad them.
        if !mono_to_stereo && out_ch > channels_to_read {
            for _ in channels_to_read..out_ch {
                write_msb_sample(0, out_subslot_bytes, &mut dst[o..o + out_sub]);
                o += out_sub;
            }
        }
    }
    debug_assert_eq!(o, out_bytes);
    frames
}

/// Reads one sample from `src` and returns it as a signed 32-bit MSB-aligned integer (`i32`).
#[inline]
fn read_sample_as_i32_msb(src: &[u8], fmt: InputPcmFormat) -> i32 {
    match fmt {
        InputPcmFormat::Pcm16Le => {
            let s = i16::from_le_bytes([src[0], src[1]]);
            i32::from(s) << 16
        }
        InputPcmFormat::Pcm24Le => {
            // 3-byte signed LE -> bits 31..8, bits 7..0 = 0
            i32::from_le_bytes([0, src[0], src[1], src[2]])
        }
        InputPcmFormat::Pcm24Be => {
            // 3-byte signed BE -> bits 31..8, bits 7..0 = 0
            i32::from_le_bytes([0, src[2], src[1], src[0]])
        }
        InputPcmFormat::Pcm32Le => i32::from_le_bytes([src[0], src[1], src[2], src[3]]),
        InputPcmFormat::Pcm32Be => i32::from_be_bytes([src[0], src[1], src[2], src[3]]),
        InputPcmFormat::PcmFloat32Le => {
            let f = f32::from_le_bytes([src[0], src[1], src[2], src[3]]);
            if !f.is_finite() {
                return 0;
            }
            // Scale by 2^31 in f64: for any i16/2^15 or i24/2^23 value in f32, multiplying by
            // 2^31 is an exact power-of-2 exponent shift yielding `s16 << 16` or `s24 << 8` with
            // ZERO rounding error! Clamp handles +1.0f cleanly without wrapping to i32::MIN.
            let scaled = (f64::from(f) * 2_147_483_648.0).round();
            if scaled >= 2_147_483_647.0 {
                i32::MAX
            } else if scaled <= -2_147_483_648.0 {
                i32::MIN
            } else {
                scaled as i32
            }
        }
    }
}

/// Writes an MSB-aligned signed `i32` into the 2, 3, or 4 little-endian wire bytes at `dst`.
#[inline]
fn write_msb_sample(sample_msb: i32, subslot_bytes: u8, dst: &mut [u8]) {
    let le = sample_msb.to_le_bytes();
    match subslot_bytes {
        2 => dst.copy_from_slice(&le[2..4]),
        3 => dst.copy_from_slice(&le[1..4]),
        4 => dst.copy_from_slice(&le[0..4]),
        _ => {}
    }
}

#[cfg(test)]
#[path = "format_tests.rs"]
mod tests;
