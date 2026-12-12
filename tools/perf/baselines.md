# Performance Baselines (WP1.1)

Baselines of the frozen apps (iced 1.0.0, Compose 1.0.1), measured in P1 (WP1.1) and used for gate G1 and the §7.2
budgets (`docs/FLUTTER_MIGRATION_PLAN.md`, procedures in Appendix D). Results of the comparison: `docs/P1_REPORT.md`.

Fill every value from a run of `tools/perf/linux-measure.sh` /
`tools/perf/android-measure.sh` on the owner's main machine and phone, with
the same library for both apps. Do not copy numbers from elsewhere (e.g. the
README session) into this file — every cell starts as
`TBD (measure on the owner's main machine)` and is replaced only by a fresh
measurement. Wherever the Linux app is launched by the script, use a scratch
`AZUROSE_APPDIR`; never measure against (or touch) `~/.azurose`.

## Measurement context

### Linux (iced 1.0.0)

| Field | Value |
|---|---|
| Date | 2026-12-12 |
| Machine (CPU, GPU, RAM) | Intel Core i5-12500H, Intel Iris Xe (iced renders with Vulkan on it) + NVIDIA RTX 4050 Laptop, 16 GB |
| OS / distro | CachyOS |
| Kernel (`uname -r`) | 7.3.8-1-cachyos |
| Session type (Wayland / X11) | Wayland |
| Library track count (and album count) | 983 tracks, 105 albums (copy of the owner's library without the YouTube Music auth files) |
| Audio setup (format, sample rate, output, EQ) | PipeWire 1.6.12 (PulseAudio API), analog stereo, shared output; EQ off; playing = Ado – AiAiA, FLAC 44.1 kHz / 16-bit (first track of the first album in `library.json`, the same track the Flutter spike plays) |
| Window size / scaling | the app's restored window size, 100 % scaling; album grid (LibraryView forced to `albums` in the copy) |
| Binary measured (path and version) | iced 1.0.0 (`legacy-desktop-1.0.0`) + `tools/perf/iced-first-frame.patch`, release build |
| Exact commands used | `spike/tools/p1-measure.sh --iced-auto --only iced --library <copy>` (spike commit `11d1058`, deleted at G1) (3 cold starts, 60 s idle, 60 s playing, 60 s Now Playing; caches not dropped) |

### Android (Compose 1.0.1)

| Field | Value |
|---|---|
| Date | 2026-12-11 |
| Phone (model, SoC, RAM) | Xiaomi 25053RT47C, Snapdragon SM8735, 12 GB (MemTotal 11.0 GiB) |
| Android version / API level | Android 17 (API 37), HyperOS 4.0; the owner's reference phone for P1+ Android measurements |
| Package / applicationId | `dev.okarin.azurose` |
| Launcher activity (component) | `dev.okarin.azurose/.MainActivity` |
| Library track count (and album count) | 982 tracks, 104 albums (the owner's phone library) |
| APK measured (path and version) | the installed release `base.apk` (pulled with `adb pull`), versionName 1.0.1, versionCode 172 |
| Exact commands used | `tools/perf/android-measure.sh --pkg dev.okarin.azurose --runs 5 --apk base.apk`; playing: `--runs 1 --playing` with the queue resumed from the mini-player Play button (state checked as PLAYING in `dumpsys media_session`) |

## (a) iced 1.0.0 release binary on Linux

Method: `linux-measure.sh`, 60 s per state, 1 sample/s from
`/proc/<pid>/smaps_rollup`; CPU % of one core from `utime+stime` deltas.
Idle = album grid after startup; playing = a local FLAC track;
fullscreen = full-screen player open (iced: the Now Playing tab). "MB" = MiB (kB / 1024).

| Metric | Value |
|---|---|
| PSS, idle (median) | 95.70 MB (97998 kB) |
| PSS, playing FLAC (median) | 110.05 MB (112694 kB) |
| PSS, fullscreen player (median) | ≈ 110 MB clean: measured 118.25 MB (121090 kB) on the Now Playing tab, which includes ~8 MB left by the harness screenshot (playing on the grid after the screenshot: 118.21 MB; before it: 110.05 MB) |
| RSS, idle (median) | 105.36 MB (107884 kB) |
| RSS, playing FLAC (median) | 120.79 MB (123692 kB) |
| RSS, fullscreen player (median) | 128.99 MB (132084 kB) |
| Anonymous memory, idle (median) | 35.98 MB (36840 kB) |
| Anonymous memory, playing FLAC (median) | 40.04 MB (41000 kB) |
| Anonymous memory, fullscreen player (median) | 48.23 MB (49392 kB) |
| CPU, idle (median, % of one core) | 0.00 % |
| CPU, idle (p95, % of one core) | 0.99 % |
| CPU, playing FLAC (median, % of one core) | 1.98 % |
| CPU, playing FLAC (p95, % of one core) | 2.97 % |
| Threads, idle (max) | 22 |
| Threads, playing FLAC (max) | 27 |
| Threads, fullscreen player (max) | 26 |
| Cold start, exec -> first frame (cold / warm start) | 844 ms first run / 139 ms median of 3 (139–844); page cache not dropped |
| Release binary size | 25 MB |
| Package size (`.tar.gz`) | not measured in P1 (packages were not built) |
| Package size (`.deb`) | not measured in P1 (packages were not built) |
| Package size (`.rpm`) | not measured in P1 (packages were not built) |
| Package size (`.pkg.tar.zst`) | not measured in P1 (packages were not built) |

## (b) Compose 1.0.1 release APK on Android

Method: `android-measure.sh` — `am force-stop` + `am start -W` TotalTime
(or WaitTime where newer Android prints that; the script labels which) for
cold start; `dumpsys meminfo <pkg>` TOTAL PSS 10 s after start (idle), and
again with playback started manually (`--playing`) for the playing sample.
Measure with the device awake and unlocked.

| Metric | Value |
|---|---|
| Cold start, run 1 (TotalTime) | 185 ms |
| Cold start, run 2 (TotalTime) | 175 ms |
| Cold start, run 3 (TotalTime) | 185 ms |
| Cold start, run 4 (TotalTime) | 180 ms |
| Cold start, run 5 (TotalTime) | 154 ms |
| Cold start, median | 180 ms |
| Cold start, min | 154 ms |
| Total PSS, idle (`dumpsys meminfo`) | 111.51 MiB (114183 kB) |
| Total PSS, playing (`dumpsys meminfo`) | 113.67 MiB (116396 kB) |
| APK size | 12.02 MiB (12607714 bytes) |
| APK native libs, `arm64-v8a` | 6.71 MiB (7035232 bytes, 3 .so files) |

Delete ABI rows that the APK does not contain, and add one row per ABI it
does contain.

## Canonical commands

Record the exact commands actually used in the context tables above. The
canonical procedure (Appendix D) they should follow is:

```sh
# Linux: never point AZUROSE_APPDIR at ~/.azurose itself. Work on a copy
# in a fresh mktemp directory instead (the copy may contain YouTube Music
# auth files, so delete it afterwards with the `rm -rf "$D"` below):
D=$(mktemp -d) && cp -r ~/.azurose/. "$D"/

# Linux, idle (script launches the app; --keep-running leaves it running
# afterwards so the --pid samples below can measure the same process --
# by default the script terminates the app when sampling finishes):
AZUROSE_APPDIR="$D" \
  tools/perf/linux-measure.sh --cmd '/path/to/azurose-1.0.0' \
  --label iced-1.0.0-idle --duration 60 --out iced-idle.csv --keep-running

# Linux, playing FLAC and fullscreen (app already running; note its pid):
tools/perf/linux-measure.sh --pid <pid> --label iced-1.0.0-playing \
  --duration 60 --out iced-playing.csv
tools/perf/linux-measure.sh --pid <pid> --label iced-1.0.0-fullscreen \
  --duration 60 --out iced-fullscreen.csv

# Linux, cold start (only with an app that writes AZUROSE_PERF_LOG; stop
# the still-running app above first):
AZUROSE_APPDIR="$D" AZUROSE_PERF_LOG=/tmp/azurose-perf.log \
  tools/perf/linux-measure.sh --cmd '/path/to/azurose-1.0.0' \
  --label iced-1.0.0-coldstart --duration 60 --drop-caches

# Delete the scratch copy (it may contain YouTube Music auth files):
rm -rf "$D"

# Android, idle + cold start:
tools/perf/android-measure.sh --pkg <package> --runs 5 \
  --apk /path/to/app-release.apk

# Android, playing (start playback on the phone when prompted):
tools/perf/android-measure.sh --pkg <package> --runs 1 --playing \
  --apk /path/to/app-release.apk
```
