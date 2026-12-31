//! Ogg Vorbis, Ogg Opus and any other Symphonia format to float32 PCM.

use std::fs::File;
use std::io::ErrorKind;
use std::path::Path;

use azurose_core::opus::{OpusTrim, make_audio_decoder};
use symphonia::core::audio::{Channels, Position};
use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::AudioDecoder;
use symphonia::core::codecs::audio::well_known::{CODEC_ID_OPUS, CODEC_ID_VORBIS};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::Timestamp;

use super::{PcmDecodeError, f32_slice_to_le_bytes};

/// Decoded and dropped before a seek target, so the decoder's history is right when sound starts:
/// RFC 7845 asks for 80 ms of Opus, and Vorbis overlaps blocks of up to 8192 frames.
const SEEK_PREROLL_FRAMES: i64 = 8192;
/// The demuxer cannot place packets exactly when a seek lands on the last Ogg page (its end
/// padding is unknown there), so a seek near the end starts at least one page earlier. An Opus
/// page of 20 ms packets holds at most 5.1 s.
const LAST_PAGE_SECONDS: i64 = 6;

pub(super) struct SymphoniaStream {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    pub(super) sample_rate: u32,
    /// Output channels: 1 or 2. More are mixed down, because `AVAudioFormat` needs a channel
    /// layout beyond stereo and phones play stereo.
    pub(super) channels: u16,
    pub(super) duration_s: f64,
    pub(super) codec_label: String,
    opus: Option<OpusTrim>,
    /// Timestamps in frames: the first packet, the first frame to hear, one past the last frame.
    start_ts: i64,
    zero_ts: i64,
    end_ts: Option<i64>,
    /// After a seek: drop decoded frames before this timestamp.
    skip_until: Option<i64>,
    planes: Vec<Vec<f32>>,
    pending_f32: Vec<f32>,
    pending_pos: usize,
}

fn failed(error: impl ToString) -> PcmDecodeError {
    PcmDecodeError::Failed(error.to_string())
}

impl SymphoniaStream {
    pub(super) fn open(path: &Path) -> Result<Self, PcmDecodeError> {
        let file = File::open(path).map_err(failed)?;
        let source = MediaSourceStream::new(Box::new(file), Default::default());
        let extension = path.extension().and_then(|e| e.to_str());
        let mut hint = Hint::new();
        if let Some(ext) = extension {
            hint.with_extension(ext);
        }
        let format = symphonia::default::get_probe()
            .probe(
                &hint,
                source,
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .map_err(failed)?;

        let track = format
            .default_track(TrackType::Audio)
            .ok_or_else(|| failed("no audio track"))?;
        let params = track
            .codec_params
            .as_ref()
            .and_then(CodecParameters::audio)
            .ok_or_else(|| failed("missing audio codec parameters"))?;
        let sample_rate = params
            .sample_rate
            .filter(|rate| *rate > 0)
            .ok_or_else(|| failed("unknown sample rate"))?;
        // Positions and seeks below count in frames.
        if track
            .time_base
            .is_some_and(|tb| tb.numer.get() != 1 || tb.denom.get() != sample_rate)
        {
            return Err(failed("unsupported container time base"));
        }
        let channels = params.channels.as_ref().map_or(2, Channels::count);
        let opus = OpusTrim::for_track(track);
        let start_ts = track.start_ts.get();
        // Below zero is encoder delay, which the Vorbis decoder drops by itself.
        let zero_ts = opus.map_or(start_ts.max(0), OpusTrim::audible_from);
        // The Ogg demuxer reports the end timestamp here, not a count from `start_ts`.
        let end_ts = track
            .num_frames
            .and_then(|n| i64::try_from(n).ok())
            .filter(|n| *n > zero_ts);
        let audible = end_ts.map_or(0, |end| end - zero_ts);
        let codec_label = match params.codec {
            CODEC_ID_VORBIS => "VORBIS".to_owned(),
            CODEC_ID_OPUS => "OPUS".to_owned(),
            _ => extension.unwrap_or("PCM").to_ascii_uppercase(),
        };
        let decoder = make_audio_decoder(params).map_err(failed)?;

        Ok(Self {
            track_id: track.id,
            decoder,
            sample_rate,
            channels: channels.clamp(1, 2) as u16,
            duration_s: audible as f64 / f64::from(sample_rate),
            codec_label,
            opus,
            start_ts,
            zero_ts,
            end_ts,
            skip_until: None,
            planes: Vec::new(),
            pending_f32: Vec::new(),
            pending_pos: 0,
            format,
        })
    }

    /// Seeks to the exact frame at `seconds`, or to the end of the stream if that is earlier.
    pub(super) fn seek_seconds(&mut self, seconds: f64) -> Result<f64, PcmDecodeError> {
        let rate = f64::from(self.sample_rate);
        let end = self.end_ts.unwrap_or(i64::MAX);
        let target = ((seconds * rate).round() as i64).saturating_add(self.zero_ts).min(end);
        let last_page = i64::from(self.sample_rate) * LAST_PAGE_SECONDS;
        let from = (target - SEEK_PREROLL_FRAMES)
            .min(end.saturating_sub(last_page))
            .max(self.start_ts);
        self.format
            .seek(
                SeekMode::Accurate,
                SeekTo::Timestamp {
                    ts: Timestamp::new(from),
                    track_id: self.track_id,
                },
            )
            .map_err(failed)?;
        self.decoder.reset();
        self.pending_f32.clear();
        self.pending_pos = 0;
        self.skip_until = Some(target);
        Ok((target - self.zero_ts) as f64 / rate)
    }

    pub(super) fn read_f32_bytes(&mut self, max_frames: usize) -> Result<Vec<u8>, PcmDecodeError> {
        let want_samples = max_frames * usize::from(self.channels);
        let mut out = Vec::with_capacity(want_samples);

        while out.len() < want_samples {
            if self.pending_pos < self.pending_f32.len() {
                let take =
                    (want_samples - out.len()).min(self.pending_f32.len() - self.pending_pos);
                out.extend_from_slice(&self.pending_f32[self.pending_pos..self.pending_pos + take]);
                self.pending_pos += take;
                continue;
            }
            if !self.decode_next_packet()? {
                break;
            }
        }
        Ok(f32_slice_to_le_bytes(&out))
    }

    fn decode_next_packet(&mut self) -> Result<bool, PcmDecodeError> {
        self.pending_f32.clear();
        self.pending_pos = 0;
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => return Ok(false),
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(SymphoniaError::IoError(e)) if e.kind() == ErrorKind::UnexpectedEof => {
                    return Ok(false);
                }
                Err(e) => return Err(failed(e)),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(buf) => {
                    let frames = buf.frames();
                    // Opus arrives untrimmed; the other decoders already cut `trim_start`.
                    let (mut range, frame0_ts) = match self.opus {
                        Some(opus) => (opus.audible(&packet, frames), packet.pts.get()),
                        None => {
                            let trimmed = packet.trim_start.get() as i64;
                            (0..frames, packet.pts.get().saturating_add(trimmed))
                        }
                    };
                    if let Some(until) = self.skip_until {
                        let skip = usize::try_from(until.saturating_sub(frame0_ts)).unwrap_or(0);
                        range.start = range.start.max(skip.min(range.end));
                    }
                    if range.is_empty() || buf.spec().channels().count() == 0 {
                        continue;
                    }
                    self.skip_until = None;
                    let mix = StereoMix::for_channels(buf.spec().channels());
                    buf.copy_to_vecs_planar::<f32>(&mut self.planes);
                    if let Some(opus) = self.opus {
                        opus.order_planes(&mut self.planes);
                    }
                    interleave(
                        &self.planes,
                        range,
                        usize::from(self.channels),
                        mix.as_ref(),
                        &mut self.pending_f32,
                    );
                    return Ok(true);
                }
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(SymphoniaError::IoError(e)) if e.kind() == ErrorKind::UnexpectedEof => {
                    return Ok(false);
                }
                Err(e) => return Err(failed(e)),
            }
        }
    }
}

