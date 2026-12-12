# P1 Gate Report: Flutter Feasibility (Draft)

Status: **draft, gate G1 not decided.** The spike code and the scripts were written and tested on a secondary
laptop (HwLaptop: i5-6200U, 8 GB, no desktop session for the build user, Xvfb only). The owner decided
(2026-12-11) that the Linux measurements and the desktop integration checks run on the owner's main machine with the
real library. Every cell marked **TBD** below comes from that run (section 6).

Branch `spike/flutter`. Spike code: `spike/azurose_spike` (Linux), `spike/android_proof` (Android), `spike/tools/`
(synthetic library generator, iced `first_frame` patch, one-shot measurement script). Scripts kept after the spike:
`tools/perf/`.

## 1. Versions

| Component | Version |
|---|---|
| Flutter / Dart | 3.50.3 stable / 3.14.3 |
| `material_ui` | 1.13.0 (Expressive `StyleVariant` on icon, filled, elevated, outlined buttons; `Springs`) |
| flutter_rust_bridge | 2.13.0 (cargokit) |
| uniffi (Android proof) | 0.32 (same as `legacy/android`) |
| media3 / JNA | 1.11.1 / 5.19.1 (same as `legacy/android`) |
| Rust | 1.99.1. Cargokit ignores `rust-toolchain.toml` and builds with `stable`; the spike patches Cargokit to default to 1.99.1 (verified in the built `.so`: rustc `58cf8f9c3`). See risk 5 |
| Linux renderer | Impeller (OpenGL ES backend) is the default on Linux in 3.50.3; a Skia comparison is **TBD** |
| Sizes (main machine) | iced 1.0.0 binary 25 MB; Flutter spike release bundle 30 MB |
| Third-party plugin (spike only) | `desktop_drop` 0.9.2, for the drag-and-drop probe (Flutter has no file-drop API on Linux) |

## 2. Gate G1 Metrics (§7.1)

| Metric | Threshold | Result | Status |
|---|---|---|---|
| Linux idle PSS, album grid after startup | ≤ ~120 MB (and ≤ 1.3× iced) | **Main machine** (Intel Iris Xe + RTX 4050, Wayland, real library 105 albums / 983 tracks, 60 s medians). `p1-measure.sh` run on 2026-12-12 (section 6): iced **90.0 MB** idle, 104.1 MB playing, 117.5 MB Now Playing; Flutter **223.7 MB** idle (≈ **2.5×**), 243.6 MB playing. Earlier manual run (2026-12-11): iced 1.0.0 **70.6 MB** (Vulkan on Intel). Flutter spike **250.1 MB** default (≈ 3.5×); GTK's EGL loads both the NVIDIA and the Mesa GL stacks (~73 MB of driver mappings). Forcing Mesa only (`__EGL_VENDOR_LIBRARY_FILENAMES=…/50_mesa.json`): **176.5 MB** (≈ 2.5×); plus `MALLOC_ARENA_MAX=2`: 172.7 MB. Flutter playing (default EGL): 217.3 MB. Remaining Flutter cost at 176 MB: malloc heap + anon ≈ 63 MB, Mesa GL + LLVM ≈ 37 MB, Flutter engine 12.8 MB, Dart heap 7.4 MB | **Fail** |
| Cold start to first useful frame | ≤ iced + 0.5 s | Exec → `first_frame` (same point in both apps: first build/view with a non-empty library, before raster; iced via `spike/tools/iced-first-frame.patch`), 3 runs: iced 807 / 141 / 104 ms (median **141 ms**), Flutter 364 / 224 / 221 ms (median **224 ms**). Page cache was not dropped (`sudo -n` needs a password), so only the first run of each app is close to cold | Pass |
| Seek latency, command → playback restarted | < ~50 ms | **Inconclusive.** The timing is from the seek command to `time-pos` moving past the target, which mpv updates about every 50 ms, so results are quantized at ~50 ms. `LibMpvClient` does not surface `playback-restart`, so the exact event needs a P4 change. HwLaptop: p50 ≈ 50 ms outside Flutter; 83 ms p50 / 90 ms p95 inside the app under software-GL load. Main machine (50 seeks on a FLAC track of the real library): p50 50.7 ms, p95 126.1 ms, max 149.1 ms | Inconclusive |
| EQ / volume latency | < ~50 ms | **TBD**, not measured. The Dart → Rust hop is p50 2 µs / p95 4 µs for a sync call, and **p50 1.35 ms / p95 1.75 ms** for an async call through the frb worker pool, which is how `seek`, `set_volume` and `set_peq` travel (HwLaptop); main machine: sync p50 < 1 µs / p95 1 µs, async **p50 1.16 ms / p95 1.33 ms** | TBD |
| Scrolling 1,000 covers | 60 fps, p95 build + raster < 16 ms | Main machine, synthetic library of 1,000 albums with distinct 300×300 covers (`gen_library.py`), scripted scroll top → bottom → top at ~2,500 px/s, 2,230 frames per run, 3 runs: build + raster p95 **1.70 / 1.93 / 1.71 ms**, max 2.31 ms, 0 frames over 16 ms. (The real 105-album library: p95 2.71 ms, max 8.10 ms) | Pass |
| Android idle PSS (album grid, reference phone) | ≤ 1.2× Compose 1.0.1 | Flutter probe 128.9 MiB vs Compose 116.4 MiB = **1.11×** idle; after a full scroll 196.1 vs 249.1 MiB = 0.79× (section 4) | Pass (probe) |
| Android background playback without Flutter | WP1.4 (a)–(d) | **Pass**: (a)–(d) on a Xiaomi 25053RT47C (Android 17, HyperOS 4), see section 4. HyperOS swipe-away force-stops the app (risk 8) | Pass |
| One native library, both bindings (V-01) | Works | **Pass**: one `.so`; Dart and Kotlin both see the same engine instance in the same pid (twice, two builds) | Pass |

