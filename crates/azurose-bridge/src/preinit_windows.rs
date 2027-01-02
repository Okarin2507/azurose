//! The Windows runner's pre-window startup work (WP8.3).
//!
//! `app/windows/runner/main.cpp` resolves [`azurose_preinit`], [`azurose_preinit_initial_dark`],
//! and [`azurose_register_hwnd`] from `azurose_bridge.dll` via `GetProcAddress`:
//!
//! 1. **Single instance.** Claims the per-app-dir named mutex + named pipe; a secondary launch
//!    forwards its paths / URIs to the running primary and exits before creating a window.
//! 2. **First-frame theme.** Reads `AppSettings::color_scheme`, falling back to Windows'
//!    `AppsUseLightTheme` Registry value when set to `System`, and caches the colour preferences
//!    so Flutter's first-frame bootstrap skips a redundant `native-settings.json` disk read.
//! 3. **HWND registration.** After `CreateWindow`, the runner registers the top-level HWND so
//!    SMTC (`ISystemMediaTransportControlsInterop`) and modal COM pickers attach to it.

use std::collections::VecDeque;
use std::ffi::{CStr, c_char, c_int};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use azurose_core::settings::ColorSchemePref;
use azurose_core::{AppSettings, CoverPaths};
use azurose_platform_windows::{
    SingleInstance, SingleInstanceCommand, SingleInstanceGuard, SingleInstanceOutcome,
    prefers_dark_from_registry, register_main_hwnd,
};
use tokio::sync::mpsc;

/// The runner should exit without creating a window: the primary instance was notified.
pub const PREINIT_SECONDARY: c_int = 1;
/// The runner should start: this process owns the instance (or the check was unavailable).
pub const PREINIT_PRIMARY: c_int = 0;

/// Launches forwarded by secondary Windows instances, oldest first.
///
/// Holds the unbounded `mpsc` receiver directly (fed by the single-instance pipe listener with
/// no extra relay thread). The bridge's `init` drains any early launches and then spawns an
/// async forwarder task on `azurose-rt`, avoiding dedicated OS forwarder threads.
#[derive(Debug, Clone, Default)]
pub(crate) struct ForwardedArgs(Arc<Mutex<ForwardedInner>>);

#[derive(Debug, Default)]
struct ForwardedInner {
    queue: VecDeque<SingleInstanceCommand>,
    receiver: Option<mpsc::UnboundedReceiver<SingleInstanceCommand>>,
}

impl ForwardedArgs {
    fn from_receiver(receiver: mpsc::UnboundedReceiver<SingleInstanceCommand>) -> Self {
        Self(Arc::new(Mutex::new(ForwardedInner {
            queue: VecDeque::new(),
            receiver: Some(receiver),
        })))
    }

    pub(crate) fn drain_commands(&self) -> Vec<SingleInstanceCommand> {
        let mut inner = self.0.lock().unwrap_or_else(|p| p.into_inner());
        let ForwardedInner { queue, receiver } = &mut *inner;
        if let Some(rx) = receiver.as_mut() {
            while let Ok(cmd) = rx.try_recv() {
                queue.push_back(cmd);
            }
        }
        queue.drain(..).collect()
    }

    fn take_receiver(&self) -> Option<mpsc::UnboundedReceiver<SingleInstanceCommand>> {
        let mut inner = self.0.lock().unwrap_or_else(|p| p.into_inner());
        inner.receiver.take()
    }
}

struct PreinitState {
    dark: bool,
    accent_from_cover: bool,
    color_scheme: ColorSchemePref,
    forwarded: ForwardedArgs,
    _single_instance: Option<SingleInstanceGuard>,
}

static STATE: OnceLock<PreinitState> = OnceLock::new();
static FORWARDER_SPAWNED: OnceLock<()> = OnceLock::new();

fn collect_launch_args(argc: c_int, argv: *const *const c_char) -> Vec<String> {
    if argv.is_null() || argc <= 1 {
        return Vec::new();
    }
    let mut args = Vec::with_capacity((argc - 1) as usize);
    for index in 1..argc {
        let pointer = unsafe { *argv.add(index as usize) };
        if pointer.is_null() {
            continue;
        }
        let value = unsafe { CStr::from_ptr(pointer) }.to_string_lossy();
        if !value.is_empty() {
            args.push(value.into_owned());
        }
    }
    args
}

fn absolute_forward_args(args: &[String]) -> Vec<String> {
    let cwd = std::env::current_dir().ok();
    args.iter()
        .map(|arg| {
            if arg.starts_with('-') || arg.contains("://") || Path::new(arg).is_absolute() {
                return arg.clone();
            }
            match &cwd {
                Some(cwd) => cwd.join(arg).to_string_lossy().into_owned(),
                None => arg.clone(),
            }
        })
        .collect()
}

fn run(argc: c_int, argv: *const *const c_char) -> c_int {
    if STATE.get().is_some() {
        return PREINIT_PRIMARY;
    }
    let args = absolute_forward_args(&collect_launch_args(argc, argv));
    let app_dir = CoverPaths::app_dir();

    let (guard, forwarded) = match SingleInstance::acquire(&app_dir, &args) {
        Ok(SingleInstanceOutcome::Primary(guard, receiver)) => {
            (Some(guard), ForwardedArgs::from_receiver(receiver))
        }
        Ok(SingleInstanceOutcome::SecondaryNotified) => return PREINIT_SECONDARY,
        Err(error) => {
            azurose_core::error_log::write("preinit", &format!("single instance: {error}"));
            (None, ForwardedArgs::default())
        }
    };

    let settings = AppSettings::load();
    let dark = match settings.color_scheme {
        ColorSchemePref::Dark => true,
        ColorSchemePref::Light => false,
        ColorSchemePref::System => prefers_dark_from_registry().unwrap_or(false),
    };

    let _ = STATE.set(PreinitState {
        dark,
        accent_from_cover: settings.accent_from_cover,
        color_scheme: settings.color_scheme,
        forwarded,
        _single_instance: guard,
    });
    PREINIT_PRIMARY
}

