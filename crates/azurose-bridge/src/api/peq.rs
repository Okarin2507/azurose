//! PEQ curve points, the profiles the equalizer screen draws, and its edit commands.
//!
//! The Flutter graph is a `CustomPainter` over precomputed points: the response of a whole
//! profile is summed in Rust (overlapping bands interact), so Dart only maps points to pixels.
//! Points are log-spaced in frequency, which is how the iced 1.0.0 equalizer plotted them.
//!
//! Band `extra` keys are not exposed; the settings and audio commands keep the stored profile
//! authoritative, so a save from the UI never drops a newer build's band data.

use azurose_core::{PeqBand, PeqProfile};
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::audio;
use flutter_rust_bridge::frb;

use crate::api::engine::{engine, send_or_closed, BridgeError};

pub use azurose_core::PeqFilterType;

/// Most points [`response_curve`] computes; a 1 000-point curve is well under a millisecond.
pub const MAX_CURVE_POINTS: u32 = 2_048;

/// One band of a profile, as the editor shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct PeqBandDto {
    pub enabled: bool,
    pub filter_type: PeqFilterType,
    /// Hz, `20..=20 000`.
    pub freq: f64,
    /// dB, `-24..=24` (unused by low/high pass).
    pub gain: f64,
    pub q: f64,
}

/// A PEQ profile: preamp plus up to 32 bands.
#[derive(Debug, Clone, PartialEq)]
pub struct PeqProfileDto {
    pub name: String,
    /// The stored preamp (dB).
    pub preamp: f64,
    /// The preamp is recomputed from the bands (`PeqProfile::auto_preamp`).
    pub auto_preamp: bool,
    /// The preamp actually applied: stored, or the computed one when `auto_preamp`.
    pub effective_preamp: f64,
    pub bands: Vec<PeqBandDto>,
}

/// One point of the response graph.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeqCurvePoint {
    pub freq_hz: f64,
    /// Gain in dB; the graph draws 0 dB as a flat line.
    pub db: f64,
}

/// The response of a profile: the sampled curve plus the preamp actually applied.
///
/// The points exclude the preamp (the legacy graph drew the bands alone and showed the
/// preamp as its own control); `effective_preamp` is the stored preamp, or the computed
/// auto preamp when `auto_preamp` is on, so the editor can show and adopt the real value
/// after an edit instead of the draft's stale copy.
#[derive(Debug, Clone, PartialEq)]
pub struct PeqCurve {
    pub points: Vec<PeqCurvePoint>,
    pub effective_preamp: f64,
}

impl From<&PeqBand> for PeqBandDto {
    fn from(band: &PeqBand) -> Self {
        Self {
            enabled: band.enabled,
            filter_type: band.filter_type,
            freq: band.freq,
            gain: band.gain,
            q: band.q,
        }
    }
}

impl From<PeqBandDto> for PeqBand {
    fn from(band: PeqBandDto) -> Self {
        Self {
            enabled: band.enabled,
            filter_type: band.filter_type,
            freq: band.freq,
            gain: band.gain,
            q: band.q,
            ..PeqBand::default()
        }
    }
}

impl PeqProfileDto {
    pub(crate) fn from_profile(profile: &PeqProfile) -> Self {
        Self {
            name: profile.name.clone(),
            preamp: profile.preamp,
            auto_preamp: profile.auto_preamp,
            effective_preamp: profile.effective_preamp_db(),
            bands: profile.bands.iter().map(PeqBandDto::from).collect(),
        }
    }

    /// The engine profile this DTO describes (band `extra` keys start empty).
    pub(crate) fn to_profile(&self) -> PeqProfile {
        PeqProfile {
            name: self.name.clone(),
            preamp: self.preamp,
            auto_preamp: self.auto_preamp,
            bands: self.bands.iter().cloned().map(PeqBand::from).collect(),
            ..PeqProfile::flat()
        }
    }
}

/// Samples the combined response of `profile` at `points` log-spaced frequencies in
/// `[min_hz, max_hz]`.
///
/// `points` is clamped to `2..=MAX_CURVE_POINTS`, the range to `20..=20 000 Hz`, and the default
/// whole audio band is used when the range is invalid.
pub fn response_curve(
    profile: PeqProfileDto,
    points: u32,
    min_hz: f64,
    max_hz: f64,
) -> Result<PeqCurve, BridgeError> {
    let profile = profile.to_profile().sanitized();
    let effective_preamp = profile.effective_preamp_db();
    let points = points.clamp(2, MAX_CURVE_POINTS);
    let (min_hz, max_hz) =
        if min_hz.is_finite() && max_hz.is_finite() && min_hz > 0.0 && max_hz > min_hz {
            (min_hz.max(20.0), max_hz.min(20_000.0))
        } else {
            (azurose_core::PEQ_MIN_FREQ, azurose_core::PEQ_MAX_FREQ)
        };
    if max_hz <= min_hz {
        return Err(BridgeError::invalid("the frequency range is empty"));
    }
    let lo = min_hz.ln();
    let hi = max_hz.ln();
    Ok(PeqCurve {
        points: (0..points)
            .map(|i| {
                let t = f64::from(i) / f64::from(points - 1);
                let freq_hz = (lo + (hi - lo) * t).exp();
                PeqCurvePoint {
                    freq_hz,
                    db: profile.response_db(freq_hz),
                }
            })
            .collect(),
        effective_preamp,
    })
}

