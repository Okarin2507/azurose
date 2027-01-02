# Performance Measurement Tools

Scripts for the §7 performance budgets (`docs/FLUTTER_MIGRATION_PLAN.md` §7), the WP1.1 baselines
and the WP1.5 spike measurements. Results go in [`baselines.md`](baselines.md). WP4.6 runs the
Linux measurement in CI (`.github/workflows/flutter.yml`, job `perf`) and compares it with
[`budgets.json`](budgets.json).

Requirements: `bash`, `awk`, `sort`, `getconf` (Linux script), `python3` + `ffmpeg` for
`gen_library.py`, `xvfb` + `xauth` + `xdotool` for the CI-style Xvfb run, optionally `gamescope`
for local GPU measurements on a private headless display (Android script: `adb`, and `unzip` for
per-ABI APK sizes).

## Linux: `linux-measure.sh`

```sh
# Launch-and-measure (needs a scratch app dir; never touches ~/.azurose):
AZUROSE_APPDIR=/tmp/azurose-perf-scratch \
  tools/perf/linux-measure.sh --cmd '/path/to/app' \
  --label idle --duration 60 --out idle.csv

# Measure an already-running process (e.g. while playing / fullscreen):
tools/perf/linux-measure.sh --pid <pid> --duration 60 --out playing.csv

# Local GPU measurement on a private 1920x1080 headless display (gamescope; no window on the
# owner's desktop). Samples the app, not gamescope, and uses the app's first_frame line:
AZUROSE_APPDIR=/tmp/azurose-perf-scratch \
  tools/perf/linux-measure.sh --headless --cmd '/path/to/bundle/azurose' \
  --label idle --duration 60 --summary idle.summary --out idle.csv

# Flutter app under Xvfb (CI path): startup = exec -> the visible window (Flutter shows it in
# its first-frame callback), plus a machine-readable summary:
unset WAYLAND_DISPLAY; export GDK_BACKEND=x11 LC_NUMERIC=C LIBGL_ALWAYS_SOFTWARE=1
AZUROSE_APPDIR=/tmp/azurose-perf-scratch \
  xvfb-run -a -s "-screen 0 1440x900x24" \
  tools/perf/linux-measure.sh --cmd '/path/to/bundle/azurose' --first-window Azurose \
  --label idle --duration 30 --summary idle.summary --out idle.csv
```

- Samples every 1 s: PSS, RSS, Anonymous (kB) from `/proc/<pid>/smaps_rollup`, CPU % of one core
  from `utime+stime` deltas in `/proc/<pid>/stat`, thread count from `/proc/<pid>/status`.
- Writes per-sample CSV (`t_s,pss_kb,rss_kb,anon_kb,cpu_pct,threads`) and prints a summary: median
  PSS/RSS/anon in MB, median and p95 CPU %, max threads. Child processes are not summed; a
  warning is printed if the pid has children.
- `--cmd` launches the command via `bash -c`. The app's stdout/stderr go to `<csv>.app.log` next
  to the CSV, not the script's streams, so pipelines are not held open by the app. The app is
  terminated when sampling finishes (SIGTERM, up to 5 s, then SIGKILL; printed in the output);
  `--keep-running` leaves it running (Ctrl-C stops it either way). It refuses to run without a
  scratch `AZUROSE_APPDIR` and refuses `~/.azurose`.
- Cold start, app-log method: with `AZUROSE_PERF_LOG=<file>` the script waits up to 30 s for a new
  `first_frame <epoch_ns>` line and reports exec -> first-frame in ms. The Flutter app writes the
  line when the album grid is first painted (`core/util/perf_log.dart`); `--headless` sets the
  variable automatically when it is unset. In the gamescope path the launcher records the app's
  exec timestamp just before `exec`, so cold start is `exec(app) -> first_frame` and does not
  include gamescope/Xwayland startup; `--headless-backend xvfb` measures the same span.
- Cold start, X11 method: `--first-window NAME` polls `xdotool search --onlyvisible --name NAME`
  every 50 ms for up to 30 s and reports exec -> visible window. The Flutter Linux runner shows
  its window in the first-frame callback, so this is the first-frame point. Needs `DISPLAY`.
  `--headless` ignores it: the nested display is not exported, and the app log is used instead.
- `--summary FILE` writes the `key=value` lines that `check_budgets.py` reads: `label`, `pid`,
  `comm`, `start_kind`, `duration_s`, `samples`, `pss_median_kb`, `rss_median_kb`,
  `anon_median_kb`, `cpu_median_pct`, `cpu_p95_pct`, `threads_max`, and `cold_start_ms` with
  `cold_start_source` (`app-log` or `x11-window`) when startup was measured.