Memory note (superseded by the main-machine row above, which is worse than the HwLaptop estimate): the indicative 1.64× ratio was a warning, not a verdict. Software GL inflates both apps (LLVM JIT,
large GL buffers) and may inflate Impeller more than wgpu. If the main-machine run also misses the threshold, the
§4/P1 optimization levers apply (renderer choice, image cache cap, `cacheWidth`, Dart heap flags, malloc arenas).

## 3. WP1.3 Linux Desktop Integration Checks (main machine, all TBD)

The spike has a probe for each item. Open the probe panel with the flask button in the app bar.

| Check | How (spike) | Result |
|---|---|---|
| Borderless window with custom drag and resize (Wayland; X11 if available) | `AZUROSE_SPIKE_BORDERLESS=1`: drag the title area, double-click it, use the window buttons and the 6 px edges | TBD |
| Fractional scaling 125 % and 150 %, crisp text and icons | Set the desktop scale and look at the grid and bar | TBD |
| Vietnamese IME (fcitx5 and/or ibus) | Type in the probe panel's search field; the panel shows the text and the composing range | TBD |
| Drag-and-drop of audio files onto the window | Drop files on the probe panel | TBD |
| File chooser through the XDG portal | "Open files (XDG portal)": the same `ashpd` call the iced app uses | TBD |
| MPRIS and tray alongside the GTK main loop | The panel lists the service status; try `playerctl`, the media keys and the tray icon | TBD |
| Impeller vs Skia renderer | Not wired; check whether 3.50.3 still allows Skia on Linux | TBD |

## 4. WP1.4 Android Proof

