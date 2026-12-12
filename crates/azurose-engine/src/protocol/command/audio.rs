//! Audio output, equalizer and ReplayGain commands.

use std::path::PathBuf;

use azurose_core::PeqProfile;

#[derive(Debug, Clone)]
pub enum Command {
    SetVolume(f64),
    ToggleMute,
    /// Select a shared output or a direct (`alsa/hw:`) device by its protocol id.
    SelectOutput(String),
    RefreshDevices,
    SetEqEnabled(bool),
    ApplyPeqProfile {
        profile: PeqProfile,
        enable_if_off: bool,
        emit_settings: bool,
    },
    SavePeqProfile(PeqProfile),
    DeletePeqProfile(String),
    ImportPeqFile(PathBuf),
    ExportPeqFile {
        profile: PeqProfile,
        dest: PathBuf,
    },
    /// ReplayGain mode (`off`, `track`, `album`, ...).
    SetReplayGain(String),
    SetCrossfadeSeconds(i32),
}
