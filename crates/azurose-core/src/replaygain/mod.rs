//! ReplayGain: tag reading, the external `rsgain` runner, and the in-process apply pipeline.
//!
//! The parts mirror ADR 0003:
//!
//! - `tags`: reads `REPLAYGAIN_*` and Opus `R128_*` tags. `REPLAYGAIN_*` wins; the sources are
//!   never mixed (R3).
//! - `rsgain`: the legacy desktop runner (feature `rsgain`), kept until the owner accepts the
//!   value comparison. The pure planner ([`plan_replaygain_batches`]) is always available.
//! - `decode`: in-process Symphonia decoding for the scan (feature `rg-scan`), so a platform
//!   without a decoder callback can measure a file directly.
//! - `apply`: the decoder-agnostic part after measurement. It turns [`r128`](crate::r128)
//!   results into tags plus the `library.json` gain cache, writes the file's own metadata on every
//!   platform (R4), and reports one outcome per file. The platform supplies a [`RgWriteAccess`]
//!   gate; core never prompts.

mod apply;
#[cfg(feature = "rg-scan")]
pub mod decode;
mod rsgain;
mod tags;

pub use apply::{
    RgAccess, RgAlbumJob, RgApplyReport, RgFileOutcome, RgOutcome, RgTrackMeasure, RgWriteAccess,
    apply_replay_gain_results,
};
pub use rsgain::{
    RSGAIN_EXTENSIONS, ReplayGainBatch, ReplayGainPlan, is_rsgain_supported,
    plan_replaygain_batches,
};
#[cfg(feature = "rsgain")]
pub use rsgain::{
    ReplayGainError, ReplayGainOptions, ReplayGainProgress, ReplayGainResult,
    parse_rsgain_version, probe_rsgain, probe_rsgain_cmd, run_replaygain_scan,
};
pub use tags::{ReplayGainTags, has_replaygain_tags, read_replaygain_tags};

pub(crate) use tags::{parse_gain_db, read_replaygain_from_tagged};

#[cfg(test)]
mod apply_mode_tests;

#[cfg(test)]
mod apply_tests;

#[cfg(test)]
mod tags_tests;

#[cfg(test)]
mod tests;
