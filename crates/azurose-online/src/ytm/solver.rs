//! In-process JavaScript runtime for the vendored yt-dlp `yt_dlp_ejs` solver.
//!
//! The solver scripts in `solver/` are evaluated in a dedicated QuickJS worker thread owned
//! by this module. There is no Node.js, Deno, `yt-dlp`, or other subprocess: the scripts are
//! embedded in the binary and executed in-process. One worker is shared process-wide so the
//! expensive `base.js` extraction is installed once per player revision.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use rquickjs::{CatchResultExt, Context, Runtime, Value};

use super::decipher::{self, SignatureCipher};

/// Matches Kotlin's `INSTALL_TIMEOUT_MS`: parsing/extracting a fresh `base.js` is expensive.
const INSTALL_TIMEOUT_MS: u64 = 45_000;
/// Matches Kotlin's `SOLVE_TIMEOUT_MS`.
const SOLVE_TIMEOUT_MS: u64 = 10_000;
/// Upper bound for the embedded JS heap. The 3 MB `base.js` AST needs well under this.
const JS_MEMORY_LIMIT_BYTES: usize = 384 * 1024 * 1024;

enum Command {
    Solve {
        player_id: String,
        base_js: Arc<str>,
        cipher: SignatureCipher,
        reply: Sender<Result<String, String>>,
    },
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn spawn_worker() -> Result<Sender<Command>, String> {
    let (tx, rx) = mpsc::channel::<Command>();
    std::thread::Builder::new()
        .name("azurose-ytm-solver".to_owned())
        .spawn(move || worker_loop(rx))
        .map_err(|e| format!("failed to start signature solver: {e}"))?;
    Ok(tx)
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
    // 2 MiB matches the Android sandbox headroom for the recursive AST walker.
    runtime.set_max_stack_size(2 * 1024 * 1024);
    let deadline = Arc::new(AtomicU64::new(0));
    {
        let deadline = Arc::clone(&deadline);
        runtime.set_interrupt_handler(Some(Box::new(move || {
            let d = deadline.load(Ordering::Relaxed);
            d != 0 && now_ms() > d
        })));
    }
    let context = match Context::full(&runtime) {
        Ok(ctx) => ctx,
        Err(e) => {
            fail_pending(rx, &format!("signature solver context failed: {e:?}"));
            return;
        }
    };

    context.with(|ctx| {
        let mut bootstrapped = false;
        let mut installed_id: Option<String> = None;

        while let Ok(cmd) = rx.recv() {
            let Command::Solve {
                player_id,
                base_js,
                cipher,
                reply,
            } = cmd;
            let result = solve_with_runtime(
                &ctx,
                &deadline,
                &mut bootstrapped,
                &mut installed_id,
                &player_id,
                &base_js,
                &cipher,
            );
            let _ = reply.send(result);
        }
    });
}

fn fail_pending(rx: Receiver<Command>, message: &str) {
    while let Ok(Command::Solve { reply, .. }) = rx.recv() {
        let _ = reply.send(Err(message.to_owned()));
    }
}

fn eval_to_string(
    ctx: &rquickjs::Ctx<'_>,
    deadline: &AtomicU64,
    script: &str,
    timeout_ms: u64,
) -> Result<String, String> {
    deadline.store(now_ms().saturating_add(timeout_ms), Ordering::Relaxed);
    let eval = ctx.eval::<Value, _>(script).catch(ctx);
    deadline.store(0, Ordering::Relaxed);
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

fn bootstrap(
    ctx: &rquickjs::Ctx<'_>,
    deadline: &AtomicU64,
    bootstrapped: &mut bool,
) -> Result<(), String> {
    if *bootstrapped {
        return Ok(());
    }
    let script = format!("{}\n;\"ok\"", decipher::solver_bootstrap());
    let out = eval_to_string(ctx, deadline, &script, INSTALL_TIMEOUT_MS)?;
    if out != "ok" {
        return Err("signature solver bootstrap did not complete".to_owned());
    }
    let _ = eval_to_string(ctx, deadline, ENV_SETUP, SOLVE_TIMEOUT_MS)?;
    *bootstrapped = true;
    Ok(())
}

fn install(
    ctx: &rquickjs::Ctx<'_>,
    deadline: &AtomicU64,
    player_id: &str,
    base_js: &str,
) -> Result<(), String> {
    let script = decipher::install_program(base_js, player_id)?;
    let out = eval_to_string(ctx, deadline, &script, INSTALL_TIMEOUT_MS)?;
    if out.trim_matches('"') != "ok" {
        return Err("signature solver did not install the player".to_owned());
    }
    Ok(())
}

fn eval_solver_program(
    ctx: &rquickjs::Ctx<'_>,
    deadline: &AtomicU64,
    player_id: &str,
    cipher: &SignatureCipher,
) -> Result<String, String> {
    let requests = cipher.solver_requests();
    let script = decipher::fast_program(player_id, &requests)?;
    eval_to_string(ctx, deadline, &script, SOLVE_TIMEOUT_MS)
}

#[allow(clippy::too_many_arguments)]
fn solve_with_runtime(
    ctx: &rquickjs::Ctx<'_>,
    deadline: &AtomicU64,
    bootstrapped: &mut bool,
    installed_id: &mut Option<String>,
    player_id: &str,
    base_js: &str,
    cipher: &SignatureCipher,
) -> Result<String, String> {
    bootstrap(ctx, deadline, bootstrapped)?;
    if installed_id.as_deref() != Some(player_id) {
        install(ctx, deadline, player_id, base_js)?;
        *installed_id = Some(player_id.to_owned());
    }
    let mut output = eval_solver_program(ctx, deadline, player_id, cipher)?;
    if output.trim() == decipher::CACHE_MISS {
        // The isolate lost the installed player (e.g. a fresh worker): install and retry once.
        install(ctx, deadline, player_id, base_js)?;
        *installed_id = Some(player_id.to_owned());
        output = eval_solver_program(ctx, deadline, player_id, cipher)?;
    }
    let responses = decipher::parse_responses(&output)?;
    decipher::deciphered_url(cipher, &responses)
}

/// Solve `cipher` with the vendored embedded solver. Blocking; installs `base_js` once per
/// `player_id` on the shared worker thread.
pub(crate) fn solve_cipher(
    player_id: &str,
    base_js: Arc<str>,
    cipher: &SignatureCipher,
) -> Result<String, String> {
    static WORKER: OnceLock<Mutex<Option<Sender<Command>>>> = OnceLock::new();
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
        let (reply_tx, reply_rx) = mpsc::channel();
        if tx
            .send(Command::Solve {
                player_id: player_id.to_owned(),
                base_js: Arc::clone(&base_js),
                cipher: cipher.clone(),
                reply: reply_tx,
            })
            .is_err()
        {
            last_err = "signature solver worker stopped".to_owned();
            let mut guard = cell
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *guard = None;
            continue;
        }
        return match reply_rx.recv() {
            Ok(res) => res,
            Err(_) => {
                last_err = "signature solver worker stopped with a request".to_owned();
                let mut guard = cell
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                *guard = None;
                Err(last_err)
            }
        };
    }
    Err(last_err)
}

/// A tiny synthetic `base.js` matching `yt_dlp_ejs`'s model shape for offline tests.
///
/// Its transform reverses `n` with a `T` prefix and appends `-S` to `s`.
#[cfg(test)]
pub(crate) const FAKE_PLAYER_JS: &str = r#"var _yt_player={signatureTimestamp:12345};
(function(g) {
"use strict";
var model;
Object.alr = function() { return "yes"; };
g.qL = function(a, b) {
  var q = a.indexOf("?") >= 0 ? a.slice(a.indexOf("?") + 1) : "";
  this.map = {};
  var pairs = q ? q.split("&") : [];
  for (var i = 0; i < pairs.length; i++) {
    var kv = pairs[i].split("=");
    if (kv.length) this.map[decodeURIComponent(kv[0])] = decodeURIComponent(kv[1] || "");
  }
};
g.qL.prototype.set = function(k, v) {
  if (v === undefined || v === null) delete this.map[k];
  else this.map[k] = String(v);
};
g.qL.prototype.get = function(k) {
  return Object.prototype.hasOwnProperty.call(this.map, k) ? this.map[k] : null;
};
g.qL.prototype.clone = function() { return this; };
g.qL.prototype.transform = function() {
  var n = this.get("n");
  if (n !== null) this.map["n"] = "T" + n.split("").reverse().join("");
  var s = this.get("s");
  if (s !== null) this.map["s"] = s + "-S";
};
model = function(a, b, c) {
  Object.alr("alr", "yes");
  var u = new g.qL(a, true);
  if (b) u.set(b, c);
  return u;
};
})(_yt_player);
"#;

#[cfg(test)]
mod tests;
