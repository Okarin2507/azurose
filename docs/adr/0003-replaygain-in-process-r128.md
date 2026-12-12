# ADR 0003 — ReplayGain Scanning In Process with `r128` (O-03)

- **Status:** Accepted. Decision by the owner on 2026-12-11 (plan §5.3, O-03); R1–R3 and the comparison criteria
  decided by the owner on 2026-12-12; R4 (tags on every platform) added by the owner on 2026-12-12, after the WP2.1
  fixtures.
- **Date:** 2026-12-12
- **Phase:** P2 (WP2.7)
- **Related:** ADR 0001; WP2.3 item 5 (`tag_writer`); WP2.7; WP2.8 (features)

## Context

Both 1.x apps scan ReplayGain 2.0 loudness and write the tags, in different ways:

- **Desktop (iced 1.0.0):** `crates/azurose-core/src/replaygain.rs` (1,238 lines) plans batches and runs the external
  [`rsgain`](https://github.com/complexlogic/rsgain) tool as `rsgain custom` with `rsgain easy`'s defaults: `-18 LUFS`,
  `-s i` and `-c p` (**clip prevention**: the gain is lowered when the peak would clip). `rsgain` decodes the audio
  itself and writes the tags. For Opus files it wrote `REPLAYGAIN_*` (dB), **not** `R128_*`: the WP2.1 fixture
  `desktop-1.0.0/audio/…/*.opus` carries only `REPLAYGAIN_*`. The desktop reader still understands `R128_*` (Q7.8).
  `rsgain` is an optional user-installed dependency (README, `packaging/linux/PKGBUILD`).
- **Android (Compose 1.0.1):** `legacy/android/rust/azurose-core/src/r128.rs` (600 lines) measures loudness in process
  (ITU-R BS.1770-4 K-weighting and gating, `-18 LUFS` reference, album gain from the track blocks). Its result is
  `(-18 − LUFS)` clamped to [−40, +24] dB, **without** clip prevention. `R128Analyzer` takes **decoded PCM only**
  (`feed_s16le` / `s24le` / `s32le` / `f32le`); Kotlin decodes with `MediaExtractor` + `MediaCodec` and feeds it
  through the FFI. `tag_writer` can write `REPLAYGAIN_*` through lofty (`{:+.2} dB`, peak `{:.6}`), with no Opus
  `R128_*` handling, **but the 1.0.1 scan does not use it**: the WP2.1 fixtures show the values stored only in
  `library.json` (`replayGain { albumGain, albumPeak, trackGain, trackPeak }`) and the audio files untouched.
- The unified core has **no audio decoder** today (no Symphonia or FFmpeg dependency; desktop playback uses libmpv).

Windows and iOS cannot rely on an external tool being installed, and one implementation is easier to keep correct.

## Decision

1. **Every platform measures loudness in process with `r128`.** It moves into the unified core in WP2.7 (ADR 0001).
2. **The desktop `rsgain` runner is removed only after a value comparison passes** (criteria below). If it fails,
   WP2.7 stops and reports the failing files and values (`AGENTS.md` house rule 7); the runner stays until the owner
   decides.

### Owner Decisions on R1–R4 (2026-12-12)

- **R1 — Where the PCM comes from on desktop, Windows and iOS.** `r128` needs decoded samples.
  - Option A: **Symphonia** (pure Rust) behind a feature (for example `rg-scan`), on in desktop builds. Covers FLAC,
    WAV, MP3, AAC, ALAC and Vorbis; **not Opus**, which needs an extra decoder or stays on another path.
  - Option B: a **platform decode callback** like Android's (the platform hands PCM to core). Desktop has no decoder
    besides libmpv, so this means writing one per platform.
  - Option C: keep `rsgain` on Linux until a decoder exists (contradicts O-03's intent).
  - **Decided: A**, behind a feature so the default core stays lean (D-10, WP2.8); Android keeps its
    `MediaCodec` path through the same `R128Analyzer`; Opus handled by a small Opus decoder crate in the same feature,
    or reported as unsupported until P5 if that is too heavy.
- **R2 — Clip prevention.** Desktop 1.0.0 applied `-c p`; Android 1.0.1 did not.
  - **Decided:** reproduce clip prevention in core (gain ≤ −20·log10(peak)) for every platform, so desktop users
    see no change and Android gains are never clipping. It is a one-line rule on top of `r128`, tested on its own.
- **R3 — Tag format.** Desktop (`rsgain`) and Android (`tag_writer`) write different tags, notably for Opus.
  - **Decided:** read every form both 1.x apps read; write `REPLAYGAIN_*` with Android's number formats for all
    non-Opus files, and `R128_TRACK_GAIN` / `R128_ALBUM_GAIN` (Q7.8, relative to −23 LUFS) for Opus.
    WP2.3 item 5 adds an Opus test; WP2.1 fixtures should include one Opus file tagged by each 1.x app if possible.
  - **Correction after the WP2.1 fixtures:** this decision said Opus gets `R128_*` "as `rsgain` does", but desktop
    1.0.0 wrote `REPLAYGAIN_*` into its Opus file. So R3 changes the Opus tag form for desktop users too, and Android
    1.0.1 never wrote Opus tags. **Open, owner to confirm:** keep `R128_*` only for Opus (recommended: it is the form
    the Opus format defines and players honour; the reader accepts both), or keep `REPLAYGAIN_*` as 1.0.0 did, or
    write both (risk: a player applying both).

- **R4 — Tags on every platform (owner, 2026-12-12).** Desktop 1.0.0 writes the result into the files, Android 1.0.1
  keeps it only in `library.json`.
  - **Decided:** on **every platform** (Linux, Windows, Android, iOS) a ReplayGain scan writes its result into the
    file's own metadata, in the R3 format. The tags in the file are the source of truth, so any other player reads them
    too. Android stops being library-only.
  - Requirements that follow (WP2.3 item 5, WP2.7):
    - `tag_writer` has a path backend and an fd backend; Android opens the SAF file descriptor in write mode (`fd-io`),
      iOS writes inside the app sandbox or a security-scoped URL.
    - A failed or partial write must never leave a damaged audio file, on either backend:
      - the path backend writes a temp copy beside the original and renames it over (needs free space and folder write
        access);
      - an fd cannot be renamed, so the fd backend keeps a backup of the original bytes, writes in place, and restores
        the backup if the write fails (as Android 1.0.1 `SafeRewrite.kt` does); a failed restore is its own error.
    - The scan reports an error per file and goes on with the rest; it never skips silently.
    - Tests cover write-then-read for every supported format, including the Opus `R128_*` case, on the path backend and
      on the fd backend, and a failure-injection test (write fails halfway) on both backends proving the original file
      is intact.
    - After a successful write the scan updates the file's stored size and mtime in the library, so the next rescan
      does not re-parse every written file. The file being played (and its neighbours in the queue) are handled by the
      engine, which reopens them after the write.
  - **Owner answers on the three follow-up points (2026-12-12):**
    1. **Cache: yes.** `library.json` keeps the gain values as a read cache filled at scan time, so playback and the
       UI do not re-read tags (speed). The tag in the file wins whenever the file is rescanned, **except** when the last
       write to that file failed: then the cached value stays until a write succeeds, so a stale old tag cannot
       replace it.
    2. **Unwritable files: ask for write permission where the platform allows it.**
       - Android: the SAF read-write tree grant for the library root (existing users hold read-only grants, so the
         app asks them to add the folder again); for MediaStore tracks on API 30+, `MediaStore.createWriteRequest`
         (a system dialog per batch; API 28–29 use plain file access).
       - iOS: security-scoped access to the picked folder or file, in read-write mode.
       - A scan that cannot show a dialog (automatic or background scan) does not ask: files without write access get
         a per-file "needs permission" error, and the next foreground scan asks.
       - If the permission is refused or the file is still not writable (read-only media, a Files provider without
         write support), the scan reports a per-file error and keeps the value in the library cache, so playback gain
         still works.
    3. **Legacy data is not preserved.** The `replayGain` values in an Android 1.0.1 `library.json` need no
       migration or compatibility code. Because `replayGain` is the cache field of the unified library model, an old
       value simply loads as a cache entry and is overwritten by the next scan, which recomputes it and writes the tags.
       No one-off bulk write.

### Comparison Criteria (WP2.7, Decided)

- Sample set: synthetic tones and noise, several sample rates, bit depths, channel counts and formats, grouped into at
  least two albums; generated at test time, or committed under `contracts/` if small. Never taken from a real library.
- Compare **loudness and peak**, and the **applied gain with clip prevention on both sides** (after R2):
  - integrated loudness (track and album): |Δ| ≤ 0.1 LU;
  - gain (track and album): |Δ| ≤ 0.1 dB;
  - peak: |Δ| ≤ 0.001 (linear), with the **same peak kind** on both sides (sample peak vs true peak is checked first
    and stated in the handoff).

## Consequences

- Linux loses the optional `rsgain` dependency once the comparison passes. The WP that removes the runner updates, in
  the same change (house rule 1): `README.md` (ReplayGain row and the Linux optional-tools table), `Guideline.md`
  (module table), `docs/Architect.md` and `packaging/linux/PKGBUILD`. WP2.7 also updates the `README.md` and
  `Architect.md` ReplayGain rows to say that tags are written on every platform, Android included.
- The in-tree `legacy/desktop-iced/` source imports `azurose_core::replaygain`. It is not built (its buildable source is
  the tag `legacy-desktop-1.0.0`), so removing the runner does not break a supported build, but the WP notes it.
- Android users get the tags in their files for the first time (R4). That is a visible behaviour change and a new write
  access requirement; the release notes for the cutover say so.
- Writing tags changes the file's mtime and size, and other apps or sync tools see modified files. The cutover release
  notes mention it too.
- Desktop users with Opus files see their tag form change if the owner confirms `R128_*` (R3 correction above).
- The `rsgain` feature proposed in WP2.8 is only needed if the comparison fails and the owner keeps the runner.
- If R1 = A, the decoder adds a dependency; WP2.8 keeps it out of the default build.
- Scanning speed becomes our responsibility. Large libraries are scanned on a background worker with progress, as the
  desktop runner does today; checked when the engine wires it up (P3).

## Alternatives Considered

- **Keep `rsgain` on Linux, `r128` elsewhere.** Two implementations that can disagree, and an external dependency on
  one platform only.
- **Bundle `rsgain` with every build.** Adds a native binary per platform, does not work on iOS, and adds packaging
  work for no user-visible gain.
