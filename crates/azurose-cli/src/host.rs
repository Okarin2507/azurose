//! Host wiring for the CLI: backend, platform services and settings.
//!
//! Kept apart from the run loop so the same construction is used by `play` and `devices`.

use std::path::Path;
use std::sync::Arc;

use azurose_core::platform::{NullPlatform, PlatformServices};
use azurose_core::{AppSettings, CoverPaths};
use azurose_engine::backend::PlaybackBackend;
use azurose_engine::{Engine, EngineOptions, engine_init_with};
use azurose_platform_linux::LinuxPlatform;

use crate::args::{BackendChoice, PlatformChoice, PlayArgs};
use crate::backend::{DurationTable, SimBackend};

pub(crate) fn start_engine(
    args: &PlayArgs,
    app_dir: &Path,
    ephemeral: bool,
) -> (Arc<Engine>, Option<DurationTable>) {
    let (backend, durations) = backend_for(args.backend);
    let options = EngineOptions::new(backend)
        .with_settings(settings_from(args, app_dir, ephemeral))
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

/// Settings for a fresh (ephemeral) app dir: no tray, no Discord, no folder watcher and no
/// listening history, so the run only touches its own directory and stays deterministic in CI.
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

/// The settings the engine starts with.
///
/// A kept directory (`--app-dir` / `$AZUROSE_APPDIR`) loads its own `native-settings.json` and
/// only the fields a CLI flag sets are overlaid, so a run cannot reset the owner's theme, library
/// folders or other options. Harness-only toggles are applied only for a fresh ephemeral dir: the
/// engine saves the settings it receives, and forcing tray/Discord/watcher/startup-scan/history
/// off would rewrite a kept directory's own choices. A kept directory therefore keeps its toggles.
pub(crate) fn settings_from(args: &PlayArgs, app_dir: &Path, ephemeral: bool) -> AppSettings {
    let mut settings = base_settings(app_dir, ephemeral);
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

/// Harness defaults for a fresh dir, the kept directory's own file otherwise.
pub(crate) fn base_settings(app_dir: &Path, ephemeral: bool) -> AppSettings {
    if ephemeral {
        return harness_settings();
    }
    // The engine sets the same global dir at startup; doing it here lets `AppSettings::load`
    // read the kept directory before the engine exists.
    CoverPaths::set_app_dir(app_dir.to_path_buf());
    AppSettings::load()
}

pub(crate) fn shutdown_startup_failure(engine: &Arc<Engine>) {
    engine.shutdown();
}
