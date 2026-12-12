use std::collections::HashSet;
use std::f64::consts::PI;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const PEQ_MAX_BANDS: usize = 32;
/// Most saved profiles [`sanitize_peq_profiles`] keeps (from the Android core).
pub const PEQ_MAX_PROFILES: usize = 64;
pub const PEQ_MIN_FREQ: f64 = 20.0;
pub const PEQ_MAX_FREQ: f64 = 20_000.0;
pub const PEQ_MIN_GAIN: f64 = -24.0;
pub const PEQ_MAX_GAIN: f64 = 24.0;
pub const PEQ_MIN_Q: f64 = 0.1;
pub const PEQ_MAX_Q: f64 = 20.0;
pub const PEQ_MIN_PREAMP: f64 = -24.0;
pub const PEQ_MAX_PREAMP: f64 = 12.0;
pub const PEQ_MAX_IMPORT_BYTES: usize = 256 * 1024;
pub const PEQ_RESPONSE_SAMPLE_RATE: f64 = 48_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum PeqFilterType {
    #[default]
    Pk,
    Lsq,
    Hsq,
    Lp,
    Hp,
}

impl PeqFilterType {
    pub const ALL: [Self; 5] = [Self::Pk, Self::Lsq, Self::Hsq, Self::Lp, Self::Hp];

