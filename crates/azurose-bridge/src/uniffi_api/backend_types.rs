//! The `PlaybackBackend` contract as uniffi records/enums (WP6.2).
//!
//! [`MobilePlaybackBackend`](super::backend::MobilePlaybackBackend) mirrors
//! `azurose_core::backend::PlaybackBackend` method for method (plan §3.3); this file owns the
//! data that crosses it in both directions and the conversions to the core types, so
//! `backend.rs` stays the trait + wrapper only. Closed sets are uniffi enums, the one
//! open-ended set of event kinds is a documented string tag on a flat record (a backend event
//! is built on the player's callback thread, where a flat record is the cheapest safe shape).

use azurose_core::backend::{
    BackendCaps, BitPerfect, CrossfadeMode, DsdMode, DspChain, MediaItem, MediaSource, PeqBandSpec,
    PeqChain, PeqStage, ReplayGainMode,
};
use azurose_core::peq::PeqFilterType;
use azurose_core::replaygain::ReplayGainTags;

/// What the output path does to the samples (`Verified`/`Unverified`/`Unsupported`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BitPerfectU {
    Verified,
    Unverified,
    Unsupported,
}

impl From<BitPerfect> for BitPerfectU {
    fn from(value: BitPerfect) -> Self {
        match value {
            BitPerfect::Verified => Self::Verified,
            BitPerfect::Unverified => Self::Unverified,
            BitPerfect::Unsupported => Self::Unsupported,
        }
    }
}

/// How crossfades are executed (`EngineSpare`/`BackendDriven`/`None`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CrossfadeModeU {
    EngineSpare,
    BackendDriven,
    None,
}

impl From<CrossfadeMode> for CrossfadeModeU {
    fn from(value: CrossfadeMode) -> Self {
        match value {
            CrossfadeMode::EngineSpare => Self::EngineSpare,
            CrossfadeMode::BackendDriven => Self::BackendDriven,
            CrossfadeMode::None => Self::None,
        }
    }
}

/// Where the parametric EQ runs (`Backend`/`None`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum PeqStageU {
    Backend,
    None,
}

impl From<PeqStage> for PeqStageU {
    fn from(value: PeqStage) -> Self {
        match value {
            PeqStage::Backend => Self::Backend,
            PeqStage::None => Self::None,
        }
    }
}

/// Native DSD handling (`Native`/`Dop`/`PcmConvert`/`None`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DsdModeU {
    Native,
    Dop,
    PcmConvert,
    None,
}

impl From<DsdMode> for DsdModeU {
    fn from(value: DsdMode) -> Self {
        match value {
            DsdMode::Native => Self::Native,
            DsdMode::Dop => Self::Dop,
            DsdMode::PcmConvert => Self::PcmConvert,
            DsdMode::None => Self::None,
        }
    }
}

/// Static backend capabilities, filled once by the foreign backend (Media3: gapless +
/// backend-driven crossfade after WP6.3, PEQ as an `AudioProcessor`, USB DSD where claimed).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct BackendCapsU {
    pub bit_perfect: BitPerfectU,
    pub gapless: bool,
    pub crossfade: CrossfadeModeU,
    pub peq_stage: PeqStageU,
    pub dsd: DsdModeU,
    pub hw_volume: bool,
    pub video: bool,
}

impl From<BackendCaps> for BackendCapsU {
    fn from(caps: BackendCaps) -> Self {
        Self {
            bit_perfect: caps.bit_perfect.into(),
            gapless: caps.gapless,
            crossfade: caps.crossfade.into(),
            peq_stage: caps.peq_stage.into(),
            dsd: caps.dsd.into(),
            hw_volume: caps.hw_volume,
            video: caps.video,
        }
    }
}

