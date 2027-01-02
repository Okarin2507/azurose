//! In-process JavaScript runtime for the vendored yt-dlp `yt_dlp_ejs` solver.
//!
//! The solver scripts in `solver/` are evaluated in a dedicated QuickJS worker thread owned
//! by this module. There is no Node.js, Deno, `yt-dlp`, or other subprocess: the scripts are
//! embedded in the binary and executed in-process. One worker is shared process-wide so the
//! expensive `base.js` extraction is installed once per player revision.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use rquickjs::{CatchResultExt, Context, Runtime, Value};

use super::decipher::{self, SignatureCipher};

/// Matches Kotlin's `INSTALL_TIMEOUT_MS`: parsing/extracting a fresh `base.js` is expensive.
const INSTALL_TIMEOUT_MS: u64 = 45_000;
/// Matches Kotlin's `SOLVE_TIMEOUT_MS`.
const SOLVE_TIMEOUT_MS: u64 = 10_000;
/// Poll cadence while waiting for the solver thread so cancellation wakes quickly.
const CANCEL_POLL_STEP: Duration = Duration::from_millis(25);
/// Upper bound for the embedded JS heap. Extracting `n`/`sig` transforms from YouTube's
/// ~3.2 MB `base.js` via Meriyah/astring transiently peaks above 150 MiB of AST objects before
/// `runtime.run_gc()` immediately reclaims them back to ~15–20 MiB. Keep 384 MiB on mobile as
/// well as desktop so signed-in `WEB_REMIX` extraction never OOMs and falls back to 128 kbps.
const JS_MEMORY_LIMIT_BYTES: usize = 384 * 1024 * 1024;
const _: () = assert!(JS_MEMORY_LIMIT_BYTES >= 384 * 1024 * 1024);
/// QuickJS recursion ceiling inside the solver worker.
const JS_MAX_STACK_BYTES: usize = 2 * 1024 * 1024;
/// OS thread stack size for `azurose-ytm-solver`. Windows defaults to a 1 MiB PE stack when
/// omitted, which overflows (`STATUS_STACK_OVERFLOW`) as soon as Meriyah walks a real 3–4 MB
/// `base.js` AST while QuickJS assumes `JS_MAX_STACK_BYTES` is available.
const SOLVER_THREAD_STACK_BYTES: usize = 8 * 1024 * 1024;
const _: () = assert!(SOLVER_THREAD_STACK_BYTES >= JS_MAX_STACK_BYTES * 2);
/// Tear down the QuickJS worker thread and heap after 10 minutes without YTM cipher work.
const SOLVER_IDLE_TIMEOUT: Duration = Duration::from_secs(10 * 60);

pub(crate) const SOLVER_CANCELLED: &str = "cancelled";

enum Command {
    Warm {
        player_id: String,
        base_js: Option<Arc<str>>,
        preprocessed_js: Option<Arc<str>>,
        cancel: Arc<AtomicBool>,
        started: Arc<AtomicBool>,
        reply: Sender<Result<Option<String>, String>>,
    },
    Solve {
        player_id: String,
        base_js: Option<Arc<str>>,
        preprocessed_js: Option<Arc<str>>,
        cipher: SignatureCipher,
        cancel: Arc<AtomicBool>,
        started: Arc<AtomicBool>,
        reply: Sender<Result<(String, Option<String>), String>>,
    },
}

fn elapsed_ms(origin: Instant) -> u64 {
    origin.elapsed().as_millis().min(u64::MAX as u128) as u64
}

fn spawn_worker() -> Result<Sender<Command>, String> {
    let (tx, rx) = mpsc::channel::<Command>();
    std::thread::Builder::new()
        .name("azurose-ytm-solver".to_owned())
        .stack_size(SOLVER_THREAD_STACK_BYTES)
        .spawn(move || worker_loop(rx))
        .map_err(|e| format!("failed to start signature solver: {e}"))?;
    Ok(tx)
}

#[derive(Default)]
struct SolverState {
    env_ready: bool,
    bootstrapped: bool,
    installed_id: Option<String>,
    installed_preprocessed: Option<String>,
}

