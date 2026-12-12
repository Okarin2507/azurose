# ADR 0001 — Merge Base for Each Core Module (O-01)

- **Status:** Accepted by the owner on 2026-12-12, including the answers to C1 and C2 below.
- **Date:** 2026-12-12
- **Phase:** P2 (core unification)
- **Related:** `docs/FLUTTER_MIGRATION_PLAN.md` §4/P2, Appendix A; ADR 0002 (Track IDs); ADR 0003 (ReplayGain)

## Context

Two copies of `azurose-core` exist:

- the desktop core in `crates/azurose-core/src` (iced 1.0.0), and
- the Android core in `legacy/android/rust/azurose-core/src` (Compose 1.0.1).

They forked from the same code and drifted. P2 must produce **one** core that serves Linux, Android, Windows and iOS
without breaking any on-disk format that either 1.x app wrote (plan §3.1 principle 6). For every shared module we have
to say which side the merge starts from, and what the other side contributes.

The plan recommends, per module: the **feature superset**, the side with **more tests**, and the side with **fewer
platform dependencies**. This ADR turns that into a rule and a table.

### Evidence (measured on `phase/p2` at `9c33fb8`)

`D` = desktop, `A` = Android. Lines / `#[test]` count in the file itself. Android also keeps tests in separate files:
`covers/tests.rs` (14 tests), `scanner/tests.rs` (9), `scan_tests.rs` (15).

| Module | D lines / tests | A lines / tests | Changed lines |
|---|---|---|---|
| `ui_scheme.rs` | 208 / 3 | 208 / 3 | 0 |
| `listens/{mod,time,recap,store}.rs` | 2,254 / 31 | 2,253 / 30 | 153 |
| `covers/{hash,palette,encode,store,gc}.rs` | 1,189 / 11 | 983 / 0 (+14 in `tests.rs`) | 850 |
| `collections.rs` | 174 / 1 | 215 / 3 | 97 |
| `artist_images.rs` | 278 / 4 | 345 / 5 | 269 |
| `error_log.rs` | 64 / 0 | 110 / 3 | 52 |
| `session.rs` | 79 / 0 | 193 / 4 | 132 |
| `stats.rs` | 132 / 1 | 307 / 7 | 283 |
| `lyrics.rs` | 308 / 2 | 461 / 7 | 451 |
| `tag_writer.rs` | 271 / 2 | 439 / 6 | 410 |
| `smart.rs` | 726 / 3 | 811 / 6 | 859 |
| `peq.rs` | 884 / 4 | 924 / 6 | 1,476 |
| `library.rs` | 605 / 3 | 605 / 5 | 648 |
| `models.rs` | 510 / 3 | 744 / 5 | 526 |
| `settings.rs` | 513 / 7 | 733 / 13 | 766 |
| `paths.rs` | 242 / 2 | 247 / 4 | 207 |
| `scanner/{mod,discovery,grouping,metadata,prune,cover_extract}.rs` | 1,960 / 9 | 1,258 / 0 (+24 in test files) | 2,074 |

Public API differences worth naming (from `pub fn/struct/enum/const` lists):

