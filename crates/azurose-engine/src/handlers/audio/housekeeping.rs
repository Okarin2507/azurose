//! The 1 s housekeeping tick and the audio-path status events.
//!
//! Port of `legacy/desktop-iced/src/controller/audio.rs:1213-1424`.

use std::time::Duration;

use azurose_audio_linux::{
    AlsaDirect, AlsaMixer, BitPerfectKind, BitPerfectStatus, BridgeEvent, evaluate_bit_perfect,
};
use azurose_audio_mpv::MpvEngine;

use super::device::{SINK_STAGE_EPSILON, sink_stage_after_external_change};
use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{
    AudioFormat as ProtocolAudioFormat, AudioPath as ProtocolAudioPath,
    BitPerfectKind as ProtocolBitPerfectKind, DirectStatus,
};

impl Coordinator {
    pub(crate) async fn handle_pw_bridge_event(&mut self, evt: BridgeEvent) {
        match evt {
            BridgeEvent::Ready { node_id, .. } => {
                self.pw_bridge_node_id = Some(node_id);
                self.emit_direct_status();
            }
            // The bridge sink is the system volume stage (desktop slider, media keys).
            BridgeEvent::VolumeChanged(v) => {
                if self.direct_card.is_some() && self.direct_control.is_some() {
                    self.direct_sink_vol = v.clamp(0.0, 1.0);
                    self.push_direct_gain();
                } else {
                    self.apply_volume(v, false).await;
                }
            }
            BridgeEvent::MuteChanged(muted) => {
                if self.direct_card.is_some() && self.direct_control.is_some() {
                    self.direct_sink_muted = muted;
                    self.push_direct_mute();
                } else {
                    self.apply_mute(muted, false);
                }
            }
            BridgeEvent::DefaultSinkPinned { previous } => {
                self.record_pinned_default(previous).await;
            }
            BridgeEvent::Disconnected(_) => {
                self.pw_rx = None;
                self.pw_bridge_node_id = None;
                if let Some(mut bridge) = self.pw_bridge.take() {
                    // Shutdown joins the (already exiting) bridge thread: keep it off the runtime.
                    let _ = tokio::task::spawn_blocking(move || bridge.shutdown()).await;
                }
                if self.default_sink_pinned {
                    // The bridge vanished without restoring (PipeWire restarted): try once now.
                    self.default_sink_pinned = false;
                    self.recover_pinned_default_sink().await;
                }
                self.emit_direct_status();
            }
        }
    }

    pub(crate) async fn poll_external_mixer_and_save(&mut self) {
        if let Some(card) = self.direct_card {
            let poll_mixer = !self.hw_writer.recently_wrote(Duration::from_millis(500))
                && self.direct_control.is_some();
            let ctrl = self.direct_control.clone();
            let dev = self.settings.audio_device.clone();

            let gen_before = self.hw_writer.write_generation();
            let (hw_vol, hw_mute, hw_params) = tokio::task::spawn_blocking(move || {
                let hw_params = AlsaDirect::read_hw_params(&dev);
                if poll_mixer && let Some(ctrl_name) = ctrl.as_deref() {
                    (
                        AlsaMixer::read_volume(card, ctrl_name),
                        AlsaMixer::read_muted(card, ctrl_name),
                        hw_params,
                    )
                } else {
                    (None, None, hw_params)
                }
            })
            .await
            .unwrap_or((None, None, None));
            let gen_after = self.hw_writer.write_generation();

            let params_changed = self.last_hw_params != hw_params;
            self.last_hw_params = hw_params;

            // Compare against the previous reading, not against what Azurose meant to write:
            // a change between two polls with no write of ours in between came from someone else
            // (alsamixer, the DAC's own buttons). It is applied to the system stage and mirrored
            // to the bridge sink; the app volume is left alone.
            if poll_mixer && gen_before == gen_after && (hw_vol.is_some() || hw_mute.is_some()) {
                if let Some((base_gen, base_vol, base_mute)) = self.direct_hw_baseline
                    && base_gen == gen_after
                {
                    if let (Some(base), Some(now)) = (base_vol, hw_vol)
                        && !self.direct_muted()
                        && let Some(sink) = sink_stage_after_external_change(
                            self.direct_sink_vol,
                            self.direct_hw_gain().db,
                            base,
                            now,
                        )
                        && (sink - self.direct_sink_vol).abs() >= SINK_STAGE_EPSILON
                    {
                        self.direct_sink_vol = sink;
                        if let Some(pw) = &self.pw_bridge {
                            pw.set_volume(sink);
                        }
                    }
                    if let (Some(base), Some(muted)) = (base_mute, hw_mute)
                        && base != muted
                    {
                        self.direct_sink_muted = muted;
                        if !muted && self.current_muted {
                            self.current_muted = false;
                            self.shared_muted = false;
                            self.emit_volume();
                            self.sync_mpris().await;
                        }
                        if let Some(pw) = &self.pw_bridge {
                            pw.set_mute(muted);
                        }
                    }
                }
                self.direct_hw_baseline = Some((gen_after, hw_vol, hw_mute));
            }
            if params_changed {
                self.emit_direct_status();
            }
        }

        if let Some(since) = self.peq_af_dirty_since
            && since.elapsed() >= Duration::from_millis(600)
        {
            // Persist live `af-command` parameter edits into mpv's `af` property once dragging settles
            // so future tracks and format changes retain the edited curve.
            self.apply_mpv_filters_and_gain();
        }

        if let Some(since) = self.settings_dirty_since
            && since.elapsed() >= Duration::from_millis(800)
        {
            self.settings_dirty_since = None;
            self.save_settings_async();
        }

        // Playback position is saved every 15 s while playing, and on pause/seek/track change
        // through the explicit `save_session_state_async` calls; a 2 s interval wrote the whole
        // queue and state file dozens of times a minute for no extra crash safety.
        if self.is_playing && self.session_last_saved.elapsed() >= Duration::from_secs(15) {
            self.save_session_state_async();
        }
    }