fn worker_loop(rx: Receiver<Command>) {
    let runtime = match Runtime::new() {
        Ok(rt) => rt,
        Err(e) => {
            fail_pending(rx, &format!("signature solver runtime failed: {e:?}"));
            return;
        }
    };
    runtime.set_memory_limit(JS_MEMORY_LIMIT_BYTES);
    // 2 MiB matches the Android sandbox headroom for the recursive AST walker,
    // strictly below the 8 MiB OS stack reserved in `spawn_worker`.
    runtime.set_max_stack_size(JS_MAX_STACK_BYTES);
    let origin = Instant::now();
    let deadline = Arc::new(AtomicU64::new(0));
    let active_cancel: Arc<Mutex<Option<Arc<AtomicBool>>>> = Arc::new(Mutex::new(None));
    {
        let deadline = Arc::clone(&deadline);
        let active_cancel = Arc::clone(&active_cancel);
        runtime.set_interrupt_handler(Some(Box::new(move || {
            let d = deadline.load(Ordering::Relaxed);
            if d != 0 && elapsed_ms(origin) > d {
                return true;
            }
            if let Ok(guard) = active_cancel.try_lock()
                && let Some(flag) = guard.as_ref()
                && flag.load(Ordering::Relaxed)
            {
                return true;
            }
            false
        })));
    }
    let context = match Context::full(&runtime) {
        Ok(ctx) => ctx,
        Err(e) => {
            fail_pending(rx, &format!("signature solver context failed: {e:?}"));
            return;
        }
    };

    let mut state = SolverState::default();
    let mut fast_solves_since_gc: u32 = 0;
    let mut deferred_gc = false;
    let mut pending_cmd: Option<Command> = None;

    // Keep `context.with` scoped to each command so `runtime.run_gc()` runs after the
    // `RefCell` borrow on `runtime` is released (calling `run_gc` inside `with` panics).
    // Always deliver `reply` *before* `runtime.run_gc()` and defer heavy post-Warm GC when an
    // interactive `Solve` is already queued so playback never stalls on a 150 MiB GC sweep.
    loop {
        let cmd = if let Some(queued) = pending_cmd.take() {
            queued
        } else {
            if deferred_gc {
                deferred_gc = false;
                runtime.run_gc();
            }
            match rx.recv_timeout(SOLVER_IDLE_TIMEOUT) {
                Ok(cmd) => cmd,
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
            }
        };
        match cmd {
            Command::Warm {
                player_id,
                base_js,
                preprocessed_js,
                cancel,
                started,
                reply,
            } => {
                started.store(true, Ordering::Release);
                if cancel.load(Ordering::Relaxed) {
                    let _ = reply.send(Err(SOLVER_CANCELLED.to_owned()));
                    continue;
                }
                {
                    let mut guard = active_cancel
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    *guard = Some(Arc::clone(&cancel));
                }
                let result = context.with(|ctx| {
                    ensure_installed(
                        &ctx,
                        origin,
                        &deadline,
                        &cancel,
                        &mut state,
                        &player_id,
                        base_js.as_deref(),
                        preprocessed_js.as_deref(),
                        false,
                    )
                });
                {
                    let mut guard = active_cancel
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    *guard = None;
                }
                let _ = reply.send(result);
                fast_solves_since_gc = 0;
                if let Ok(next) = rx.try_recv() {
                    pending_cmd = Some(next);
                    deferred_gc = true;
                } else {
                    runtime.run_gc();
                }
            }
            Command::Solve {
                player_id,
                base_js,
                preprocessed_js,
                cipher,
                cancel,
                started,
                reply,
            } => {
                started.store(true, Ordering::Release);
                if cancel.load(Ordering::Relaxed) {
                    let _ = reply.send(Err(SOLVER_CANCELLED.to_owned()));
                    continue;
                }
                {
                    let mut guard = active_cancel
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    *guard = Some(Arc::clone(&cancel));
                }
                let result = context.with(|ctx| {
                    solve_with_runtime(
                        &ctx,
                        origin,
                        &deadline,
                        &cancel,
                        &mut state,
                        &player_id,
                        base_js.as_deref(),
                        preprocessed_js.as_deref(),
                        &cipher,
                    )
                });
                {
                    let mut guard = active_cancel
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    *guard = None;
                }
                let should_gc = matches!(&result, Ok((_, Some(_))) | Err(_));
                let _ = reply.send(result);
                if should_gc {
                    fast_solves_since_gc = 0;
                    runtime.run_gc();
                } else {
                    fast_solves_since_gc = fast_solves_since_gc.saturating_add(1);
                    if fast_solves_since_gc >= 16 {
                        fast_solves_since_gc = 0;
                        runtime.run_gc();
                    }
                }
            }
        }
    }
}