| Test | Result |
|---|---|
| (a) Activity killed while playing → playback continues | **Pass.** Back on the root Activity finishes it (no history record left); the same pid keeps playing, the session stays PLAYING and its position keeps advancing. Note: `am kill` cannot kill the process while the foreground service runs (correct), HyperOS ignores "Don't keep activities", and swiping the task away in recents force-stops the whole package (risk 8) |
| (b) Headset/Bluetooth next → Kotlin → Rust → ExoPlayer | **Pass.** `cmd media_session dispatch next` → `session command -> Rust: next` → `act next` → `Rust -> load …`, both with the UI open and with the Activity destroyed |
| (c) Reopen → Flutter re-attaches with the correct state | **Pass.** After a `next` with no UI, reopening re-attaches Dart to the same engine instance and pid, and the UI shows the engine's seq 5, track 1/3, Playing |
| (d) One engine instance | **Pass** (now on two phones) |

Proof APK: 17.4 MB release (arm64 only), cold start 988 ms on the Xiaomi 2201117TG and 406 ms on the 25053RT47C
(`am start -W`, TotalTime). Rust logs reach logcat under the tag
`azurose-proof`.

### Android memory probe (2026-12-11, reference phone)

The proof app gained an album grid shaped like the Compose Library screen (`lib/library_probe.dart`: 2-column cover
cards, mini player, navigation bar; covers decoded with `cacheWidth` = cell width × DPR). It shows the owner's
desktop library (105 albums, 100 cover files) pushed to the app's external files dir; the Compose app shows the
phone library (104 albums). Same procedure for both, 3 runs each: force-stop, cold start, 10 s, `dumpsys meminfo`
TOTAL PSS (idle); then 18 swipes down and 18 up through the whole grid, 10 s, TOTAL PSS (scrolled).

| | Idle PSS, runs (median) | After full scroll, runs (median) |
|---|---|---|
| Compose 1.0.1 | 117.2 / 116.2 / 116.4 MiB (**116.4 MiB**) | 255.6 / 220.4 / 249.1 MiB (**249.1 MiB**) |
| Flutter probe | 154.5 / 128.9 / 128.3 MiB (**128.9 MiB**) | 205.8 / 190.3 / 196.1 MiB (**196.1 MiB**) |
| Ratio Flutter / Compose | **1.11×** (budget ≤ 1.2×) | **0.79×** |

`dumpsys meminfo` App Summary after the last scrolled run: Compose Graphics 159.7 MiB of 242.8 MiB; Flutter Graphics
74.6 MiB of 164.7 MiB. The Compose app keeps far more decoded cover memory after scrolling (likely larger decode
sizes; not investigated). The first Flutter run is an outlier (+26 MiB, first start after install).

Not in the Flutter probe, so the real app will add to it: the real Rust engine and library in memory
(`libazurose_ffi.so` is 6.5 MiB of code), other screens, and the real data layer. The Compose idle sample here is
higher than the 111.5 MiB single sample in `tools/perf/baselines.md` (different session; same app).

## 5. Risks and Findings

1. **libmpv crashes under GTK without `LC_NUMERIC=C`.** GTK sets the locale from the environment. The spike sets
   `LC_NUMERIC=C` in the runner right after GTK startup, before the Flutter engine or any mpv thread exists, and the
   Rust side only checks it (calling `setlocale` later would race other threads). P4 must keep both.
2. **Unwinder clash on Linux (serious).** `libflutter_linux_gtk.so` exports LLVM libunwind's `_Unwind_*` symbols and
   is loaded before `libgcc_s`. Any Rust panic, and any `anyhow` error that captures a backtrace, then unwinds
   through the wrong unwinder and **segfaults the app**. A LuaJIT error inside libmpv crashes the same way. Fix
   (verified): make `libgcc_s` the first DT_NEEDED of the runner (`--push-state,--no-as-needed,-lgcc_s,--pop-state`
   in `linux/runner/CMakeLists.txt`). Mpv's built-in Lua scripts must stay disabled, as `MpvEngine` already does.
   P4 must carry the fix and a regression test (`AZUROSE_SPIKE_FAIL=1` checks both an error and a panic).
