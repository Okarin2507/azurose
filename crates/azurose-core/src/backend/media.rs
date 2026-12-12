//! The items the engine hands the backend and the DSP chain that shapes them.

use std::path::PathBuf;

use crate::peq::PeqFilterType;
use crate::replaygain::ReplayGainTags;

/// Where a [`MediaItem`]'s bytes come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaSource {
    /// An absolute local file path.
    LocalFile(PathBuf),
    /// A resolved HTTPS stream (YouTube Music audio).
    Stream { url: String },
    /// A video stream with its audio in a separate stream (YouTube adaptive formats).
    StreamWithVideo {
        video_url: String,
        audio_url: String,
    },
    /// A platform URI (`content://…` on Android, a file URL on iOS/Windows). The backend maps it
    /// to a stream or path as it can; the mpv backend hands it to mpv as the target.
    Uri(String),
}

impl MediaSource {
    pub fn is_local(&self) -> bool {
        matches!(self, Self::LocalFile(_))
    }
}

/// One playable item handed to the backend.
///
/// `key` is the runtime key the engine uses for events (`Track::id`, `ytm:<video id>`).
#[derive(Debug, Clone, PartialEq)]
pub struct MediaItem {
    pub key: String,
    pub source: MediaSource,
    /// ReplayGain tags of the item, when the engine already has them. A backend that applies
    /// ReplayGain on a hardware control (Direct ALSA on a mixer with a dB scale) may read them
    /// itself when this is `None`; the mpv path applies ReplayGain itself and ignores them.
    /// The engine never does blocking tag I/O on its actor thread.
    pub gain: Option<ReplayGainTags>,
    /// Bit depth of the source, 0 when unknown (lossy streams report 0). Direct output uses it to
    /// judge whether the card truncates the samples.
    pub bits_per_sample: i32,
}

impl MediaItem {
    pub fn local(key: impl Into<String>, path: impl Into<PathBuf>) -> Self {
        Self {
            key: key.into(),
            source: MediaSource::LocalFile(path.into()),
            gain: None,
            bits_per_sample: 0,
        }
    }

    pub fn with_gain(mut self, gain: Option<ReplayGainTags>) -> Self {
        self.gain = gain;
        self
    }

    pub fn with_bits(mut self, bits_per_sample: i32) -> Self {
        self.bits_per_sample = bits_per_sample;
        self
    }
}

/// ReplayGain mode, as the engine stores it in settings (`"no"` / `"track"` / `"album"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReplayGainMode {
    #[default]
    Off,
    Track,
    Album,
}

impl ReplayGainMode {
    /// Maps the settings string; anything unknown is off (as mpv does).
    pub fn from_setting(mode: &str) -> Self {
        match mode {
            "track" => Self::Track,
            "album" => Self::Album,
            _ => Self::Off,
        }
    }

    /// The settings string for [`ReplayGainMode`].
    pub fn as_setting(self) -> &'static str {
        match self {
            Self::Off => "no",
            Self::Track => "track",
            Self::Album => "album",
        }
    }

    /// Gain in dB for a set of tags under this mode (mpv's rules, see `ReplayGainTags::gain_db`).
    pub fn gain_db(self, tags: Option<ReplayGainTags>) -> f64 {
        match (self, tags) {
            (Self::Off, _) | (_, None) => 0.0,
            (mode, Some(tags)) => tags.gain_db(mode.as_setting()),
        }
    }
}

/// One PEQ band as the engine's profile stores it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeqBandSpec {
    pub enabled: bool,
    pub filter_type: PeqFilterType,
    pub freq: f64,
    pub gain: f64,
    pub q: f64,
}

/// The enabled PEQ curve.
#[derive(Debug, Clone, PartialEq)]
pub struct PeqChain {
    pub preamp_db: f64,
    pub bands: Vec<PeqBandSpec>,
    /// Sample rate of the current stream, when known: bands above Nyquist are skipped.
    pub sample_rate_hz: Option<i32>,
}

/// Everything the engine hands the backend's DSP stage.
#[derive(Debug, Clone, PartialEq)]
pub struct DspChain {
    /// `Some` when the EQ is enabled; the backend drops it on bit-perfect paths anyway.
    pub peq: Option<PeqChain>,
    pub replay_gain: ReplayGainMode,
    /// Prefer live parameter edits (`af-command`) over rebuilding the whole chain when the
    /// filter topology is unchanged, so dragging a band does not click. The backend falls back to
    /// a rebuild when it cannot.
    pub live: bool,
}

impl DspChain {
    /// No EQ, no ReplayGain.
    pub fn flat() -> Self {
        Self {
            peq: None,
            replay_gain: ReplayGainMode::Off,
            live: false,
        }
    }
}

/// The equal-power crossfade curve (`t` 0..=1 from the old track to the new one), shared by the
/// engine's policy and every backend that executes an engine-side fade.
pub fn equal_power_gains(t: f64, base_vol: f64) -> (f64, f64) {
    use std::f64::consts::FRAC_PI_2;
    let t = t.clamp(0.0, 1.0);
    let base = base_vol.clamp(0.0, 1.0);
    let theta = t * FRAC_PI_2;
    let fade_out = base * theta.cos().max(0.0).cbrt();
    let fade_in = base * theta.sin().max(0.0).cbrt();
    (fade_out, fade_in)
}
