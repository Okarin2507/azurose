# P1 Gate Report: Flutter Feasibility (Draft)

Status: **draft, gate G1 not decided.** The spike code and the scripts were written and tested on a secondary
laptop (HwLaptop: i5-6200U, 8 GB, no desktop session for the build user, Xvfb only). The owner decided
(2026-12-11) that the Linux measurements and the desktop integration checks run on the owner's main machine with the
real library. Every cell marked **TBD** below comes from that run.

Branch `spike/flutter`. Spike code: `spike/azurose_spike` (Linux), `spike/android_proof` (Android),
`spike/tools/gen_library.py` (synthetic library). Scripts kept after the spike: `tools/perf/`.

## 1. Versions

| Component | Version |
|---|---|
| Flutter / Dart | 3.50.3 stable / 3.14.3 |
| `material_ui` | 1.13.0 (Expressive `StyleVariant` on icon, filled, elevated, outlined buttons; `Springs`) |
| flutter_rust_bridge | 2.13.0 (cargokit) |
| uniffi (Android proof) | 0.32 (same as `legacy/android`) |
| media3 / JNA | 1.11.1 / 5.19.1 (same as `legacy/android`) |
| Rust | 1.99.1 (pinned) |
| Linux renderer | Impeller (OpenGL ES backend) is the default on Linux in 3.50.3; a Skia comparison is **TBD** |

## 2. Gate G1 Metrics (§7.1)

| Metric | Threshold | Result | Status |
|---|---|---|---|
| Linux idle PSS, album grid after startup | ≤ ~120 MB | **TBD** on the main machine. Indicative only (HwLaptop, Xvfb + Mesa llvmpipe software GL, same 1,000-album synthetic library, both apps): iced 1.0.0 (`WGPU_BACKEND=gl`) 195 MB, Flutter spike 320 MB, **ratio ≈ 1.64×** | **At risk** |
| Cold start to first useful frame | ≤ iced + 0.5 s | **TBD**. Indicative: Flutter spike 1.06 s exec → first frame on Xvfb | TBD |
| Seek latency, command → playback restarted | < ~50 ms | p50 ≈ 50 ms, p95 ≈ 50–100 ms (libmpv, PipeWire output, 16/44.1 and 24/96 FLAC). Quantized by mpv's ~50 ms `time-pos` updates; same engine as iced, so no regression. Dart → Rust hop: p50 1 µs, p95 4 µs | Pass (engine-bound) |
| EQ / volume latency | < ~50 ms | Same engine calls as iced (`set_peq_filters`, `set_volume`), plus the 1 µs hop | Pass by construction; audible check **TBD** |
| Scrolling 1,000 covers | 60 fps, p95 build + raster < 16 ms | **TBD** (needs a GPU). Xvfb software rendering gave p50 33 ms, which says nothing about real hardware | TBD |
| Android background playback without Flutter | WP1.4 (a)–(d) | (d) pass; (a)–(c) not run yet (phone locked) | Partial |
| One native library, both bindings (V-01) | Works | **Pass**: one `.so`, Dart and Kotlin both see engine `0x79001653d8` in the same pid | Pass |

Memory note: the indicative 1.64× ratio is a warning, not a verdict. Software GL inflates both apps (LLVM JIT,
large GL buffers) and may inflate Impeller more than wgpu. If the main-machine run also misses the threshold, the
§4/P1 optimization levers apply (renderer choice, image cache cap, `cacheWidth`, Dart heap flags, malloc arenas).

## 3. WP1.3 Linux Desktop Integration Checks (main machine, all TBD)

| Check | Result |
|---|---|
| Borderless window with custom drag and resize (Wayland; X11 if available) | TBD |
| Fractional scaling 125 % and 150 %, crisp text and icons | TBD |
| Vietnamese IME (fcitx5 and/or ibus) in a search `TextField` | TBD |
| Drag-and-drop of audio files onto the window | TBD |
| File and folder chooser through the XDG portal | TBD |
| MPRIS and tray alongside the GTK main loop | TBD |
| Impeller vs Skia renderer | TBD |

## 4. WP1.4 Android Proof

| Test | Result |
|---|---|
| (a) Activity killed while playing → playback continues | Not run (phone locked during the session) |
| (b) Headset/Bluetooth next → Kotlin → Rust → ExoPlayer | Not run |
| (c) Reopen → Flutter re-attaches with the correct state | Not run |
| (d) One engine instance | **Pass** |

Proof APK: 17.4 MB release (arm64 only), cold start 988 ms (`am start -W`).

## 5. Risks and Findings

1. **libmpv crashes under GTK without `LC_NUMERIC=C`.** GTK sets the locale from the environment. Fix: call
   `setlocale(LC_NUMERIC, "C")` before `mpv_create` (done in the spike). The real bridge (P4) must do the same.
2. **Unwinder clash on Linux (serious).** `libflutter_linux_gtk.so` exports LLVM libunwind's `_Unwind_*` symbols and
   is loaded before `libgcc_s`. Any Rust panic, and any `anyhow` error that captures a backtrace, then unwinds
   through the wrong unwinder and **segfaults the app**. A LuaJIT error inside libmpv crashes the same way. Fix
   (verified): make `libgcc_s` the first DT_NEEDED of the runner (`target_link_options` in
   `linux/runner/CMakeLists.txt`). Mpv's built-in Lua scripts must stay disabled, as `MpvEngine` already does.
   P4 must carry the fix and a regression test (`AZUROSE_SPIKE_FAIL=1` checks both an error and a panic).
3. **Android PSS for release builds is not measurable on the owner's phone.** On this Android 16 phone,
   `dumpsys meminfo` prints only its header and `procstats` reports PSS as 0 (RSS only). `run-as` works for
   debuggable builds only. Options: measure the Compose 1.0.1 baseline and the Flutter app as debuggable builds,
   use an emulator or another phone, or switch the Android budget to RSS. Owner decision needed before the WP1.5
   Android numbers.
4. **Memory headroom on Linux is the main G1 risk** (section 2).
5. The frb template lockfile pins old crates (`syn` 2.0.39), which breaks uniffi 0.32's macros. A plain
   `cargo update` fixes it; P4 starts from a fresh lockfile.

## 6. Owner Steps on the Main Machine

```sh
git switch spike/flutter            # or a worktree of it
# Flutter 3.50.3 (stable), cmake, ninja, clang, gtk3, mpv must be installed.
cp -r ~/.azurose /tmp/azurose-copy  # never point the tools at ~/.azurose itself
cd spike/azurose_spike && flutter build linux --release --tree-shake-icons --split-debug-info=build/symbols
B=build/linux/x64/release/bundle/azurose_spike
AZUROSE_APPDIR=/tmp/azurose-copy AZUROSE_PERF_LOG=/tmp/p1.log ../../tools/perf/linux-measure.sh --cmd "$B" --label flutter-idle
AZUROSE_APPDIR=/tmp/azurose-copy AZUROSE_PERF_LOG=/tmp/p1.log AZUROSE_SPIKE_SCROLL=1 AZUROSE_SPIKE_EXIT=1 "$B"
# iced 1.0.0 baseline on the same library (release build), then fill tools/perf/baselines.md:
AZUROSE_APPDIR=/tmp/azurose-copy ../../tools/perf/linux-measure.sh --cmd /path/to/azurose-1.0.0 --label iced-idle
```

Then walk through the WP1.3 checklist by hand, and run WP1.4 (a)–(c) with the phone unlocked
(`spike/android_proof/README.md`).