impl From<BackendCapsU> for BackendCaps {
    fn from(u: BackendCapsU) -> Self {
        Self {
            bit_perfect: match u.bit_perfect {
                BitPerfectU::Verified => BitPerfect::Verified,
                BitPerfectU::Unverified => BitPerfect::Unverified,
                BitPerfectU::Unsupported => BitPerfect::Unsupported,
            },
            gapless: u.gapless,
            crossfade: match u.crossfade {
                CrossfadeModeU::EngineSpare => CrossfadeMode::EngineSpare,
                CrossfadeModeU::BackendDriven => CrossfadeMode::BackendDriven,
                CrossfadeModeU::None => CrossfadeMode::None,
            },
            peq_stage: match u.peq_stage {
                PeqStageU::Backend => PeqStage::Backend,
                PeqStageU::None => PeqStage::None,
            },
            dsd: match u.dsd {
                DsdModeU::Native => DsdMode::Native,
                DsdModeU::Dop => DsdMode::Dop,
                DsdModeU::PcmConvert => DsdMode::PcmConvert,
                DsdModeU::None => DsdMode::None,
            },
            hw_volume: u.hw_volume,
            video: u.video,
        }
    }
}

/// Where a [`MediaItemU`]'s bytes come from. `Uri` is a platform URI (`content://…` on
/// Android SAF tracks — the `src` of the track, see ADR 0002).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum MediaSourceU {
    LocalFile {
        path: String,
    },
    Stream {
        url: String,
    },
    StreamWithVideo {
        video_url: String,
        audio_url: String,
    },
    Uri {
        uri: String,
    },
}

impl From<&MediaSource> for MediaSourceU {
    fn from(source: &MediaSource) -> Self {
        match source {
            MediaSource::LocalFile(path) => Self::LocalFile {
                path: path.to_string_lossy().into_owned(),
            },
            MediaSource::Stream { url } => Self::Stream { url: url.clone() },
            MediaSource::StreamWithVideo {
                video_url,
                audio_url,
            } => Self::StreamWithVideo {
                video_url: video_url.clone(),
                audio_url: audio_url.clone(),
            },
            MediaSource::Uri(uri) => Self::Uri { uri: uri.clone() },
        }
    }
}

impl From<MediaSourceU> for MediaSource {
    fn from(u: MediaSourceU) -> Self {
        match u {
            MediaSourceU::LocalFile { path } => Self::LocalFile(path.into()),
            MediaSourceU::Stream { url } => Self::Stream { url },
            MediaSourceU::StreamWithVideo {
                video_url,
                audio_url,
            } => Self::StreamWithVideo {
                video_url,
                audio_url,
            },
            MediaSourceU::Uri { uri } => Self::Uri(uri),
        }
    }
}

/// ReplayGain tags of one item, when the engine already has them (dB / linear peak).
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct ReplayGainTagsU {
    pub track_gain_db: Option<f64>,
    pub track_peak: Option<f64>,
    pub album_gain_db: Option<f64>,
    pub album_peak: Option<f64>,
}

impl From<&ReplayGainTags> for ReplayGainTagsU {
    fn from(tags: &ReplayGainTags) -> Self {
        Self {
            track_gain_db: tags.track_gain_db,
            track_peak: tags.track_peak,
            album_gain_db: tags.album_gain_db,
            album_peak: tags.album_peak,
        }
    }
}

impl From<ReplayGainTagsU> for ReplayGainTags {
    fn from(u: ReplayGainTagsU) -> Self {
        Self {
            track_gain_db: u.track_gain_db,
            track_peak: u.track_peak,
            album_gain_db: u.album_gain_db,
            album_peak: u.album_peak,
        }
    }
}

/// One playable item handed to the foreign backend by the engine.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MediaItemU {
    /// Runtime key (`Track.id`, `ytm:<video id>`); events report it back verbatim.
    pub key: String,
    pub source: MediaSourceU,
    pub gain: Option<ReplayGainTagsU>,
    /// Bit depth of the source, 0 when unknown (lossy streams report 0).
    pub bits_per_sample: i32,
}

impl From<&MediaItem> for MediaItemU {
    fn from(item: &MediaItem) -> Self {
        Self {
            key: item.key.clone(),
            source: MediaSourceU::from(&item.source),
            gain: item.gain.as_ref().map(ReplayGainTagsU::from),
            bits_per_sample: item.bits_per_sample,
        }
    }
}

