//! Direct ALSA staging: gain/mute writes, external mixer mirroring, status and bit-perfect verdict.

use std::time::Duration;

use crate::backend::devices::{SINK_STAGE_EPSILON, direct_gain, sink_stage_after_external_change};
use crate::mpv_engine::{AudioPath, MpvEngine};
use azurose_audio_linux::{
    AlsaDirect, AudioFormat, BitPerfectKind as AlsaBitPerfectKind,
    BitPerfectReason as AlsaBitPerfectReason, HwGain, MixerReader, evaluate_bit_perfect,
};
use azurose_core::backend::{
    AudioFormatInfo, BitPerfectKind, BitPerfectReason, BitPerfectStatus, OutputStatus,
    ReplayGainMode, VolumeApply,
};
use azurose_core::replaygain::ReplayGainTags;

const HW_WRITE_WINDOW: Duration = Duration::from_millis(500);

impl super::DirectOutput {
    /// Whether a hardware ReplayGain write needs the item's tags (mixer with a dB scale).
    pub(crate) fn needs_tags(&self) -> bool {
        self.is_active() && self.control.is_some() && self.control_has_db
    }

    pub(crate) fn set_item_gain(&mut self, gain: Option<ReplayGainTags>) {
        self.current_gain = gain;
        self.rg_db = self.rg_mode.gain_db(gain);
    }

    pub(crate) fn set_replay_gain(&mut self, mode: ReplayGainMode) {
        self.rg_mode = mode;
        self.rg_db = mode.gain_db(self.current_gain);
        self.refresh_gain();
    }

    /// Re-writes the hardware gain after a track change or a ReplayGain mode change.
    pub(crate) fn refresh_gain(&self) {
        if let (Some(card), Some(control)) = (self.card, self.control.as_deref())
            && !self.muted()
        {
            self.hw_writer.push_gain(card, control, self.gain());
        }
    }

    pub(crate) fn gain(&self) -> HwGain {
        direct_gain(self.sink_vol, self.app_volume, self.rg_db)
    }

    pub(crate) fn muted(&self) -> bool {
        self.app_muted || self.sink_muted
    }

    /// Applies the app volume; mixerless cards cannot take one (the samples stay at 100%).
    pub(crate) fn set_app_volume(&mut self, app_volume: f64, muted: bool) -> VolumeApply {
        self.app_volume = app_volume.clamp(0.0, 1.0);
        self.app_muted = muted;
        if self.control.is_some() {
            self.refresh_gain();
            VolumeApply::Applied
        } else {
            VolumeApply::Locked
        }
    }

    /// Re-applies the mixerless mute to a fresh mpv instance (a restart is not muted).
    pub(crate) fn sync_engine_mute(&self, engine: &MpvEngine) {
        if self.card.is_some() && self.control.is_none() {
            engine.set_mute(self.app_muted);
        }
    }

    pub(crate) fn set_app_mute(&mut self, muted: bool, engine: &MpvEngine) {
        self.app_muted = muted;
        match (self.card, self.control.as_deref()) {
            (Some(card), Some(control)) => {
                let gain = self.gain();
                if !self.muted() {
                    // The level may be stale from while muted; set it before the switch opens.
                    self.hw_writer.push_gain(card, control, gain);
                }
                self.hw_writer.push_mute(card, control, self.muted(), gain);
            }
            (Some(_), None) => {
                // Mixerless direct DAC mutes safely inside mpv without touching the app mute.
                engine.set_mute(muted);
                if let Some(bridge) = &self.bridge {
                    bridge.set_mute(muted);
                }
            }
            (None, _) => {}
        }
    }

    pub(crate) fn push_mute(&self) {
        if let (Some(card), Some(control)) = (self.card, self.control.as_deref()) {
            let gain = self.gain();
            if !self.muted() {
                self.hw_writer.push_gain(card, control, gain);
            }
            self.hw_writer.push_mute(card, control, self.muted(), gain);
        }
    }

    pub(crate) async fn refresh(&mut self, engine: &MpvEngine) {
        let Some(device) = self.device.clone() else {
            return;
        };
        let (hw, alteration) = tokio::join!(
            tokio::task::spawn_blocking(move || AlsaDirect::read_hw_params(&device)),
            engine.get_sample_alteration()
        );
        self.last_hw_params = hw.ok().flatten();
        self.alteration = alteration;
    }

