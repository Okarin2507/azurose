//! Host wiring for the CLI: backend, platform services and harness settings.
//!
//! Kept apart from the run loop so the same construction is used by `play` and `devices`.

use std::path::Path;
use std::sync::Arc;

use azurose_core::AppSettings;
use azurose_core::platform::{NullPlatform, PlatformServices};
use azurose_engine::backend::PlaybackBackend;
use azurose_engine::{Engine, EngineOptions, engine_init_with};
use azurose_platform_linux::LinuxPlatform;

use crate::args::{BackendChoice, PlatformChoice, PlayArgs};
use crate::backend::{DurationTable, SimBackend};

pub(crate) fn start_engine(
    args: &PlayArgs,
    app_dir: &Path,
) -> (Arc<Engine>, Option<DurationTable>) {
    let (backend, durations) = backend_for(args.backend);
    let options = EngineOptions::new(backend)
        .with_settings(harness_settings_from(args))
        .with_platform(platform_for(args.common.platform, app_dir));
    (engine_init_with(app_dir, options), durations)
}

fn backend_for(choice: BackendChoice) -> (Box<dyn PlaybackBackend>, Option<DurationTable>) {
    match choice {
        BackendChoice::Mpv => (
            Box::new(azurose_audio_mpv::backend::MpvBackend::new()),
            None,
        ),
        BackendChoice::Silent => {
            let backend = SimBackend::new();
            let durations = backend.durations();
            (Box::new(backend), Some(durations))
        }
    }
}

pub(crate) fn platform_for(choice: PlatformChoice, app_dir: &Path) -> Box<dyn PlatformServices> {
    match choice {
        PlatformChoice::Null => Box::new(NullPlatform),
        PlatformChoice::Linux => Box::new(LinuxPlatform::without_single_instance(app_dir, &[])),
    }
}

/// Settings for the harness: no tray, no Discord, no folder watcher and no listening history, so
/// a run only touches its own app dir and stays deterministic under CI.
pub(crate) fn harness_settings() -> AppSettings {
    AppSettings {
        enable_tray: false,
        enable_discord_rpc: false,
        watch_folders: false,
        scan_on_startup: false,
        listening_stats: false,
        ..AppSettings::default()
    }
}

pub(crate) fn harness_settings_from(args: &PlayArgs) -> AppSettings {
    let mut settings = harness_settings();
    if let Some(volume) = args.volume {
        settings.volume = volume;
    }
    if let Some(replay_gain) = args.replaygain {
        settings.replay_gain = replay_gain.setting().to_owned();
    }
    if let Some(crossfade) = args.crossfade {
        settings.crossfade_seconds = crossfade;
    }
    if let Some(device) = args.direct.as_ref().or(args.device.as_ref()) {
        settings.audio_device = device.clone();
    }
    settings
}

pub(crate) fn shutdown_startup_failure(engine: &Arc<Engine>) {
    engine.shutdown();
}
