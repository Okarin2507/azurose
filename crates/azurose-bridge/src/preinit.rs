//! The Linux runner's pre-GTK startup work (WP4.3).
//!
//! `app/linux/runner/main.cc` calls [`azurose_preinit`] before `gtk_init`, in this order:
//!
//! 0. **Early shutdown latch.** `azurose_engine::install_early_shutdown_latch()` catches a
//!    SIGTERM/SIGINT that lands before the engine installs Tokio's handlers, so an early signal
//!    still saves the session instead of killing the process.
//! 1. **Single instance.** [`SingleInstance::acquire`] claims the per-app-dir lock; a secondary
//!    launch forwards its paths / `file://` URIs to the running primary and tells the runner to
//!    exit. The guard lives in a [`OnceLock`] for the rest of the process.
//! 2. **Allocator.** [`limit_malloc_arenas`] caps glibc at two arenas before any thread pool.
//! 3. **Graphics policy.** [`apply_startup_graphics_policy`] resolves the hybrid iGPU/dGPU and
//!    display-backend environment from the stored settings, before GTK or any other library
//!    reads it.
//! 4. **First frame.** [`prefers_dark_blocking`] asks the XDG colour-scheme portal with a 250 ms
//!    timeout (UX budget) when the stored `ColorScheme` setting is `System`; a stored `Dark` or
//!    `Light` skips the probe and wins, as in iced. The runner paints the window background from
//!    the answer until Flutter shows its own first frame. `None` (no portal, headless Xvfb) means
//!    light.
//!
//! Panics never cross the C ABI (D-11): [`azurose_preinit`] catches them, logs to
//! `native-error.log` and lets the app start without the pre-init work.
//!
//! # Safety of the environment writes
//!
//! Step 1 starts the single-instance listener thread before step 3 mutates the process
//! environment, which is the order the brief fixes. The listener only does Unix-socket I/O and
//! never reads the environment; no GTK, Flutter, mpv, tokio or PipeWire thread exists yet, so the
//! `setenv` calls still happen before any library or worker can observe them (the same
//! precondition the legacy host relied on).

use std::collections::VecDeque;
use std::ffi::{CStr, c_char, c_int};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use azurose_core::settings::ColorSchemePref;
use azurose_core::{AppSettings, CoverPaths};
use azurose_platform_linux::{
    SingleInstance, SingleInstanceCommand, SingleInstanceGuard, SingleInstanceOutcome,
    apply_startup_graphics_policy, limit_malloc_arenas, portal::prefers_dark_blocking,
};

/// The runner should exit without starting GTK: the primary instance was notified.
pub const PREINIT_SECONDARY: c_int = 1;
/// The runner should start: this process owns the instance (or the check was unavailable).
pub const PREINIT_PRIMARY: c_int = 0;

/// How long the first-frame colour-scheme probe may take (UX budget: ≤ 250 ms).
const COLOUR_SCHEME_TIMEOUT: Duration = Duration::from_millis(250);

/// Launches a second window found on the single-instance socket, oldest first.
///
/// The bridge's `init` (WP5.8) drains these into the engine: URIs merge into the cold-open
/// list when they arrive before startup, and everything after startup is injected as a
/// `PlatformEvent` (`OpenUris` / `WindowAction::Raise`) by the forwarder `init` spawns,
/// which blocks on the condvar instead of polling (review r1).
#[derive(Debug, Clone, Default)]
pub(crate) struct ForwardedArgs(Arc<ForwardedQueue>);

#[derive(Debug, Default)]
struct ForwardedQueue {
    queue: Mutex<VecDeque<SingleInstanceCommand>>,
    available: std::sync::Condvar,
    closed: std::sync::atomic::AtomicBool,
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

    /// Blocks until a launch is queued or the queue is closed (without draining).
    fn wait_until_nonempty(&self) {
        let mut queue = self.0.queue.lock().unwrap_or_else(|p| p.into_inner());
        while queue.is_empty()
            && !self
                .0
                .closed
                .load(std::sync::atomic::Ordering::SeqCst)
        {
            queue = self
                .0
                .available
                .wait(queue)
                .unwrap_or_else(|p| p.into_inner());
        }
    }