    /// The one-second housekeeping pass: external mixer changes and hardware format changes.
    ///
    /// Returns `(status_changed, app_muted)` for the engine.
    pub(crate) async fn tick(
        &mut self,
        _engine: &MpvEngine,
        app_volume: f64,
        app_muted: bool,
    ) -> (bool, Option<bool>) {
        self.app_volume = app_volume;
        self.app_muted = app_muted;
        let Some(card) = self.card else {
            return (false, None);
        };
        let poll_mixer = !self.hw_writer.recently_wrote(HW_WRITE_WINDOW) && self.control.is_some();
        let ctrl = self.control.clone();
        let dev = self.device.clone().unwrap_or_default();

        let gen_before = self.hw_writer.write_generation();
        let mut reader = self.mixer_reader.take();
        let (hw_vol, hw_mute, hw_params, returned_reader) = tokio::task::spawn_blocking(move || {
            let hw_params = AlsaDirect::read_hw_params(&dev);
            if poll_mixer && let Some(ctrl_name) = ctrl.as_deref() {
                if reader.as_ref().is_none_or(|r| !r.matches(card, ctrl_name)) {
                    reader = MixerReader::open(card, ctrl_name);
                }
                let state = match reader.as_mut() {
                    Some(r) => match r.read_state() {
                        Some(s) => s,
                        None => {
                            reader = None;
                            (None, None)
                        }
                    },
                    None => (None, None),
                };
                (state.0, state.1, hw_params, reader)
            } else {
                (None, None, hw_params, reader)
            }
        })
        .await
        .unwrap_or((None, None, None, None));
        self.mixer_reader = returned_reader;
        let gen_after = self.hw_writer.write_generation();

        let params_changed = self.last_hw_params != hw_params;
        self.last_hw_params = hw_params;
        let mut status_changed = params_changed;
        let mut app_muted_change = None;

        if poll_mixer && gen_before == gen_after && (hw_vol.is_some() || hw_mute.is_some()) {
            if let Some((base_gen, base_vol, base_mute)) = self.hw_baseline
                && base_gen == gen_after
            {
                if let (Some(base), Some(now)) = (base_vol, hw_vol)
                    && !self.muted()
                    && let Some(sink) =
                        sink_stage_after_external_change(self.sink_vol, self.gain().db, base, now)
                    && (sink - self.sink_vol).abs() >= SINK_STAGE_EPSILON
                {
                    self.sink_vol = sink;
                    if let Some(bridge) = &self.bridge {
                        bridge.set_volume(sink);
                    }
                    status_changed = true;
                }
                if let (Some(base), Some(muted)) = (base_mute, hw_mute)
                    && base != muted
                {
                    self.sink_muted = muted;
                    if !muted && self.app_muted {
                        self.app_muted = false;
                        app_muted_change = Some(false);
                    }
                    if let Some(bridge) = &self.bridge {
                        bridge.set_mute(muted);
                    }
                    status_changed = true;
                }
            }
            self.hw_baseline = Some((gen_after, hw_vol, hw_mute));
        }
        (status_changed, app_muted_change)
    }

    /// Builds the output/bit-perfect status as the engine's `DirectStatus` expects it.
    pub(crate) fn status(
        &self,
        path: &AudioPath,
        track_bits: i32,
        rg_mode: ReplayGainMode,
        is_stream: bool,
    ) -> OutputStatus {
        let active = self.is_active();
        let (bit_perfect, volume_hint) = if active {
            let status = if is_stream {
                BitPerfectStatus::with_reasons(
                    BitPerfectKind::Direct,
                    "Lossy stream · direct output",
                    vec![BitPerfectReason::LossyCodec],
                )
            } else {
                let input = path.input.as_ref().map(to_alsa_format);
                let evaluated = evaluate_bit_perfect(
                    input.as_ref(),
                    path.output.is_some(),
                    self.last_hw_params.as_ref(),
                    track_bits,
                    self.alteration.as_deref(),
                );
                BitPerfectStatus::with_reasons(
                    map_bit_perfect(evaluated.kind),
                    evaluated.text,
                    evaluated.reasons.iter().map(|r| map_reason(*r)).collect(),
                )
            };
            (status, self.volume_hint(rg_mode))
        } else {
            let status = BitPerfectStatus::new(BitPerfectKind::Unknown, String::new());
            (status, String::new())
        };
        OutputStatus {
            direct_active: active,
            bit_perfect,
            volume_hint,
            mixer_control: self.control.clone(),
            bridge_node_id: self.bridge_node_id,
            audio_path: path.clone(),
        }
    }