fn fail_pending(rx: Receiver<Command>, message: &str) {
    while let Ok(cmd) = rx.recv() {
        match cmd {
            Command::Warm { reply, .. } => {
                let _ = reply.send(Err(message.to_owned()));
            }
            Command::Solve { reply, .. } => {
                let _ = reply.send(Err(message.to_owned()));
            }
        }
    }
}

fn eval_to_string(
    ctx: &rquickjs::Ctx<'_>,
    origin: Instant,
    deadline: &AtomicU64,
    cancel: &AtomicBool,
    script: &str,
    timeout_ms: u64,
) -> Result<String, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err(SOLVER_CANCELLED.to_owned());
    }
    deadline.store(
        elapsed_ms(origin).saturating_add(timeout_ms).max(1),
        Ordering::Relaxed,
    );
    let eval = ctx.eval::<Value, _>(script).catch(ctx);
    deadline.store(0, Ordering::Relaxed);
    if cancel.load(Ordering::Relaxed) {
        return Err(SOLVER_CANCELLED.to_owned());
    }
    match eval {
        Ok(value) => value.get::<String>().map_err(|e| {
            format!("signature solver returned a non-string ({e:?}): {}", value.type_name())
        }),
        Err(err) => Err(format!("signature solver failed: {err:?}")),
    }
}

const ENV_SETUP: &str = r#"
globalThis.location = {
  hash: "", host: "www.youtube.com", hostname: "www.youtube.com",
  href: "https://www.youtube.com/watch?v=yt-dlp-wins",
  origin: "https://www.youtube.com", password: "", pathname: "/watch",
  port: "", protocol: "https:", search: "?v=yt-dlp-wins", username: ""
};
if (typeof globalThis.document === "undefined") globalThis.document = Object.create(null);
if (typeof globalThis.navigator === "undefined") globalThis.navigator = Object.create(null);
globalThis.self = globalThis;
globalThis.window = globalThis;
if (typeof globalThis.XMLHttpRequest === "undefined") globalThis.XMLHttpRequest = { prototype: {} };
"ok";
"#;

fn ensure_env(
    ctx: &rquickjs::Ctx<'_>,
    origin: Instant,
    deadline: &AtomicU64,
    cancel: &AtomicBool,
    state: &mut SolverState,
) -> Result<(), String> {
    if state.env_ready {
        return Ok(());
    }
    let _ = eval_to_string(ctx, origin, deadline, cancel, ENV_SETUP, SOLVE_TIMEOUT_MS)?;
    state.env_ready = true;
    Ok(())
}

fn bootstrap(
    ctx: &rquickjs::Ctx<'_>,
    origin: Instant,
    deadline: &AtomicU64,
    cancel: &AtomicBool,
    state: &mut SolverState,
) -> Result<(), String> {
    if state.bootstrapped {
        return ensure_env(ctx, origin, deadline, cancel, state);
    }
    let script = format!("{}\n;\"ok\"", decipher::solver_bootstrap());
    let out = eval_to_string(ctx, origin, deadline, cancel, &script, INSTALL_TIMEOUT_MS)?;
    if out != "ok" {
        return Err("signature solver bootstrap did not complete".to_owned());
    }
    ensure_env(ctx, origin, deadline, cancel, state)?;
    state.bootstrapped = true;
    Ok(())
}

