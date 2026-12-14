//! UniFFI streaming EBU R128 loudness analyzer (WP6.2), ported from the legacy Android
//! `replay_gain_api.rs` (WP6.1 classification: uniffi, ADR 0003 R1).
//!
//! Symphonia has no Opus decoder, so on Android the service decodes PCM with
//! `MediaExtractor`/`MediaCodec` and streams chunks here; the engine applies the results to
//! its own scan (WP6.4 feeds this from the MediaStore/SAF side). The legacy
//! `apply_replay_gain_results` setter is *not* ported: classified delete, the engine writes
//! the values itself.

use std::sync::Mutex;

use azurose_core::r128::{R128Analyzer, R128TrackResult, compute_album_replay_gain_iter};

#[derive(Debug, Clone, uniffi::Record)]
pub struct R128TrackSummaryDto {
    pub track_id: String,
    pub gain_db: f32,
    pub peak: f32,
    pub integrated_lufs: f32,
    /// Per-400 ms gating-block energies (core `R128TrackResult::block_energies`, WP6.4):
    /// the engine re-pools the album gain from these exact values when it applies the
    /// results, instead of trusting a gain computed on the platform side.
    pub block_energies: Vec<f64>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct R128AlbumSummaryDto {
    pub album_gain_db: f32,
    pub album_peak: f32,
    pub tracks: Vec<R128TrackSummaryDto>,
}

/// One platform-measured track for [`super::library_feed::engine_apply_replay_gain`]
/// (WP6.4): a decoded measurement (`ok`, carrying the R128 result incl. block energies so
/// the engine re-pools album gain exactly) or a decode failure (`error` text). The legacy
/// `apply_replay_gain_results` setter (gains cached to `library.json` only) is deleted per
/// the WP6.1 classification — the engine writes the tags itself (ADR 0003 R4).
#[derive(Debug, Clone, uniffi::Record)]
pub struct RgTrackMeasureU {
    pub id: String,
    pub ok: bool,
    pub error: Option<String>,
    pub gain_db: f32,
    pub peak: f32,
    pub integrated_lufs: f32,
    pub block_energies: Vec<f64>,
}

impl From<RgTrackMeasureU> for azurose_core::RgTrackMeasure {
    fn from(m: RgTrackMeasureU) -> Self {
        if m.ok {
            azurose_core::RgTrackMeasure::measured(
                m.id,
                azurose_core::r128::R128TrackResult {
                    gain_db: m.gain_db,
                    peak: m.peak,
                    integrated_lufs: m.integrated_lufs,
                    block_energies: m.block_energies,
                },
            )
        } else {
            azurose_core::RgTrackMeasure::failed(
                m.id,
                m.error.unwrap_or_else(|| "decode failed".to_owned()),
            )
        }
    }
}

/// One album (or track-only) batch of platform measurements (WP6.4).
#[derive(Debug, Clone, uniffi::Record)]
pub struct RgAlbumJobU {
    /// `true`: pooled album gain; `false`: track-only (`Unknown Album` tracks).
    pub album_mode: bool,
    pub tracks: Vec<RgTrackMeasureU>,
}

impl From<RgAlbumJobU> for azurose_core::RgAlbumJob {
    fn from(job: RgAlbumJobU) -> Self {
        azurose_core::RgAlbumJob {
            album_mode: job.album_mode,
            tracks: job.tracks.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<&R128TrackSummaryDto> for RgTrackMeasureU {
    fn from(t: &R128TrackSummaryDto) -> Self {
        Self {
            id: t.track_id.clone(),
            ok: true,
            error: None,
            gain_db: t.gain_db,
            peak: t.peak,
            integrated_lufs: t.integrated_lufs,
            block_energies: t.block_energies.clone(),
        }
    }
}

struct R128BatchState {
    active_track_id: Option<String>,
    active: Option<R128Analyzer>,
    finished: Vec<(String, R128TrackResult)>,
}

/// Streaming EBU R128 / ITU-R BS.1770-4 loudness analyzer for one album (or loose track).
/// Kotlin decodes PCM with Android's `MediaExtractor` + `MediaCodec` and streams chunks here.
#[derive(uniffi::Object)]
pub struct R128BatchScanner {
    inner: Mutex<R128BatchState>,
}

#[uniffi::export]
impl R128BatchScanner {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(R128BatchState {
                active_track_id: None,
                active: None,
                finished: Vec::new(),
            }),
        }
    }

    pub fn begin_track(&self, track_id: String, sample_rate: u32, channels: u8) {
        let mut g = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        g.active_track_id = Some(track_id);
        g.active = Some(R128Analyzer::new(sample_rate, channels));
    }

    pub fn feed_s16le(&self, pcm: Vec<u8>) {
        let mut g = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(a) = g.active.as_mut() {
            a.feed_s16le(&pcm);
        }
    }

    /// Feeds interleaved signed 24-bit little-endian packed PCM (3 bytes/sample).
    pub fn feed_s24le(&self, pcm: Vec<u8>) {
        let mut g = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(a) = g.active.as_mut() {
            a.feed_s24le(&pcm);
        }
    }

    /// Feeds interleaved signed 32-bit little-endian PCM.
    pub fn feed_s32le(&self, pcm: Vec<u8>) {
        let mut g = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(a) = g.active.as_mut() {
            a.feed_s32le(&pcm);
        }
    }

    pub fn feed_f32le(&self, pcm: Vec<u8>) {
        let mut g = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(a) = g.active.as_mut() {
            a.feed_f32le(&pcm);
        }
    }

    pub fn finish_track(&self) -> Option<R128TrackSummaryDto> {
        let mut g = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        let id = g.active_track_id.take()?;
        let analyzer = g.active.take()?;
        let res = analyzer.finish();
        let summary = R128TrackSummaryDto {
            track_id: id.clone(),
            gain_db: res.gain_db,
            peak: res.peak,
            integrated_lufs: res.integrated_lufs,
            block_energies: res.block_energies.clone(),
        };
        g.finished.push((id, res));
        Some(summary)
    }

    pub fn finish_album(&self) -> R128AlbumSummaryDto {
        let mut g = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        let finished = std::mem::take(&mut g.finished);
        let (album_gain_db, album_peak) =
            compute_album_replay_gain_iter(finished.iter().map(|(_, r)| r));
        let tracks = finished
            .into_iter()
            .map(|(track_id, r)| R128TrackSummaryDto {
                track_id,
                gain_db: r.gain_db,
                peak: r.peak,
                integrated_lufs: r.integrated_lufs,
                block_energies: r.block_energies.clone(),
            })
            .collect();
        R128AlbumSummaryDto {
            album_gain_db,
            album_peak,
            tracks,
        }
    }
}

impl Default for R128BatchScanner {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_measures_without_peak_or_nan() {
        let scanner = R128BatchScanner::new();
        scanner.begin_track("t1".to_owned(), 48_000, 2);
        // One second of stereo silence in s16le.
        scanner.feed_s16le(vec![0u8; 48_000 * 2 * 2]);
        let summary = scanner.finish_track().expect("a begun track finishes");
        assert_eq!(summary.track_id, "t1");
        assert_eq!(summary.peak, 0.0);
        assert!(summary.gain_db.is_finite(), "gain stays finite for silence");
        let album = scanner.finish_album();
        assert_eq!(album.tracks.len(), 1);
        assert!(album.album_peak.is_finite());
    }

    #[test]
    fn finishing_without_a_track_is_none_and_album_is_empty() {
        let scanner = R128BatchScanner::new();
        assert!(scanner.finish_track().is_none());
        let album = scanner.finish_album();
        assert!(album.tracks.is_empty());
    }
}
