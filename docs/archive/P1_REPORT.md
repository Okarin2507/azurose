# P1 Gate Report: Flutter Feasibility

Status: **final. Gate G1 decided on 2026-12-12: Go** (section 7). The spike code and the scripts were written and tested on a secondary
laptop (HwLaptop: i5-6200U, 8 GB, no desktop session for the build user, Xvfb only). The owner decided
(2026-12-11) that the Linux measurements and the desktop integration checks run on the owner's main machine with the
real library. Those runs happened on 2026-12-11 and 2026-12-12 (section 6); cells still marked **TBD** were not
measured. Linux memory figures labelled MB come from `linux-measure.sh`, which divides kB by 1024, so they are MiB.

Branch `spike/flutter`, merged into `dev` at G1. Spike code: `spike/azurose_spike` (Linux), `spike/android_proof`
(Android), `spike/tools/` (one-shot measurement script). As the plan requires, `spike/` was **deleted at G1**; its last
state is commit `11d1058` (reachable from `dev` through the merge), so every `spike/…` path and `AZUROSE_SPIKE_*`
switch below refers to that commit. Kept: `tools/perf/` (measurement scripts, `baselines.md`, the synthetic library
generator `gen_library.py` and the iced `first_frame` patch).

## 1. Versions

| Component | Version |
|---|---|
| Flutter / Dart | 3.50.3 stable / 3.14.3 |
| `material_ui` | 1.13.0 (Expressive `StyleVariant` on icon, filled, elevated, outlined buttons; `Springs`) |
| flutter_rust_bridge | 2.13.0 (cargokit) |
| uniffi (Android proof) | 0.32 (same as `legacy/android`) |
| media3 / JNA | 1.11.1 / 5.19.1 (same as `legacy/android`) |
| Rust | 1.99.1. Cargokit ignores `rust-toolchain.toml` and builds with `stable`; the spike patches Cargokit to default to 1.99.1 (verified in the built `.so`: rustc `58cf8f9c3`). See risk 5 |
| Linux renderer | Impeller (OpenGL ES backend) is the default on Linux in 3.50.3; Skia is still available (section 3) |
| Sizes (main machine) | iced 1.0.0 binary 25 MB; Flutter spike release bundle 30 MB |
| Third-party plugin (spike only) | `desktop_drop` 0.9.2, for the drag-and-drop probe (Flutter has no file-drop API on Linux) |

## 2. Gate G1 Metrics (§7.1)

