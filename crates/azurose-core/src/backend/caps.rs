//! What a backend can do: the capabilities the engine gates features on.

/// What the output path does to the samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitPerfect {
    /// The backend can prove the samples reach the DAC unchanged.
    Verified,
    /// The backend plays exclusive/best-effort but cannot prove it (no introspection).
    Unverified,
    /// Bit-perfect output is not available on this platform.
    Unsupported,
}

/// How crossfades are executed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeMode {
    /// The backend owns a spare stream; the engine drives the equal-power curve.
    EngineSpare,
    /// The backend performs the fade itself (Media3, AVAudioEngine) after `begin_crossfade`.
    BackendDriven,
    /// No crossfade (Direct ALSA, bit-perfect paths).
    None,
}

/// Where the parametric EQ runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeqStage {
    /// The backend builds and applies the filter chain (libmpv `af`, Media3 AudioProcessor).
    Backend,
    /// No PEQ stage: the engine must report the feature as unavailable.
    None,
}

/// Native DSD handling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DsdMode {
    /// Native DSD frames reach the DAC.
    Native,
    /// DSD over PCM (DoP).
    Dop,
    /// The backend converts DSD to PCM itself.
    PcmConvert,
    /// DSD files play as PCM through the normal decoder.
    #[default]
    None,
}

/// What a backend can do. The engine gates features on this instead of platform `cfg`s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackendCaps {
    pub bit_perfect: BitPerfect,
    pub gapless: bool,
    pub crossfade: CrossfadeMode,
    pub peq_stage: PeqStage,
    pub dsd: DsdMode,
    /// A hardware volume control (DAC mixer / OS device volume) is driven by the backend.
    pub hw_volume: bool,
    /// Decoded video frames can be produced (P10).
    pub video: bool,
}

impl BackendCaps {
    /// The smallest possible backend: no gapless, no DSP, no bit-perfect.
    pub const SILENT: Self = Self {
        bit_perfect: BitPerfect::Unsupported,
        gapless: false,
        crossfade: CrossfadeMode::None,
        peq_stage: PeqStage::None,
        dsd: DsdMode::None,
        hw_volume: false,
        video: false,
    };
}