- `--drop-caches` (with `--cmd`) tries to drop page caches first
  (`sudo -n tee /proc/sys/vm/drop_caches`); if that fails it continues and labels the result
  "warm start".
- `--headless` applies the private session itself: a D-Bus daemon without service activation, a
  private `XDG_RUNTIME_DIR` (removed by the trap), the silent backend by default and a private
  Xvfb/gamescope cleaned up on exit. After a run `pgrep -a Xvfb`,
  `pgrep -a gamescope` and `pgrep -x azurose` must be empty. Set `HEADLESS_AUDIO=1` before the
  run for a real-audio measurement: it keeps the private bus/runtime but points
  `PIPEWIRE_REMOTE`/`PULSE_SERVER` at the owner's real sockets. Without it, no audio node is
  created.
- `gen_library.py --multilingual` generates the synthetic Vietnamese/Thai/Japanese/Korean/
  Chinese/Arabic/Hebrew plus long-Latin seed used by the `AZUROSE_SHOT` font check; the stable
  Spike names remain the perf default.

## Budgets: `check_budgets.py`

```sh
tools/perf/check_budgets.py --summary idle.summary
tools/perf/check_budgets.py --platform windows --summary win-idle.summary
tools/perf/check_budgets.py --summary idle.summary --github-summary "$GITHUB_STEP_SUMMARY"
tools/perf/check_budgets.py --self-test
```

[`budgets.json`](budgets.json) is the single place for the numbers and names its §7 source:

| Metric | Budget | Note |
|---|---|---|
| PSS idle | < 270 MB | D-23: hard ceiling < 3 × iced; optimise as far as practical. Checked on the owner's GPU session; report-only in CI |
| PSS playing FLAC | < 327 MB | D-23; measured by hand on the owner's GPU session |
| PSS fullscreen | < 441 MB | D-23; measured by hand on the owner's GPU session (fullscreen player lands in WP5.3) |
| CPU idle | < 1 % of one core | §7.2, median |
| CPU playing FLAC | ≤ 2 % of one core | §7.2, measured by hand on the owner's machine; CI has no audio device |
| Cold start | ≤ 639 ms | §7.2: iced baseline + 0.5 s. Iced warm-start median 139 ms (`baselines.md`) + 500 ms; a product budget for the owner's GPU session |

The checker fails a metric when it exceeds its budget by more than 10 % (the tolerance is in the
JSON). It prints a Markdown table, appends it to `--github-summary` when given, and exits 1 on a
failure. A budgeted metric missing from the summary is a failure; a metric without a CI
measurement (CPU playing) is reported as such and does not fail. An empty or renamed `linux`
section fails instead of passing with no metrics checked, and `--self-test` covers the pass, fail,
missing-metric, advisory and empty-metrics results (the CI `structure` job runs it).

The cold-start budget is `ci_enforced: false`: §7.2 defines it for the owner's GPU session, while
this job runs Xvfb with llvmpipe (about 2.9 s locally vs the 639 ms budget). The summary still
shows the comparison; it does not gate. **It stays report-only in CI**: D-23 relaxed CI timing, so there is
no CI cold-start ceiling, and the P4 exit's cold start is measured on the owner's GPU session, not
here. Idle PSS is report-only for the same reason: llvmpipe inflates it (313–364 MB locally for a
build that the GPU session measures far lower), so the D-23 ceiling is checked on the owner's GPU
session. CPU idle stays enforced.

The CI job generates a fixed 200-album / 3-track synthetic seed library with
`gen_library.py`, measures the release bundle for 30 s under Xvfb with
`LIBGL_ALWAYS_SOFTWARE=1`, and uploads the CSV, app log and summary as the
`azurose-linux-perf` artifact (7 days). CI numbers on a shared runner are for regressions, not a
replacement for the owner's baseline runs.

## Windows: `windows-measure.ps1`

```powershell
# Launch-and-measure (needs a scratch AZUROSE_APPDIR; never touches %APPDATA%\Azurose or %USERPROFILE%\.azurose):
$env:AZUROSE_APPDIR = "$env:TEMP\azurose-perf-scratch"
pwsh -File tools\perf\windows-measure.ps1 `
  -Command app\build\windows\x64\runner\Release\azurose.exe `
  -Label win-idle -Duration 60 `
  -Out win-idle.csv -Summary win-idle.summary

# Compare the summary with the §7.2 Windows budgets:
python tools\perf\check_budgets.py --platform windows --summary win-idle.summary

# Measure an already-running process (e.g. while playing FLAC / fullscreen):
pwsh -File tools\perf\windows-measure.ps1 `
  -ProcessId <pid> -Label win-playing -Duration 60 -Out win-playing.csv
```

- Works on Windows PowerShell 5.1 and PowerShell 7+ (`pwsh`), using invariant-culture formatting
  and UTF-8 without BOM + LF line endings so summaries work directly with `check_budgets.py`.