- `peq.rs`: desktop has built-in presets, detailed APO/text import, APO export, file-name suggestion and response
  curves; Android has public `biquad_coeffs` / `biquad_mag_db`, `sanitize_peq_{bands,preamp_db,profiles}` and
  profile limits. **Both** compute RBJ Audio EQ Cookbook coefficients, but the stored shapes differ (see "Known
  Behaviour Conflicts").
- `settings.rs`: desktop types about 55 keys, including `DirectVolumeBridge`, `DisplayBackend` and `GpuPreference`.
  Android types about 40 (plus `eq_preset` / `eq_gains`, which desktop lacks), keeps desktop-only keys through
  `extra`, and adds device-local key constants (`KEY_USB_*`, `KEY_SAF_TREES`, `KEY_USE_MEDIA_STORE`) plus
  `normalize_*` / `try_save`. Neither side is a superset.
- `models.rs`: Android adds YTM-aware helpers (`from_ytm`, `is_ytm`), ReplayGain helpers and `play_uri`; desktop
  `Track` has `bitrate_kbps`, which Android lacks. Neither side is a superset.
- `smart.rs`: both sides define the same 12 rule fields. Desktop has `field`, `count`, `uses_liked` / `uses_stats`,
  `rules_use_*` and `evaluate_indices`; Android has `evaluate_albums`, a `Codecs` type and more tests (6 vs 3).
- `scanner/prune.rs`: desktop has `PrunePolicy` with a safe / suspect split; Android has unreadable / walked / gone
  handling and SAF logic (no `Path::exists` for `/saf/` IDs). Android `discovery.rs` adds `ScanSources` (files, roots,
  SAF files, SAF roots) and `gone_dirs`.

## Decision

### Rule

For each module, in this order:

1. **On-disk compatibility wins over everything.** The merged module reads and writes every file either 1.x app
   produced, byte-compatible where the WP2.1 fixtures say so. Key names and casing (camelCase / PascalCase) stay
   exactly as they are. Unknown keys survive through `extra`.
2. **Start from the feature superset.** If one side does strictly more, start there and port the rest.
3. **If both sides add features,** start from the side with more tests, then port the other side's features.
4. **Platform-specific I/O goes behind an abstraction or a feature**, never behind `cfg(target_os)` scattered through
   logic: a trait (`TrackSource`, the `tag_writer` I/O backend, a path or fd opener) or a Cargo feature (`fs-watch`,
   `dsd`, `fd-io`).
5. **Port both sides' tests.** A test is dropped only if the behaviour it covers is deliberately removed, and the WP
   handoff says so.
6. **Behaviour conflicts are not resolved silently.** If both sides behave differently (not just style), the merge WP
   lists each case with a recommendation and asks the owner (`AGENTS.md` house rule 7).

### Per-Module Base

| Module | Base | Port from the other side | WP |
|---|---|---|---|
| `ui_scheme.rs` | Either (identical) | — | 2.3.1 |
| `listens/import/*` | Either (near-identical) | 2–4 line reconciles | 2.3.1 |
| `listens/{mod,time,recap}.rs` | Desktop | Android deltas (small) | 2.3.1 |
| `listens/store.rs` | Android (likely superset) | desktop-only paths, if any | 2.3.1 |
| `listens/history.rs` | Android (only side) | — | 2.3.1 |
| `covers/hash.rs` | Desktop (has the test) | — ; output must be byte-identical on both sides (`hash_name` contract) | 2.3.2 |
| `covers/{palette,encode,store,gc}.rs` | Desktop | Android behaviour, and **all** of Android `covers/tests.rs` | 2.3.2 |
| `artist_images.rs`, `collections.rs`, `error_log.rs` | Android | desktop-only functions | 2.3.2 |
| `covers/mod.rs` | Either (15 changed lines) | — | 2.3.2 |
| `peq.rs` | Desktop (presets, import / export) | Android `biquad_coeffs`, `biquad_mag_db`, sanitizers, profile limits; stored shape stays desktop's (C1); property test that both coefficient paths agree for every filter type (RBJ cookbook is the reference), including the C1 edge cases | 2.3.3 |
| `lyrics.rs`, `stats.rs`, `session.rs` | Android | desktop-only functions | 2.3.4 |
| `smart.rs` | Android (more tests; same rule fields) | desktop `field`, `count`, `uses_*`, `rules_use_*`, `evaluate_indices` | 2.3.4 |
| `tag_writer.rs` | Android (fd I/O) | a path-based backend for desktop and iOS behind one I/O trait; tag format per ADR 0003 | 2.3.5 |
| `models.rs` | Android (more tests; neither side is a superset) | desktop-only fields (`bitrate_kbps`, …) and helpers | 2.4 |
| `settings.rs` | Android (more tests; neither side is a superset) | every desktop key as a typed field (`DirectVolumeBridge`, `DisplayBackend`, `GpuPreference`, …); PEQ keys per C1; storage on `json_store` | 2.4 |
| `library.rs` | Field superset of both, built on `json_store` | — | 2.4 |
| `paths.rs` | Desktop (owns the `~/.azurose` layout contract) | Android dir resolution and its 4 tests; add Windows (O-04) and iOS | 2.4 |
| `json_store.rs` | Desktop (only side) | absorbs Android `fsutil.rs` where they overlap | 2.4 |
| `lib.rs` | Rewritten during the merges | each merge WP adds its own module and re-exports | 2.3–2.7 |
| `test_util.rs` + Android `testing.rs` | Desktop `test_util.rs` | Android `testing.rs` helpers, merged by the first WP that needs them (expected WP2.3 item 2) | 2.3 |
| `backup/*` + `zip_archive/*` + `playlist_io/*` | Android `backup/` **API and semantics**, on the desktop hardened `zip_archive/` | desktop `playlist_io/m3u.rs` reconciled with Android `m3u.rs`; one `path_mapper` (ADR 0002) | 2.5 |
| `scanner/{mod,discovery,grouping,metadata,cover_extract}.rs` | Desktop walker (`discovery`) + Android feed (`scan.rs`, `metadata`, `cover_extract`, `ScanSources`) under `TrackSource` | both sides' tests (`scanner/tests.rs`, `scan_tests.rs`); `grouping` must produce identical album keys | 2.6 |
| `scanner/prune.rs` | **Compare** (conflict C2) | — | 2.6 |
| `watcher.rs` | Desktop (only side) | behind `fs-watch` | 2.6 / 2.8 |
| `listen_art_cache.rs` | Desktop (only side) | keep | 2.3.1 |
| `replaygain.rs` (`rsgain` runner) | Desktop | removed or kept per ADR 0003 | 2.7 |
| `dsd_file.rs`, `dsd_pcm.rs`, `r128.rs` | Android (only side) | behind `dsd`; `r128` per ADR 0003 | 2.7 |
| `library_view.rs` | Android (only side) | parked in core, moves to the engine in P3 | 2.7 |
| `ytm.rs`, `ytm/*`, `playlist_import.rs` | Left in place | move to `azurose-online` in P3; YTM merged in P10 | P3 / P10 |
| Android `playback/*` | Not merged into core | its tests become the engine spec (D-02) | P3 |

"Android (likely superset)" rows are a starting point, not a verdict: the merge WP confirms it with a diff and reports
anything the other side had that the base lacks.

### Known Behaviour Conflicts (Owner Decisions, Rule 6)

These are on-disk or user-visible differences found while writing this ADR. The owner decided both on 2026-12-12.

- **C1 — PEQ stored shape and edge cases (WP2.3 item 3, WP2.4).**
  - Filter-type tokens: desktop `PK` / `LSQ` / `HSQ` / `LP` / `HP` (`rename_all = "UPPERCASE"`); Android `Pk` / `Ls` /
    `Hs` / `Lp` / `Hp` (`PascalCase`).
  - Band keys: desktop `Freq` / `Gain`; Android `FreqHz` / `GainDb`. Profile keys: desktop `Name` / `Preamp` /
    `AutoPreamp` / `Bands`; Android `Name` / `PreampDb` / `Bands`.
  - Settings keys: desktop `PeqProfile` + `PeqProfiles`; Android `PeqEnabled`, `PeqPreampDb`, `PeqAutoPreamp`,
    `PeqActiveProfile`, `PeqBands` + `PeqProfiles` (same key name, different item shape). `native-settings.json` is also
    a backup entry, so a cross-device import hits this today.
  - Behaviour: default Q 1.41 (desktop) vs 1.0 (Android); desktop clamps f0 to 0.98 × Nyquist and skips bands below
    1e-6 dB, Android drops a band at f0 ≥ 0.495 × fs and skips below 1e-4 dB.
  - **Decision (owner): unify on the desktop shape and behaviour, and drop Android 1.0.1 PEQ data.**
    - Every platform reads and writes the desktop shape (tokens, band, profile and settings keys), default Q 1.41 and
      the desktop edge handling.
    - Android 1.0.1 PEQ data is **not** migrated. Loading it must never fail the settings load or a backup import: an
      Android-shaped `PeqProfiles` value (or a band that does not parse) is discarded with a log line and replaced by
      the default, and the other settings load normally. The Android-only PEQ keys (`PeqEnabled`, `PeqPreampDb`,
      `PeqAutoPreamp`, `PeqActiveProfile`, `PeqBands`) are ignored and not written back.
    - Users of Android 1.0.1 recreate their PEQ profiles after upgrading; the 2.0.0 release notes say so.
    - Tests: an `android-1.0.1` settings fixture with PEQ data loads, every non-PEQ key survives, and PEQ comes back as
      the default.
- **C2 — Prune safety (WP2.6).**
  - Today: both sides skip unreadable folders, look only under walked or gone roots, and check that the file is really
    absent. Desktop splits the result into **safe** (folder online) and **suspect** (absent root, or an empty folder
    that looks like an unmounted mount point) and lets `PrunePolicy` (`Never` / `Safe` / `ForceAll`) decide; desktop
    keys are case-sensitive on Unix. Android prunes everything it finds missing, **including tracks under an absent
    root**, never calls `Path::exists` on `/saf/` IDs (not being listed by the provider is the signal), and lower-cases
    every key.
  - **Decision (owner asked for one model for every platform): source-owned evidence plus the desktop policy.**
    1. Each `TrackSource` reports, per root, one of: **walked completely**, **walked partially** (interrupted, or a
       sub-folder was unreadable), **unreadable**, **absent**, or **empty-suspect**. `DirectoryWalker` derives this
       from the filesystem (desktop, Windows, iOS bookmark roots); `ExternalFeed` from MediaStore / SAF (an SAF tree
       whose permission was revoked is **unreadable**, not absent).
    2. Each source also answers "is this ID gone?" in its own way: `Path::exists` for real paths, MediaStore
       files included (owner decision 2026-12-12: a file MediaStore no longer lists but that is still on disk is kept,
       as in both 1.x apps), "not listed by the provider in a complete walk" for `/saf/` IDs, bookmark resolution plus a file check for iOS
       `root:` IDs. Core never calls `Path::exists` itself.
    3. Each source owns its key comparison: case-sensitive on Linux and iOS, case-insensitive on Windows and Android
       shared storage (as both 1.x apps do today).
    4. Classification: a track not seen in this scan is **safe-missing** only if its root was walked completely and the
       source confirms it is gone; **suspect-missing** if its root is absent or empty-suspect; otherwise it is **kept**
       (unreadable or partial roots never prune).
    5. Desktop's `PrunePolicy` applies on every platform: `Never` keeps everything, `Safe` removes safe-missing only,
       `ForceAll` removes both. The Android 1.0.1 setting `prune_missing = true` maps to `Safe`; the UI offers a
       one-off "remove missing tracks anyway" (`ForceAll`) when suspect tracks exist (screen and wording in
       `docs/UX_SPEC.md`).
    6. **Behaviour change on Android, accepted with this decision:** a removed SD card or an unmounted volume no longer
       empties the library; its tracks stay as suspect until the user removes them or the root comes back.
  - WP2.6 ports both sides' prune tests into this model and reports any case where the two 1.x apps would still give a
    different result.

## Consequences

- WP2.3–WP2.7 agents get a fixed starting point and do not re-decide the base. Deviating from this table needs the
  owner's approval, recorded in the WP handoff.
- `models` and `settings` start from Android under rule 3 (both sides add fields; Android has more tests). Every
  desktop key becomes a typed field, so desktop behaviour must be checked against the `desktop-1.0.0` fixtures.
- The desktop hardened ZIP layer stays the only ZIP code (Guideline invariant 5), even though the backup API follows
  Android.
- Platform I/O differences end up behind traits and features, which WP2.8 (feature flags) and WP2.9 (cross-target
  checks) then verify.

## Alternatives Considered

- **Desktop core as the base for everything.** Simple, but loses Android tests and features (USB settings, YTM-aware
  models, `history.rs`, the backup API) that would have to be re-ported blind.
- **Android core as the base for everything.** Loses the desktop hardened ZIP layer, the filesystem walker and
  `fs-watch`, and the desktop PEQ preset / import / export features.
- **Rewrite each module from scratch.** Highest risk to on-disk formats and the slowest option.
