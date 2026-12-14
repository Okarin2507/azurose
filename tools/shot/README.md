# `tools/shot/` — headless screenshot and golden runs (WP4.5)

`AZUROSE_SHOT` is the Flutter app's in-app screenshot mode. It replaces the frozen iced
`devshot.rs` harness: the app captures its own root `RepaintBoundary` with
`RenderRepaintBoundary.toImage` and writes PNGs, so no screen grab is involved.

**Never run the harness on the owner's desktop display.** It moves focus and shows windows. Use
[`run-headless.sh`](run-headless.sh), which renders into a private 1920×1080 headless display:

```bash
export PATH="$HOME/develop/flutter/bin:$PATH"
(cd app && flutter build linux --release)

python3 tools/perf/gen_library.py --out /tmp/az-shot --albums 12 --tracks 3
AZUROSE_APPDIR=/tmp/az-shot \
AZUROSE_SHOT=/tmp/az-shot/shots \
AZUROSE_SHOT_STEPS="lib,detail,play" \
  tools/shot/run-headless.sh -- app/build/linux/x64/release/bundle/azurose
```

The wrapper uses `gamescope --backend headless -W 1920 -H 1080` when installed (real GPU), and
falls back to `xvfb-run` + llvmpipe on CI runners. It clears `WAYLAND_DISPLAY` and `DISPLAY`, so
nothing can appear on the caller's session, refuses an `AZUROSE_APPDIR` at or above
`~/.azurose`, and forwards `AZUROSE_APPDIR`, `AZUROSE_SHOT`, `AZUROSE_SHOT_STEPS` and
`AZUROSE_PERF_LOG`. It runs the child in a private session (`headless-env.sh`): a D-Bus
daemon started from a config with **no service directories** (nothing can activate portals,
gvfs or at-spi) and a private `XDG_RUNTIME_DIR` (0700, removed by the trap). The default
`AZUROSE_SILENT_BACKEND=1` selects the engine's silent backend + null platform (no speaker
output, MPRIS or tray). `--audio` is the explicit real-audio opt-in: the bus/runtime stay
private, but `PIPEWIRE_REMOTE=<real runtime>/pipewire-0` and
`PULSE_SERVER=unix:<real runtime>/pulse/native` point at the owner's real sockets, so audio
deliberately reaches their server. The trap kills the child's whole process group on EXIT/INT/TERM and removes
the status file and runtime dir, so `timeout 8 tools/shot/run-headless.sh -- sleep 301` leaves
nothing behind. It returns the app's exit code (gamescope itself always exits 0, so the wrapper
records the child's status and treats a missing status file as failure).

## `AZUROSE_SHOT` steps (WP4.5)

| Variable | Meaning |
|---|---|
| `AZUROSE_SHOT=<dir>` | turn the mode on and write `<n>-<step>.png` into `<dir>` |
| `AZUROSE_SHOT_STEPS=step[@ms],…` | steps to walk; `@ms` overrides the 1500 ms settle; default `lib` |

| Step | Action |
|---|---|
| `lib` | Library destination |
| `detail` | open the first album |
| `back` | back (Library if there is nothing to pop) |
| `play` | play the first album |
| `toggle` | play / pause; use `--audio` (the silent backend has no pause event). A silent run logs the no-op and keeps the current state; `--audio` really pauses |
| `next` | next track |
| `pane` / `pane-lyrics` | supporting pane open on Up next / Lyrics (wide windows) |
| `player` | full player: the wide content layer at ≥ 840 dp, the `/player` route below (WP5.3) |
| `search` | Search destination |
| `onboarding` | First-run welcome screen (WP5.13); needs a fresh `AZUROSE_APPDIR` with no library folders and no tracks — on a seeded library the router gate redirects it to Library and the step fails verification. For the compact size, pass `--width 400` to `run-headless.sh` |
| `light` / `dark` | force the colour scheme |