    pub fn code(self) -> &'static str {
        match self {
            Self::Pk => "PK",
            Self::Lsq => "LSQ",
            Self::Hsq => "HSQ",
            Self::Lp => "LP",
            Self::Hp => "HP",
        }
    }

    /// Filter type token used in Equalizer APO / Squig.link `.txt` exports.
    /// Uses `LSC`/`HSC` (with Q) for widest Equalizer APO, Peace, AutoEQ, and Squig.link compatibility.
    pub fn apo_code(self) -> &'static str {
        match self {
            Self::Pk => "PK",
            Self::Lsq => "LSC",
            Self::Hsq => "HSC",
            Self::Lp => "LPQ",
            Self::Hp => "HPQ",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pk => "Peaking",
            Self::Lsq => "Low Shelf",
            Self::Hsq => "High Shelf",
            Self::Lp => "Low Pass",
            Self::Hp => "High Pass",
        }
    }

    pub fn uses_gain(self) -> bool {
        !matches!(self, Self::Lp | Self::Hp)
    }

    pub fn next(self) -> Self {
        match self {
            Self::Pk => Self::Lsq,
            Self::Lsq => Self::Hsq,
            Self::Hsq => Self::Lp,
            Self::Lp => Self::Hp,
            Self::Hp => Self::Pk,
        }
    }

    pub fn parse_apo(token: &str) -> Option<Self> {
        match token.trim().to_ascii_uppercase().as_str() {
            "PK" | "PEQ" | "PKQ" | "PEAKING" => Some(Self::Pk),
            "LS" | "LSC" | "LSQ" | "LOWSHELF" => Some(Self::Lsq),
            "HS" | "HSC" | "HSQ" | "HIGHSHELF" => Some(Self::Hsq),
            "LP" | "LPQ" | "LOWPASS" => Some(Self::Lp),
            "HP" | "HPQ" | "HIGHPASS" => Some(Self::Hp),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct PeqBand {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub filter_type: PeqFilterType,
    #[serde(default = "default_freq")]
    pub freq: f64,
    #[serde(default)]
    pub gain: f64,
    #[serde(default = "default_q")]
    pub q: f64,
    /// Keys this build does not know, kept so a newer build's band data survives a save.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn default_true() -> bool {
    true
}

fn default_freq() -> f64 {
    1000.0
}

fn default_q() -> f64 {
    1.41
}

impl Default for PeqBand {
    fn default() -> Self {
        Self {
            enabled: true,
            filter_type: PeqFilterType::Pk,
            freq: 1000.0,
            gain: 0.0,
            q: 1.41,
            extra: Map::new(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct RawBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a0: f64,
    a1: f64,
    a2: f64,
}

/// Normalized (`a0 = 1`) second-order IIR biquad coefficients, for a platform DSP that runs the
/// filters itself (the Android audio path did).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

/// RBJ Audio EQ Cookbook coefficients for `band` at `sample_rate`, normalized to `a0 = 1`.
///
/// Uses the desktop edge handling on every platform (ADR 0001 C1): the centre frequency is clamped
/// to 0.98 × Nyquist, and gain filters within 1e-6 dB of flat are skipped. `None` means the band
/// has no effect (disabled, flat, or a bad sample rate).
pub fn biquad_coeffs(band: &PeqBand, sample_rate: f64) -> Option<BiquadCoeffs> {
    let c = band.raw_biquad(sample_rate)?;
    if !c.a0.is_finite() || c.a0.abs() < 1e-18 {
        return None;
    }
    // Divide (not multiply by 1/a0) so the response matches the 1.0.0 desktop math bit for bit.
    Some(BiquadCoeffs {
        b0: c.b0 / c.a0,
        b1: c.b1 / c.a0,
        b2: c.b2 / c.a0,
        a1: c.a1 / c.a0,
        a2: c.a2 / c.a0,
    })
}

/// Closed-form magnitude of `c` in dB at `freq_hz`, clamped to ±60 dB (desktop behaviour).
pub fn biquad_mag_db(c: &BiquadCoeffs, freq_hz: f64, sample_rate: f64) -> f64 {
    if !freq_hz.is_finite() || freq_hz <= 0.0 || !sample_rate.is_finite() || sample_rate <= 0.0 {
        return 0.0;
    }
    let w = 2.0 * PI * freq_hz / sample_rate;
    let phi = (w * 0.5).sin().powi(2);
    let (b0, b1, b2, a1, a2) = (c.b0, c.b1, c.b2, c.a1, c.a2);
    let num = (b0 + b1 + b2).powi(2) - 4.0 * (b0 * b1 + 4.0 * b0 * b2 + b1 * b2) * phi
        + 16.0 * b0 * b2 * phi * phi;
    let den =
        (1.0 + a1 + a2).powi(2) - 4.0 * (a1 + 4.0 * a2 + a1 * a2) * phi + 16.0 * a2 * phi * phi;
    if num <= 0.0 || den <= 0.0 {
        return -60.0;
    }
    (10.0 * (num / den).log10()).clamp(-60.0, 60.0)
}

/// `db` clamped to the preamp range; non-finite values become 0 dB.
pub fn sanitize_peq_preamp_db(db: f64) -> f64 {
    if db.is_finite() {
        db.clamp(PEQ_MIN_PREAMP, PEQ_MAX_PREAMP)
    } else {
        0.0
    }
}

/// At most [`PEQ_MAX_BANDS`] bands, each sanitized.
pub fn sanitize_peq_bands<'a>(bands: impl IntoIterator<Item = &'a PeqBand>) -> Vec<PeqBand> {
    bands
        .into_iter()
        .take(PEQ_MAX_BANDS)
        .map(PeqBand::sanitized)
        .collect()
}

/// Sanitizes profiles, drops Android 1.0.1-shaped ones (ADR 0001 C1), drops case-insensitive duplicate names (the last one wins, in its original
/// position order) and keeps at most [`PEQ_MAX_PROFILES`] (from the Android core).
pub fn sanitize_peq_profiles<'a>(
    profiles: impl IntoIterator<Item = &'a PeqProfile>,
) -> Vec<PeqProfile> {
    let valid: Vec<PeqProfile> = profiles
        .into_iter()
        .filter(|p| !p.is_android_shaped())
        .map(PeqProfile::sanitized)
        .collect();
    let mut seen: HashSet<String> = HashSet::new();
    let mut cleaned: Vec<PeqProfile> = Vec::new();
    for profile in valid.into_iter().rev() {
        if seen.insert(profile.name.to_lowercase()) {
            cleaned.push(profile);
            if cleaned.len() >= PEQ_MAX_PROFILES {
                break;
            }
        }
    }
    cleaned.reverse();
    cleaned
}

impl PeqBand {
    pub fn new(filter_type: PeqFilterType, freq: f64, gain: f64, q: f64) -> Self {
        Self {
            enabled: true,
            filter_type,
            freq,
            gain,
            q,
            extra: Map::new(),
        }
        .sanitized()
    }

    pub fn sanitized(&self) -> Self {
        let freq = if self.freq.is_finite() {
            self.freq.clamp(PEQ_MIN_FREQ, PEQ_MAX_FREQ)
        } else {
            1000.0
        };
        let gain = if self.filter_type.uses_gain() && self.gain.is_finite() {
            self.gain.clamp(PEQ_MIN_GAIN, PEQ_MAX_GAIN)
        } else {
            0.0
        };
        let q = if self.q.is_finite() {
            self.q.clamp(PEQ_MIN_Q, PEQ_MAX_Q)
        } else {
            default_q()
        };
        Self {
            enabled: self.enabled,
            filter_type: self.filter_type,
            freq,
            gain,
            q,
            extra: self.extra.clone(),
        }
    }

    /// Standard RBJ Audio EQ Cookbook digital biquad coefficients (matches Squig.link and FFmpeg).
    fn raw_biquad(&self, sample_rate: f64) -> Option<RawBiquad> {
        if !self.enabled || !sample_rate.is_finite() || sample_rate <= 0.0 {
            return None;
        }
        let b = self.sanitized();
        let nyquist = sample_rate * 0.5;
        let f0 = b.freq.min(nyquist * 0.98).max(1.0);
        let w0 = 2.0 * PI * f0 / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let q = b.q.max(PEQ_MIN_Q);
        let alpha = sin_w0 / (2.0 * q);

        match b.filter_type {
            PeqFilterType::Pk => {
                if b.gain.abs() < 1e-6 {
                    return None;
                }
                let a = 10f64.powf(b.gain / 40.0);
                Some(RawBiquad {
                    b0: 1.0 + alpha * a,
                    b1: -2.0 * cos_w0,
                    b2: 1.0 - alpha * a,
                    a0: 1.0 + alpha / a,
                    a1: -2.0 * cos_w0,
                    a2: 1.0 - alpha / a,
                })
            }
            PeqFilterType::Lsq => {
                if b.gain.abs() < 1e-6 {
                    return None;
                }
                let a = 10f64.powf(b.gain / 40.0);
                let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
                Some(RawBiquad {
                    b0: a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
                    b1: 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0),
                    b2: a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
                    a0: (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
                    a1: -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0),
                    a2: (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
                })
            }
            PeqFilterType::Hsq => {
                if b.gain.abs() < 1e-6 {
                    return None;
                }
                let a = 10f64.powf(b.gain / 40.0);
                let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
                Some(RawBiquad {
                    b0: a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
                    b1: -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0),
                    b2: a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
                    a0: (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
                    a1: 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0),
                    a2: (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
                })
            }
            PeqFilterType::Lp => Some(RawBiquad {
                b0: (1.0 - cos_w0) * 0.5,
                b1: 1.0 - cos_w0,
                b2: (1.0 - cos_w0) * 0.5,
                a0: 1.0 + alpha,
                a1: -2.0 * cos_w0,
                a2: 1.0 - alpha,
            }),
            PeqFilterType::Hp => Some(RawBiquad {
                b0: (1.0 + cos_w0) * 0.5,
                b1: -(1.0 + cos_w0),
                b2: (1.0 + cos_w0) * 0.5,
                a0: 1.0 + alpha,
                a1: -2.0 * cos_w0,
                a2: 1.0 - alpha,
            }),
        }
    }

    /// Frequency response magnitude of this single band in dB at `freq_hz`.
    pub fn magnitude_db(&self, freq_hz: f64, sample_rate: f64) -> f64 {
        match biquad_coeffs(self, sample_rate) {
            Some(c) => biquad_mag_db(&c, freq_hz, sample_rate),
            None => 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct PeqProfile {
    #[serde(default = "default_profile_name")]
    pub name: String,
    #[serde(default)]
    pub preamp: f64,
    #[serde(default = "default_true")]
    pub auto_preamp: bool,
    #[serde(default)]
    pub bands: Vec<PeqBand>,
    /// Keys this build does not know, kept so a newer build's profile data survives a save.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn default_profile_name() -> String {
    "FLAT".to_owned()
}

impl Default for PeqProfile {
    fn default() -> Self {
        Self::flat()
    }
}

impl PeqProfile {
    pub fn flat() -> Self {
        Self {
            name: "FLAT".to_owned(),
            preamp: 0.0,
            auto_preamp: true,
            bands: Self::default_flat_bands(),
            extra: Map::new(),
        }
    }

    /// Five evenly spaced starter filters (like Squig.link's starter EQ rack) ready to tweak.
    pub fn default_flat_bands() -> Vec<PeqBand> {
        vec![
            PeqBand::new(PeqFilterType::Lsq, 105.0, 0.0, 0.71),
            PeqBand::new(PeqFilterType::Pk, 250.0, 0.0, 1.41),
            PeqBand::new(PeqFilterType::Pk, 1000.0, 0.0, 1.41),
            PeqBand::new(PeqFilterType::Pk, 4000.0, 0.0, 1.41),
            PeqBand::new(PeqFilterType::Hsq, 10000.0, 0.0, 0.71),
        ]
    }

    /// Built-in Parametric EQ presets.
    pub fn builtin_presets() -> Vec<Self> {
        vec![
            Self::flat(),
            Self {
                name: "HARMAN".to_owned(),
                preamp: -5.5,
                auto_preamp: true,
                bands: vec![
                    PeqBand::new(PeqFilterType::Lsq, 105.0, 5.5, 0.71),
                    PeqBand::new(PeqFilterType::Pk, 200.0, -1.5, 0.9),
                    PeqBand::new(PeqFilterType::Pk, 3000.0, 2.5, 1.2),
                    PeqBand::new(PeqFilterType::Hsq, 10000.0, -1.0, 0.71),
                ],
                extra: Map::new(),
            },
            Self {
                name: "BASS".to_owned(),
                preamp: -5.0,
                auto_preamp: true,
                bands: vec![
                    PeqBand::new(PeqFilterType::Lsq, 90.0, 5.0, 0.71),
                    PeqBand::new(PeqFilterType::Pk, 180.0, 1.5, 1.0),
                    PeqBand::new(PeqFilterType::Pk, 1000.0, 0.0, 1.41),
                    PeqBand::new(PeqFilterType::Hsq, 10000.0, 0.0, 0.71),
                ],
                extra: Map::new(),
            },
            Self {
                name: "VOCAL".to_owned(),
                preamp: -3.5,
                auto_preamp: true,
                bands: vec![
                    PeqBand::new(PeqFilterType::Lsq, 120.0, -2.0, 0.71),
                    PeqBand::new(PeqFilterType::Pk, 1200.0, 3.0, 1.1),
                    PeqBand::new(PeqFilterType::Pk, 3200.0, 2.5, 1.5),
                    PeqBand::new(PeqFilterType::Hsq, 9000.0, -1.0, 0.71),
                ],
                extra: Map::new(),
            },
            Self {
                name: "V-SHAPE".to_owned(),
                preamp: -4.5,
                auto_preamp: true,
                bands: vec![
                    PeqBand::new(PeqFilterType::Lsq, 100.0, 4.5, 0.71),
                    PeqBand::new(PeqFilterType::Pk, 800.0, -2.5, 0.8),
                    PeqBand::new(PeqFilterType::Hsq, 6500.0, 4.0, 0.71),
                ],
                extra: Map::new(),
            },
            Self {
                name: "WARM".to_owned(),
                preamp: -3.0,
                auto_preamp: true,
                bands: vec![
                    PeqBand::new(PeqFilterType::Lsq, 140.0, 3.0, 0.65),
                    PeqBand::new(PeqFilterType::Pk, 400.0, 1.0, 1.0),
                    PeqBand::new(PeqFilterType::Hsq, 5500.0, -2.5, 0.71),
                ],
                extra: Map::new(),
            },
        ]
    }

    pub fn find_builtin(name: &str) -> Option<Self> {
        Self::builtin_presets()
            .into_iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
    }

    pub fn is_builtin_name(name: &str) -> bool {
        Self::builtin_presets()
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(name))
    }

    /// True when this profile was written by Android 1.0.1 (`PreampDb`, or a band with `FreqHz` /
    /// `GainDb`), which the desktop shape cannot read. ADR 0001 C1 drops such profiles; serde alone
    /// would accept one with no bands, filling desktop defaults.
    pub fn is_android_shaped(&self) -> bool {
        self.extra.contains_key("PreampDb")
            || self
                .bands
                .iter()
                .any(|b| b.extra.contains_key("FreqHz") || b.extra.contains_key("GainDb"))
    }

    pub fn sanitized(&self) -> Self {
        let name = self.name.trim();
        let name = if name.is_empty() {
            "CUSTOM".to_owned()
        } else {
            name.chars().take(64).collect()
        };
        let bands: Vec<PeqBand> = self
            .bands
            .iter()
            .take(PEQ_MAX_BANDS)
            .map(PeqBand::sanitized)
            .collect();
        let preamp = if self.preamp.is_finite() {
            self.preamp.clamp(PEQ_MIN_PREAMP, PEQ_MAX_PREAMP)
        } else {
            0.0
        };
        Self {
            name,
            preamp,
            auto_preamp: self.auto_preamp,
            bands,
            extra: self.extra.clone(),
        }
    }

    /// Combined filter magnitude response (excluding preamp) in dB at `freq_hz`.
    pub fn response_db(&self, freq_hz: f64) -> f64 {
        self.bands
            .iter()
            .filter(|b| b.enabled)
            .map(|b| b.magnitude_db(freq_hz, PEQ_RESPONSE_SAMPLE_RATE))
            .sum()
    }

    /// Headroom preamp (<= 0 dB) computed from the highest peak across 20 Hz..20 kHz so the
    /// combined PEQ curve never exceeds 0 dBFS.
    pub fn auto_preamp_db(&self) -> f64 {
        const SAMPLES: usize = 400;
        let lo = PEQ_MIN_FREQ.ln();
        let hi = PEQ_MAX_FREQ.ln();
        let mut peak = 0.0_f64;
        for i in 0..=SAMPLES {
            let t = i as f64 / SAMPLES as f64;
            let f = (lo + (hi - lo) * t).exp();
            peak = peak.max(self.response_db(f));
        }
        for b in &self.bands {
            if b.enabled {
                let f = b.sanitized().freq;
                for mult in [0.85, 1.0, 1.18] {
                    let probe = (f * mult).clamp(PEQ_MIN_FREQ, PEQ_MAX_FREQ);
                    peak = peak.max(self.response_db(probe));
                }
            }
        }
        if peak <= 0.05 {
            return 0.0;
        }
        let db = -(peak * 10.0).ceil() / 10.0;
        db.clamp(PEQ_MIN_PREAMP, 0.0)
    }

    pub fn effective_preamp_db(&self) -> f64 {
        if self.auto_preamp {
            self.auto_preamp_db()
        } else if self.preamp.is_finite() {
            self.preamp.clamp(PEQ_MIN_PREAMP, PEQ_MAX_PREAMP)
        } else {
            0.0
        }
    }

    /// Serializes the profile in Equalizer APO / Squig.link `.txt` format.
    pub fn to_apo_text(&self) -> String {
        let p = self.sanitized();
        let preamp = p.effective_preamp_db();
        let mut out = String::new();
        out.push_str(&format!("Preamp: {} dB\n", fmt_db_1(preamp)));
        for (i, b) in p.bands.iter().enumerate() {
            let idx = i + 1;
            let state = if b.enabled { "ON" } else { "OFF" };
            let code = b.filter_type.apo_code();
            let freq = fmt_freq(b.freq);
            let q = fmt_q(b.q);
            if b.filter_type.uses_gain() {
                out.push_str(&format!(
                    "Filter {idx}: {state} {code} Fc {freq} Hz Gain {} dB Q {q}\n",
                    fmt_db_1(b.gain)
                ));
            } else {
                out.push_str(&format!(
                    "Filter {idx}: {state} {code} Fc {freq} Hz Q {q}\n"
                ));
            }
        }
        out
    }

    /// Parses Equalizer APO / Squig.link / AutoEQ `.txt` text, returning `(profile, skipped_unsupported_filters)`.
    pub fn parse_apo_text_detailed(
        text: &str,
        fallback_name: &str,
    ) -> Result<(Self, usize), String> {
        let mut preamp: Option<f64> = None;
        let mut bands = Vec::new();
        let mut saw_filter_line = false;
        let mut skipped_unsupported = 0usize;

        for raw_line in text.lines() {
            let line = raw_line.trim().trim_start_matches('\u{feff}');
            if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
                continue;
            }
            if let Some(rest) = strip_ascii_prefix_ci(line, "preamp:") {
                let num_tok = rest.split_whitespace().next().unwrap_or("");
                let num_tok = num_tok.trim_end_matches(|c: char| c.is_ascii_alphabetic());
                if let Ok(v) = parse_f64_token(num_tok) {
                    preamp = Some(v.clamp(PEQ_MIN_PREAMP, PEQ_MAX_PREAMP));
                }
                continue;
            }
            if strip_ascii_prefix_ci(line, "filter").is_some() {
                saw_filter_line = true;
                match parse_apo_filter_line(line) {
                    ApoLineResult::Band(band) => {
                        if bands.len() < PEQ_MAX_BANDS {
                            bands.push(band);
                        } else {
                            skipped_unsupported += 1;
                        }
                    }
                    ApoLineResult::Unsupported => {
                        skipped_unsupported += 1;
                    }
                    ApoLineResult::Ignored => {}
                }
                continue;
            }
            if strip_ascii_prefix_ci(line, "graphiceq:").is_some() {
                return Err(
                    "GraphicEQ convolution format is not supported; export Parametric EQ (Equalizer APO) from Squig.link".to_owned(),
                );
            }
        }

        if bands.is_empty() && preamp.is_none() {
            if saw_filter_line {
                return Err("No active parametric filters found in file".to_owned());
            }
            return Err(
                "Unrecognized EQ file format (expected Equalizer APO / Squig.link text or JSON)"
                    .to_owned(),
            );
        }

        let name = clean_profile_name(fallback_name);
        let auto_preamp = preamp.is_none();
        let mut profile = Self {
            name,
            preamp: preamp.unwrap_or(0.0),
            auto_preamp,
            bands,
            extra: Map::new(),
        }
        .sanitized();
        if profile.auto_preamp {
            profile.preamp = profile.auto_preamp_db();
        }
        Ok((profile, skipped_unsupported))
    }

    /// Parses `.txt` or `.json`, returning `(profile, skipped_unsupported_filters)`.
    pub fn parse_import_bytes_detailed(
        bytes: &[u8],
        fallback_name: &str,
    ) -> Result<(Self, usize), String> {
        if bytes.len() > PEQ_MAX_IMPORT_BYTES {
            return Err(format!(
                "EQ file exceeds maximum size ({} KB)",
                PEQ_MAX_IMPORT_BYTES / 1024
            ));
        }
        let text =
            std::str::from_utf8(bytes).map_err(|_| "EQ file must be UTF-8 text".to_owned())?;
        let trimmed = text.trim().trim_start_matches('\u{feff}');
        if trimmed.starts_with('{')
            && let Ok(mut parsed) = serde_json::from_str::<PeqProfile>(trimmed)
        {
            if parsed.is_android_shaped() {
                return Err("This EQ file uses the Android 1.0 format, which is not supported".to_owned());
            }
            if parsed.name.trim().is_empty() {
                parsed.name = clean_profile_name(fallback_name);
            }
            // A shared file must not carry arbitrary keys into the settings file.
            parsed.extra.clear();
            for band in &mut parsed.bands {
                band.extra.clear();
            }
            return Ok((parsed.sanitized(), 0));
        }
        Self::parse_apo_text_detailed(trimmed, fallback_name)
    }

    /// Bounded read of a PEQ file (safe even for FIFOs/special files), returning `(profile, skipped)`.
    pub fn import_file_detailed(path: &Path) -> Result<(Self, usize), String> {
        let file = File::open(path).map_err(|e| format!("Cannot read file: {e}"))?;
        let mut bytes = Vec::new();
        file.take(PEQ_MAX_IMPORT_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("Cannot read file: {e}"))?;
        if bytes.len() > PEQ_MAX_IMPORT_BYTES {
            return Err(format!(
                "EQ file exceeds maximum size ({} KB)",
                PEQ_MAX_IMPORT_BYTES / 1024
            ));
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("IMPORTED EQ");
        Self::parse_import_bytes_detailed(&bytes, stem)
    }

    pub fn export_apo_file(&self, dest: &Path) -> Result<(), String> {
        let text = self.to_apo_text();
        fs::write(dest, text.as_bytes()).map_err(|e| format!("Could not write EQ file: {e}"))
    }

    pub fn suggest_export_filename(name: &str) -> String {
        let mut clean = String::new();
        for ch in name.trim().chars() {
            if ch.is_ascii_alphanumeric() || matches!(ch, ' ' | '-' | '_') {
                clean.push(ch);
            } else {
                clean.push('_');
            }
        }
        let clean = clean.trim().trim_matches('_');
        let base = if clean.is_empty() {
            "parametric-eq"
        } else {
            clean
        };
        format!("{base}.txt")
    }
}

fn clean_profile_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        "CUSTOM".to_owned()
    } else {
        trimmed.chars().take(64).collect()
    }
}

fn parse_f64_token(tok: &str) -> Result<f64, ()> {
    let cleaned = tok.trim().replace(',', ".");
    cleaned
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or(())
}

fn strip_ascii_prefix_ci<'a>(s: &'a str, ascii_prefix: &str) -> Option<&'a str> {
    let head = s.get(..ascii_prefix.len())?;
    head.eq_ignore_ascii_case(ascii_prefix)
        .then(|| &s[ascii_prefix.len()..])
}

enum ApoLineResult {
    Band(PeqBand),
    Unsupported,
    Ignored,
}

/// Converts bandwidth in octaves (`BW Oct N`) to equivalent Q factor.
fn bw_oct_to_q(bw_oct: f64) -> Option<f64> {
    if !bw_oct.is_finite() || bw_oct <= 0.0 {
        return None;
    }
    let two_bw = 2f64.powf(bw_oct);
    let denom = two_bw - 1.0;
    if denom <= 1e-9 {
        return None;
    }
    Some((two_bw.sqrt() / denom).clamp(PEQ_MIN_Q, PEQ_MAX_Q))
}

/// Parses one Equalizer APO line such as:
/// `Filter 1: ON PK Fc 32 Hz Gain 8.6 dB Q 0.5`
/// `Filter 2: ON LSC Fc 105 Hz Gain 3.0 dB Q 0.71`
/// `Filter 3: ON PK Fc 500 Hz Gain -2.0 dB BW Oct 0.5`
/// `Filter 4: OFF NONE`
fn parse_apo_filter_line(line: &str) -> ApoLineResult {
    let Some((_, rhs)) = line.split_once(':') else {
        return ApoLineResult::Ignored;
    };
    let tokens: Vec<&str> = rhs.split_whitespace().collect();
    if tokens.len() < 2 {
        return ApoLineResult::Ignored;
    }
    let enabled = match tokens[0].to_ascii_uppercase().as_str() {
        "ON" => true,
        "OFF" => false,
        _ => return ApoLineResult::Ignored,
    };
    let type_tok = tokens[1].to_ascii_uppercase();
    if matches!(type_tok.as_str(), "NONE" | "NO") {
        return ApoLineResult::Ignored;
    }
    let Some(filter_type) = PeqFilterType::parse_apo(&type_tok) else {
        return ApoLineResult::Unsupported;
    };

    let mut freq: Option<f64> = None;
    let mut gain: f64 = 0.0;
    let mut q: Option<f64> = None;

    let mut i = 2;
    while i < tokens.len() {
        let key = tokens[i].to_ascii_uppercase();
        if key == "FC" && i + 1 < tokens.len() {
            let raw = tokens[i + 1];
            let v_tok = raw.trim_end_matches(|c: char| c.is_ascii_alphabetic());
            let mut unit = &raw[v_tok.len()..];
            i += 2;
            // The unit may also be its own token: `Fc 1.5 kHz` (Android 1.0.1 read kHz too).
            if unit.is_empty()
                && let Some(next) = tokens.get(i)
                && (next.eq_ignore_ascii_case("hz") || next.eq_ignore_ascii_case("khz"))
            {
                unit = next;
                i += 1;
            }
            let mult = if unit.eq_ignore_ascii_case("khz") { 1000.0 } else { 1.0 };
            if let Ok(v) = parse_f64_token(v_tok) {
                // `min` also turns an overflow to infinity into the top of the range.
                freq = Some((v * mult).min(PEQ_MAX_FREQ));
            }
            continue;
        }
        if key == "GAIN" && i + 1 < tokens.len() {
            let v_tok = tokens[i + 1].trim_end_matches(|c: char| c.is_ascii_alphabetic());
            if let Ok(v) = parse_f64_token(v_tok) {
                gain = v;
            }
            i += 2;
            continue;
        }
        if key == "Q" && i + 1 < tokens.len() {
            if let Ok(v) = parse_f64_token(tokens[i + 1]) {
                q = Some(v);
            }
            i += 2;
            continue;
        }
        if key == "BW" && i + 2 < tokens.len() && tokens[i + 1].eq_ignore_ascii_case("OCT") {
            if let Ok(bw) = parse_f64_token(tokens[i + 2])
                && let Some(converted) = bw_oct_to_q(bw)
            {
                q = Some(converted);
            }
            i += 3;
            continue;
        }
        i += 1;
    }

    let Some(freq) = freq else {
        return ApoLineResult::Unsupported;
    };
    let default_q_for_type = match filter_type {
        PeqFilterType::Lsq | PeqFilterType::Hsq | PeqFilterType::Lp | PeqFilterType::Hp => 0.707,
        PeqFilterType::Pk => 1.41,
    };
    ApoLineResult::Band(
        PeqBand {
            enabled,
            filter_type,
            freq,
            gain,
            q: q.unwrap_or(default_q_for_type),
            extra: Map::new(),
        }
        .sanitized(),
    )
}

fn fmt_db_1(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    if r.abs() < 0.05 {
        "0.0".to_owned()
    } else {
        format!("{r:.1}")
    }
}

fn fmt_freq(f: f64) -> String {
    let r = (f * 10.0).round() / 10.0;
    if (r - r.round()).abs() < 0.05 {
        format!("{}", r.round() as i64)
    } else {
        format!("{r:.1}")
    }
}

fn fmt_q(q: f64) -> String {
    let r = (q * 100.0).round() / 100.0;
    format!("{r:.2}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_squig_link_apo_text_and_roundtrips() {
        let squig = "\
# Exported from squig.link
Preamp: -5.4 dB
Filter 1: ON PK Fc 32 Hz Gain 8.6 dB Q 0.50
Filter 2: ON LSQ Fc 105 Hz Gain 3.0 dB Q 0.71
Filter 3: OFF PK Fc 500 Hz Gain -2.5 dB Q 1.80
Filter 4: ON HSQ Fc 10000 Hz Gain -2.0 dB Q 0.71
Filter 5: ON LPQ Fc 18000 Hz Q 0.71
Filter 6: ON NONE
";
        let profile = PeqProfile::parse_apo_text_detailed(squig, "Moondrop Blessing 3")
            .unwrap()
            .0;
        assert_eq!(profile.name, "Moondrop Blessing 3");
        assert!(!profile.auto_preamp);
        assert!((profile.preamp + 5.4).abs() < 1e-6);
        assert_eq!(profile.bands.len(), 5);
        assert_eq!(profile.bands[0].filter_type, PeqFilterType::Pk);
        assert!(profile.bands[0].enabled);
        assert_eq!(profile.bands[1].filter_type, PeqFilterType::Lsq);
        assert!(!profile.bands[2].enabled);
        assert_eq!(profile.bands[3].filter_type, PeqFilterType::Hsq);
        assert_eq!(profile.bands[4].filter_type, PeqFilterType::Lp);

        let exported = profile.to_apo_text();
        let reparsed = PeqProfile::parse_apo_text_detailed(&exported, "Again")
            .unwrap()
            .0;
        assert_eq!(reparsed.bands.len(), profile.bands.len());
        assert!((reparsed.preamp - profile.preamp).abs() < 0.05);
        for (a, b) in profile.bands.iter().zip(&reparsed.bands) {
            assert_eq!(a.enabled, b.enabled);
            assert_eq!(a.filter_type, b.filter_type);
            assert!((a.freq - b.freq).abs() < 0.2);
            assert!((a.gain - b.gain).abs() < 0.1);
            assert!((a.q - b.q).abs() < 0.02);
        }
    }

    #[test]
    fn biquad_response_and_auto_preamp_match_physics() {
        let mut p = PeqProfile::flat();
        assert_eq!(p.auto_preamp_db(), 0.0);
        assert!(p.response_db(1000.0).abs() < 1e-6);

        p.bands = vec![PeqBand::new(PeqFilterType::Pk, 1000.0, 6.0, 1.41)];
        // At center frequency, peaking filter gain equals its nominal gain.
        assert!((p.response_db(1000.0) - 6.0).abs() < 0.05);
        // Far away from center frequency, response approaches 0 dB.
        assert!(p.response_db(40.0).abs() < 0.2);
        // Auto preamp negates the +6 dB peak.
        assert!((p.auto_preamp_db() + 6.0).abs() <= 0.15);

        // Low shelf boosts low frequencies and leaves high frequencies flat.
        p.bands = vec![PeqBand::new(PeqFilterType::Lsq, 120.0, 4.0, 0.71)];
        assert!((p.response_db(20.0) - 4.0).abs() < 0.3);
        assert!(p.response_db(10_000.0).abs() < 0.1);

        // High shelf cuts high frequencies and leaves low frequencies flat.
        p.bands = vec![PeqBand::new(PeqFilterType::Hsq, 6000.0, -4.0, 0.71)];
        assert!(p.response_db(100.0).abs() < 0.1);
        assert!(p.response_db(16_000.0) < -3.0);
    }

    #[test]
    fn rejects_invalid_or_graphic_eq_imports_and_handles_multibyte_and_bw_oct() {
        assert!(PeqProfile::parse_apo_text_detailed("GraphicEQ: 25 0; 50 3", "x").is_err());
        assert!(PeqProfile::parse_apo_text_detailed("hello world", "x").is_err());
        // Multi-byte UTF-8 on lines near byte offsets 6/7/10 must never panic.
        let txt = "ab日本語: comment\nPreamp: -2.0 dB\nFilter 1: ON PK Fc 500 Hz Gain 2.0 dB BW Oct 1.0\nFilter 2: ON BP Fc 1000 Hz Q 1.0\n";
        let (p, skipped) = PeqProfile::parse_apo_text_detailed(txt, "UTF8").unwrap();
        assert_eq!(p.bands.len(), 1);
        assert!((p.bands[0].q - 1.414).abs() < 0.01);
        assert_eq!(skipped, 1);
    }

    #[test]
    fn json_import_works_too() {
        let orig = PeqProfile::find_builtin("HARMAN").unwrap();
        let bytes = serde_json::to_vec(&orig).unwrap();
        let parsed = PeqProfile::parse_import_bytes_detailed(&bytes, "fallback")
            .unwrap()
            .0;
        assert_eq!(parsed.name, "HARMAN");
        assert_eq!(parsed.bands.len(), orig.bands.len());
    }

    // ---------------------------------------------------------------------------------------
    // WP2.3 item 3: property test against the plain RBJ reference, C1 edge cases, serde and
    // sanitizer coverage, plus the Android 1.0.1 test suite ported to the desktop API.
    // ---------------------------------------------------------------------------------------

    /// Deterministic xorshift64 PRNG, so the property test needs no extra crate.
    struct XorShift64(u64);

    impl XorShift64 {
        fn new(seed: u64) -> Self {
            Self(seed.max(1))
        }

        fn next_u64(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x
        }

        /// Uniform in `[0, 1)`.
        fn next_f64(&mut self) -> f64 {
            (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
        }

        fn range(&mut self, lo: f64, hi: f64) -> f64 {
            lo + (hi - lo) * self.next_f64()
        }
    }

    /// Plain RBJ Audio EQ Cookbook coefficients (Android's `biquad_coeffs` math), normalized to
    /// `a0 = 1`, with no sanitization, Nyquist clamping or flat-gain skipping.
    fn rbj_reference(
        filter: PeqFilterType,
        f0: f64,
        gain_db: f64,
        q: f64,
        sample_rate: f64,
    ) -> (f64, f64, f64, f64, f64) {
        let w0 = 2.0 * PI * f0 / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);

        let (b0, b1, b2, a0, a1, a2) = match filter {
            PeqFilterType::Pk => {
                let a = 10f64.powf(gain_db / 40.0);
                (
                    1.0 + alpha * a,
                    -2.0 * cos_w0,
                    1.0 - alpha * a,
                    1.0 + alpha / a,
                    -2.0 * cos_w0,
                    1.0 - alpha / a,
                )
            }
            PeqFilterType::Lsq => {
                let a = 10f64.powf(gain_db / 40.0);
                let beta = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) - (a - 1.0) * cos_w0 + beta),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0),
                    a * ((a + 1.0) - (a - 1.0) * cos_w0 - beta),
                    (a + 1.0) + (a - 1.0) * cos_w0 + beta,
                    -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0),
                    (a + 1.0) + (a - 1.0) * cos_w0 - beta,
                )
            }
            PeqFilterType::Hsq => {
                let a = 10f64.powf(gain_db / 40.0);
                let beta = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) + (a - 1.0) * cos_w0 + beta),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0),
                    a * ((a + 1.0) + (a - 1.0) * cos_w0 - beta),
                    (a + 1.0) - (a - 1.0) * cos_w0 + beta,
                    2.0 * ((a - 1.0) - (a + 1.0) * cos_w0),
                    (a + 1.0) - (a - 1.0) * cos_w0 - beta,
                )
            }
            PeqFilterType::Lp => {
                let half = (1.0 - cos_w0) * 0.5;
                (
                    half,
                    1.0 - cos_w0,
                    half,
                    1.0 + alpha,
                    -2.0 * cos_w0,
                    1.0 - alpha,
                )
            }
            PeqFilterType::Hp => {
                let half = (1.0 + cos_w0) * 0.5;
                (
                    half,
                    -(1.0 + cos_w0),
                    half,
                    1.0 + alpha,
                    -2.0 * cos_w0,
                    1.0 - alpha,
                )
            }
        };

        (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0)
    }

    fn assert_coeff_close(actual: f64, expected: f64, ctx: &str) {
        let tolerance = 1e-9 * expected.abs().max(1.0);
        assert!(
            (actual - expected).abs() <= tolerance,
            "{ctx}: got {actual}, expected {expected}"
        );
    }

    /// Property test: for every filter type and several sample rates, `biquad_coeffs` must equal
    /// the plain RBJ formulas (no edge handling) within 1e-9. Cases stay below 0.49 x fs, inside
    /// the sanitizer bounds and above the 1e-6 dB flat-skip threshold, so no desktop edge
    /// handling kicks in.
    #[test]
    fn biquad_coeffs_match_rbj_reference_for_every_filter_type_and_sample_rate() {
        const SAMPLE_RATES: [f64; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];
        let mut rng = XorShift64::new(0x05ee_d233);
        let mut cases = 0usize;

        for filter in PeqFilterType::ALL {
            for sample_rate in SAMPLE_RATES {
                for _ in 0..125 {
                    let max_freq = (sample_rate * 0.48).min(PEQ_MAX_FREQ);
                    let freq = rng.range(PEQ_MIN_FREQ, max_freq);
                    let mut gain = rng.range(PEQ_MIN_GAIN, PEQ_MAX_GAIN);
                    if filter.uses_gain() && gain.abs() <= 0.01 {
                        gain = if gain < 0.0 { -0.02 } else { 0.02 };
                    }
                    let q = rng.range(PEQ_MIN_Q, PEQ_MAX_Q);

                    let band = PeqBand::new(filter, freq, gain, q);
                    let got = biquad_coeffs(&band, sample_rate).unwrap_or_else(|| {
                        panic!(
                            "{filter:?} at {freq} Hz, fs {sample_rate}, gain {gain}, Q {q} returned None"
                        )
                    });
                    let (b0, b1, b2, a1, a2) = rbj_reference(filter, freq, gain, q, sample_rate);
                    let ctx = format!("{filter:?} f0={freq} gain={gain} q={q} fs={sample_rate}");
                    for (index, (actual, expected)) in [
                        (got.b0, b0),
                        (got.b1, b1),
                        (got.b2, b2),
                        (got.a1, a1),
                        (got.a2, a2),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        assert_coeff_close(actual, expected, &format!("{ctx} coeff[{index}]"));
                    }
                    cases += 1;
                }
            }
        }
        assert!(cases >= 2000, "property test only ran {cases} cases");
    }

    #[test]
    fn c1_edge_cases_follow_desktop_behaviour() {
        // ADR 0001 C1: clamp f0 to 0.98 x Nyquist and still return coefficients. Android 1.0.1
        // dropped a band at f0 >= 0.495 x fs instead.
        let sample_rate = 32_000.0;
        let above_nyquist = PeqBand::new(PeqFilterType::Pk, 20_000.0, 6.0, 1.41);
        let got = biquad_coeffs(&above_nyquist, sample_rate)
            .expect("desktop clamps to 0.98 x Nyquist instead of dropping the band");
        let clamped = sample_rate * 0.5 * 0.98;
        let (b0, b1, b2, a1, a2) =
            rbj_reference(PeqFilterType::Pk, clamped, 6.0, 1.41, sample_rate);
        assert_coeff_close(got.b0, b0, "clamped band b0");
        assert_coeff_close(got.b1, b1, "clamped band b1");
        assert_coeff_close(got.b2, b2, "clamped band b2");
        assert_coeff_close(got.a1, a1, "clamped band a1");
        assert_coeff_close(got.a2, a2, "clamped band a2");

        // ADR 0001 C1: desktop skips gain filters below 1e-6 dB, Android skipped below 1e-4 dB.
        let in_between = PeqBand::new(PeqFilterType::Pk, 1000.0, 5e-5, 1.41);
        assert!(
            biquad_coeffs(&in_between, 48_000.0).is_some(),
            "5e-5 dB is above the desktop 1e-6 dB skip threshold"
        );
        let in_between_negative = PeqBand::new(PeqFilterType::Pk, 1000.0, -5e-5, 1.41);
        assert!(biquad_coeffs(&in_between_negative, 48_000.0).is_some());
        let negligible = PeqBand::new(PeqFilterType::Pk, 1000.0, 5e-7, 1.41);
        assert!(biquad_coeffs(&negligible, 48_000.0).is_none());

        // Disabled bands never produce coefficients.
        let mut disabled = PeqBand::new(PeqFilterType::Pk, 1000.0, 6.0, 1.41);
        disabled.enabled = false;
        assert!(biquad_coeffs(&disabled, 48_000.0).is_none());

        assert_eq!(PeqBand::default().q, 1.41);

        // LP/HP use no gain; sanitization zeroes it and the coefficients stay equal.
        for filter in [PeqFilterType::Lp, PeqFilterType::Hp] {
            let flat = PeqBand::new(filter, 1000.0, 0.0, 0.707);
            let boosted = PeqBand::new(filter, 1000.0, 12.0, 0.707);
            assert_eq!(boosted.gain, 0.0, "{filter:?} sanitizes gain to 0");
            assert_eq!(
                biquad_coeffs(&flat, 48_000.0),
                biquad_coeffs(&boosted, 48_000.0),
                "{filter:?} coefficients must ignore gain"
            );
        }
    }

    #[test]
    fn android_shaped_band_json_is_rejected() {
        // Android 1.0.1 wrote PascalCase filter tokens and FreqHz/GainDb band keys; the merged
        // shape is desktop's (ADR 0001 C1), so this must fail rather than be silently migrated.
        let android_band =
            r#"{"Enabled":true,"FilterType":"Pk","FreqHz":100.0,"GainDb":3.0,"Q":1.0}"#;
        assert!(serde_json::from_str::<PeqBand>(android_band).is_err());
    }

    #[test]
    fn desktop_band_and_profile_unknown_keys_round_trip_in_extra() {
        let band_json = serde_json::json!({
            "Enabled": true,
            "FilterType": "PK",
            "Freq": 1000.0,
            "Gain": 3.0,
            "Q": 1.41,
            "ZzFutureBandKey": { "nested": [1, 2, 3] },
        });
        let band: PeqBand = serde_json::from_value(band_json.clone()).unwrap();
        assert_eq!(
            band.extra.get("ZzFutureBandKey"),
            Some(&serde_json::json!({ "nested": [1, 2, 3] }))
        );
        assert_eq!(serde_json::to_value(&band).unwrap(), band_json);
        let reparsed: PeqBand =
            serde_json::from_value(serde_json::to_value(&band).unwrap()).unwrap();
        assert_eq!(reparsed, band);

        let profile_json = serde_json::json!({
            "Name": "Future",
            "Preamp": -2.0,
            "AutoPreamp": false,
            "Bands": [band_json],
            "ZzFutureProfileKey": "kept",
        });
        let profile: PeqProfile = serde_json::from_value(profile_json.clone()).unwrap();
        assert_eq!(
            profile.extra.get("ZzFutureProfileKey"),
            Some(&serde_json::json!("kept"))
        );
        assert_eq!(
            profile.bands[0].extra.get("ZzFutureBandKey"),
            Some(&serde_json::json!({ "nested": [1, 2, 3] }))
        );
        assert_eq!(serde_json::to_value(&profile).unwrap(), profile_json);
        let reparsed: PeqProfile =
            serde_json::from_value(serde_json::to_value(&profile).unwrap()).unwrap();
        assert_eq!(reparsed, profile);
    }

    fn profile(name: &str, preamp: f64) -> PeqProfile {
        PeqProfile {
            name: name.to_owned(),
            preamp,
            auto_preamp: false,
            bands: Vec::new(),
            extra: Map::new(),
        }
    }

    #[test]
    fn sanitizers_clamp_cap_and_dedupe_profiles() {
        assert_eq!(sanitize_peq_preamp_db(99.0), PEQ_MAX_PREAMP);
        assert_eq!(sanitize_peq_preamp_db(-99.0), PEQ_MIN_PREAMP);
        assert_eq!(sanitize_peq_preamp_db(f64::NAN), 0.0);
        assert_eq!(sanitize_peq_preamp_db(f64::INFINITY), 0.0);
        assert_eq!(profile("X", 99.0).sanitized().preamp, PEQ_MAX_PREAMP);
        assert_eq!(profile("X", f64::NEG_INFINITY).sanitized().preamp, 0.0);

        let band = PeqBand {
            enabled: true,
            filter_type: PeqFilterType::Lp,
            freq: 99_999.0,
            gain: 15.0,
            q: f64::NAN,
            extra: Map::new(),
        }
        .sanitized();
        assert_eq!(band.freq, PEQ_MAX_FREQ);
        assert_eq!(band.gain, 0.0);
        assert_eq!(band.q, 1.41, "desktop default Q, not Android's per-type 0.707");

        let many_bands: Vec<PeqBand> = (0..PEQ_MAX_BANDS + 5)
            .map(|i| PeqBand::new(PeqFilterType::Pk, 100.0 + i as f64, 6.0, 1.0))
            .collect();
        assert_eq!(sanitize_peq_bands(&many_bands).len(), PEQ_MAX_BANDS);

        let cleaned = sanitize_peq_profiles(&[
            profile("   ", 0.0),
            profile("HD600", -2.0),
            profile("IE600", -4.0),
            profile(" hd600 ", -5.5),
        ]);
        assert_eq!(cleaned.len(), 3);
        // Desktop keeps an empty name as "CUSTOM"; Android dropped such a profile.
        assert_eq!(cleaned[0].name, "CUSTOM");
        assert_eq!(cleaned[1].name, "IE600");
        assert_eq!(cleaned[2].name, "hd600");
        assert_eq!(cleaned[2].preamp, -5.5, "last duplicate wins");

        let many_profiles: Vec<PeqProfile> = (0..PEQ_MAX_PROFILES + 6)
            .map(|i| profile(&format!("P{i}"), 0.0))
            .collect();
        let cleaned = sanitize_peq_profiles(&many_profiles);
        assert_eq!(cleaned.len(), PEQ_MAX_PROFILES);
        assert_eq!(cleaned.first().map(|p| p.name.as_str()), Some("P6"));
        assert_eq!(cleaned.last().map(|p| p.name.as_str()), Some("P69"));
    }

    // ---------------------------------------------------------------------------------------
    // Android 1.0.1 peq tests ported to the desktop API (ADR 0001 C1).
    // ---------------------------------------------------------------------------------------

    #[test]
    fn rbj_biquad_responses_match_expected_shapes() {
        let fs = 48_000.0;

        // Peaking: +6 dB at 1 kHz, 0 dB far away.
        let pk = PeqBand::new(PeqFilterType::Pk, 1000.0, 6.0, 2.0);
        let pk_c = biquad_coeffs(&pk, fs).unwrap();
        assert!((biquad_mag_db(&pk_c, 1000.0, fs) - 6.0).abs() < 1e-3);
        assert!((pk.magnitude_db(1000.0, fs) - 6.0).abs() < 1e-3);
        assert!(biquad_mag_db(&pk_c, 20.0, fs).abs() < 0.05);
        assert!(biquad_mag_db(&pk_c, 20_000.0, fs).abs() < 0.1);

        // Low shelf: +6 dB at 100 Hz boosts bass and stays near 0 dB in treble.
        let ls = PeqBand::new(PeqFilterType::Lsq, 100.0, 6.0, 0.707);
        let ls_c = biquad_coeffs(&ls, fs).unwrap();
        assert!((biquad_mag_db(&ls_c, 20.0, fs) - 6.0).abs() < 0.15);
        assert!((biquad_mag_db(&ls_c, 100.0, fs) - 3.0).abs() < 0.15);
        assert!(biquad_mag_db(&ls_c, 10_000.0, fs).abs() < 0.05);

        // High shelf: -6 dB at 4 kHz attenuates treble and leaves bass untouched.
        let hs = PeqBand::new(PeqFilterType::Hsq, 4000.0, -6.0, 0.707);
        let hs_c = biquad_coeffs(&hs, fs).unwrap();
        assert!(biquad_mag_db(&hs_c, 40.0, fs).abs() < 0.05);
        assert!((biquad_mag_db(&hs_c, 4000.0, fs) + 3.0).abs() < 0.15);
        assert!((biquad_mag_db(&hs_c, 18_000.0, fs) + 6.0).abs() < 0.35);

        // Low-pass: -3 dB at cutoff, flat below, steep roll-off above.
        let lp = PeqBand::new(PeqFilterType::Lp, 1000.0, 99.0, std::f64::consts::FRAC_1_SQRT_2);
        assert_eq!(lp.gain, 0.0, "LP ignores gain");
        let lp_c = biquad_coeffs(&lp, fs).unwrap();
        assert!(biquad_mag_db(&lp_c, 50.0, fs).abs() < 0.05);
        assert!((biquad_mag_db(&lp_c, 1000.0, fs) + 3.01).abs() < 0.05);
        assert!(biquad_mag_db(&lp_c, 10_000.0, fs) < -35.0);

        // High-pass: -3 dB at cutoff, steep cut below, flat above.
        let hp = PeqBand::new(PeqFilterType::Hp, 1000.0, 0.0, std::f64::consts::FRAC_1_SQRT_2);
        let hp_c = biquad_coeffs(&hp, fs).unwrap();
        assert!(biquad_mag_db(&hp_c, 100.0, fs) < -35.0);
        assert!((biquad_mag_db(&hp_c, 1000.0, fs) + 3.01).abs() < 0.05);
        assert!(biquad_mag_db(&hp_c, 10_000.0, fs).abs() < 0.05);

        // Disabled and flat bands bypass cleanly.
        assert!(biquad_coeffs(&PeqBand { enabled: false, ..pk.clone() }, fs).is_none());
        assert!(biquad_coeffs(&PeqBand::new(PeqFilterType::Pk, 1000.0, 0.0, 2.0), fs).is_none());
        // Android 1.0.1 returned None for 20 kHz at fs 32 kHz; the desktop behaviour (clamp to
        // 0.98 x Nyquist) is covered by `c1_edge_cases_follow_desktop_behaviour`.
    }

    #[test]
    fn auto_preamp_accounts_for_overlapping_peaks_and_cuts_stay_at_zero() {
        let overlapping = vec![
            PeqBand::new(PeqFilterType::Pk, 1000.0, 4.0, 0.7),
            PeqBand::new(PeqFilterType::Pk, 1100.0, 4.0, 0.7),
        ];
        let mut profile = PeqProfile {
            name: "overlap".to_owned(),
            preamp: 0.0,
            auto_preamp: true,
            bands: overlapping.clone(),
            extra: Map::new(),
        };
        let preamp = profile.auto_preamp_db();
        assert!((-8.1..=-7.5).contains(&preamp), "got {preamp}");

        profile.bands = vec![PeqBand::new(PeqFilterType::Pk, 500.0, -6.0, 1.4)];
        assert_eq!(profile.auto_preamp_db(), 0.0);

        profile.bands = overlapping;
        profile.auto_preamp = false;
        profile.preamp = -3.5;
        assert_eq!(profile.effective_preamp_db(), -3.5);
    }

    #[test]
    fn parse_and_format_apo_handles_autoeq_oratory_bw_oct_glued_and_disabled() {
        let input = "\
# AutoEQ example
Preamp: -6,4 dB
Filter 1: ON LSC Fc 105Hz Gain 5.4dB Q 0.71
Filter 2: OFF PK Fc 1.5 kHz Gain -3.0 dB BW Oct 1.0
Filter: ON HSC Fc 10000 Hz Gain -2.0 dB
Filter 4: ON HPQ Fc 30 Hz Q 0.707
Filter 5: ON NONE
";
        // Behaviour difference: Android skipped the GraphicEQ line and kept the rest; the desktop
        // parser rejects the whole text for GraphicEQ, so that line is not part of this port.
        let (profile, skipped) =
            PeqProfile::parse_apo_text_detailed(input, "AutoEQ example").unwrap();
        assert!(!profile.auto_preamp);
        assert!((profile.preamp + 6.4).abs() < 1e-6);
        assert_eq!(skipped, 0);
        assert_eq!(profile.bands.len(), 4);

        assert!(profile.bands[0].enabled);
        assert_eq!(profile.bands[0].filter_type, PeqFilterType::Lsq);
        assert!((profile.bands[0].freq - 105.0).abs() < 1e-6);
        assert!((profile.bands[0].gain - 5.4).abs() < 1e-6);
        assert!((profile.bands[0].q - 0.71).abs() < 1e-6);

        assert!(!profile.bands[1].enabled);
        assert_eq!(profile.bands[1].filter_type, PeqFilterType::Pk);
        // `Fc 1.5 kHz` (unit as its own token) is 1500 Hz, as Android 1.0.1 read it (owner decision).
        assert!((profile.bands[1].freq - 1500.0).abs() < 1e-6);
        assert!((profile.bands[1].gain + 3.0).abs() < 1e-6);
        assert!((profile.bands[1].q - std::f64::consts::SQRT_2).abs() < 1e-4);

        assert_eq!(profile.bands[2].filter_type, PeqFilterType::Hsq);
        assert_eq!(profile.bands[2].q, 0.707);

        assert_eq!(profile.bands[3].filter_type, PeqFilterType::Hp);
        assert_eq!(profile.bands[3].freq, 30.0);
        assert_eq!(profile.bands[3].gain, 0.0);

        let exported = profile.to_apo_text();
        let (round, round_skipped) =
            PeqProfile::parse_apo_text_detailed(&exported, "again").unwrap();
        assert!((round.preamp + 6.4).abs() < 1e-6);
        assert_eq!(round.bands.len(), 4);
        assert_eq!(round_skipped, 0);
        assert!(!round.bands[1].enabled);
    }

    #[test]
    fn parse_apo_rejects_empty_and_oversized_inputs() {
        assert!(PeqProfile::parse_apo_text_detailed("# only a comment\n\n", "x").is_err());
        let huge = "Filter 1: ON PK Fc 100 Hz Gain 1 dB Q 1\n".repeat(10_000);
        assert!(huge.len() > PEQ_MAX_IMPORT_BYTES);
        assert!(PeqProfile::parse_import_bytes_detailed(huge.as_bytes(), "x").is_err());
    }

    #[test]
    fn android_shaped_profiles_are_detected_and_dropped() {
        let empty: PeqProfile =
            serde_json::from_str(r#"{"Name":"X","PreampDb":-3.0,"Bands":[]}"#).unwrap();
        assert!(empty.is_android_shaped());
        let desktop = PeqProfile::flat();
        assert!(!desktop.is_android_shaped());
        let kept = sanitize_peq_profiles([&empty, &desktop]);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].name, "FLAT");
        assert!(
            PeqProfile::parse_import_bytes_detailed(
                br#"{"Name":"X","PreampDb":-3.0,"Bands":[]}"#,
                "x"
            )
            .is_err()
        );
        // A desktop JSON import keeps its values but drops unknown keys.
        let (imported, _) = PeqProfile::parse_import_bytes_detailed(
            br#"{"Name":"Y","Preamp":-2.0,"AutoPreamp":false,"Bands":[],"Junk":1}"#,
            "y",
        )
        .unwrap();
        assert!(imported.extra.is_empty());
        assert_eq!(imported.preamp, -2.0);
    }

    #[test]
    fn apo_frequency_units_hz_and_khz_glued_or_separate() {
        let text = "Filter 1: ON PK Fc 2kHz Gain 1 dB Q 1\nFilter 2: ON PK Fc 2.5 KHZ Gain 1 dB Q 1\nFilter 3: ON PK Fc 300Hz Gain 1 dB Q 1\nFilter 4: ON PK Fc 400 Hz Gain 1 dB Q 1\n";
        let (profile, _) = PeqProfile::parse_apo_text_detailed(text, "units").unwrap();
        let freqs: Vec<f64> = profile.bands.iter().map(|b| b.freq).collect();
        assert_eq!(freqs, vec![2000.0, 2500.0, 300.0, 400.0]);
    }

    #[test]
    fn parse_apo_counts_excess_bands_as_skipped_lines() {
        let mut lines = String::from("Preamp: -1.0 dB\n");
        for i in 1..=(PEQ_MAX_BANDS + 3) {
            lines.push_str(&format!(
                "Filter {i}: ON PK Fc {} Hz Gain 1.0 dB Q 1.0\n",
                50 + i * 10
            ));
        }
        let (profile, skipped) = PeqProfile::parse_apo_text_detailed(&lines, "x").unwrap();
        assert_eq!(profile.bands.len(), PEQ_MAX_BANDS);
        assert_eq!(skipped, 3);
    }
}