- Samples every 1 s: Private Bytes (`PrivateMemorySize64`, kB), Working Set (`WorkingSet64`, kB),
  CPU % of one core (`TotalProcessorTime` deltas over monotonic wall time; first sample `0.00`
  excluded from median/p95), and thread count (`Threads.Count`). Child processes (e.g. WebView2)
  are not summed; a one-time warning is printed if child processes exist.
- Writes per-sample CSV (`t_s,private_kb,working_set_kb,cpu_pct,threads`) and prints median
  Private Bytes / Working Set, median and p95 CPU %, and max threads.
- `-Command` refuses to launch without a scratch `AZUROSE_APPDIR` or when it overlaps
  `%APPDATA%\Azurose` or `%USERPROFILE%\.azurose`. App stdout/stderr go to `<Out>.app.log` and
  `<Out>.app.err.log`, and the launched app is closed cleanly (`CloseMainWindow`, 5 s wait, then
  `Kill`) at the end of sampling (or on Ctrl-C) unless `-KeepRunning` is passed.
- Startup: in `-Command` mode, `AZUROSE_PERF_LOG` defaults to `<Out>.first-frame.log` (when unset
  and `-WaitFirstWindow` is not passed) and waits up to `-StartupTimeout` (default 30 s) for
  `first_frame <epoch_ns>` written by `core/util/perf_log.dart` (`cold_start_source=app-log`).
  `-WaitFirstWindow` polls `MainWindowHandle != 0` (`cold_start_source=win32-window`) when
  `AZUROSE_PERF_LOG` is unset.
- Windows budgets in [`budgets.json`](budgets.json) (`"windows"` section) mirror the §7.2 / D-23
  Linux ceilings (`< 270 / 327 / 441 MB` Private Bytes idle / playing / fullscreen, `639 ms` cold
  start, `< 1 %` idle CPU, `<= 2 %` playing CPU) until refined from the owner's first WinBoat /
  Windows hardware measurement; Working Set is reported as informational.

## Android: `android-measure.sh`

```sh
tools/perf/android-measure.sh --pkg dev.okarin.azurose --runs 5 \
  --apk /path/to/app-release.apk
# Playing sample (start playback manually when prompted):
tools/perf/android-measure.sh --pkg dev.okarin.azurose --runs 1 --playing \
  --apk /path/to/app-release.apk
```

- Cold start: N × (`am force-stop`, then `am start -W`); reports each
  TotalTime (or WaitTime where newer Android prints that instead), the
  median and the min. Without `--activity`, the launcher activity is
  resolved via `cmd package resolve-activity`.
- Memory: 10 s after the last start, TOTAL PSS from
  `dumpsys meminfo <pkg>`. When dumpsys meminfo returns nothing (observed
  on Android 16), fallbacks in order: the main process's instantaneous
  PSS from `dumpsys meminfo --oom` (`Total PSS by OOM adjustment`,
  ignoring the RSS table and secondary `pkg:process` entries); then the
  avg PSS of the main process's TOTAL line from
  `dumpsys procstats --current <pkg>`
  (`PSS min-avg-max/USS min-avg-max/RSS min-avg-max`; also tried:
  `--hours 1 <pkg>`, then unfiltered `--current`), labelled
  "procstats avg PSS (sampled by Android, not instantaneous)"; then
  `run-as`/`smaps_rollup` for debuggable builds.
- Screen state: the script wakes the device if it is dozing (non-secure
  keyguard), temporarily holds the screen on (`stay_on_while_plugged_in=7`
  and a 600 s timeout) for the whole measurement, then restores the
  original settings and puts the device back to sleep if it woke it.
  `--playing` only labels the sample; you start playback on the device
  and press Enter when ready.
- `--self-test` runs the offline parser checks (`parse_meminfo_oom`,
  `parse_procstats`) without touching a device.
- `--apk` also prints the APK size and per-ABI native library sizes
  (`unzip -l` on `lib/<abi>/*.so`).
- The last lines of output are a Markdown table ready to paste into
  `baselines.md`. The script only force-stops/starts the app — it never
  installs, uninstalls or clears data.

## Helpers kept from P1

- `gen_library.py --out DIR [--albums N] [--tracks N]`: a synthetic app dir (library.json, distinct covers, short
  FLAC tones) for scroll and memory runs; never point it at `~/.azurose`. It refuses an `--out` that resolves to
  `~/.azurose` or a path inside it.
- `iced-first-frame.patch`: applied to a worktree of the tag `legacy-desktop-1.0.0`, it makes iced log `first_frame`
  to `AZUROSE_PERF_LOG` at the same point the Flutter app does, for cold-start comparisons.