fn interleave(
    planes: &[Vec<f32>],
    range: std::ops::Range<usize>,
    out_channels: usize,
    mix: Option<&StereoMix>,
    out: &mut Vec<f32>,
) {
    out.reserve(range.len() * out_channels);
    for i in range {
        if let Some(mix) = mix {
            let (mut left, mut right) = (0.0, 0.0);
            for (plane, (l, r)) in planes.iter().zip(&mix.gains) {
                left += plane[i] * l;
                right += plane[i] * r;
            }
            out.extend([left.clamp(-1.0, 1.0), right.clamp(-1.0, 1.0)]);
        } else {
            // A stream that turns mono mid-way repeats its last plane, so frames stay whole.
            for c in 0..out_channels {
                out.push(planes[c.min(planes.len() - 1)][i].clamp(-1.0, 1.0));
            }
        }
    }
}

/// Left and right gain of each plane of a surround stream, scaled so the mix cannot clip.
struct StereoMix {
    gains: Vec<(f32, f32)>,
}

impl StereoMix {
    /// `None` for mono and stereo, which need no mixing.
    fn for_channels(channels: &Channels) -> Option<Self> {
        if channels.count() <= 2 {
            return None;
        }
        const HALF_POWER: f32 = std::f32::consts::FRAC_1_SQRT_2;
        let Channels::Positioned(positions) = channels else {
            return None;
        };
        // Planes follow the bit order of `Position`, which is also the order of `iter`.
        let mut gains: Vec<(f32, f32)> = positions
            .iter()
            .map(|position| match position {
                Position::FRONT_LEFT => (1.0, 0.0),
                Position::FRONT_RIGHT => (0.0, 1.0),
                Position::FRONT_CENTER => (HALF_POWER, HALF_POWER),
                Position::REAR_LEFT | Position::SIDE_LEFT => (HALF_POWER, 0.0),
                Position::REAR_RIGHT | Position::SIDE_RIGHT => (0.0, HALF_POWER),
                Position::REAR_CENTER => (0.5, 0.5),
                _ => (0.0, 0.0),
            })
            .collect();
        let left: f32 = gains.iter().map(|g| g.0).sum();
        let right: f32 = gains.iter().map(|g| g.1).sum();
        let loudest = left.max(right).max(1.0);
        for gain in &mut gains {
            gain.0 /= loudest;
            gain.1 /= loudest;
        }
        Some(Self { gains })
    }
}