The run waits up to 20 s for the first library snapshot (a timeout fails the run), settles after
each step, verifies the step had its promised effect (play/toggle/next and the routes), captures,
then sends the normal engine shutdown: `AppShutdownObserver` waits for `ShutdownComplete`
(session and listen files written) and quits the GTK app. A failed step still stops the engine
and saves the session, then exits non-zero. An unknown step exits non-zero before the bridge
starts. Shot mode requires `AZUROSE_APPDIR` and refuses `~/.azurose`. Window-size steps do not
exist: the Linux runner sizes the window once at startup and exposes no resize channel; the
widget goldens cover the size classes instead.

CI's screenshot smoke uses `AZUROSE_SILENT_BACKEND=1` so it is deterministic on a runner without
an audio device. It therefore does not exercise `MpvBackend`/`LinuxPlatform` startup, and there
is deliberately no real-audio CI run; the owner's GPU session covers the real backend.

## Golden tests

Goldens are tagged `golden`, run on Linux only and are committed under
`app/test/goldens/` and `packages/azurose_ui/test/goldens/`. They load the real Roboto and
Material Symbols subsets at device pixel ratio 1.0 with fake bridge data, so they do not depend
on the machine's fonts, display, clock or library.

```bash
(cd app && flutter test --tags golden)
(cd app && flutter test --update-goldens --tags golden)   # after an intended UI change
(cd packages/azurose_ui && flutter test --update-goldens --tags golden)
```

Review the regenerated PNGs before committing. The O-14 scheme evidence (Tonal Spot, vibrant,
expressive × light/dark) lives in `app/test/goldens/scheme_variants/`, from the real fallback
accent (`#FF6B35`) and a typical blue cover accent; it is built in the test only through
`buildTheme(variant: …)`, never on the app's path.

`tools/perf/gen_library.py --multilingual` makes the deterministic script-coverage seed
(Vietnamese, Thai, Japanese, Korean, Chinese, Arabic, Hebrew and one very long Latin title):

```bash
python3 tools/perf/gen_library.py --out /tmp/az-i18n --albums 9 --tracks 3 --multilingual
AZUROSE_APPDIR=/tmp/az-i18n AZUROSE_SHOT=/tmp/az-i18n/shots \
AZUROSE_SHOT_STEPS="lib,detail,play" tools/shot/run-headless.sh -- \
  app/build/linux/x64/release/bundle/azurose
```

## Performance runs through the same wrapper

`tools/perf/linux-measure.sh --headless` starts gamescope (or a local Xvfb) itself, samples the
app process rather than the compositor, and sets `AZUROSE_PERF_LOG` when it is unset:

```bash
AZUROSE_APPDIR=/tmp/az-perf tools/perf/linux-measure.sh --headless \
  --cmd "$PWD/app/build/linux/x64/release/bundle/azurose" \
  --label local-headless --duration 30 --out /tmp/az-perf/idle.csv \
  --summary /tmp/az-perf/idle.summary
```