fn install_preprocessed(
    ctx: &rquickjs::Ctx<'_>,
    origin: Instant,
    deadline: &AtomicU64,
    cancel: &AtomicBool,
    state: &mut SolverState,
    player_id: &str,
    preprocessed_js: &str,
) -> Result<(), String> {
    ensure_env(ctx, origin, deadline, cancel, state)?;
    let script = decipher::install_preprocessed_program(preprocessed_js, player_id)?;
    let out = eval_to_string(ctx, origin, deadline, cancel, &script, SOLVE_TIMEOUT_MS)?;
    if out.trim_matches('"') != "ok" {
        return Err("preprocessed player snippet did not install".to_owned());
    }
    Ok(())
}

fn install_full(
    ctx: &rquickjs::Ctx<'_>,
    origin: Instant,
    deadline: &AtomicU64,
    cancel: &AtomicBool,
    state: &mut SolverState,
    player_id: &str,
    base_js: &str,
) -> Result<String, String> {
    bootstrap(ctx, origin, deadline, cancel, state)?;
    let script = decipher::extract_preprocessed_program(base_js, player_id)?;
    let preprocessed = eval_to_string(ctx, origin, deadline, cancel, &script, INSTALL_TIMEOUT_MS)?;
    if preprocessed.is_empty() {
        return Err("signature solver did not install the player".to_owned());
    }
    Ok(preprocessed)
}

#[allow(clippy::too_many_arguments)]
fn ensure_installed(
    ctx: &rquickjs::Ctx<'_>,
    origin: Instant,
    deadline: &AtomicU64,
    cancel: &AtomicBool,
    state: &mut SolverState,
    player_id: &str,
    base_js: Option<&str>,
    preprocessed_js: Option<&str>,
    force_reinstall: bool,
) -> Result<Option<String>, String> {
    if !force_reinstall && state.installed_id.as_deref() == Some(player_id) {
        return Ok(if preprocessed_js.is_none() {
            state.installed_preprocessed.clone()
        } else {
            None
        });
    }
    if let Some(pre) = preprocessed_js
        && install_preprocessed(ctx, origin, deadline, cancel, state, player_id, pre).is_ok()
    {
        state.installed_id = Some(player_id.to_owned());
        state.installed_preprocessed = Some(pre.to_owned());
        return Ok(None);
    }
    let Some(base) = base_js else {
        return Err("cached preprocessed player failed and full base.js is not loaded".to_owned());
    };
    let extracted = install_full(ctx, origin, deadline, cancel, state, player_id, base)?;
    state.installed_id = Some(player_id.to_owned());
    state.installed_preprocessed = Some(extracted.clone());
    Ok(Some(extracted))
}

fn eval_solver_program(
    ctx: &rquickjs::Ctx<'_>,
    origin: Instant,
    deadline: &AtomicU64,
    cancel: &AtomicBool,
    player_id: &str,
    cipher: &SignatureCipher,
) -> Result<String, String> {
    let requests = cipher.solver_requests();
    let script = decipher::fast_program(player_id, &requests)?;
    eval_to_string(ctx, origin, deadline, cancel, &script, SOLVE_TIMEOUT_MS)
}

#[allow(clippy::too_many_arguments)]
fn solve_with_runtime(
    ctx: &rquickjs::Ctx<'_>,
    origin: Instant,
    deadline: &AtomicU64,
    cancel: &AtomicBool,
    state: &mut SolverState,
    player_id: &str,
    base_js: Option<&str>,
    preprocessed_js: Option<&str>,
    cipher: &SignatureCipher,
) -> Result<(String, Option<String>), String> {
    let mut extracted = ensure_installed(
        ctx,
        origin,
        deadline,
        cancel,
        state,
        player_id,
        base_js,
        preprocessed_js,
        false,
    )?;
    let mut output = eval_solver_program(ctx, origin, deadline, cancel, player_id, cipher)?;
    if output.trim() == decipher::CACHE_MISS {
        // The isolate lost the installed player (e.g. a fresh worker): install and retry once.
        extracted = ensure_installed(
            ctx,
            origin,
            deadline,
            cancel,
            state,
            player_id,
            base_js,
            preprocessed_js,
            true,
        )?;
        output = eval_solver_program(ctx, origin, deadline, cancel, player_id, cipher)?;
    }
    let responses = decipher::parse_responses(&output)?;
    let url = decipher::deciphered_url(cipher, &responses)?;
    Ok((url, extracted))
}