3. **Android PSS for release builds is not measurable on the owner's phone.** On this Android 16 phone,
   `dumpsys meminfo` prints only its header and `procstats` reports PSS as 0 (RSS only). `run-as` works for
   debuggable builds only. Options: measure the Compose 1.0.1 baseline and the Flutter app as debuggable builds,
   use an emulator or another phone, or switch the Android budget to RSS. **Update:** the owner's newer phone
   (Xiaomi 25053RT47C, Android 17, HyperOS 4) does report full `dumpsys meminfo` PSS for a release build, so
   measuring both Android apps on that phone resolves this without changing the budget. **Decided (owner,
   2026-12-11):** that phone is the Android reference device. Compose 1.0.1 baseline on it (`tools/perf/baselines.md`):
   cold start median 180 ms, PSS idle 111.5 MiB, playing 113.7 MiB, APK 12.0 MiB. For scale only, the WP1.4 toy proof
   (Flutter + Rust + media3, not a real UI) measures cold start median 210 ms, PSS idle 96.5 MiB, APK 16.6 MiB.
4. **Memory headroom on Linux is the main G1 risk** (section 2).
5. **Cargokit does not honour the pinned toolchain.** It runs `rustup run stable` and its config only accepts
   `stable`, `beta` or `nightly`. The spike patches `rust_builder/cargokit/build_tool/lib/src/builder.dart` to default
   to 1.99.1 (`CARGOKIT_TOOLCHAIN` overrides it). P4 needs a maintained fix (upstream option or a vendored patch).
6. **Async frb calls cost about 1.4 ms per hop** on the slow laptop, versus microseconds for sync calls. That is
   fine for transport commands but rules out chatty async calls on hot paths (P4 bridge design, §8).
7. The frb template lockfile pins old crates (`syn` 2.0.39), which breaks uniffi 0.32's macros. A plain
   `cargo update` fixes it; P4 starts from a fresh lockfile.
8. **HyperOS swipe-away force-stops the package.** On the 25053RT47C the launcher's `SwipeUpClean` runs a
   force-stop when the task is swiped out of recents, which also kills the foreground media service. No app
   architecture survives that (the Compose app should be exposed the same way; not tested here); users avoid it by locking the app in
   recents. It is an OEM behaviour, not a WP1.4 failure, but P5 should document it for users.

## 6. Owner Steps on the Main Machine

Linux (one script; it never writes to `~/.azurose` and deletes its library copies at the end):

```sh
git switch spike/flutter                 # or a worktree of it
export PATH=~/develop/flutter/bin:$PATH  # Flutter 3.50.3; also cmake, ninja, clang, gtk3, mpv
spike/tools/p1-measure.sh                # asks you to press play / open fullscreen in iced
                                         # (--iced-auto drives iced via AZUROSE_SHOT instead)
```

It builds iced 1.0.0 with the `first_frame` patch and the Flutter spike, then for each app runs 3 cold starts
(caches dropped when `sudo -n` allows), 60 s idle, 60 s playing and (iced) 60 s fullscreen, plus the Flutter
scroll, ping, seek and fail checks. Results go to `/tmp/azurose-p1-<timestamp>/summary.md`.

**Done on 2026-12-12** with `--iced-auto --library <copy without ytm-auth.json / ytm-cookies.txt>` (numbers in
section 2). iced played the first library track (`PlayAllLibrary`); the screenshot at the end of the playing window
shows it playing. Caches were not dropped. The 1,000-cover scroll was run separately on a `gen_library.py` library.

Then by hand:

1. WP1.3: run the spike on a scratch copy (`D=$(mktemp -d); cp -r ~/.azurose/. "$D"/`), once normally and once
   with `AZUROSE_SPIKE_BORDERLESS=1`, and walk through section 3. Delete `$D` afterwards.
2. ~~WP1.4 (a)–(c)~~ done on 2026-12-11 (section 4).
3. ~~Android Compose 1.0.1 baseline~~ done on 2026-12-11 (risk 3). Proposal (owner to confirm): the Flutter Android comparison waits for a real
   Flutter Android UI (P5).