    /// The status when a Direct device is configured but the card is not held.
    pub(crate) fn inactive_status(&self) -> BitPerfectStatus {
        BitPerfectStatus::with_reasons(
            BitPerfectKind::Inactive,
            "Not active. Playing through PipeWire.",
            vec![BitPerfectReason::SharedOutput],
        )
    }

    fn volume_hint(&self, rg_mode: ReplayGainMode) -> String {
        if !self.is_active() {
            return String::new();
        }
        match &self.control {
            Some(control) => {
                let system = if self.bridge.is_some() {
                    "The system volume and media keys reach it through the (direct) bridge sink, which is also the system default: other sounds are silenced."
                } else {
                    "The system volume does not reach this card."
                };
                let rg = if rg_mode == ReplayGainMode::Off {
                    String::new()
                } else if !self.control_has_db {
                    " This control has no dB scale, so ReplayGain cannot be applied on it."
                        .to_owned()
                } else {
                    format!(
                        " ReplayGain ({}) {:+.1} dB is applied on that control too.",
                        rg_mode.as_setting(),
                        self.rg_db
                    )
                };
                format!(
                    "Volume sets the card's own {control} control, the file's samples are not touched.{rg} {system}"
                )
            }
            None => "This card has no volume control of its own: the volume stays at 100%. Use the DAC's own volume.".to_owned(),
        }
    }
}

fn to_alsa_format(info: &AudioFormatInfo) -> AudioFormat {
    AudioFormat {
        format: info.format.clone(),
        rate: info.rate,
        channels: info.channels,
    }
}

pub(crate) fn map_reason(reason: AlsaBitPerfectReason) -> BitPerfectReason {
    match reason {
        AlsaBitPerfectReason::Volume => BitPerfectReason::Volume,
        AlsaBitPerfectReason::Equalizer => BitPerfectReason::Equalizer,
        AlsaBitPerfectReason::ReplayGain => BitPerfectReason::ReplayGain,
        AlsaBitPerfectReason::Resampling => BitPerfectReason::Resampling,
        AlsaBitPerfectReason::ChannelMixing => BitPerfectReason::ChannelMixing,
        AlsaBitPerfectReason::BitDepthReduction => BitPerfectReason::BitDepthReduction,
        AlsaBitPerfectReason::LossyCodec => BitPerfectReason::LossyCodec,
        AlsaBitPerfectReason::SharedOutput => BitPerfectReason::SharedOutput,
        AlsaBitPerfectReason::HardwareUnavailable => BitPerfectReason::HardwareUnavailable,
        AlsaBitPerfectReason::Other => BitPerfectReason::Other,
    }
}

/// Coded reasons for one mpv alteration string (GAP-E8), via the ALSA classifier.
pub(crate) fn reasons_for_alteration(alteration: &str) -> Vec<BitPerfectReason> {
    azurose_audio_linux::bit_perfect_reasons_for_alteration(alteration)
        .iter()
        .map(|r| map_reason(*r))
        .collect()
}

fn map_bit_perfect(kind: AlsaBitPerfectKind) -> BitPerfectKind {
    match kind {
        AlsaBitPerfectKind::Unknown => BitPerfectKind::Unknown,
        AlsaBitPerfectKind::Perfect => BitPerfectKind::Perfect,
        AlsaBitPerfectKind::Direct => BitPerfectKind::Direct,
        AlsaBitPerfectKind::NotPerfect => BitPerfectKind::NotPerfect,
        AlsaBitPerfectKind::Inactive => BitPerfectKind::Inactive,
    }
}
