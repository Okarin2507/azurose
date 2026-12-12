# ADR 0003 — ReplayGain Scanning In Process with `r128` (O-03)

- **Status:** Accepted by the owner on 2026-12-11 (plan §5.3, O-03). Recorded as an ADR in WP2.2. The comparison
  tolerances below are proposed and need the owner's approval together with ADR 0001.
- **Date:** 2026-12-12
- **Phase:** P2 (WP2.7)
- **Related:** ADR 0001; WP2.7; `README.md` (ReplayGain row, Linux optional tools); `packaging/linux/PKGBUILD`

## Context

Both 1.x apps scan ReplayGain 2.0 loudness and write the tags, in different ways:

- **Desktop (iced 1.0.0):** `crates/azurose-core/src/replaygain.rs` (1,238 lines) plans batches and runs the external
  [`rsgain`](https://github.com/complexlogic/rsgain) tool, which the user installs separately (an optional dependency
  in the README and the PKGBUILD).
- **Android (Compose 1.0.1):** `legacy/android/rust/azurose-core/src/r128.rs` (600 lines) measures loudness in process:
  K-weighting filters per ITU-R BS.1770-4, gating, `-18 LUFS` reference, album gain from the track blocks. The tags are
  then written by `tag_writer`.

Windows and iOS cannot rely on an external tool being installed, and one implementation is easier to keep correct.

## Decision

1. **Every platform scans in process with `r128`.** It moves into the unified core in WP2.7 (ADR 0001).
2. **The desktop `rsgain` runner is removed only after a value comparison passes.** WP2.7 runs `r128` and `rsgain` on
   a synthetic sample set (generated tones and noise, several sample rates, bit depths, channel counts and formats,
   grouped into at least two albums) and compares track gain, album gain and peak.
3. **Proposed pass criteria (owner to approve):**
   - track gain and album gain: |Δ| ≤ 0.1 dB on every file;
   - peak: |Δ| ≤ 0.001 (linear), measured with the **same peak kind** on both sides (sample peak vs true peak is
     checked first and stated in the handoff).
4. **If any value fails,** WP2.7 stops and reports the failing files and values (`AGENTS.md` house rule 7). The
   `rsgain` runner stays until the owner decides.
5. **Tag writing goes through the merged `tag_writer`** (ADR 0001, WP2.3 item 5), using the same tag names and
   formats that 1.x wrote, so files tagged by either 1.x app read the same.

## Consequences

- Linux loses the optional `rsgain` dependency once the comparison passes. WP2.7 (or the WP that removes the runner)
  updates `README.md`, `packaging/linux/PKGBUILD` and `docs/Architect.md` in the same change (house rule 1).
- The `rsgain` feature proposed in WP2.8 is only needed if the comparison fails and the owner keeps the runner.
- Scanning speed becomes our responsibility. Large libraries should be scanned on a background worker with progress,
  as the desktop runner does today; this is checked when the engine wires it up (P3).
- The synthetic sample set lives in the tests (generated at test time or committed under `contracts/` if small), never
  taken from a real library.

## Alternatives Considered

- **Keep `rsgain` on Linux, `r128` elsewhere.** Two implementations that can disagree, and an external dependency on
  one platform only.
- **Bundle `rsgain` with every build.** Adds a native binary per platform, does not work on iOS, and adds packaging
  work for no user-visible gain.
