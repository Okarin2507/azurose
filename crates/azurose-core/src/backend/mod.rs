//! The audio backend contract: how the engine drives playback without knowing the platform.
//!
//! The engine owns the authoritative state (queue, settings, session, protocol events) and
//! decides *what* to play. A [`PlaybackBackend`] owns the audio engine and the output hardware and
//! decides *how* it reaches the speakers: libmpv plus Direct ALSA on the desktop, ExoPlayer/Media3
//! on Android, AVAudioEngine on iOS.
//!
//! * The backend is started by whoever boots the engine and handed over in `EngineOptions`
//!   (azurose-cli in WP3.6, the bridge in P4, tests). `azurose-core` has no audio implementation.
//! * Events flow **backend → engine**: [`PlaybackBackend::start`] receives a [`BackendEventSink`]
//!   (the engine's event channel) and every change is pushed through it until shutdown. The
//!   coordinator keeps one `select!` arm for them.
//! * Position ticks are backend-driven: the backend polls its engine at the interval the engine
//!   sets through [`PlaybackBackend::set_poll_interval`] and pushes [`BackendEvent::Position`].
//! * Crossfade is split: the engine owns the *decision* (when, which pair, its policy) and the
//!   backend executes it. [`CrossfadeMode::EngineSpare`] means the backend has a second stream it
//!   starts through [`PlaybackBackend::begin_crossfade`] and mixes on the 40 ms step the engine
//!   keeps.
//! * Video is optional until P10: [`PlaybackBackend::enable_video`] returns a [`VideoSurface`]
//!   when the backend can draw decoded frames.
//!
//! Modules: [`caps`] capabilities, [`media`] items and DSP, [`output`] ids/status, [`event`] the
//! event stream, [`player`] the trait, [`silent`] the no-audio backend.

mod caps;
mod event;
mod media;
mod output;
mod player;
mod silent;

/// Prefix of a Direct ALSA output id (`alsa/hw:CARD=…,DEV=…`). Shared with `azurose-audio-linux`.
pub const DIRECT_OUTPUT_PREFIX: &str = "alsa/hw:";

/// Prefix of a Windows WASAPI Exclusive output id (`wasapi-exclusive/{endpoint-guid}`).
/// The engine treats it as [`OutputId::Direct`] on every platform so crossfade/DSP gating works
/// identically to Linux Direct ALSA and Android USB-direct; only the Windows mpv backend opens it.
pub const WASAPI_EXCLUSIVE_OUTPUT_PREFIX: &str = "wasapi-exclusive/";

/// The Android USB-direct output id (`OutputId::Direct`), offered by the mobile backend when a
/// USB DAC is attached. A backend id, not a platform assumption: `OutputId::from_setting`
/// recognises it on every platform so the engine gates crossfade/DSP for it uniformly, and a
/// backend that cannot open it (desktop mpv) reports it as unsupported / replaces it at startup.
pub const USB_DIRECT_OUTPUT_ID: &str = "usb-direct";

pub use caps::*;
pub use event::*;
pub use media::*;
pub use output::*;
pub use player::*;
pub use silent::SilentBackend;

#[cfg(test)]
mod tests;