/// The profile stored in the engine's live settings (the one playback uses when PEQ is on).
pub async fn current_profile() -> Result<PeqProfileDto, BridgeError> {
    let settings = crate::api::settings::current_settings().await?;
    Ok(PeqProfileDto::from_profile(&settings.peq_profile))
}

/// Every saved PEQ profile, in the order the settings list them.
///
/// This is the `peq_profiles` list a host edits; the settings DTO deliberately omits it so a save
/// can never drop a profile. Names are unique case-insensitively (the engine sanitises them on
/// load).
pub async fn peq_profiles() -> Result<Vec<PeqProfileDto>, BridgeError> {
    let settings = crate::api::settings::current_settings().await?;
    Ok(settings
        .peq_profiles
        .iter()
        .map(PeqProfileDto::from_profile)
        .collect())
}

/// The saved profile names, for a picker that does not need the bands yet.
pub async fn peq_profile_names() -> Result<Vec<String>, BridgeError> {
    let settings = crate::api::settings::current_settings().await?;
    Ok(settings
        .peq_profiles
        .iter()
        .map(|profile| profile.name.clone())
        .collect())
}

/// Whether PEQ processing is enabled in the settings.
pub async fn peq_enabled() -> Result<bool, BridgeError> {
    let settings = crate::api::settings::current_settings().await?;
    Ok(settings.eq_enabled)
}

/// The built-in presets, in menu order.
pub fn builtin_presets() -> Vec<PeqProfileDto> {
    PeqProfile::builtin_presets()
        .iter()
        .map(PeqProfileDto::from_profile)
        .collect()
}

/// A flat (0 dB, one disabled-ish band) profile, the editor's starting point.
pub fn flat_profile() -> PeqProfileDto {
    PeqProfileDto::from_profile(&PeqProfile::flat())
}

/// Turns parametric EQ processing on or off (`Audio::SetEqEnabled`).
///
/// The settings DTO cannot carry this change: the engine keeps `eq_enabled` authoritative over a
/// settings save, so the equalizer screen sends the dedicated command.
pub fn set_eq_enabled(enabled: bool) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Audio(audio::Command::SetEqEnabled(enabled)),
    )
}

/// Makes `profile` the live profile without enabling EQ and without a `Settings::Saved` event.
///
/// This is the editor's per-edit path (band, preamp and profile selection): the engine applies
/// the DSP chain live when EQ is already on, and the settings screens re-read the authoritative
/// settings through their own reads, so no event is needed per keystroke.
pub fn apply_peq_profile(profile: PeqProfileDto) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Audio(audio::Command::ApplyPeqProfile {
            profile: profile.to_profile(),
            enable_if_off: false,
            emit_settings: false,
        }),
    )
}

/// Saves `profile` under its name and makes it the live profile (`Audio::SavePeqProfile`).
pub fn save_peq_profile(profile: PeqProfileDto) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Audio(audio::Command::SavePeqProfile(profile.to_profile())),
    )
}

/// Deletes the saved profile called `name`, case-insensitively (`Audio::DeletePeqProfile`).
pub fn delete_peq_profile(name: String) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Audio(audio::Command::DeletePeqProfile(name)),
    )
}

/// Imports an Equalizer APO / AutoEQ profile file and makes it live (`Audio::ImportPeqFile`).
pub fn import_peq_file(path: String) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Audio(audio::Command::ImportPeqFile(path.into())),
    )
}

/// Writes `profile` as an Equalizer APO text file (`Audio::ExportPeqFile`).
pub fn export_peq_file(profile: PeqProfileDto, dest: String) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Audio(audio::Command::ExportPeqFile {
            profile: profile.to_profile(),
            dest: dest.into(),
        }),
    )
}

// ---------------------------------------------------------------------------------------------
// Mirrored engine / core type
// ---------------------------------------------------------------------------------------------

#[frb(mirror(PeqFilterType))]
pub enum _PeqFilterType {
    Pk,
    Lsq,
    Hsq,
    Lp,
    Hp,
}
