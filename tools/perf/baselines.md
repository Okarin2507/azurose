# Performance Baselines (WP1.1)

Template for the frozen-app baselines that the Flutter spike is measured against
(WP1.5, gate G1 thresholds in `docs/FLUTTER_MIGRATION_PLAN.md` §7.1/§7.2,
procedures in Appendix D).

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
| Date | TBD (measure on the owner's main machine) |
| Machine (CPU, GPU, RAM) | TBD (measure on the owner's main machine) |
| OS / distro | TBD (measure on the owner's main machine) |
| Kernel (`uname -r`) | TBD (measure on the owner's main machine) |
| Session type (Wayland / X11) | TBD (measure on the owner's main machine) |
| Library track count (and album count) | TBD (measure on the owner's main machine) |
| Audio setup (format, sample rate, output, EQ) | TBD (measure on the owner's main machine) |
| Window size / scaling | TBD (measure on the owner's main machine) |
| Binary measured (path and version) | TBD (measure on the owner's main machine) |
| Exact commands used | TBD (measure on the owner's main machine) |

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
fullscreen = full-screen player open.

| Metric | Value |
|---|---|
| PSS, idle (median) | TBD (measure on the owner's main machine) |
| PSS, playing FLAC (median) | TBD (measure on the owner's main machine) |
| PSS, fullscreen player (median) | TBD (measure on the owner's main machine) |
| RSS, idle (median) | TBD (measure on the owner's main machine) |
| RSS, playing FLAC (median) | TBD (measure on the owner's main machine) |
| RSS, fullscreen player (median) | TBD (measure on the owner's main machine) |
| Anonymous memory, idle (median) | TBD (measure on the owner's main machine) |
| Anonymous memory, playing FLAC (median) | TBD (measure on the owner's main machine) |
| Anonymous memory, fullscreen player (median) | TBD (measure on the owner's main machine) |
| CPU, idle (median, % of one core) | TBD (measure on the owner's main machine) |
| CPU, idle (p95, % of one core) | TBD (measure on the owner's main machine) |
| CPU, playing FLAC (median, % of one core) | TBD (measure on the owner's main machine) |
| CPU, playing FLAC (p95, % of one core) | TBD (measure on the owner's main machine) |
| Threads, idle (max) | TBD (measure on the owner's main machine) |
| Threads, playing FLAC (max) | TBD (measure on the owner's main machine) |
| Threads, fullscreen player (max) | TBD (measure on the owner's main machine) |
| Cold start, exec -> first frame (cold / warm start) | TBD (measure on the owner's main machine) |
| Release binary size | TBD (measure on the owner's main machine) |
| Package size (`.tar.gz`) | TBD (measure on the owner's main machine) |
| Package size (`.deb`) | TBD (measure on the owner's main machine) |
| Package size (`.rpm`) | TBD (measure on the owner's main machine) |
| Package size (`.pkg.tar.zst`) | TBD (measure on the owner's main machine) |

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