| Metric | Threshold | Result | Status |
|---|---|---|---|
| Linux idle PSS, album grid after startup | ≤ ~120 MB (and ≤ 1.3× iced) | **Main machine** (Intel Iris Xe + RTX 4050, Wayland, real library 105 albums / 983 tracks, 60 s medians, MiB). Scripted run 2026-12-12 (`p1-measure.sh --iced-auto`, both apps on the album grid, both playing Ado – AiAiA, FLAC 16/44.1): iced **95.7 MB** idle, 110.1 MB playing, Now Playing ≈ 110 MB (measured 118.3 MB, but playing on the grid after the harness screenshot is 118.2 MB, so the ~8 MB step is screenshot residue and the view adds ~0); Flutter **223.7 MB** idle (**2.34×**), 243.6 MB playing (2.21×). Earlier runs: iced 70.6 MB (manual, 2026-12-11) and 90.0 MB (Artists view); Flutter 250.1 MB (manual), so noise is about ±30 MB. Flutter cost breakdown (manual run): GTK's EGL loads both the NVIDIA and the Mesa GL stacks (~73 MB of driver mappings); Mesa only (`__EGL_VENDOR_LIBRARY_FILENAMES=…/50_mesa.json`): 176.5 MB, plus `MALLOC_ARENA_MAX=2`: 172.7 MB (≈ 1.8× the 95.7 MB baseline, still over ~120 MB). At 176 MB: malloc heap + anon ≈ 63 MB, Mesa GL + LLVM ≈ 37 MB, Flutter engine 12.8 MB, Dart heap 7.4 MB | **Fail** |
| Linux CPU while playing (§7.2: ≤ 2 % of one core) | ≤ 2 % | iced 1.98 % median / 2.97 % p95. Flutter spike **about 10 %** median (9.8 % in the scripted run, 10.8 % in a dedicated run), because its progress bar interpolates position on every frame with a `Ticker`; with `AZUROSE_SPIKE_NO_TICKER=1` (bar moves on the 250 ms position ticks only) **1.97 %** median / 2.96 % p95. P5's now-playing bar must not repaint every frame | Indicative: at the budget edge without the per-frame ticker |
| Cold start to first useful frame | ≤ iced + 0.5 s | Exec → `first_frame` (same point in both apps: first build/view with a non-empty library, before raster; iced via `tools/perf/iced-first-frame.patch`), 3 runs: iced 844 / 139 / 139 ms (median **139 ms**; album-grid run; Artists-view run 807 / 141 / 104), Flutter 364 / 224 / 221 ms (median **224 ms**). Page cache was not dropped (`sudo -n` needs a password), so only the first run of each app is close to cold | Pass |
| Seek latency, command → playback restarted | < ~50 ms | **Inconclusive.** The timing is from the seek command to `time-pos` moving past the target, which mpv updates about every 50 ms, so results are quantized at ~50 ms. `LibMpvClient` does not surface `playback-restart`, so the exact event needs a P4 change. HwLaptop: p50 ≈ 50 ms outside Flutter; 83 ms p50 / 90 ms p95 inside the app under software-GL load. Main machine (50 seeks on a FLAC track of the real library): p50 50.7 ms, p95 126.1 ms (2.5× the threshold, well above the ~50 ms quantization), max 149.1 ms | Inconclusive |
| EQ / volume latency | < ~50 ms | **Not measured in P1**: command → audible change needs an audio loopback capture; P4 measures it with the real engine. The owner decides at G1 whether this can stay open. The Dart → Rust hop is p50 2 µs / p95 4 µs for a sync call, and **p50 1.35 ms / p95 1.75 ms** for an async call through the frb worker pool, which is how `seek`, `set_volume` and `set_peq` travel (HwLaptop). Main machine, 8 runs: sync p50 < 1 µs; async is bimodal, p50 11 µs – 1.16 ms, p95 21 µs – 1.39 ms, max up to 13.5 ms (slow runs look like worker wake-up latency on an idle machine) | TBD |
| Scrolling 1,000 covers | 60 fps, p95 build + raster < 16 ms | Main machine, synthetic library of 1,000 albums with distinct 300×300 covers (`gen_library.py`), scripted scroll top → bottom → top at ~2,500 px/s, 2,230 frames per run, 3 runs: build + raster p95 **1.70 / 1.93 / 1.71 ms**, max 2.31 ms, 0 frames over 16 ms. (The real 105-album library: p95 2.71 ms, max 8.10 ms). Build + raster is CPU-side frame time from `FrameTiming`; GPU time is not included | Pass |
| Android idle PSS (album grid, reference phone) | ≤ 1.2× Compose 1.0.1 | Flutter probe 128.9 MiB vs Compose 116.4 MiB = **1.11×** idle; after a full scroll 196.1 vs 249.1 MiB = 0.79× (section 4). The probe has no Rust engine, data layer or other screens; the real engine library (`libazurose_ffi.so`, 6.5 MiB) alone would use most of the 5.8 MiB headroom. This is a §7.2 budget, not a §7.1 G1 threshold | Indicative, not a pass |
| Android background playback without Flutter | WP1.4 (a)–(d) | **Pass**: (a)–(d) on a Xiaomi 25053RT47C (Android 17, HyperOS 4), see section 4. HyperOS swipe-away force-stops the app (risk 8) | Pass |
| One native library, both bindings (V-01) | Works | **Pass**: one `.so`; Dart and Kotlin both see the same engine instance in the same pid (twice, two builds) | Pass |

Memory levers for the §4/P1 optimization round: renderer choice, image cache cap, `cacheWidth`, Dart heap flags, malloc
arenas. Only the EGL vendor, `MALLOC_ARENA_MAX` (section 2) and Skia (section 3) were tried, in manual runs. The best combination
so far, Skia with Mesa-only EGL, is 164.7 MB idle: still above ~120 MB. Run-to-run noise of the Flutter idle figure on the main machine is about ±30 MB (manual
250.1 MB vs scripted 223.7 MB).

## 3. WP1.3 Linux Desktop Integration Checks (main machine)

Run on 2026-12-12 on the main machine (CachyOS, umbriel Wayland compositor with the noctalia shell, fcitx5 with the
Lotus Vietnamese engine), on a synthetic library (`gen_library.py`, 60 albums). Input was injected through a
`/dev/uinput` pointer and keyboard (the compositor treats them as real devices); results were read from the window
list (`umbriel windows`), `playerctl`, D-Bus and `grim` screenshots of the probe panel. The probe panel opens with the
flask button in the app bar.

