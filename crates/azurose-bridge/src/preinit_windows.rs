//! The Windows runner's pre-window startup work (WP8.3).
//!
//! `app/windows/runner/main.cpp` resolves [`azurose_preinit`], [`azurose_preinit_initial_dark`],
//! and [`azurose_register_hwnd`] from `azurose_bridge.dll` via `GetProcAddress`:
//!
//! 1. **Single instance.** Claims the per-app-dir named mutex + named pipe; a secondary launch
//!    forwards its paths / URIs to the running primary and exits before creating a window.
//! 2. **First-frame theme.** Reads `AppSettings::color_scheme`, falling back to Windows'
//!    `AppsUseLightTheme` Registry value when set to `System`.
//! 3. **HWND registration.** After `CreateWindow`, the runner registers the top-level HWND so
//!    SMTC (`ISystemMediaTransportControlsInterop`) and modal COM pickers attach to it.

use std::collections::VecDeque;
use std::ffi::{CStr, c_char, c_int};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;

use azurose_core::settings::ColorSchemePref;
use azurose_core::{AppSettings, CoverPaths};
use azurose_platform_windows::{
    SingleInstance, SingleInstanceCommand, SingleInstanceGuard, SingleInstanceOutcome,
    prefers_dark_from_registry, register_main_hwnd,
};

/// The runner should exit without creating a window: the primary instance was notified.
pub const PREINIT_SECONDARY: c_int = 1;
/// The runner should start: this process owns the instance (or the check was unavailable).
pub const PREINIT_PRIMARY: c_int = 0;

#[derive(Debug, Clone, Default)]
pub(crate) struct ForwardedArgs(Arc<ForwardedQueue>);

#[derive(Debug, Default)]
struct ForwardedQueue {
    queue: Mutex<VecDeque<SingleInstanceCommand>>,
    available: Condvar,
    closed: AtomicBool,
}

impl ForwardedArgs {
    pub(crate) fn push(&self, command: SingleInstanceCommand) {
        {
            let mut queue = self.0.queue.lock().unwrap_or_else(|p| p.into_inner());
            queue.push_back(command);
        }
        self.0.available.notify_one();
    }

    pub(crate) fn drain_commands(&self) -> Vec<SingleInstanceCommand> {
        let mut queue = self.0.queue.lock().unwrap_or_else(|p| p.into_inner());
        queue.drain(..).collect()
    }

    fn wait_until_nonempty(&self) {
        let mut queue = self.0.queue.lock().unwrap_or_else(|p| p.into_inner());
        while queue.is_empty() && !self.0.closed.load(Ordering::SeqCst) {
            queue = self
                .0
                .available
                .wait(queue)
                .unwrap_or_else(|p| p.into_inner());
        }
    }

    fn has_commands(&self) -> bool {
        !self
            .0
            .queue
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_empty()
    }

    fn close(&self) {
        self.0.closed.store(true, Ordering::SeqCst);
        self.0.available.notify_all();
    }

    fn is_closed(&self) -> bool {
        self.0.closed.load(Ordering::SeqCst)
    }
}

struct PreinitState {
    dark: bool,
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
        Ok(SingleInstanceOutcome::Primary(guard, mut receiver)) => {
            let forwarded = ForwardedArgs::default();
            let queue = forwarded.clone();
            match thread::Builder::new()
                .name("azurose-preinit-forwarder".to_owned())
                .spawn(move || {
                    while let Some(command) = receiver.blocking_recv() {
                        queue.push(command);
                    }
                }) {
                Ok(_) => (Some(guard), forwarded),
                Err(error) => {
                    azurose_core::error_log::write(
                        "preinit",
                        &format!("single-instance forwarder failed: {error}"),
                    );
                    (Some(guard), forwarded)
                }
            }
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

fn inject_forwarded(engine: &azurose_engine::Engine, command: SingleInstanceCommand) {
    use azurose_core::platform::{PlatformEvent, WindowAction};
    engine.inject_platform_event(match command {
        SingleInstanceCommand::OpenUris(uris) => PlatformEvent::OpenUris(uris),
        SingleInstanceCommand::Raise => PlatformEvent::WindowAction(WindowAction::Raise),
    });
}

pub(crate) fn spawn_forwarded_launch_forwarder(engine: &Arc<azurose_engine::Engine>) {
    let Some(state) = STATE.get() else {
        return;
    };
    if FORWARDER_SPAWNED.set(()).is_err() {
        return;
    }
    let queue = state.forwarded.clone();
    let engine = Arc::clone(engine);
    let spawned = thread::Builder::new()
        .name("azurose-forwarded-launches".to_owned())
        .spawn(move || loop {
            if engine.is_closed() {
                queue.close();
                return;
            }
            queue.wait_until_nonempty();
            if queue.is_closed() && !queue.has_commands() {
                return;
            }
            for command in queue.drain_commands() {
                inject_forwarded(&engine, command);
            }
        });
    if let Err(error) = spawned {
        azurose_core::error_log::write(
            "preinit",
            &format!("forwarded-launch forwarder could not start: {error}"),
        );
    }
}
