# Performance Measurement Tools

Scripts for the WP1.1 baselines and the WP1.5 spike measurements
(`docs/FLUTTER_MIGRATION_PLAN.md` §7.1/§7.2, Appendix D). Results go in
[`baselines.md`](baselines.md).

Requirements: `bash`, `awk`, `sort`, `getconf` (Linux script); `adb`, and
`unzip` for per-ABI APK sizes (Android script).

## Linux: `linux-measure.sh`

```sh
# Launch-and-measure (needs a scratch app dir; never touches ~/.azurose):
AZUROSE_APPDIR=/tmp/azurose-perf-scratch \
  tools/perf/linux-measure.sh --cmd '/path/to/app' \
  --label idle --duration 60 --out idle.csv

# Measure an already-running process (e.g. while playing / fullscreen):
tools/perf/linux-measure.sh --pid <pid> --duration 60 --out playing.csv
```

- Samples every 1 s: PSS, RSS, Anonymous (kB) from
  `/proc/<pid>/smaps_rollup`, CPU % of one core from `utime+stime` deltas in
  `/proc/<pid>/stat`, thread count from `/proc/<pid>/status`.
- Writes per-sample CSV (`t_s,pss_kb,rss_kb,anon_kb,cpu_pct,threads`) and
  prints a summary: median PSS/RSS/anon in MB, median and p95 CPU %, max
  threads. Child processes are not summed; a warning is printed if the pid
  has children.
- `--cmd` launches the command via `bash -c`. The app's stdout/stderr go
  to `<csv>.app.log` next to the CSV (e.g. `idle.csv.app.log`), not the
  script's streams, so pipelines are not held open by the app. The app is
  terminated when sampling finishes (SIGTERM, up to 5 s, then SIGKILL;
  printed in the output); `--keep-running` leaves it running instead
  (Ctrl-C stops it either way). It refuses to run without a scratch
  `AZUROSE_APPDIR`.
- Cold start: if `AZUROSE_PERF_LOG` points to a file, the script waits up to
  30 s (after `--cmd` launch) for a new line `first_frame <epoch_ns>` in it
  and reports exec -> first-frame in ms. See the header of the script for
  the exact format the app side must write.
- `--drop-caches` (with `--cmd`) tries to drop page caches first
  (`sudo -n tee /proc/sys/vm/drop_caches`); if that fails it continues and
  labels the result "warm start".

## Android: `android-measure.sh`

```sh
tools/perf/android-measure.sh --pkg dev.okarin.azurose --runs 5 \
  --apk /path/to/app-release.apk
# Playing sample (start playback manually when prompted):
tools/perf/android-measure.sh --pkg dev.okarin.azurose --runs 1 --playing
```

- Cold start: N × (`am force-stop`, then `am start -W`); reports each
  TotalTime (or WaitTime where newer Android prints that instead), the
  median and the min. Without `--activity`, the launcher activity is
  resolved via `cmd package resolve-activity`.
- Memory: 10 s after the last start, TOTAL PSS from
  `dumpsys meminfo <pkg>`. When dumpsys meminfo returns nothing (observed
  on Android 16), fallbacks in order: the avg PSS of the main process's
  TOTAL line from `dumpsys procstats --current <pkg>`
  (`PSS min-avg-max/USS min-avg-max/RSS min-avg-max`; also tried:
  `--hours 1 <pkg>`, then unfiltered `--current`), labelled
  "procstats avg PSS (sampled by Android, not instantaneous)"; then
  `run-as`/`smaps_rollup` for debuggable builds. Keep the device awake
  and unlocked while measuring. `--playing` only labels the sample; you
  start playback on the device and press Enter when ready.
- `--apk` also prints the APK size and per-ABI native library sizes
  (`unzip -l` on `lib/<abi>/*.so`).
- The last lines of output are a Markdown table ready to paste into
  `baselines.md`. The script only force-stops/starts the app — it never
  installs, uninstalls or clears data.

## Helpers kept from P1

- `gen_library.py --out DIR [--albums N] [--tracks N]`: a synthetic app dir (library.json, distinct covers, short
  FLAC tones) for scroll and memory runs; never point it at `~/.azurose`.
- `iced-first-frame.patch`: applied to a worktree of the tag `legacy-desktop-1.0.0`, it makes iced log `first_frame`
  to `AZUROSE_PERF_LOG` at the same point the Flutter app does, for cold-start comparisons.