| Check | How (spike) | Result |
|---|---|---|
| Borderless window with custom drag and resize (Wayland; X11 if available) | `AZUROSE_SPIKE_BORDERLESS=1`, floating window | **Pass, Wayland and X11 through Xwayland (`GDK_BACKEND=x11`; no native X11 session tested).** Dragging the title area by (−100, +75) moved the window by (−97, +74). The 6 px edges resize: right edge +200 → width 1280 → 1480; bottom-right corner −100/−49 → 1380 × 671; left edge +75 → x +75, width −75. Double-click on the title maximizes (1900 × 1026) and restores. Maximize, restore, minimize (window shows as minimized, restored by the compositor) and close (process exits) buttons work. X11: drag, right-edge resize and double-click maximize work the same | Pass |
| Fractional scaling 125 % and 150 %, crisp text and icons | `wlr-randr --output eDP-1 --scale 1.25 / 1.5`, output screenshots | **Pass.** Layout scales correctly and text stays sharp at both scales (judged by eye on zoomed crops of one output; icons and borders not zoomed). GTK3 has no `wp_fractional_scale`, so the compositor presumably downsamples a 2× buffer: more GPU memory at fractional scales; not measured | Pass |
| Vietnamese IME (fcitx5 and/or ibus) | Telex keystrokes into the search field with fcitx5 + Lotus active | **Pass (fcitx5).** `Tieesng Vieejt` → "Tiếng Việt"; while typing `ddaay` the field shows the underlined preedit and the panel reports `composing: đây`. ibus is not installed on this machine, not tested | Pass |
| Drag-and-drop of audio files onto the window | A GTK3 drag source offering two `file://` URIs, dragged onto the probe panel | **Pass.** The panel lists both local paths (`desktop_drop` 0.9.2). A real file manager (which may offer other MIME types) was not tried | Pass |
| File and folder chooser through the XDG portal | "Open files (XDG portal)" | **Files: pass.** The portal opens the desktop's chooser (noctalia `luciole`) titled "Add Music Files" with the "Audio Files" filter; picking a file returns its path to Dart. **Folder chooser: not implemented in the spike, not tested**; it is the same `ashpd` portal with `directory(true)`, which the iced app already uses. P4/P5 check it | Pass (files) |
| MPRIS and tray alongside the GTK main loop | `playerctl`, injected media keys, `org.kde.StatusNotifierItem.Activate` | **Pass.** Player `azurose`: status, metadata (title, artist, album, length, `file://` art URL), next, previous and play-pause work. The media keys (`XF86AudioPlay` / `XF86AudioNext`, routed by the shell to MPRIS) toggle playback and skip. The tray item is registered with the watcher and shown in the panel; `Activate` hides and shows the window. Spike gaps, not platform problems: MPRIS `Play` and `Pause` both toggle, and `Position` is not published (always 0); the tray "Exit" menu item was not exercised (risk 9). Geometry, D-Bus and `playerctl` results were observed in the session; only the screenshots and app logs were kept | Pass |
| Impeller vs Skia renderer | `AZUROSE_SPIKE_SKIA=1` (`fl_dart_project_set_enable_impeller(project, FALSE)` in the runner) | **Skia is still selectable in 3.50.3.** Idle PSS on the real library (60 s medians): Impeller 221.4 MB, Skia 205.6 / 204.9 MB (−16 MB); with Mesa-only EGL: Impeller 181.3 MB, Skia **164.7 MB** (1.72× iced's 95.7 MB). Skia renders the grid correctly (screenshot). Scrolling 1,000 covers, 2 runs each: Impeller p95 1.70 / 1.94 ms, Skia p95 1.42 / 1.35 ms, no frame over 16 ms. Playing under Skia (no per-frame ticker): CPU 1.96 % median, PSS 230.4 MB (default EGL) | Info |

## 4. WP1.4 Android Proof

| Test | Result |
|---|---|
| (a) Activity killed while playing → playback continues | **Pass.** Back on the root Activity finishes it (no history record left); the same pid keeps playing, the session stays PLAYING and its position keeps advancing. Note: `am kill` cannot kill the process while the foreground service runs (correct), HyperOS ignores "Don't keep activities", and swiping the task away in recents force-stops the whole package (risk 8) |
| (b) Headset/Bluetooth next → Kotlin → Rust → ExoPlayer | **Pass.** `cmd media_session dispatch next` → `session command -> Rust: next` → `act next` → `Rust -> load …`, both with the UI open and with the Activity destroyed |
| (c) Reopen → Flutter re-attaches with the correct state | **Pass.** After a `next` with no UI, reopening re-attaches Dart to the same engine instance and pid, and the UI shows the engine's seq 5, track 1/3, Playing |
| (d) One engine instance | **Pass** (now on two phones) |

Proof APK: 17.4 MB (16.6 MiB) release (arm64 only), cold start 988 ms on the Xiaomi 2201117TG and 406 ms on the 25053RT47C (single runs; the 5-run median on the 25053RT47C is 210 ms, risk 3)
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
6. **Async frb calls cost up to about 1.4 ms per hop** (slow laptop; on the main machine 11 µs – 1.16 ms p50 depending on the run), versus microseconds for sync calls. That is
   fine for transport commands; P4 should avoid chatty async calls on hot paths until this is measured under a
   realistic load (P4 bridge design, §8).
7. The frb template lockfile pins old crates (`syn` 2.0.39), which breaks uniffi 0.32's macros. A plain
   `cargo update` fixes it; P4 starts from a fresh lockfile.
8. **HyperOS swipe-away force-stops the package.** On the 25053RT47C the launcher's `SwipeUpClean` runs a
   force-stop when the task is swiped out of recents, which also kills the foreground media service. No app
   architecture survives that (the Compose app should be exposed the same way; not tested here); users avoid it by locking the app in
   recents. It is an OEM behaviour, not a WP1.4 failure, but P5 should document it for users.
9. **Spike MPRIS shortcuts P4 must not copy.** `Play` and `Pause` map to a toggle and `Position` is never published.
   P4's MPRIS must make `Play` / `Pause` idempotent, publish `Position` and emit `Seeked`.

## 6. Owner Steps on the Main Machine

Linux (one script; it never writes to `~/.azurose` and deletes its library copies at the end). Historical: the script
and the branch are gone; run it from commit `11d1058`:

```sh
git switch spike/flutter                 # or a worktree of it
export PATH=~/develop/flutter/bin:$PATH  # Flutter 3.50.3; also cmake, ninja, clang, gtk3, mpv
spike/tools/p1-measure.sh                # asks you to press play / open fullscreen in iced
                                         # (--iced-auto drives iced via AZUROSE_SHOT instead)
```

It builds iced 1.0.0 with the `first_frame` patch and the Flutter spike, then for each app runs 3 cold starts
(caches dropped when `sudo -n` allows), 60 s idle, 60 s playing and (iced) 60 s fullscreen, plus the Flutter
scroll, ping, seek and fail checks. With `--iced-auto` iced also gets a 15 s playing sample after the harness
screenshot (`iced-playing-aftershot`). Results go to `/tmp/azurose-p1-<timestamp>/summary.md`.

**Done on 2026-12-12** with `--iced-auto` (numbers in section 2). The first run restored the owner's Artists view and
played an Opus track; the iced part was re-run with `--iced-auto --only iced`, which forces the album grid and the
same FLAC track Flutter plays (screenshots confirm the album grid, playback and Now Playing). Caches were not
dropped. The 1,000-cover scroll was run separately on a `gen_library.py` library.

Then by hand:

1. ~~WP1.3~~ done on 2026-12-12 (section 3). Original steps: run the spike on a scratch copy (`D=$(mktemp -d); cp -r ~/.azurose/. "$D"/`), once normally and once
   with `AZUROSE_SPIKE_BORDERLESS=1`, and walk through section 3. Delete `$D` afterwards.
2. ~~WP1.4 (a)–(c)~~ done on 2026-12-11 (section 4).
3. ~~Android Compose 1.0.1 baseline~~ done on 2026-12-11 (risk 3). Proposal (owner to confirm): the Flutter Android comparison waits for a real
   Flutter Android UI (P5).

## 7. Gate G1 Decision

**Go** (owner, 2026-12-12), without the optimization round. The owner accepts the Linux memory trade-off (Flutter idle
PSS 2.34× iced, best tried combination 1.72×, all above ~120 MB) and will optimize performance later. Carried
forward:

- Desktop memory budgets (§7.1 idle ≤ ~120 MB and ≤ 1.3× iced) are relaxed by G1; the new numbers are the owner's to
  set. Untried levers: image cache cap, Dart heap flags, lazy engine init, Skia + Mesa-only EGL (164.7 MB).
- EQ / volume latency: not measured in P1, measured in P4 with the real engine.
- Flutter vs Compose on Android: compared again with a real Flutter Android UI in P5 (the probe here is indicative).
- Spike gaps for later phases: folder chooser through the portal (P4/P5), MPRIS `Play`/`Pause`/`Position` (risk 9,
  P4), no per-frame progress repaint (P5, §7.2 CPU budget), Cargokit toolchain pin (risk 5, P4), unwinder and
  `LC_NUMERIC` fixes (risks 1–2, P4).

