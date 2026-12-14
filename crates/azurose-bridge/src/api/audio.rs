//! Audio output selection and the DSP settings the settings screens write (WP5.5).
//!
//! These fields are engine-owned: a `Settings::Update` save keeps the live values of
//! `audio_device`, `replay_gain` and `crossfade_seconds` (see `api/settings.rs`), so the
//! settings screens send the dedicated audio commands instead. Device enumeration and Direct
//! status arrive through the snapshot and the audio events; `player::send` still carries the
//! payload-free `RefreshDevices`.

use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::audio;

use crate::api::engine::{engine, send_or_closed, BridgeError};

/// Selects a shared output or a direct device by its [`OutputId`](azurose_core::OutputId)
/// setting string (`auto`, a sink name, or an `alsa/hw:` id) via `Audio::SelectOutput`.
pub fn select_output(device: String) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Audio(audio::Command::SelectOutput(device)),
    )
}

/// Sets the ReplayGain mode (`no`, `track` or `album`) via `Audio::SetReplayGain`.
pub fn set_replay_gain(mode: String) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Audio(audio::Command::SetReplayGain(mode)),
    )
}

/// Sets the crossfade length in seconds via `Audio::SetCrossfadeSeconds`.
///
/// The engine normalises any value outside `CROSSFADE_CHOICES` to off.
pub fn set_crossfade_seconds(seconds: i32) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Audio(audio::Command::SetCrossfadeSeconds(seconds)),
    )
}