/// Pre-window startup. Called by `app/windows/runner/main.cpp` before creating the Flutter window.
#[unsafe(no_mangle)]
pub extern "C" fn azurose_preinit(argc: c_int, argv: *const *const c_char) -> c_int {
    match catch_unwind(AssertUnwindSafe(|| run(argc, argv))) {
        Ok(code) => code,
        Err(_) => {
            azurose_core::error_log::write("preinit", "panic during pre-init; starting anyway");
            PREINIT_PRIMARY
        }
    }
}

/// The window background the runner should use until Flutter's first frame: 1 = dark, 0 = light.
#[unsafe(no_mangle)]
pub extern "C" fn azurose_preinit_initial_dark() -> c_int {
    STATE.get().map_or(0, |state| i32::from(state.dark))
}

/// Registers the top-level Flutter HWND for SMTC and modal COM dialogs (`0` on destroy).
#[unsafe(no_mangle)]
pub extern "C" fn azurose_register_hwnd(hwnd: isize) {
    let _ = catch_unwind(AssertUnwindSafe(|| register_main_hwnd(hwnd)));
}

pub(crate) fn take_forwarded_commands() -> Vec<SingleInstanceCommand> {
    STATE
        .get()
        .map_or_else(Vec::new, |state| state.forwarded.drain_commands())
}

/// Returns the colour preferences already loaded during [`azurose_preinit`], avoiding a
/// redundant `native-settings.json` disk read on Windows startup.
pub(crate) fn cached_color_preferences() -> Option<(bool, ColorSchemePref)> {
    STATE
        .get()
        .map(|state| (state.accent_from_cover, state.color_scheme))
}

fn inject_forwarded(engine: &azurose_engine::Engine, command: SingleInstanceCommand) {
    use azurose_core::platform::{PlatformEvent, WindowAction};
    engine.inject_platform_event(match command {
        SingleInstanceCommand::OpenUris(uris) => PlatformEvent::OpenUris(uris),
        SingleInstanceCommand::Raise => PlatformEvent::WindowAction(WindowAction::Raise),
    });
}

/// Forwards live second launches into the engine on `azurose-rt` (no extra OS threads).
pub(crate) fn spawn_forwarded_launch_forwarder(engine: &Arc<azurose_engine::Engine>) {
    let Some(state) = STATE.get() else {
        return;
    };
    if FORWARDER_SPAWNED.set(()).is_err() {
        return;
    }
    for command in state.forwarded.drain_commands() {
        inject_forwarded(engine, command);
    }
    let Some(mut rx) = state.forwarded.take_receiver() else {
        return;
    };
    let engine_task = Arc::clone(engine);
    engine.spawn(async move {
        while let Some(command) = rx.recv().await {
            if engine_task.is_closed() {
                break;
            }
            inject_forwarded(&engine_task, command);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    #[test]
    fn collect_launch_args_skips_program_nulls_and_empties() {
        let prog = CString::new("azurose.exe").unwrap();
        let path = CString::new(r"C:\Music\01.flac").unwrap();
        let empty = CString::new("").unwrap();
        let argv = [
            prog.as_ptr(),
            std::ptr::null(),
            path.as_ptr(),
            empty.as_ptr(),
        ];
        assert_eq!(
            collect_launch_args(argv.len() as c_int, argv.as_ptr()),
            vec![r"C:\Music\01.flac".to_owned()]
        );
        assert!(collect_launch_args(0, std::ptr::null()).is_empty());
    }

    #[test]
    fn absolute_forward_args_preserves_flags_uris_and_absolute_paths() {
        let args = vec![
            "--flag".to_owned(),
            "file:///C:/Music/01.flac".to_owned(),
            r"C:\Music\02.flac".to_owned(),
            "relative.flac".to_owned(),
        ];
        let resolved = absolute_forward_args(&args);
        assert_eq!(resolved[0], "--flag");
        assert_eq!(resolved[1], "file:///C:/Music/01.flac");
        assert_eq!(resolved[2], r"C:\Music\02.flac");
        assert!(Path::new(&resolved[3]).is_absolute());
        assert!(resolved[3].ends_with("relative.flac"));
    }

    #[test]
    fn forwarded_args_drains_buffered_commands_in_order_before_receiver_handoff() {
        let (tx, rx) = mpsc::unbounded_channel();
        let forwarded = ForwardedArgs::from_receiver(rx);
        tx.send(SingleInstanceCommand::Raise).unwrap();
        tx.send(SingleInstanceCommand::OpenUris(vec![
            r"C:\Music\a.flac".to_owned(),
        ]))
        .unwrap();

        let drained = forwarded.drain_commands();
        assert_eq!(
            drained,
            vec![
                SingleInstanceCommand::Raise,
                SingleInstanceCommand::OpenUris(vec![r"C:\Music\a.flac".to_owned()]),
            ]
        );

        let mut taken = forwarded.take_receiver().expect("receiver present once");
        assert!(forwarded.take_receiver().is_none());
        tx.send(SingleInstanceCommand::Raise).unwrap();
        assert_eq!(taken.try_recv().ok(), Some(SingleInstanceCommand::Raise));
    }
}
