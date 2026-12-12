# Azurose Flutter spike (P1, WP1.2)

Throwaway feasibility app for gate G1 (`docs/FLUTTER_MIGRATION_PLAN.md` §4/P1). It is deleted after the gate;
only the learnings (and `tools/perf/`) are kept.

- Flutter 3.50.3 (Dart 3.14.3), `material_ui` 1.13.0, flutter_rust_bridge 2.13.0 (cargokit).
- `rust/` links the existing `crates/azurose-core` and `crates/azurose-audio` unmodified (own Cargo workspace, so
  the root workspace is untouched).
- UI: album grid paged from Rust (`albums_page`), covers via `Image.file(cacheWidth:)`, image cache capped at 48 MB,
  now-playing bar (play album, pause, prev/next, seek, volume, PEQ preset toggle), 250 ms position ticks with
  per-frame Dart interpolation. Expressive `StyleVariant` on every button theme that has it; the bar uses
  `Springs.expressiveDefaultSpatial`.

## Run

```sh
python3 spike/tools/gen_library.py --out /tmp/azurose-spike      # synthetic 1,000-album library (needs ffmpeg)
cd spike/azurose_spike
flutter build linux --release --tree-shake-icons --split-debug-info=build/symbols
AZUROSE_APPDIR=/tmp/azurose-spike build/linux/x64/release/bundle/azurose_spike
```

A real library works too: point `AZUROSE_APPDIR` at a **copy** of `~/.azurose`. The spike refuses to start
without `AZUROSE_APPDIR` or with a path that overlaps `~/.azurose`. For the full gate run use
`spike/tools/p1-measure.sh` (see `docs/P1_REPORT.md` §6).

Measurement switches (all need `AZUROSE_PERF_LOG=<file>`; see `lib/perf.dart`):

| Variable | Effect |
|---|---|
| `AZUROSE_PERF_LOG` | Appends `first_frame <epoch_ns>` (read by `tools/perf/linux-measure.sh`), `ping`, `frames`, `seek` lines |
| `AZUROSE_SPIKE_SCROLL=1` | Scripted scroll top → bottom → top over the whole grid, records build+raster per frame |
| `AZUROSE_SPIKE_SEEK=<file>` | 50 timed seeks on `<file>` (`AZUROSE_SPIKE_AO` picks the mpv `ao`) |
| `AZUROSE_SPIKE_PLAY=1` | Starts album 0, for the "playing" memory sample  (scripted checks run only when `AZUROSE_PERF_LOG` is set) |
| `AZUROSE_SPIKE_NO_TICKER=1` | No per-frame progress interpolation; the bar moves on the 250 ms position ticks only (CPU experiment) |
| `AZUROSE_SPIKE_FAIL=1` | Returns a Rust error and a Rust panic; both must arrive in Dart as exceptions |
| `AZUROSE_SPIKE_EXIT=1` | Exits when the scripted checks are done |
| `AZUROSE_SPIKE_BORDERLESS=1` | No GTK decorations; the app draws the title bar and resize edges (WP1.3) |
| `AZUROSE_SPIKE_SKIA=1` | Skia instead of Impeller (`fl_dart_project_set_enable_impeller(FALSE)` in the runner) |

The flask button in the app bar opens the WP1.3 probe panel (IME field, portal chooser, drop target, MPRIS/tray
status).

## Findings

See `docs/P1_REPORT.md` §5. In short: the runner sets `LC_NUMERIC=C` after GTK startup (libmpv needs it), and
`libgcc_s` must be the runner's first DT_NEEDED or every Rust panic and backtrace segfaults the app.