static WORKER: OnceLock<Mutex<Option<Sender<Command>>>> = OnceLock::new();

fn run_on_worker<T, F>(cancel: &AtomicBool, build_cmd: F) -> Result<T, String>
where
    F: Fn(Arc<AtomicBool>, Arc<AtomicBool>, Sender<Result<T, String>>) -> Command,
{
    if cancel.load(Ordering::Relaxed) {
        return Err(SOLVER_CANCELLED.to_owned());
    }
    let cell = WORKER.get_or_init(|| Mutex::new(None));
    let mut last_err = String::new();
    for _ in 0..2 {
        let tx = {
            let mut guard = cell
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if guard.is_none() {
                *guard = Some(spawn_worker()?);
            }
            guard.as_ref().cloned()
        };
        let Some(tx) = tx else {
            return Err("signature solver worker is unavailable".to_owned());
        };
        let job_cancel = Arc::new(AtomicBool::new(cancel.load(Ordering::Relaxed)));
        let job_started = Arc::new(AtomicBool::new(false));
        let (reply_tx, reply_rx) = mpsc::channel();
        if tx
            .send(build_cmd(
                Arc::clone(&job_cancel),
                Arc::clone(&job_started),
                reply_tx,
            ))
            .is_err()
        {
            last_err = "signature solver worker stopped".to_owned();
            let mut guard = cell
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *guard = None;
            continue;
        }
        loop {
            if cancel.load(Ordering::Relaxed) {
                job_cancel.store(true, Ordering::Relaxed);
                return Err(SOLVER_CANCELLED.to_owned());
            }
            match reply_rx.recv_timeout(CANCEL_POLL_STEP) {
                Ok(res) => return res,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => {
                    last_err = "signature solver worker stopped with a request".to_owned();
                    let mut guard = cell
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    *guard = None;
                    if !job_started.load(Ordering::Acquire) {
                        // The worker exited on idle timeout right after enqueue; retry on a fresh one.
                        break;
                    }
                    return Err(last_err);
                }
            }
        }
    }
    Err(last_err)
}

/// Pre-bootstraps QuickJS and installs `player_id` from `preprocessed_js` (fast path, skips
/// `lib.min.js`/`core.min.js` and the 3 MB AST parse) or `base_js` (returns the newly extracted
/// preprocessed snippet so the caller can persist it on disk).
pub(crate) fn warm_player_with_cache(
    player_id: &str,
    base_js: Option<Arc<str>>,
    preprocessed_js: Option<Arc<str>>,
    cancel: &AtomicBool,
) -> Result<Option<String>, String> {
    let pid = player_id.to_owned();
    run_on_worker(cancel, |job_cancel, job_started, reply| Command::Warm {
        player_id: pid.clone(),
        base_js: base_js.clone(),
        preprocessed_js: preprocessed_js.clone(),
        cancel: job_cancel,
        started: job_started,
        reply,
    })
}

/// Solve `cipher` using `preprocessed_js` when available, falling back to `base_js` extraction.
/// Returns `(solved_url, newly_extracted_preprocessed_js)`.
pub(crate) fn solve_cipher_with_cache(
    player_id: &str,
    base_js: Option<Arc<str>>,
    preprocessed_js: Option<Arc<str>>,
    cipher: &SignatureCipher,
    cancel: &AtomicBool,
) -> Result<(String, Option<String>), String> {
    let pid = player_id.to_owned();
    run_on_worker(cancel, |job_cancel, job_started, reply| Command::Solve {
        player_id: pid.clone(),
        base_js: base_js.clone(),
        preprocessed_js: preprocessed_js.clone(),
        cipher: cipher.clone(),
        cancel: job_cancel,
        started: job_started,
        reply,
    })
}

/// Solve `cipher` with the vendored embedded solver from full `base_js`.
#[cfg(test)]
pub(crate) fn solve_cipher(
    player_id: &str,
    base_js: Arc<str>,
    cipher: &SignatureCipher,
    cancel: &AtomicBool,
) -> Result<String, String> {
    solve_cipher_with_cache(player_id, Some(base_js), None, cipher, cancel).map(|(url, _)| url)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::FAKE_PLAYER_JS;
