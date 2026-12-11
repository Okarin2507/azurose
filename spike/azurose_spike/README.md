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

A real library works too: point `AZUROSE_APPDIR` at a **copy** of `~/.azurose` (never the original).

Measurement switches (all need `AZUROSE_PERF_LOG=<file>`; see `lib/perf.dart`):

| Variable | Effect |
|---|---|
| `AZUROSE_PERF_LOG` | Appends `first_frame <epoch_ns>` (read by `tools/perf/linux-measure.sh`), `ping`, `frames`, `seek` lines |
| `AZUROSE_SPIKE_SCROLL=1` | Scripted scroll top → bottom → top over the whole grid, records build+raster per frame |
| `AZUROSE_SPIKE_SEEK=<file>` | 50 timed seeks on `<file>` (`AZUROSE_SPIKE_AO` picks the mpv `ao`) |
| `AZUROSE_SPIKE_PLAY=1` | Starts album 0, for the "playing" memory sample |
| `AZUROSE_SPIKE_FAIL=1` | Returns a Rust error and a Rust panic; both must arrive in Dart as exceptions |
| `AZUROSE_SPIKE_EXIT=1` | Exits when the scripted checks are done |

## Findings so far (for `docs/P1_REPORT.md`)

1. **libmpv needs `LC_NUMERIC=C`.** GTK sets the locale from the environment; with a non-C `LC_NUMERIC` the
   process segfaults when mpv starts. `force_c_numeric_locale()` in `rust/src/api/player.rs` fixes it. The iced app
   never hit this because a pure Rust binary keeps the C locale.
2. **Unwinder clash.** `libflutter_linux_gtk.so` exports LLVM libunwind's `_Unwind_*` symbols and is a DT_NEEDED
   before `libgcc_s`, so a Rust panic **or any `anyhow` error that captures a backtrace** unwinds through the wrong
   unwinder and segfaults. A LuaJIT error inside libmpv crashes the same way. Fix: make `libgcc_s` the first
   DT_NEEDED of the runner (`linux/runner/CMakeLists.txt`); `AZUROSE_SPIKE_FAIL=1` verifies it (errors arrive as
   `AnyhowException` and `PanicException`). Mpv's built-in Lua scripts must stay disabled.
3. **Dart → Rust hop:** sync `ping` p50 ≈ 1 µs, p95 ≈ 4 µs.
4. **Seek** (command → `time-pos` advancing past the target, libmpv, real PipeWire output): p50 ≈ 50 ms, quantized by
   mpv's ~50 ms `time-pos` update cadence, so the true restart is ≤ 50 ms. Same engine as iced, so no regression.
