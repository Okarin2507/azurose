//! Audio output, DSP and device handlers.
//!
//! * [`output`] — mpv start/stop, output selection, volume/mute.
//! * [`direct`] — direct ALSA reservation and the PipeWire volume bridge.
//! * [`dsp`] — direct-DAC gain/ReplayGain, PEQ.
//! * [`housekeeping`] — the 1 s mixer poll and direct-status events.
//! * [`device`] — pure device/gain helpers.
//!
//! TEMPORARY(WP3.3): mpv, ALSA and PipeWire are driven directly; `PlaybackBackend` replaces them
//! with the backend traits.

mod device;
mod direct;
mod dsp;
mod housekeeping;
mod output;

use std::time::Duration;

use crate::coordinator::Coordinator;
use crate::protocol::command::audio;

pub(crate) use device::direct_failure_message;
pub(crate) use device::peq_filter_specs;

/// Output-open retries before giving up on the current track.
pub(super) const OUTPUT_RETRIES: u32 = 3;
pub(super) const OUTPUT_RETRY_BASE: Duration = Duration::from_millis(150);

impl Coordinator {
    pub(crate) async fn handle_audio_command(&mut self, cmd: audio::Command) {
        match cmd {
            audio::Command::SetVolume(vol) => self.apply_volume(vol, true).await,
            audio::Command::ToggleMute => self.apply_mute(!self.current_muted, true),
            audio::Command::SelectOutput(device) => self.switch_output_device(device).await,
            audio::Command::RefreshDevices => self.refresh_devices().await,
            audio::Command::SetEqEnabled(enabled) => self.set_eq_enabled(enabled).await,
            audio::Command::ApplyPeqProfile {
                profile,
                enable_if_off,
                emit_settings,
            } => {
                self.apply_peq_profile(profile, enable_if_off, emit_settings)
                    .await;
            }
            audio::Command::SavePeqProfile(profile) => self.save_peq_profile(profile).await,
            audio::Command::DeletePeqProfile(name) => self.delete_peq_profile(name),
            audio::Command::ImportPeqFile(path) => self.import_peq_file(path).await,
            audio::Command::ExportPeqFile { profile, dest } => {
                self.export_peq_file(profile, dest).await;
            }
            audio::Command::SetReplayGain(mode) => self.set_replay_gain(mode).await,
            audio::Command::SetCrossfadeSeconds(secs) => self.set_crossfade_seconds(secs),
        }
    }
}