    pub(crate) fn emit_direct_status(&self) {
        self.emit(EventKind::Audio(event::audio::Event::DirectStatus(
            self.direct_status(),
        )));
    }

    /// The current output/Direct status. Shared by `DirectStatus` events and the attach snapshot.
    pub(crate) fn direct_status(&self) -> DirectStatus {
        let active = self.direct_card.is_some();
        let status = if active {
            if self
                .queue
                .current()
                .is_some_and(azurose_core::PlayableTrack::is_ytm)
            {
                BitPerfectStatus::new(
                    BitPerfectKind::Direct,
                    "Lossy stream · direct output".to_owned(),
                )
            } else {
                let bits = self
                    .queue
                    .current()
                    .and_then(|t| t.local_track())
                    .map(|t| t.bits_per_sample)
                    .unwrap_or(0);
                evaluate_bit_perfect(
                    self.last_audio_path.input.as_ref(),
                    self.last_audio_path.output.is_some(),
                    self.last_hw_params.as_ref(),
                    bits,
                    self.last_sample_alteration.as_deref(),
                )
            }
        } else if AlsaDirect::is_direct(&self.settings.audio_device) {
            BitPerfectStatus::new(
                BitPerfectKind::Inactive,
                "Not active. Playing through PipeWire.".to_owned(),
            )
        } else {
            BitPerfectStatus::new(BitPerfectKind::Unknown, String::new())
        };
        let direct_volume_hint = match (&self.direct_control, active) {
            (_, false) => String::new(),
            (Some(control), true) => {
                let system = if self.pw_bridge.is_some() {
                    "The system volume and media keys reach it through the (direct) bridge sink, which is also the system default: other sounds are silenced."
                } else {
                    "The system volume does not reach this card."
                };
                let rg_mode = MpvEngine::normalize_replay_gain(&self.settings.replay_gain);
                let rg = if rg_mode == "no" {
                    String::new()
                } else if !self.direct_control_has_db {
                    " This control has no dB scale, so ReplayGain cannot be applied on it.".to_owned()
                } else {
                    format!(
                        " ReplayGain ({}) {:+.1} dB is applied on that control too.",
                        rg_mode, self.direct_rg_db
                    )
                };
                format!(
                    "Volume sets the card's own {} control, the file's samples are not touched.{rg} {system}",
                    control
                )
            }
            (None, true) => "This card has no volume control of its own: the volume stays at 100%. Use the DAC's own volume.".to_owned(),
        };
        DirectStatus {
            audio_device: self.settings.audio_device.clone(),
            bit_perfect_status: status.text,
            bit_perfect_kind: map_bit_perfect_kind(status.kind),
            direct_active: active,
            direct_volume_hint,
            audio_path: protocol_audio_path(
                self.last_audio_path.input.as_ref(),
                self.last_audio_path.output.as_ref(),
            ),
            pw_bridge_node_id: self.pw_bridge_node_id,
            direct_mixer_control: self.direct_control.clone(),
        }
    }
}

fn map_bit_perfect_kind(kind: BitPerfectKind) -> ProtocolBitPerfectKind {
    match kind {
        BitPerfectKind::Unknown => ProtocolBitPerfectKind::Unknown,
        BitPerfectKind::Perfect => ProtocolBitPerfectKind::Perfect,
        BitPerfectKind::Direct => ProtocolBitPerfectKind::Direct,
        BitPerfectKind::NotPerfect => ProtocolBitPerfectKind::NotPerfect,
        BitPerfectKind::Inactive => ProtocolBitPerfectKind::Inactive,
    }
}

fn protocol_audio_path(
    input: Option<&azurose_audio_linux::AudioFormat>,
    output: Option<&azurose_audio_linux::AudioFormat>,
) -> ProtocolAudioPath {
    fn format(f: &azurose_audio_linux::AudioFormat) -> ProtocolAudioFormat {
        ProtocolAudioFormat {
            format: f.format.clone(),
            rate: f.rate,
            channels: f.channels,
        }
    }
    ProtocolAudioPath {
        input: input.map(format),
        output: output.map(format),
    }
}