Cold start in the gamescope path is `exec(app) -> first_frame` from the app-log line (the launcher
records the app's exec time, so compositor startup is excluded); with `--headless-backend xvfb`
it is the same span. The CI perf job keeps its existing `xvfb-run` invocation (no `--headless`).

## Launch regression matrix (no window manager, floating X, floating Wayland, tiling)

The Flutter runner maximizes the window and falls back to the monitor work area when no window
manager honours the hint. Re-run this matrix after touching `app/linux/runner/`. Every case is
headless, uses a scratch app dir and the same capture, and checks: window size, clean exit 0,
`native-session.json` written, a `lib` PNG showing the album grid, no GTK/Flutter warnings.

```bash
BUNDLE=$PWD/app/build/linux/x64/release/bundle/azurose
SEED=/tmp/az-matrix; rm -rf "$SEED" /tmp/az-matrix-shots
python3 tools/perf/gen_library.py --out "$SEED" --albums 12 --tracks 3
```

It needs Xvfb, xdotool, xprop, openbox, weston and dbus-daemon. The known
`atk_socket_embed` Atk-CRITICAL from bare headless X is filtered from the warning report as an
environment artifact; weston's missing-input-seat warnings are still shown.

The script writes a fresh `<out>/run-<timestamp>-<pid>` directory and never deletes the output
root; it refuses `$HOME` itself, `~`, `/`, `~/.azurose` and their parents, but allows a subdir of
`$HOME` such as `~/.cache/...`. It picks a free X display instead of a fixed number, verifies its
own Xvfb owns the socket, and fails a case unless the width is 1920, the height is within the
case's range and (for openbox) both maximize flags are set. Every case runs in the same private
session as `run-headless.sh` (no D-Bus service activation, private runtime dir, silent backend);
weston's socket lives in that short private runtime, not under `--out`.

1. **No WM (bare Xvfb).**
   ```bash
   Xvfb :97 -screen 0 1920x1080x24 -nolisten tcp & XVFB=$!
   DISPLAY=:97 GDK_BACKEND=x11 AZUROSE_APPDIR=/tmp/az-matrix \
   AZUROSE_SHOT=/tmp/az-matrix-shots AZUROSE_SHOT_STEPS=lib "$BUNDLE"
   kill $XVFB
   ```
   The runner falls back to the monitor work area: the log prints `window 1920x1080 dp`, the
   PNG is 1920×1080.
2. **Floating X WM (openbox).**
   ```bash
   Xvfb :96 -screen 0 1920x1080x24 -nolisten tcp & XVFB=$!
   DISPLAY=:96 openbox & WM=$!
   DISPLAY=:96 GDK_BACKEND=x11 AZUROSE_APPDIR=/tmp/az-matrix \
   AZUROSE_SHOT=/tmp/az-matrix-shots AZUROSE_SHOT_STEPS=lib "$BUNDLE"
   DISPLAY=:96 xdotool search --name '^Azurose$' getwindowgeometry --shell
   DISPLAY=:96 xprop -id "$(DISPLAY=:96 xdotool search --name '^Azurose$' | head -1)" _NET_WM_STATE
   kill $WM $XVFB
   ```
   Expect `WIDTH=1920 HEIGHT=1080` and `_NET_WM_STATE_MAXIMIZED_VERT, _NET_WM_STATE_MAXIMIZED_HORZ`.
3. **Floating Wayland compositor (weston headless).**
   ```bash
   mkdir -p /tmp/az-weston-runtime
   XDG_RUNTIME_DIR=/tmp/az-weston-runtime \
     weston --backend=headless --width=1920 --height=1080 --socket=az-weston &
   XDG_RUNTIME_DIR=/tmp/az-weston-runtime WAYLAND_DISPLAY=az-weston GDK_BACKEND=wayland \
   AZUROSE_APPDIR=/tmp/az-matrix \
   AZUROSE_SHOT=/tmp/az-matrix-shots AZUROSE_SHOT_STEPS=lib "$BUNDLE"
   ```
   No X tools see a Wayland window; the app's own `Azurose shot: window 1920x1080 dp` line is
   the geometry evidence and the PNG is 1920×1080.
4. **Tiling/nested (gamescope headless).**
   ```bash
   AZUROSE_APPDIR=/tmp/az-matrix AZUROSE_SHOT=/tmp/az-matrix-shots \
   AZUROSE_SHOT_STEPS=lib tools/shot/run-headless.sh -- "$BUNDLE"
   ```
   The gamescope compositor is 1920×1080 and the window fills it.

Each case must exit 0 and leave `/tmp/az-matrix/native-session.json` behind. Expected geometry
(measured 2026-12-13): (a) 1920×1080, (b) maximized with a 1920×1059 client (openbox titlebar),
(c) 1920×1012 with weston's desktop-shell chrome, (d) 1920×1080. Delete the scratch directories
afterwards.

`tools/shot/launch-matrix.sh` runs all four checks, asserts geometry/maximize state and prints
exit code, session and warnings:

```bash
tools/shot/launch-matrix.sh --bundle "$BUNDLE" --seed /tmp/az-matrix \
  --out /tmp/az-launch-matrix-results
```
