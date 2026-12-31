//! Opus decoding for the Symphonia-based paths: the ReplayGain scan (`replaygain::decode`) and the
//! iOS PCM decoder in `azurose-bridge`.
//!
//! Symphonia 0.6 reads the Ogg Opus container but ships no Opus decoder, so
//! [`make_audio_decoder`] adds the pure-Rust `symphonia-opus` one.
//!
//! The decoder applies the header's output gain but returns every decoded frame. The encoder
//! delay ("pre-skip", RFC 7845) and the end padding are cut by the caller with [`OpusTrim`], which
//! also puts surround channels in Symphonia's order.

use std::ops::Range;
use std::sync::LazyLock;

use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::well_known::CODEC_ID_OPUS;
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::errors::Result;
use symphonia::core::formats::Track;
use symphonia::core::packet::Packet;

static CODECS: LazyLock<CodecRegistry> = LazyLock::new(|| {
    let mut registry = CodecRegistry::new();
    symphonia::default::register_enabled_codecs(&mut registry);
    registry.register_audio_decoder::<symphonia_opus::OpusDecoder>();
    registry
});

/// Builds a decoder for any codec Symphonia supports here, plus Opus.
pub fn make_audio_decoder(params: &AudioCodecParameters) -> Result<Box<dyn AudioDecoder>> {
    CODECS.make_audio_decoder(params, &AudioDecoderOptions::default())
}

/// Cuts the frames of an Ogg Opus stream that must not be heard. Packet timestamps count the
/// encoder delay too, so the audible part starts at timestamp [`OpusTrim::audible_from`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpusTrim {
    audible_from: i64,
}

impl OpusTrim {
    /// The trim of `track`, or `None` when it is not Opus (Symphonia's own decoders trim).
    pub fn for_track(track: &Track) -> Option<Self> {
        let params = track.codec_params.as_ref().and_then(CodecParameters::audio)?;
        (params.codec == CODEC_ID_OPUS).then(|| Self {
            // A stream cut out of a longer one starts at a timestamp above zero.
            audible_from: track
                .start_ts
                .get()
                .saturating_add(i64::from(track.delay.unwrap_or(0))),
        })
    }

    /// Timestamp (48 kHz frames) of the first frame to hear.
    pub fn audible_from(self) -> i64 {
        self.audible_from
    }

    /// The audible part of the `frames` decoded from `packet`.
    pub fn audible(self, packet: &Packet, frames: usize) -> Range<usize> {
        let before = self.audible_from.saturating_sub(packet.pts.get());
        let start = usize::try_from(before).unwrap_or(0).min(frames);
        let padding = usize::try_from(packet.trim_end.get()).unwrap_or(usize::MAX);
        start..frames.saturating_sub(padding).max(start)
    }

    /// Reorders decoded channel planes from the stream's order (RFC 7845 §5.1.1.2, the Vorbis
    /// one: left, centre, right, ...) to the order of Symphonia's `Position` bits, which the
    /// decoder's channel spec promises but its planes do not follow.
    pub fn order_planes<T>(self, planes: &mut [T]) {
        // `order[i]` is the stream index of the plane that belongs at `i`.
        let order: &[usize] = match planes.len() {
            3 => &[0, 2, 1],
            5 => &[0, 2, 1, 3, 4],
            6 => &[0, 2, 1, 5, 3, 4],
            7 => &[0, 2, 1, 6, 5, 3, 4],
            8 => &[0, 2, 1, 7, 5, 6, 3, 4],
            _ => return,
        };
        // Follow each swap already made, so no plane is cloned.
        for i in 0..order.len() {
            let mut from = order[i];
            while from < i {
                from = order[from];
            }
            planes.swap(i, from);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use symphonia::core::units::{Duration, Timestamp};

    fn packet(pts: i64, padding: u64) -> Packet {
        let mut packet = Packet::new(0, Timestamp::new(pts), Duration::from(960u64), Vec::new());
        packet.trim_end = Duration::from(padding);
        packet
    }

    #[test]
    fn cuts_the_delay_and_the_padding() {
        let trim = OpusTrim { audible_from: 1000 };
        assert_eq!(trim.audible(&packet(0, 0), 960), 960..960);
        assert_eq!(trim.audible(&packet(960, 0), 960), 40..960);
        assert_eq!(trim.audible(&packet(1920, 0), 960), 0..960);
        assert_eq!(trim.audible(&packet(1920, 648), 960), 0..312);
        // Delay and padding in one packet, and a padding longer than the packet.
        assert_eq!(trim.audible(&packet(960, 100), 960), 40..860);
        assert_eq!(trim.audible(&packet(960, 5000), 960), 40..40);
    }

    #[test]
    fn surround_planes_follow_the_position_bits() {
        let order = |stream: &[&'static str]| {
            let mut planes = stream.to_vec();
            OpusTrim { audible_from: 0 }.order_planes(&mut planes);
            planes.join(" ")
        };
        assert_eq!(order(&["L", "R"]), "L R");
        assert_eq!(order(&["L", "C", "R"]), "L R C");
        assert_eq!(order(&["L", "R", "RL", "RR"]), "L R RL RR");
        assert_eq!(order(&["L", "C", "R", "RL", "RR"]), "L R C RL RR");
        assert_eq!(order(&["L", "C", "R", "RL", "RR", "LFE"]), "L R C LFE RL RR");
        assert_eq!(
            order(&["L", "C", "R", "SL", "SR", "RC", "LFE"]),
            "L R C LFE RC SL SR"
        );
        assert_eq!(
            order(&["L", "C", "R", "SL", "SR", "RL", "RR", "LFE"]),
            "L R C LFE RL RR SL SR"
        );
    }
}
