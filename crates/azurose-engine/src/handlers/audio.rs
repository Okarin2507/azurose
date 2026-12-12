//! Audio output, DSP and device handlers.
//!
//! * [`output`] — backend start/select, output switching, volume/mute and the DSP chain.
//! * [`dsp`] — the engine-side PEQ profile commands and the per-item ReplayGain tags.
//! * [`housekeeping`] — the 1 s backend tick, settings/session saves and the status cache.
//! * [`device`] — pure conversions into backend request/status types.
//!
//! Since WP3.3 the audio engine and the output hardware live in the `PlaybackBackend`
//! (`azurose-audio-mpv` on the desktop). The engine keeps settings, notices, protocol events and
//! session state; it never touches mpv, ALSA or PipeWire.

mod device;
mod dsp;
mod housekeeping;
mod output;

use std::time::Duration;

use crate::coordinator::Coordinator;
use crate::protocol::command::audio;

pub(crate) use device::{device_option, direct_failure_message, output_request};

/// Output-open retries before giving up on the current track.
pub(super) const OUTPUT_RETRIES: u32 = 3;
pub(super) const OUTPUT_RETRY_BASE: Duration = Duration::from_millis(150);

impl Coordinator {
    pub(crate) async fn handle_audio_command(&mut self, cmd: audio::Command) {
        match cmd {
            audio::Command::SetVolume(vol) => self.apply_volume(vol).await,
            audio::Command::ToggleMute => self.apply_mute(!self.shared_muted),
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