impl From<MediaItemU> for MediaItem {
    fn from(u: MediaItemU) -> Self {
        Self {
            key: u.key,
            source: u.source.into(),
            gain: u.gain.map(ReplayGainTags::from),
            bits_per_sample: u.bits_per_sample,
        }
    }
}

/// One PEQ band (`Pk`/`Lsq`/`Hsq`/`Lp`/`Hp`, as stored in the engine profile).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum PeqFilterTypeU {
    Pk,
    Lsq,
    Hsq,
    Lp,
    Hp,
}

impl From<PeqFilterType> for PeqFilterTypeU {
    fn from(value: PeqFilterType) -> Self {
        match value {
            PeqFilterType::Pk => Self::Pk,
            PeqFilterType::Lsq => Self::Lsq,
            PeqFilterType::Hsq => Self::Hsq,
            PeqFilterType::Lp => Self::Lp,
            PeqFilterType::Hp => Self::Hp,
        }
    }
}

impl From<PeqFilterTypeU> for PeqFilterType {
    fn from(u: PeqFilterTypeU) -> Self {
        match u {
            PeqFilterTypeU::Pk => Self::Pk,
            PeqFilterTypeU::Lsq => Self::Lsq,
            PeqFilterTypeU::Hsq => Self::Hsq,
            PeqFilterTypeU::Lp => Self::Lp,
            PeqFilterTypeU::Hp => Self::Hp,
        }
    }
}

/// One PEQ band as the engine's profile stores it.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct PeqBandU {
    pub enabled: bool,
    pub filter_type: PeqFilterTypeU,
    pub freq: f64,
    pub gain: f64,
    pub q: f64,
}

impl From<PeqBandSpec> for PeqBandU {
    fn from(b: PeqBandSpec) -> Self {
        Self {
            enabled: b.enabled,
            filter_type: b.filter_type.into(),
            freq: b.freq,
            gain: b.gain,
            q: b.q,
        }
    }
}

impl From<PeqBandU> for PeqBandSpec {
    fn from(u: PeqBandU) -> Self {
        Self {
            enabled: u.enabled,
            filter_type: u.filter_type.into(),
            freq: u.freq,
            gain: u.gain,
            q: u.q,
        }
    }
}

/// The enabled PEQ curve. `sample_rate_hz` is the current stream rate when known (bands
/// above Nyquist are skipped by the applying side).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PeqChainU {
    pub preamp_db: f64,
    pub bands: Vec<PeqBandU>,
    pub sample_rate_hz: Option<i32>,
}

impl From<PeqChain> for PeqChainU {
    fn from(chain: PeqChain) -> Self {
        Self {
            preamp_db: chain.preamp_db,
            bands: chain.bands.into_iter().map(PeqBandU::from).collect(),
            sample_rate_hz: chain.sample_rate_hz,
        }
    }
}

impl From<PeqChainU> for PeqChain {
    fn from(u: PeqChainU) -> Self {
        Self {
            preamp_db: u.preamp_db,
            bands: u.bands.into_iter().map(PeqBandSpec::from).collect(),
            sample_rate_hz: u.sample_rate_hz,
        }
    }
}

/// Everything the engine hands the backend's DSP stage. `replay_gain_mode` is the settings
/// string (`"no"`/`"track"`/`"album"`). Ignored on bit-perfect paths by the applying side.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct DspChainU {
    pub peq: Option<PeqChainU>,
    pub replay_gain_mode: String,
    pub live: bool,
}

impl From<&DspChain> for DspChainU {
    fn from(chain: &DspChain) -> Self {
        Self {
            peq: chain.peq.as_ref().map(|p| p.clone().into()),
            replay_gain_mode: chain.replay_gain.as_setting().to_owned(),
            live: chain.live,
        }
    }
}

impl From<DspChainU> for DspChain {
    fn from(u: DspChainU) -> Self {
        Self {
            peq: u.peq.map(PeqChain::from),
            replay_gain: ReplayGainMode::from_setting(&u.replay_gain_mode),
            live: u.live,
        }
    }
}