    /// Whether a blocking wait would return with work (queued or closed).
    fn has_commands(&self) -> bool {
        !self.0.queue.lock().unwrap_or_else(|p| p.into_inner()).is_empty()
    }

    fn close(&self) {
        self.0.closed.store(true, std::sync::atomic::Ordering::SeqCst);
        self.0.available.notify_all();
    }

    fn is_closed(&self) -> bool {
        self.0.closed.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// What the single-instance check produced.
pub(crate) enum Claim {
    /// This process is the primary; the guard must live for the whole process.
    Primary {
        guard: SingleInstanceGuard,
        forwarded: ForwardedArgs,
    },
    /// Another instance answered; the runner exits.
    Secondary,
    /// No usable lock or socket: continue as a primary, without forwarding.
    Unavailable(String),
}

/// One process's pre-init result. Set once, by [`azurose_preinit`].
struct PreinitState {
    dark: bool,
    forwarded: ForwardedArgs,
    _single_instance: Option<SingleInstanceGuard>,
}

static STATE: OnceLock<PreinitState> = OnceLock::new();

/// Parses the C `argv` into the launch arguments (without the binary name).
///
/// Invalid UTF-8 is accepted lossily: a filename the platform encoded oddly must not stop the
/// app from starting. Null entries are skipped.
pub(crate) fn collect_launch_args(argc: c_int, argv: *const *const c_char) -> Vec<String> {
    if argv.is_null() || argc <= 1 {
        return Vec::new();
    }
    let mut args = Vec::with_capacity((argc - 1) as usize);
    for index in 1..argc {
        // SAFETY: the C runner passes the `main(argc, argv)` pair, so entries `1..argc` are valid
        // NUL-terminated strings (or null, which is skipped).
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

/// Runs the single-instance check for [app_dir] and, when primary, keeps listening.
pub(crate) fn claim(app_dir: &Path, args: &[String]) -> Claim {
    // A secondary instance's relative paths must mean the same file in the primary: resolve them
    // against *this* process's working directory before they cross the socket (iced did the same).
    let args = absolute_forward_args(args);
    match SingleInstance::acquire(app_dir, &args) {
        Ok(SingleInstanceOutcome::Primary(guard, mut receiver)) => {
            let forwarded = ForwardedArgs::default();
            let queue = forwarded.clone();
            let spawned = thread::Builder::new()
                .name("azurose-preinit-forwarder".to_owned())
                .spawn(move || {
                    while let Some(command) = receiver.blocking_recv() {
                        queue.push(command);
                    }
                });
            match spawned {
                Ok(_) => Claim::Primary { guard, forwarded },
                Err(error) => Claim::Unavailable(format!(
                    "single-instance listener could not start: {error}"
                )),
            }
        }
        Ok(SingleInstanceOutcome::SecondaryNotified) => Claim::Secondary,
        Err(error) => Claim::Unavailable(error),
    }
}

/// Whether the first Flutter frame should be dark; an unavailable portal is light.
pub(crate) fn dark_from(portal: Option<bool>) -> bool {
    portal.unwrap_or(false)
}

/// The stored `ColorScheme` setting wins over the portal (iced honoured it); `System` asks the
/// portal with the 250 ms budget.
pub(crate) fn first_frame_dark(preference: ColorSchemePref, portal: Option<bool>) -> bool {
    match preference {
        ColorSchemePref::Dark => true,
        ColorSchemePref::Light => false,
        ColorSchemePref::System => dark_from(portal),
    }
}

/// Resolves the filesystem paths a secondary launch forwards against its own working directory.
///
/// Flags (a leading `-`), URI-shaped arguments (`file://`, `http://`, …) and absolute paths pass
/// through unchanged; only plain relative paths are joined with the current directory. Nothing is
/// canonicalised: a symlink or a file that no longer exists must still reach the primary as the
/// path the user named. When the current directory is unavailable the argument is kept as it is.
pub(crate) fn absolute_forward_args(args: &[String]) -> Vec<String> {
    let cwd = std::env::current_dir().ok();
    args.iter()
        .map(|arg| {
            if arg.starts_with('-')
                || arg.contains("://")
                || Path::new(arg).is_absolute()
            {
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
    // The earliest Rust code in the process: latch SIGTERM/SIGINT before the engine installs its
    // own handlers (plan P4 deferral), so a signal during GTK/Flutter startup still saves the
    // session instead of killing the process. Idempotent and harmless when the engine is never
    // started.
    azurose_engine::install_early_shutdown_latch();
    let args = collect_launch_args(argc, argv);
    let app_dir = CoverPaths::app_dir();

    // 1. Single instance: a secondary launch forwards and exits before anything else.
    let (guard, forwarded) = match claim(&app_dir, &args) {
        Claim::Primary { guard, forwarded } => (Some(guard), forwarded),
        Claim::Secondary => return PREINIT_SECONDARY,
        Claim::Unavailable(error) => {
            azurose_core::error_log::write("preinit", &format!("single instance: {error}"));
            (None, ForwardedArgs::default())
        }
    };

    // 2. glibc arenas, before any thread pool or library allocates in bulk.
    let _ = limit_malloc_arenas();

    // 3. Hybrid-GPU / display-backend environment from the stored settings.
    let settings = AppSettings::load();
    // SAFETY: step 3 runs before GTK, Flutter, mpv, tokio or PipeWire start, and the only thread
    // that exists is the single-instance listener, which never touches the environment.
    let _ = unsafe { apply_startup_graphics_policy(&settings) };

    // 4. First-frame light/dark, bounded to the 250 ms budget. A stored Dark/Light choice needs no
    //    portal round-trip at all, and wins over the desktop preference like it did in iced.
    let dark = match settings.color_scheme {
        ColorSchemePref::System => dark_from(prefers_dark_blocking(COLOUR_SCHEME_TIMEOUT)),
        stored => first_frame_dark(stored, None),
    };

    let _ = STATE.set(PreinitState {
        dark,
        forwarded,
        _single_instance: guard,
    });
    PREINIT_PRIMARY
}

/// Pre-GTK startup. Called by the Flutter Linux runner before `gtk_init`.
///
/// Returns [`PREINIT_PRIMARY`] to start the app, or [`PREINIT_SECONDARY`] when another instance
/// already handled this launch (forwarded to it; the caller must exit without building a window).
/// A panic is logged and treated as "continue without pre-init": the app must still open.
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

/// Launches a secondary launch forwarded to this primary, oldest first.
///
/// Empty until a second launch arrives (and empty when pre-init never ran, e.g. in bridge
/// tests). The engine `init` drains these and keeps forwarding live ones (WP5.8).
pub(crate) fn take_forwarded_commands() -> Vec<SingleInstanceCommand> {
    STATE.get().map_or_else(Vec::new, |state| state.forwarded.drain_commands())
}

/// Set once the forwarded-launch forwarder thread exists (a reused `init` must not spawn a
/// second one draining the same queue).
static FORWARDER_SPAWNED: OnceLock<()> = OnceLock::new();

/// Maps one forwarded launch onto the engine's platform arm and injects it.
fn inject_forwarded(engine: &azurose_engine::Engine, command: SingleInstanceCommand) {
    use azurose_core::platform::{PlatformEvent, WindowAction};
    engine.inject_platform_event(match command {
        SingleInstanceCommand::OpenUris(uris) => PlatformEvent::OpenUris(uris),
        SingleInstanceCommand::Raise => PlatformEvent::WindowAction(WindowAction::Raise),
    });
}

/// Drains every queued launch into `engine` (the unit the forwarder thread loops over).
pub(crate) fn forward_queued_commands(engine: &azurose_engine::Engine, queue: &ForwardedArgs) {
    for command in queue.drain_commands() {
        inject_forwarded(engine, command);
    }
}

/// Forwards live second launches into the engine (WP5.8) for the rest of the process.
///
/// Only the runner's pre-init ever queues a launch, so without it (tests, other hosts) no
/// thread is spawned. The thread blocks on the queue's condvar (no polling); it exits when
/// the engine closes or the queue is closed at process teardown.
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
            forward_queued_commands(&engine, &queue);
        });
    if let Err(error) = spawned {
        azurose_core::error_log::write(
            "preinit",
            &format!("forwarded-launch forwarder could not start: {error}"),
        );
    }
}
