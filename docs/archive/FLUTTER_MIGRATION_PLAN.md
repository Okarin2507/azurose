# Azurose — Rust Core + Flutter Monorepo Migration Plan

> **Status:** Draft v1 · **Created:** 2026-12-11 · **Scope:** Linux, Android, Windows, iOS (macOS out of scope)
> **Tracked in git** since 2026-12-11; the repository is **public**, so never add secrets, keys or personal paths.
> **Audience:** the project owner and the AI coding agents that execute the work packages below, whatever the tool
> (Claude Code, opencode, Gemini CLI, …). Repository-wide agent rules live in [`AGENTS.md`](../AGENTS.md).

---

## 0. How to Use This Document (Agents Read First)

1. **Read order before any task:** [`AGENTS.md`](../AGENTS.md) → this file (sections 0–6 plus your phase) →
   [`Guideline.md`](../Guideline.md) → [`docs/Architect.md`](Architect.md) → the files listed in your work package.
2. **Unit of work = one work package (WP).** Each WP has an ID like `WP2.3`. Execute exactly one WP per agent
   session, on its own branch and git worktree, unless the WP says it can be batched. Put the WP ID in the branch name (`p2/wp2.3-covers-merge`) and
   at the start of every commit subject (`[WP2.3] core: merge covers module`). WP branches start from the phase
   branch `phase/p<N>`, which starts from `dev`; `main` only takes releases (branch model in `AGENTS.md`, D-20).
3. **Never decide an open decision (section 5.2) inside a WP.** If a WP hits an open decision, stop and report
   back with options and a recommendation (`AGENTS.md` house rule 7: ask if you can, otherwise put it in the
   handoff and stop).
4. **Parallel WPs must not touch the same files.** Shared files with a single owner per phase:
   - Rust `Command` and `Event` enums
   - `crates/azurose-bridge/src/api/{mod,engine}.rs` and the generated Dart. WP4.1 creates every
     `api/<feature>.rs` from the §3.8 slice table as a stub; from P5 on, each feature WP owns its own
     `api/<feature>.rs`.
   - `packages/azurose_ui/**`
   - Root `Cargo.toml`, `pubspec.yaml` files and CI workflows
   - **Coordination files, owned by the coordinator** (`AGENTS.md`): this plan, `AGENTS.md`, and `docs/UX_SPEC.md`
     after G2
   
   Other WPs request changes to these files in their handoff and do not edit them.
5. **Definition of done for every WP:**
   - the WP's own exit checks pass
   - the verification commands in section 9.3 pass
   - a **cross-review** of the diff by a reviewer the owner picks (any model), using the review brief in
     `AGENTS.md`, with findings fixed or answered
   - a handoff (format in `AGENTS.md`) with the branch, head SHA, verification results and review result
   - after the merge into the phase branch, the **coordinator** ticks the WP checkbox and adds one line to the Change Log (section 14). WP
     agents never edit the status board, checkboxes or change log themselves.
6. **House rules carried over from the repo:**
   - Do not run `cargo fmt` on existing files (the repo is not rustfmt-clean). Format only new files.
     `dart format` is fine, because all Dart code is new.
   - No AI attribution from any tool (no `Co-Authored-By` trailers, no "Generated with" lines). Commit as the owner.
   - Never commit secrets, signing keys, or personal library paths. Fixtures must be synthetic or anonymized.
   - Release titles are always `Azurose X.Y.Z`.
7. **Keep docs synchronized.** At the end of every phase, update `docs/Architect.md` and `Guideline.md` for any
   structural change made in that phase.
8. **Structure and UX are part of done.**
   - Put every file where §3.8 says it belongs, and keep the import and file-size rules.
   - UI work follows the approved `docs/UX_SPEC.md` (§3.7) and the §3.6 component rules.
   - If the spec does not cover a screen state or an action, stop and ask (house rule 7). Do not invent UX.
9. **Tool-neutral.** Every rule, brief and check in this plan must work in any agent tool. Tool features such as
   subagents, skills or hosted delegation are optional helpers, never requirements.

### Phase Status Board

| Phase | Name | Status | Started | Done |
|---|---|---|---|---|
| P0 | Monorepo consolidation | Done | 2026-12-11 | 2026-12-11 |
| P1 | Flutter feasibility spike + gate G1 | Done (G1: Go, D-21) | 2026-12-11 | 2026-12-12 |
| P2 | Core unification and contract lock | Done (merged into `dev`) | 2026-12-12 | 2026-12-12 |
| P3 | Engine extraction and crate restructure | Done (merged into `dev`) | 2026-12-12 | 2026-12-13 |
| P4 | Bridge, Flutter foundation and UX spec (gate G2) | Done (merged into `dev`) | 2026-12-13 | 2026-12-13 |
| P5 | Linux parity with the new UX | Done (merged into `dev`, awaiting dogfood, D-24) | 2026-12-13 | 2026-12-14 |
| P6 | Android parity | Done (merged into `dev`, awaiting real-device DAC & 1.0.1→2.0.0 hardware verification, D-31) | 2026-12-14 | 2026-12-19 |
| P7 | Cutover: Azurose 2.0.0 (Linux + Android), retire legacy | Not started | | |
| P8 | Windows | In progress | 2027-01-01 | |
| P9 | iOS (free sideload) | Done (merged into `dev`, awaiting macOS CI IPA build & real iPhone/iPad sideload verification, D-24/D-31) | 2026-12-19 | 2026-12-19 |
| P10 | YouTube Music port | Done (merged into `dev`) | 2026-12-14 | 2026-12-19 |

**Execution order (D-27, D-29, 2026-12-14):** P5 → **P10 (YTM) starts right after P5** (Linux first; Android YTM once WP6.5 has the compact UI; the rest of P6 runs in parallel in free implementer slots) → P6 done → **P7 (cutover 2.0.0 with YTM)** → P9 (iOS) → **P8 (Windows, last)**. Phase numbers and WP IDs are kept; only the order changes.

---

## 1. Context Captured from the Owner (2026-12-11)

These answers are binding inputs. Do not re-ask them. Ask the owner only if something here is contradicted by
evidence.

| Topic | Owner's answer | Consequence for this plan |
|---|---|---|
| Top priority when trading off | **Keep the app light and keep audio quality** | Performance budgets (section 7) are **release blockers**, not goals. Bit-perfect paths must not regress. |
| Time available | **Full time** | Estimates in section 13 assume roughly 40 h/week with agents. |
| Devices available | **USB DAC, real iPhone/iPad, Windows machine or VM**, Android phone | Bit-perfect can be verified on Linux, Android and Windows. iOS can be tested on a real device. |
| Mac | **None** | iOS builds run on GitHub macOS runners. There is no Xcode debugger, so the iOS layer must stay thin. |
| Paid services | **None** (no Apple Developer, no code-signing cert, no paid CI) | iOS: unsigned IPA plus free-Apple-ID sideload. Windows: unsigned installer (SmartScreen warning). Free CI only. |
| Users today | **A few friends** | In-place upgrades must keep their data: same Android `applicationId` and keystore, same `~/.azurose`. |
| Legacy apps during migration | **Frozen completely** | No releases of the iced or Compose apps after P0. Escape hatch: hotfix branches from the frozen tags (section 10.4). |
| Distribution | **GitHub Releases only** | No Play Store or App Store constraints. Keep `targetSdk = 35`. |
| Repo strategy | **Use `Okarin2507/azurose`, import Android with `git subtree`, archive `azurose-android`** | See P0. |
| Why the C#/Avalonia build was abandoned | **Audio was hard; UI was not good enough; .NET on Linux was poor** | Audio stays in Rust and native backends. The Flutter **UI quality** and **Linux desktop integration** are the risks most likely to repeat, so P1 tests them explicitly. |
| UI direction for the rewrite (added 2026-12-11) | **Material 3 Expressive, using only what Flutter officially supports** (briefly considered pure M3, then reversed) | Official `material_ui` components with the Expressive style variant. Where an Expressive component has not shipped, use the baseline one until it does. Never hand-build Expressive components. Full rules in §3.6. |
| Features allowed to be deferred | **YouTube Music, both audio and video** | YTM is deferred to P10 and its code is preserved, not deleted. |
| macOS | **Out of scope** | No macOS phase. |
| P1 gate thresholds | **As proposed** (section 7.1) | Hard gate. |
| If P1 misses the thresholds | **Optimize for 1–2 weeks, then measure again** | See gate G1 (section 4, P1). |
| Plan language and location | **English; `docs/`**. Originally local-only; **changed 2026-12-11 to tracked in git** so every agent, worktree and cloud session can read it | This file, `AGENTS.md`, `CLAUDE.md`/`GEMINI.md` (pointers), `docs/DEVELOPMENT.md` and the UX docs are tracked; only tool config and personal routing stay local. |
| Who executes | **Mostly AI agents** | Every phase has WPs plus a ready-to-paste agent brief. |
| More stable playback logic today | **Desktop (iced) is more stable** | `azurose-engine` is based on `crates/azurose-app/src/{controller,playback}`, at `legacy/desktop-iced/src/` since G1 (decision D-02). |
| UI/UX during the rewrite (added 2026-12-11) | **Optimise the UX too**: unify the IA across desktop and mobile | §3.7. Gate G2: the owner approves `docs/UX_SPEC.md` before P5 screens are built. |
| Worst UX pain points | **Messy settings, awkward queue / now playing, navigation differing between desktop and mobile, weak search and filtering** | Each one has a dedicated redesign in §3.7. |
| UX priority when platforms conflict | **Desktop first** | Expanded/Large is the reference layout; compact adapts from it. |
| UX feedback from friends | **No** | The owner is the only UX reviewer. |
| Code organization (added 2026-12-11) | **Scientific, modular, easy to maintain and edit** | §3.8: feature-first vertical slices, import rules, file-size limits, feature READMEs, CI enforcement. |
| Agents used (added 2026-12-11) | **Claude Code, opencode, Gemini CLI**; the workflow must not be Claude-only | `AGENTS.md` is the single tool-neutral entry point; `GEMINI.md` imports it; opencode reads it natively; `CLAUDE.md` imports it too (§0 rule 9). |
| Division of work | **Any agent can take any WP; the owner picks each reviewer.** Assigning a WP authorises commits on its branch. The coordinator merges WPs into the phase branch and closed phases into `dev`; only the owner pushes and moves `main` | The owner picks the reviewer model and effort for every review, any family; review brief and git rules in `AGENTS.md`. |
| WP status tracking | **Status board and checkboxes in this plan** | Only the coordinator edits them (§0 rules 4–5), which avoids merge conflicts between parallel WP branches. |

---

## 2. Current State Snapshot (Measured 2026-12-11)

### 2.1 Desktop repo `azurose` (Linux, iced)

- Single commit `3adb05e Azurose 1.0.0`. Rust 2024, MSRV 1.89, `panic = "abort"` in release, license EUPL-1.2.
- Rust code totals about 103k lines:

| Crate | Lines | Notes |
|---|---|---|
| `azurose-app` | 59,385 | iced 0.14 UI plus `controller/` and `playback/` (about 13.5k lines of coordinator and queue code) |
| `azurose-core` | 17,517 | domain, stores, scanner, PEQ, ZIP64, listens, `ui_scheme` |
| `azurose-linux` | 19,952 | MPRIS, tray, portal, single instance, GPU policy, power, Discord, **plus non-Linux online code**: artwork and lyrics lookup, YTM, playlist import |
| `azurose-audio` | 6,165 | libmpv engine, `video.rs`, `alsa_direct`, `alsa_mixer`, `pipewire_bridge` |

- **Measured resource use** (README, i5-12500H, 983 tracks): about 90 MB PSS idle, about 109 MB playing FLAC, about 147 MB in
  the fullscreen player, under 1 % CPU idle and 1–2 % while playing, 20–26 threads. The binary is about 25 MB and the
  packages about 10–11 MB.
- **Audio:** libmpv (gapless via playlist pre-append, equal-power crossfade with a spare mpv instance, PEQ via
  `af`), Direct ALSA `hw:` bit-perfect with D-Bus device reservation, and an optional PipeWire virtual bridge.
- CI: `.github/workflows/rust.yml`, triggered by `v*` tags. Packaging scripts are in `packaging/linux/`.

### 2.2 Android repo `azurose-android` (Kotlin, Compose, Rust via uniffi)

- `applicationId = "dev.okarin.azurose"`, `minSdk 28`, `targetSdk 35`, ABIs `arm64-v8a` and `x86_64`.
- `versionCode` is the 1-based position among `v*` tags (`release.yml`). **This scheme breaks in a monorepo**;
  see section 10.2.
- Signing secrets: `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`,
  plus `FANART_KEY`.
- Rust (workspace `rust/`, uniffi 0.32, `panic = "unwind"`):

| Crate | Lines | Notes |
|---|---|---|
| `azurose-core` | 30,082 | larger than desktop: `playback/`, `backup/`, DSD, `r128`, pure-Rust `ytm/` (~5.8k) |
| `azurose-ffi` | 10,232 | 83 uniffi exports; already uses `#[uniffi::export(with_foreign)]` traits (`ScanProgressListener`, `UriOpener`) |
| `azurose-usb` | 7,523 | userspace USB audio, the bit-perfect path |

- Kotlin is 48,660 lines, but 17,507 of them are generated bindings (`azurose_ffi.kt`). The hand-written code by area:

| Area | Lines | Notes |
|---|---|---|
| `feature/` | 14,638 | |
| `playback/` | 5,849 | Media3 1.11.1, `PlaybackCoordinator`, `CrossfadeFsm`, `WindowReconciler`, USB, DSD, DSP |
| `online/` | 4,863 | |
| `ui/` | 3,271 | |
| `data/` | 1,710 | |
| `app/` | 822 | |

### 2.3 Divergence Between the Two Cores

- 39 files share a path: **3 are identical, 36 have diverged**, with about 9.4k changed lines in total.
- 17 files exist only on desktop, 36 only on Android. The full per-file table is in Appendix A.
- `ui_scheme.rs` is identical. `peq.rs`, `settings.rs`, `models.rs`, `library.rs`, `smart.rs` and `scanner/mod.rs` are heavily
  diverged.

---

## 3. Target Architecture

### 3.1 Principles (Non-Negotiable)

1. **The Rust engine is the single source of truth.** Flutter renders snapshots and sends commands. This is the
   same `Command → Coordinator → Event` contract as `Architect.md` §2 today.
2. **The engine is UI-independent and survives without Flutter.** On Android, playback lives in a Media3
   `MediaSessionService` that outlives the Activity and the Flutter engine. Media buttons, Bluetooth and the
   notification reach Kotlin, and **Kotlin calls the Rust engine directly**, never through Dart.
3. **One native library per app** (`libazurose.so`, `azurose.dll`, or a static library inside the iOS Runner) that
   carries **both** binding layers:
   - **flutter_rust_bridge v2 (frb)** for Dart: UI commands, event stream, paged queries.
   - **uniffi** for Kotlin and Swift: foreign traits for the platform playback backends, library feeds and file
     openers.
   
   Two separately loaded copies would mean two engine singletons. This is forbidden.
4. **Audio backends are per platform**, behind a `PlaybackBackend` trait with explicit `BackendCaps`. The UI
   hides features a backend lacks instead of showing errors.
5. **Nothing heavy crosses FFI.**
   - Covers cross as **file paths**.
   - Lists are **paged**.
   - Position is a throttled tick that Dart interpolates.
   - PEQ curves are precomputed point arrays.
6. **On-disk contracts are frozen** unless an ADR plus fixture tests say otherwise: backup ZIP, settings, library
   and stats JSON, cover hashing, and the `~/.azurose` layout. The cross-repo golden contract on `ui_scheme` ends at P7,
   when one Flutter UI replaces both apps (§3.6, O-12).
7. **Light first.** Every Flutter feature must stay inside the section 7 budgets. Work that would break them goes to Rust or
   gets cut.
8. **M3 Expressive through official Flutter support only.** The UI uses official `material_ui` components and theming
   with the Expressive style variant (§3.6). Expressive pieces are never built by hand. Custom widgets are the exception
   and need a reason.

### 3.2 Runtime Topology

```
┌───────────────────── Flutter (Dart) ─────────────────────┐
│ Projection store ← Event stream; widgets render snapshot │
│ Commands → bridge.send(cmd); queries → bridge.page(..)   │
└───────────────┬──────────────────────────▲───────────────┘
        frb (async, non-blocking)          │ frb StreamSink<Event>
┌───────────────▼──────────────────────────┴───────────────┐
│ libazurose  (ONE native library)                          │
│  azurose-bridge   frb API  +  uniffi foreign traits       │
│  azurose-engine   coordinator · queue · crossfade policy  │
│                   persist worker · listen writer · ticks  │
│  azurose-core     library · settings · backup · PEQ …     │
│  azurose-online   artwork/lyrics lookup · playlist import │
│  PlaybackBackend ─┬─ MpvBackend (Linux, Windows)  [Rust]  │
│                   └─ ForeignBackend (uniffi) ─────────────┼─► Kotlin: Media3 service, USB, DSD
│  PlatformServices ┬─ Linux (MPRIS, tray, portal, …)       │   Swift: AVAudioEngine, NowPlaying
│                   ├─ Windows (SMTC, tray, …)              │
│                   └─ Foreign (Android/iOS media session)  │
└───────────────────────────────────────────────────────────┘
```

**Threading:** the engine owns its Tokio runtime (`azurose-rt`, 3 workers, as today), created once by an
idempotent `engine_init(app_dir)` behind a `OnceLock`. Whichever side calls it first wins: the Flutter UI, the Android
service, or the iOS app delegate. Bridge calls only enqueue commands or read snapshots. They never block the
Dart UI thread.

**Attach protocol (avoids races):**
1. Dart calls `events()`. The bridge calls `Engine::attach()`, which subscribes before it takes the snapshot.
2. The stream's first item is the snapshot (`kind = Snapshot`, full state with sequence number `seq`); every following
   `kind = Event` item has `seq > snapshot.seq`.
3. A lagging subscriber gets one `kind = Resync` item carrying a fresh snapshot, which Dart applies in place. A newer
   `events()` call retires the previous stream. `snapshot()` stays for ad-hoc reads only (WP4.1).

Every `Event` carries a monotonically increasing `seq`.

**Ticks:** the engine emits `Position { pos, rate, at_mono }` at the `PlaybackTickMode` rate:
- Active: about 250 ms.
- Unfocused: 1 Hz.
- Hidden: none.

Dart interpolates between ticks for a smooth progress bar, and maps `AppLifecycleState` and window focus to `SetPlaybackTickMode`.

### 3.3 `PlaybackBackend` Sketch (Refined in P3)

```rust
pub struct BackendCaps {
    pub bit_perfect: BitPerfect,      // Verified | Unverified | Unsupported
    pub gapless: bool,
    pub crossfade: CrossfadeMode,     // EngineSpare (mpv) | BackendDriven (Media3/AVAudioEngine) | None
    pub peq_stage: PeqStage,          // Backend | None
    pub dsd: DsdMode,                 // Native | Dop | PcmConvert | None
    pub hw_volume: bool,
    pub video: bool,                  // false until P10
}

pub trait PlaybackBackend: Send {
    fn caps(&self) -> BackendCaps;
    fn load(&mut self, item: MediaItem, start: Duration, autoplay: bool);
    fn set_next(&mut self, item: Option<MediaItem>);          // gapless slot
    fn play(&mut self); fn pause(&mut self);
    fn seek(&mut self, pos: Duration);
    fn set_volume(&mut self, linear: f32);
    fn set_dsp(&mut self, chain: DspChain);                    // ignored when bit-perfect is active
    fn begin_crossfade(&mut self, next: MediaItem, dur: Duration); // only when caps.crossfade == BackendDriven
    fn select_output(&mut self, out: OutputId, mode: OutputMode);
}
// Backend → engine events: Position, Advanced, Ended, Error, Buffering, StreamInfo, DevicesChanged
```

On Android and iOS, a `#[uniffi::export(with_foreign)] trait MobilePlaybackBackend` mirrors this trait, and Rust
wraps it in `ForeignBackend`. Backend events come back through a uniffi-exported `engine_backend_event(...)`.

### 3.4 Target Repository Layout (After P7)

```
azurose/
├─ Cargo.toml                       # one Rust workspace (exclude = ["legacy"] while legacy exists)
├─ rust-toolchain.toml
├─ crates/
│  ├─ azurose-core/                 # merged pure logic, feature-gated platform bits
│  ├─ azurose-engine/               # coordinator, Command/Event, queue, crossfade policy, workers
│  ├─ azurose-audio-mpv/            # MpvBackend (Linux + Windows), video.rs (dormant until P10)
│  ├─ azurose-audio-linux/          # alsa_direct, alsa_mixer, pipewire_bridge, device_reservation
│  ├─ azurose-online/               # artwork/lyrics lookup, playlist import, innertube, ytm (feature, P10), discord_rpc
│  ├─ azurose-platform-linux/       # MPRIS, tray, portal, single instance, power, gpu policy, malloc tuning
│  ├─ azurose-platform-windows/     # SMTC, tray, single instance, WASAPI device enum (P8)
│  ├─ azurose-usb/                  # Android userspace USB audio
│  ├─ azurose-bridge/               # cdylib + staticlib: frb API + uniffi foreign traits
│  └─ azurose-cli/                  # headless engine harness for tests/perf (P3)
├─ app/                             # Flutter application
│  ├─ pubspec.yaml
│  ├─ lib/
│  │  ├─ main.dart
│  │  ├─ app/                       # composition root: app, router, shell, shortcuts, lifecycle (§3.8)
│  │  ├─ core/                      # bridge wrappers, projection store, action catalogue, platform caps, l10n (§3.8)
│  │  ├─ features/                  # library, player, playlists, search, stats, settings, tag_editor, onboarding, ytm (§3.8)
│  │  └─ src/rust/                  # frb-generated bindings (committed; CI checks freshness)
│  ├─ linux/ windows/ android/ ios/ # runners (Linux runner calls Rust pre-init before GTK)
│  ├─ rust_builder/                 # cargokit glue
│  ├─ test/                         # widget + golden tests
│  └─ integration_test/
├─ packages/
│  ├─ azurose_ui/                   # thin M3 Expressive theme layer on official material_ui + composite widgets (§3.6)
│  └─ azurose_platform/             # plugin: android/ (Kotlin Media3 service), ios/ (Swift AVAudioEngine)
├─ contracts/fixtures/              # synthetic backup ZIPs, settings/library/stats JSON from iced 1.0.0 & Compose 1.0.1
├─ tools/
│  ├─ perf/                         # linux-measure.sh, android-measure.sh, windows-measure.ps1
│  ├─ lint/                         # structure checks: Dart imports + file size, crate deps, feature READMEs (§3.8)
│  └─ version/                      # bump script: Cargo + pubspec (+ versionCode)
├─ packaging/linux/                 # adapted to the Flutter bundle layout (P5)
├─ packaging/windows/               # Inno Setup script (P8)
├─ docs/  docs/adr/  Guideline.md  README.md  .github/workflows/
```

The Dart, package and crate internals follow §3.8. If this tree and §3.8 ever disagree, §3.8 wins.

**Transitional layout (P0–P6):** the iced app stays at `crates/azurose-app` until gate G1. The Android repo lives
at `legacy/android/` (subtree). After G1, the iced app moves to `legacy/desktop-iced/` and leaves the workspace (done 2026-12-12, D-21).

### 3.5 Old → New Module Map

Since G1 the `azurose-app/src/…` sources below are at `legacy/desktop-iced/src/…`.

| Today | Target | Phase |
|---|---|---|
| `azurose-app/src/controller/*` (minus iced glue) | `azurose-engine` | P3 |
| `azurose-app/src/playback/{queue,crossfade,library_view}.rs` | `azurose-engine` (paging queries reconciled with Android `library_view.rs`) | P3 |
| `azurose-app/src/media/*` fetch logic | `azurose-engine` / `azurose-online`; UI image caches are dropped (Flutter's image cache replaces them) | P3 |
| `azurose-app/src/{app,features,overlays,ui,theme,motion}` | Rewritten in Dart (`app/lib`, `packages/azurose_ui`); iced source frozen in `legacy/` | P4–P5 |
| `azurose-app/src/devshot.rs` | Flutter golden tests + `AZUROSE_SHOT` in-app capture | P4 |
| `azurose-audio/src/{libmpv,mpv_engine,video}.rs` | `azurose-audio-mpv` | P3 |
| `azurose-audio/src/{alsa_direct,alsa_mixer,pipewire_bridge}.rs` | `azurose-audio-linux` | P3 |
| `azurose-linux/src/{artwork_lookup,lyrics_lookup,playlist_import,innertube_http,ytm,discord_rpc}` | `azurose-online` | P3 |
| `azurose-linux/src/{mpris,tray,portal,single_instance,gpu_policy,power_profile,malloc_tuning,device_reservation}` | `azurose-platform-linux` (`device_reservation` → `azurose-audio-linux`) | P3 |
| Android `rust/azurose-core` | merged into `crates/azurose-core` | P2 |
| Android `rust/azurose-ffi` | UI-facing parts → frb API; service-facing parts → uniffi in `azurose-bridge` | P4/P6 |
| Android `rust/azurose-usb` | `crates/azurose-usb` | P6 |
| Android Kotlin `playback/` | `packages/azurose_platform/android` (see Appendix C) | P6 |
| Android Kotlin `feature/`, `ui/`, most of `app/` | Deleted (Flutter replaces them) | P7 |
| Android Kotlin `online/` | Deleted; Rust `azurose-online` is used instead | P6 |

### 3.6 UI Direction: Material 3 Expressive, Official Flutter Support Only (Owner Decision, 2026-12-11)

The rewrite targets **Material 3 Expressive**, but **only as far as the official Flutter Material library supports it**.
Nothing Expressive is built by hand:
- Where the official library has not shipped an Expressive component yet, the app uses the baseline M3 counterpart.
- That counterpart is swapped out when the official component lands.

The rewrite does not port the iced 1.0 look. `Guideline.md` §4 describes the iced app and **does not apply to Flutter
code**; WP7.4 replaces it with the rules below.

**Source of truth: the official `material_ui` package.** Since the 2026 decoupling, Flutter's Material widgets live in
the Flutter-team package [`material_ui`](https://pub.dev/packages/material_ui), and Expressive work happens there.
As of 2026-12-11 the latest version is 1.13.0, which needs Flutter 3.47 / Dart 3.13. It ships these Expressive pieces:

| Shipped officially | `material_ui` version |
|---|---|
| `StyleVariant` enum (Material 3 vs Material 3 Expressive) | 1.2.0 |
| Expressive `IconButton` | 1.5.0 |
| `MaterialShapes`, `RoundedPolygon`, `CornerRounding`, `MaterialShapeBorder` (shape catalogue; morphs when lerped) | 1.8.0 |
| `Springs`: Expressive spring motion tokens (standard and expressive schemes) | 1.11.0 |
| Expressive `ElevatedButton` with selectable states | 1.11.0 |
| Expressive `FilledButton`, `FilledButton.tonal`, `OutlinedButton` with selectable states | 1.13.0 |

**Not shipped yet:**
- connected button groups
- split button
- loading indicator (shape morph)
- wavy progress indicator
- FAB menu
- docked and floating toolbars
- Expressive navigation rail and navigation bar
- Expressive slider

Re-check this list at P1 and on every upgrade (V-15).

**Rules**
1. Apply the **Expressive style variant app-wide** through the theme (`StyleVariant`, using the exact API of the pinned
   version), and use the official `Springs` motion tokens.
2. **Use official components only.** If an Expressive component has not shipped, use the baseline M3 component from the
   mapping table below and record it in the Expressive adoption table.
3. **Never hand-build an Expressive component**, and do not add third-party Expressive packages such as
   `material_3_expressive` (O-13).
4. **Customise only through theme APIs and official tokens:** `ThemeData`, `ColorScheme`, `TextTheme`, component
   themes, `MaterialShapes`, `Springs`. Do not restyle components beyond what those APIs expose. No hardcoded colours,
   font sizes or radii.
5. **One design on every platform.** Android, iOS, Linux and Windows all get the same UI: no Cupertino, no Fluent.
6. **No blur or glass effects.** This is also a performance rule (§7.3).
7. **Material Symbols Rounded** (subset) and **Roboto**, which also covers Vietnamese diacritics.
8. **Not in scope:** the iced 1.0 custom styling (floating pill tracks, "no borders at rest" rules, custom sliders and
   play button) and any custom design-system kit.

**Colour**
- Seed: Rust `scheme_seed()`. This is the cover accent when `AccentFromCover` is on and the cover has a usable hue;
  otherwise it is the default accent.
- Scheme: `ColorScheme.fromSeed(seedColor: seed, brightness: …, dynamicSchemeVariant: DynamicSchemeVariant.tonalSpot)`.
  This is the same Tonal Spot variant the apps use today.
- Brightness follows the existing `ColorScheme` setting (System/Dark/Light). Both settings keep their on-disk keys.
- The seed changes only when the track changes, so theme rebuilds are rare. `MaterialApp`'s built-in theme animation
  handles the transition.
- Android 12+ wallpaper colours (Material You) are not in parity scope (O-11).
- The scheme variant stays Tonal Spot for continuity with 1.0. Switching to a more Expressive-leaning variant
  (`vibrant` or `expressive`) is O-14.

**Layout by window size class**

| Class | Width | Navigation | Now playing | Library |
|---|---|---|---|---|
| Compact | < 600 dp | `NavigationBar` | Mini player above the bar; full player as a full-screen route | Single pane |
| Medium | 600–839 dp | `NavigationRail` | Bottom player bar | Single pane, grid |
| Expanded | 840–1199 dp | `NavigationRail` with labels | Bottom player bar | List-detail |
| Large / Extra-large | ≥ 1200 dp | Extended `NavigationRail` (UX-D2; collapses to 80 dp while the supporting pane is open) | Bottom player bar; queue or lyrics in a supporting pane | List-detail + supporting pane |

Desktop windows normally open in Expanded or Large. The desktop mini player is a separate small window that uses the
compact components.

**Component mapping (iced 1.0 element → official component today → Expressive target)**

| iced 1.0 element | Use now (official `material_ui`) | Swap to when officially shipped |
|---|---|---|
| Top-bar tabs | `NavigationBar` / `NavigationRail` (extended on Large) | Expressive navigation rail / navigation bar |
| Play / pause | Expressive `IconButton` (filled, large), using selectable state for the toggle | — |
| Previous / next, shuffle, repeat | Expressive `IconButton`s (selectable state for toggles) | Connected button group |
| Secondary actions | Expressive `FilledButton.tonal`, `OutlinedButton`, `ElevatedButton`; `TextButton` | — |
| Segmented controls | `SegmentedButton` | Connected button group |
| "Play / Shuffle" + more options | `FilledButton` + `MenuAnchor` | Split button |
| Player bar | `Material` surface container holding Expressive buttons | Docked toolbar |
| Fullscreen player actions (queue, lyrics, like) | Expressive `IconButton`s | Floating toolbar |
| Create actions on mobile | `FloatingActionButton` | FAB menu |
| Seek and volume | `Slider` | Expressive slider |
| Buffering, scanning, batch progress | `LinearProgressIndicator` / `CircularProgressIndicator` | Wavy progress indicator / loading indicator |
| Filter chips | `FilterChip` / `ChoiceChip` | — |
| Dropdowns | `DropdownMenu` | — |
| Context menus | `MenuAnchor` (right-click on desktop, long-press on mobile) | — |
| Modals and pickers | `AlertDialog`, `Dialog`, `Dialog.fullscreen` on compact, `showModalBottomSheet` | — |
| Toasts | `SnackBar` | — |
| Tooltips | `Tooltip`. Kept rule: every icon button has one, with its keyboard shortcut on desktop | — |
| Search | `SearchBar` / `SearchAnchor` | — |
| Settings rows | `ListTile` + `Switch` / `Checkbox` / `Radio` | — |
| Album cards | `Card` (filled); the cover may be clipped with an official `MaterialShapes` shape via `MaterialShapeBorder` | — |
| Reorderable queue | `ReorderableListView` | — |
| In-page tabs | `TabBar` | — |
| Scrollbars | `Scrollbar`, always visible on desktop | — |

**Custom widgets are allowed only where Material has no component at all:**
- cover image
- synced lyrics view
- PEQ response graph
- stats charts
- recap story
- desktop title bar
- mini-player window

They may use only scheme colour roles, `TextTheme` styles, official `MaterialShapes` and `Springs`. They must never
imitate an Expressive component that `material_ui` has not shipped.

**Desktop specifics**
- `VisualDensity.compact` on Linux and Windows; standard density on mobile.
- Hover and focus state layers on every interactive element, and full keyboard focus traversal.
- `Shortcuts` and `Actions` cover the README shortcut table.
- The borderless title bar is a `surface` region with official Expressive `IconButton`s for minimise, maximise and close.

**Accessibility**
- 48 dp minimum touch targets on mobile.
- `Semantics` labels on every custom widget.
- Text scale up to 200 % on mobile without clipping.
- Contrast comes from the scheme roles, never from hand-picked colours.

**Review**
- Golden tests per screen: light and dark, two different seeds, compact and expanded sizes.
- The owner signs off each screen before its WP counts as done.

**Expressive adoption table (living list).** Every row marked "baseline" in the mapping table above is also logged
here. On each Flutter or `material_ui` upgrade:
1. Read the `material_ui` changelog.
2. Swap any component that has now shipped.
3. Update its goldens.
4. Fill in the row.

| Expressive component | Placeholder in use | Shipped in `material_ui` | Swapped in WP / date |
|---|---|---|---|
| Navigation rail / bar (Expressive) | `NavigationRail` / `NavigationBar` | not yet | |
| Connected button group | `IconButton`s, `SegmentedButton` | not yet | |
| Split button | `FilledButton` + `MenuAnchor` | not yet | |
| Docked / floating toolbar | surface container + `IconButton`s | not yet | |
| FAB menu | `FloatingActionButton` | not yet | |
| Expressive slider | `Slider` | not yet | |
| Wavy progress / loading indicator | `LinearProgressIndicator` / `CircularProgressIndicator` | not yet | |

### 3.7 UX Optimization Track (Owner Decision, 2026-12-11)

The rewrite **improves the UX**; it is not a 1:1 port of either app.

**Owner inputs (binding)**

| Topic | Answer |
|---|---|
| How far UX may change | **Unify the information architecture (IA)** across desktop and mobile and rework the main flows. Every existing feature is kept |
| Worst pain points today | **Settings are messy**, **queue / now playing is awkward**, **navigation differs between desktop and mobile**, **search and filtering are weak** |
| When platforms conflict | **Desktop first.** The Expanded/Large layout is the reference design; compact adapts from it |
| Friends' feedback | **No.** The owner's judgement is the only UX review |

**UX principles** (every UI work package follows these)
1. **Music is always one action away.** The current track and play/pause are visible on every screen: the player bar on
   desktop, the mini player on compact.
2. **One IA everywhere.** The same destinations, names, icons and order on every platform. Only the container changes
   with the window size class (§3.6).
3. **Desktop first.** Design Expanded/Large first, with dense lists, hover, right-click and multi-select. Then adapt down
   to compact.
4. **Keyboard complete on desktop.** Every action is reachable by keyboard. Shortcuts appear in tooltips and in the `?`
   sheet.
5. **Fewer, clearer settings.** Good defaults, grouped by what the user wants to do, and searchable. Every setting has
   one line saying what it changes. Settings that don't apply to the platform are hidden through capabilities.
6. **Every state is designed.** Each screen specifies its loading, empty, error and partial states (for example, a scan
   in progress). No screen is just a spinner.
7. **Prefer undo to confirm.** Reversible actions (queue edits, removing from a playlist) happen immediately and offer an
   Undo snackbar. Confirmation dialogs are only for irreversible actions: deleting files or albums, clearing history.
8. **Speed is UX.** Transport reacts instantly (optimistic UI, reconciled by events). Search updates as you type, with a
   target of under 50 ms from Rust. No skeleton shimmer; cached data shows at once.
9. **One action catalogue.** A track, album, artist or playlist offers the same actions in the same order everywhere:
   context menu, long-press, overflow button, multi-select bar. The catalogue is defined once (`core/actions/`, §3.8).

**Proposed unified IA** (a draft; WP4.9 finalises it and the owner approves it at gate G2)

| Destination | Contains | Desktop (Expanded/Large) | Compact |
|---|---|---|---|
| Library | Albums · Artists · Tracks as in-page tabs, each with filter, sort and grid/list view | Rail item 1 | Nav bar item 1 |
| Playlists | Favorites, custom and smart playlists; M3U and backup import entry points | Rail item 2 | Nav bar item 2 |
| Search | Global search with grouped results | Rail item 3, plus a search field in the top app bar (`Ctrl+F` or `/`) | Nav bar item 3 |
| Stats | Listening history, charts and recaps (only when listening stats are on) | Rail item 4 | Nav bar item 4 |
| Settings | Grouped settings (map below) | Rail footer | Nav bar item 5 |
| *Now playing* | Not a destination but a persistent layer: player bar, full player, queue, lyrics | Player bar + supporting pane | Mini player → full player |

Today desktop has top tabs (Albums, Tracks, Artists, Playlists, Stats, YouTube). Android has a bottom bar (Library,
Playlists, Search, Stats or YT Music, Settings). In the unified IA, YTM (P10) is **a source, not a
destination** (O-17, decided). Library gets a Local / YTM source filter and Search gets a YTM result group. `UX_SPEC.md`
reserves both slots from the start.

**Pain point 1: Settings.** Today there are 56 desktop and 42 Android typed settings fields, plus `extra` (counted by WP4.8). Target map:

| Group | Contents (draft; WP4.8 confirms the field list) |
|---|---|
| Playback | crossfade, ReplayGain mode, auto ReplayGain scan |
| Audio output | device, Direct / bit-perfect mode, volume bridge (Linux), USB direct and DSD (Android) |
| Equalizer | its own page: PEQ on/off, profiles, APO/AutoEQ import and export |
| Library | folders (desktop paths; Android MediaStore volumes and SAF folders), watch folders, scan on startup, rescan and prune actions |
| Appearance | colour scheme, accent from cover, animations, title bar and sidebar (desktop) |
| Online sources | artwork, artist-image and lyrics providers, one ordered list per kind; API keys under an "Advanced" expander; YouTube Music as one source row (O-17; hidden until P10) |
| Integrations | tray / minimise to tray, Discord RPC (desktop only) |
| History & recaps | listening stats, recap pop-ups, import / export / clear listens |
| Backup & restore | backup ZIP, M3U import and export |
| Advanced | GPU preference and display backend (Linux), diagnostics and logs |
| About | version, licences, keyboard shortcuts |

- A **settings search field** at the top filters by label and keywords.
- Fields that are UI state rather than settings never appear in Settings. They keep their JSON keys for compatibility.
  `Volume` and `YtmVideoPanelHidden` are UI state (the volume lives on the player bar); `DiscordClientId` is file-only
  (coordinator decisions Q-S2/Q-S3/Q-S5 from WP4.8, 2026-12-13, pending owner review at G2).
  These are `recap_seen_*`, `mini_x/y`, `*_dismissed`, `*_hint_shown`, `library_view`, `library_sort` and
  `sidebar_visible`.

**Pain point 2: Queue and now playing**
- **Desktop player bar.** It contains:
  - cover and title (click opens the full player)
  - transport controls
  - seek bar with elapsed and remaining time
  - volume
  - an **output / bit-perfect status chip**, for example "Bit-perfect · 24/96"; clicking it opens the output options
  - toggles for Queue (`Q`) and Lyrics (`L`)
- **Desktop supporting pane: "Up next | Lyrics"**, available from every screen. "Up next" shows the current track and
  then the queue, with drag reorder, multi-select remove, Clear with Undo, and "Save queue as playlist".
- **Full player.** It shows a large cover, with lyrics side by side on wide windows. On compact it is a full-screen route
  opened by swiping up the mini player, with tabs "Up next | Lyrics | Audio" (Audio holds EQ and output). Swiping down or
  predictive back closes it.
- **Queue model (O-15, decided): two sections.**
  - "Play next" holds the tracks the user inserted, shown above "Next from <album / playlist / artist>".
  - Changing the playback source never discards the inserted tracks.
  - The engine change lands in WP3.2. Whether "Add to queue" appends to the user section or to the end of the
    source section is confirmed in WP4.9. The default is the user section.

**Pain point 3: Navigation mismatch.** The unified IA above solves this. Desktop and compact share destinations, names,
order, icons and the action catalogue.

**Pain point 4: Search and filtering**
- **Global search.** Results are grouped as Tracks / Albums / Artists / Playlists, with type-ahead from Rust and capped
  hits. Keyboard: arrows move, `Enter` plays, `Shift+Enter` adds to the queue. Recent searches are kept as UI state.
- **In-view filtering.** Every library view has a filter field, a sort control (`DropdownMenu`) and a view mode
  (grid/list), always in the same place.
- **Filter chips** (a proposal; the owner approves at G2): Liked, Hi-res (above 16/48), Lossless, DSD, Recently added.

**Other improvements** (proposals; the owner approves at G2)
- **First run.** Desktop: pick music folders. Android: media permission. iOS: pick a folder. Then a non-blocking scan
  banner, and an empty-library state with a clear call to action.
- **Multi-select on desktop.** Shift/Ctrl-click on tracks and albums, with a contextual action bar: Play, Queue, Add to
  playlist, Edit tags.
- **Drag and drop** of tracks and albums onto playlists (navigation items) and onto the queue pane.
- **Motion:** respect the `enable_animations` setting and the system reduce-motion setting.

**UX acceptance metrics** (desktop first; baselines are measured on iced 1.0.0 in WP4.8)

| Task (starting from a running app) | Target |
|---|---|
| Play an album from Library | ≤ 2 actions |
| Find and play a track by name | `Ctrl+F`, type, `Enter` |
| Add the current or selected track(s) to a playlist | ≤ 3 actions |
| Reorder or remove a queue item | 1 drag or 1 action, and it can be undone |
| Switch output device or toggle bit-perfect | ≤ 2 actions from the player-bar chip |
| Change any setting by name | Settings search plus ≤ 1 action |
| Keyboard coverage on desktop | 100 % of the action catalogue |

Each target must also be equal to or better than its iced 1.0.0 baseline.

**Deliverables:**
- `docs/UX_AUDIT.md`, written in WP4.8.
- `docs/UX_SPEC.md`, written in WP4.9.

Both are tracked in git, like this plan. The owner approves `UX_SPEC.md` at **gate G2**, before P5 screen work starts;
from then on it is a coordinator-owned file (§0 rule 4).

### 3.8 Code Organization and Maintainability Standards

**Goal:** a new contributor or agent finds any feature's code in under a minute, and can change it without touching
unrelated files.

**Vertical slice map.** A feature has the same name at every layer:

| Feature | Dart (`app/lib/features/`) | Bridge (`azurose-bridge/src/api/`) | Engine (`azurose-engine/src/handlers/`) | Core (`azurose-core/src/`) |
|---|---|---|---|---|
| Library | `library/` | `library.rs` | `library.rs` | `library.rs`, `scanner/` |
| Player (now playing, queue, lyrics) | `player/` | `engine.rs`, `player.rs` | `playback.rs`, `lyrics.rs` | `lyrics.rs`, `session.rs` |
| Playlists | `playlists/` | `playlists.rs` | `playlists.rs` | `collections.rs`, `smart.rs`, `playlist_io/`, `zip_archive/` |
| Search | `search/` | `search.rs` | `library.rs` (queries) | `library.rs` |
| Stats & recaps | `stats/` | `stats.rs` | `listens.rs` | `listens/`, `stats.rs` |
| Settings | `settings/` | `settings.rs` | `settings.rs` | `settings.rs` |
| Appearance / theme | `settings/appearance/`, `azurose_ui/theme/` | `theme.rs` | `settings.rs` | `scheme_seed` + cover palette (`ui_scheme.rs` is deleted in P7, O-12) |
| Equalizer and output | `settings/equalizer/`, `player/output/` | `peq.rs`, `audio.rs` | `audio.rs` | `peq.rs` |
| Tag editor | `tag_editor/` | `tags.rs` | `tags.rs` | `tag_writer.rs` |
| Onboarding | `onboarding/` | `library.rs` | `library.rs` | `scanner/` |
| YTM (P10) | `ytm/` | `ytm.rs` | `ytm.rs` | — (in `azurose-online`) |

**Dart app layout**

```
app/lib/
├─ main.dart                 # bootstrap only: init bridge, build theme, runApp
├─ app/                      # composition root
│  ├─ app.dart               # MaterialApp + theme wiring
│  ├─ router.dart            # every route in one place (O-16)
│  ├─ shell/                 # adaptive scaffold, destinations, player bar host, supporting pane host
│  ├─ shortcuts/             # global Intents / Actions / Shortcuts
│  └─ lifecycle.dart         # AppLifecycleState and focus → SetPlaybackTickMode
├─ core/                     # shared code, no pages
│  ├─ bridge/                # the ONLY importer of src/rust; thin typed wrappers
│  ├─ state/                 # projection store (snapshot + events), base providers
│  ├─ actions/               # action catalogue: TrackActions, AlbumActions, PlaylistActions (§3.7 principle 9)
│  ├─ platform/              # capability queries (BackendCaps, OS)
│  ├─ l10n/                  # app_en.arb + generated localizations
│  └─ util/
├─ features/
│  └─ <feature>/
│     ├─ <feature>.dart      # public barrel: routes + entry widgets ONLY
│     ├─ README.md           # ≤ 30 lines: purpose, routes, commands sent, events and selectors read
│     ├─ application/        # notifiers/controllers: selectors + command dispatch
│     └─ presentation/
│        ├─ pages/           # one page per file (*_page.dart)
│        ├─ sections/        # large parts of a page (*_section.dart)
│        ├─ widgets/         # feature-private widgets
│        └─ layouts/         # compact / expanded variants where they differ
└─ src/rust/                 # generated by frb, never edited by hand
```

**Package layouts**
- `packages/azurose_ui/lib/`:
  - `theme/`: `build_theme.dart`, `color.dart`, `typography.dart`, `motion.dart`, `shapes.dart`
  - `scroll/`: `lenis_scroll.dart`, `lenis_math.dart`, `lenis_scroll_activity.dart`, `lenis_scroll_driver.dart`, `lenis_scroll_driver_touchpad.dart`, `lenis_pointer_region.dart`, `scroll_glide_scope.dart`
  - `adaptive/`: `window_size_class.dart`, `adaptive_scaffold.dart`
  - `widgets/`: only the composite widgets from WP5.0
  - `icons/`: constants for the Material Symbols subset
  - one barrel file, `azurose_ui.dart`
- `packages/azurose_platform/`:
  - Android: `src/main/kotlin/.../{service,backend,library,usb,dsd,dsp}/`
  - iOS: `Classes/{Backend,NowPlaying,Session,Library}/`

**Dart rules**
1. **Import direction** is `app → features → core / azurose_ui`.
   - `core` never imports `features`.
   - A feature imports another feature only through that feature's barrel `<feature>.dart`, for example to navigate.
   - Only `core/bridge` imports `src/rust`.
2. **Widgets are dumb.** Pages read selectors and call their feature's `application/` layer. No bridge calls, business
   logic or async work inside widgets.
3. **One public widget per file.** Soft limit 300 lines, hard limit 500 lines (generated code is exempt).
4. **Naming:** `snake_case.dart`, with the suffixes `_page`, `_section`, `_tile`, `_card`, `_sheet`, `_dialog`, `_menu`,
   `_controller`, `_notifier`, and `_state` for pure state classes and helpers in `application/` (no providers, no
   bridge calls; D-28).
5. **Every user-facing string lives in ARB** (`core/l10n/app_en.arb`; English only for now). No string literals in
   widgets.
6. **Lints:** `flutter_lints` plus `strict-casts`, `strict-inference`, `strict-raw-types`, `prefer_const_constructors`
   and `always_use_package_imports`. CI allows zero warnings. Generated code is excluded.
7. **Tests mirror `lib/`** (`test/features/<feature>/…`). Goldens live in `test/goldens/<feature>/`.
8. **One Riverpod style** (O-05, decided). Agents trained at different times mix styles, so the style is pinned:
   - `flutter_riverpod` 3.x with **manual** declarations: `Provider`, `NotifierProvider` / `AsyncNotifierProvider`,
     `StreamProvider` for engine events. No `riverpod_generator` / `build_runner`: frb is already the codegen step.
   - No legacy APIs (`StateProvider`, `StateNotifierProvider`, `ChangeNotifierProvider` from `legacy.dart`).
     No experimental features (offline persistence, mutations).
   - Riverpod 3 retries failed providers automatically. Set the retry policy explicitly in the root `ProviderScope`,
     with no automatic retry for providers that wrap engine commands.
   - High-frequency values (position ticks, levels) use a plain `ValueNotifier` exposed by `core/state`, not a
     provider rebuild per tick.
   - Routing uses `go_router` 18.x (O-16, decided). All routes are declared in `app/router.dart`.

**Rust rules**
1. **Crate dependency graph (§3.4):** `core ← engine ← bridge`. `audio-*`, `platform-*` and `online` plug into the
   engine through traits. `core` has no platform I/O outside feature gates.
2. **Protocol and handler layout.**
   - `azurose-engine/src/protocol/{command,event,snapshot}.rs` defines the protocol.
   - Variants are grouped in domain submodules that mirror `Architect.md` §2: transport, audio, collections, library,
     history, settings.
   - Handlers live in `src/handlers/<domain>.rs`.
3. **`pub(crate)` by default.** Each `lib.rs` documents the crate's public surface.
4. **One concept per module directory.** `mod.rs` holds only re-exports and docs. Files have a soft limit of 600 lines.
   Oversized files are split when a WP touches them, for example the Android `ytm/parse.rs` (2,014 lines) and `replaygain.rs`
   (1,238 lines).
5. **Tests:** a `tests.rs` submodule per module (the Android style) rather than large inline blocks; integration tests
   in `crates/<crate>/tests/`.
6. **Errors:** one `thiserror` enum per crate. The bridge maps it to stable `BridgeError` codes.

**Enforcement** (in CI, with no extra dependencies)
- `tools/lint/check_dart_imports.dart` checks Dart rule 1 and the file-size limits.
- `tools/lint/check_crate_deps.sh` reads `cargo metadata --locked --no-deps` (direct workspace edges, including dev,
  build and target-specific ones) to catch forbidden edges, such as `core` depending on
  `azurose-engine`, `flutter_rust_bridge` or `uniffi`, or any crate depending on iced. Core already depends on `tokio`
  unconditionally; WP2.8 makes it optional "where possible", and only after that is "core → tokio without the feature" added as a check.
- A check that every feature has a README.
- Allowlists (`tools/lint/dart_allowlist.txt`, `tools/lint/rust_size_allowlist.txt`) list existing offenders only; an
  entry that no longer matches a finding fails the check, and the Dart check enforces the full §3.8 directory tree.
- The cross-review (`AGENTS.md` review brief) checks Dart rules 2–5 and rule 8 on every WP.

**Documentation that keeps it maintainable**
- Every feature has its `README.md`.
- The vertical slice table moves into `Guideline.md` §3 at P7 (WP7.4).
- Accepted decisions become ADRs in `docs/adr/NNNN-<title>.md`. This plan is the working document; ADRs are the
  durable record.

---

## 4. Phases and Work Packages

> **Ordering logic:**
> - P0 is cheap and useful whatever P1 shows.
> - P1 runs **before** the core merge, so that the merge does not have to keep the frozen legacy apps compiling if
>   Flutter is a Go.
> - P2 and P3 are useful even if Flutter later fails.
> - **Order changed by D-27 (2026-12-14):** P10 (YTM) runs right after P6 and before the P7 cutover, so 2.0.0 ships
>   with YouTube Music on Linux and Android. iOS (P9) follows P7, and Windows (P8) is the last phase. Phase numbers
>   stay as they are.

### P0 — Monorepo Consolidation (1–3 days)

**Goal:** both codebases live in `Okarin2507/azurose`, both keep building, and the Android repo is archived.

- [x] **WP0.1 Import Android with history.** Imported from the owner's local repo (branch `release/1.0.0`, after committing its unreleased work as `21a4add`), not from GitHub `main`, which holds only a squashed 1.0.0 commit.
  - `git subtree add --prefix=legacy/android https://github.com/Okarin2507/azurose-android main`.
  - Add `exclude = ["legacy"]` to the root `[workspace]`.
  - Verify that `legacy/android/rust` still builds as its own workspace.
- [x] **WP0.2 CI split.** The legacy release workflow builds signed artifacts only (explicit `version_code` input, no tags or releases, because `v*` tags belong to the desktop app). Secrets copied to `azurose` on 2026-12-11 (recovered from the `azurose-android` secrets; keystore verified against the 1.0.0 APK signer).
  - Desktop `rust.yml`: path filters exclude `legacy/**` and `app/**`.
  - Move the Android workflows to `.github/workflows/legacy-android*.yml`, with paths fixed to `legacy/android/**` and
    triggers reduced to `workflow_dispatch` only (frozen).
  - Copy the secrets (`ANDROID_KEYSTORE_*`, `ANDROID_KEY_*`, `FANART_KEY`) to the `azurose` repo settings.
    **The owner does this by hand.**
- [x] **WP0.3 Freeze tags.** Tags `legacy-desktop-1.0.0` → `3adb05e` and `legacy-android-1.0.1` → `21a4add`, pushed with the P0 merge.
  - Tag the current heads `legacy-desktop-1.0.0` and `legacy-android-1.0.1`.
  - Record the existing Android `versionCode` values used in releases, because section 10.2 needs the maximum.
- [x] **WP0.4 Docs.** README section, archive notice (`azurose-android` `c450e5c`), and the repo archived on GitHub.
  - Root README: a short "Platforms" section pointing to `legacy/android` for now.
  - Archive notice in `azurose-android`'s README. **The owner archives the repo on GitHub.**
- [x] **WP0.5 Toolchain pin.** Add `rust-toolchain.toml`: pin one toolchain for builds (the Android CI uses 1.99.1;
  keep `rust-version = "1.89"` as MSRV in Cargo), plus the NDK version `27.3.13750724` for Android builds.

**Exit:** `cargo test --workspace` is green at the root, `legacy/android` builds through `workflow_dispatch`, and
`azurose-android` is archived.

**Prerequisite (coordinator, on `main` — before D-20; the coordinator now works on `dev` — before any WP worktree exists):**
- Commit the shared agent docs: `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `docs/DEVELOPMENT.md`, this plan and the
  `.gitignore` change. These have been tracked since 2026-12-11.
- WP worktrees only contain tracked files, so no agent can follow this plan until these are committed.

**Agent brief (P0):**
```
Read docs/FLUTTER_MIGRATION_PLAN.md §0–§3 and §4/P0. Execute WP0.1–WP0.5 in order on branch p0/monorepo.
Import azurose-android via git subtree at legacy/android (keep history). Do not modify any source under
crates/ or legacy/android except build/CI paths. List manual steps for the owner (secrets, archiving) at the
end instead of attempting them. Verify: cargo test --workspace at root; cargo build inside legacy/android/rust.
```

---

### P1 — Flutter Feasibility Spike + Gate G1 (1–2 weeks, +1–2 weeks optional optimization)

**Goal:** real measurements and architecture proofs before the project commits to Flutter. Spike code lives on branch
`spike/flutter` in `spike/` and is **thrown away** after the gate. Only learnings and scripts are kept.

**WPs:**
- [x] **WP1.1 Baselines.** Done: `tools/perf/{linux,android}-measure.sh`, `tools/perf/baselines.md` (iced 1.0.0 on the main machine, Compose 1.0.1 on the reference phone).
  - Write `tools/perf/linux-measure.sh`, using the README method: sample `/proc/<pid>/smaps_rollup` PSS/RSS/anon once per
    second, and CPU from `utime+stime` in `/proc/<pid>/stat`.
  - Write `tools/perf/android-measure.sh`, using `dumpsys meminfo <pkg>` (total PSS), `am start -W` (cold start) and APK size.
  - Measure the **iced 1.0.0 release binary** and the **Compose 1.0.1 release APK** on the owner's machine and phone, with the
    same library. Store the results in `tools/perf/baselines.md`. These are kept after the spike.
- [x] **WP1.2 Linux spike app.** Done (spike deleted at G1; last state `11d1058`).
  - Flutter Linux app plus a frb crate that links the current desktop crates (`azurose-core`, `azurose-audio`).
  - Album grid from the real `library.json`: paged from Rust, covers via `Image.file(path, cacheWidth: …)`.
  - Now-playing bar: play album, pause, seek, volume, next, and a PEQ preset toggle.
  - 250 ms position ticks with Dart-side interpolation.
  - Pin Flutter ≥ 3.47 and the latest `material_ui`. Build the spike UI only from official `material_ui` widgets with
    the Expressive style variant and `Springs` (§3.6). This doubles as an early look at the UI direction on Linux.
- [x] **WP1.3 Linux desktop integration checks.** Done: all pass except the folder chooser (not implemented in the spike), `docs/P1_REPORT.md` §3. The Avalonia lesson; record pass or fail for each item:
  - Borderless window with custom drag and resize on the owner's Wayland session, and on X11 if available.
  - Fractional scaling at 125 % and 150 %, with crisp text and icons.
  - **Vietnamese IME** (fcitx5 and/or ibus) in a search `TextField`.
  - Drag-and-drop of audio files onto the window.
  - File and folder chooser through the XDG portal (Rust `ashpd` called from Dart, or a Flutter plugin).
  - MPRIS and the tray still work while the Flutter GTK main loop runs (zbus and ksni on Rust threads).
  - Impeller vs Skia/GL renderer on Linux: measure both if the Flutter version allows a choice.
- [x] **WP1.4 Android architecture proof.** Done: (a)–(d) pass on the reference phone.
  - One `cdylib` that exports **both** a frb API and a uniffi foreign trait.
  - A toy Rust engine singleton (queue of 3 local tracks) drives a Kotlin `MediaSessionService`/ExoPlayer through the
    foreign trait.
  - Flutter shows the state.
  - Tests:
    - (a) Kill the Activity while playing (swipe away, or `adb shell am kill` while backgrounded) → playback continues.
    - (b) A headset or Bluetooth next button → Kotlin → Rust → ExoPlayer.
    - (c) Reopen the app → Flutter re-attaches and shows the correct state (snapshot + `seq`).
    - (d) Only one engine instance exists (log the instance pointer from both sides).
- [x] **WP1.5 Measurements.** Done: `docs/P1_REPORT.md` §2; EQ / volume latency carried to P4.
  - Run the section 7.1 metrics on both spikes.
  - Frame timings come from `SchedulerBinding.addTimingsCallback`, written to a file when `AZUROSE_PERF_LOG` is set, during
    a scripted scroll over 1,000 covers.
  - Seek latency is the time from the command timestamp to mpv's `playback-restart` event (Linux) or ExoPlayer's
    `onPositionDiscontinuity` (Android).
- [x] **WP1.6 Gate report.** Done: `docs/P1_REPORT.md`. Write `spike/REPORT.md`, with a copy kept in `docs/` (tracked): a metrics table against the
  thresholds, a pass/fail list for WP1.3 and WP1.4, the chosen Flutter version and renderer, and the risks found.

**Gate G1 (owner decides):**

| Outcome | Action |
|---|---|
| All thresholds and proofs pass | **Go** → P2. Move `crates/azurose-app` to `legacy/desktop-iced/` and drop it from the workspace. Delete the spike. |
| Any threshold misses | **Optimization round, 1–2 weeks** (owner's choice). Levers: renderer choice; image cache cap; `cacheWidth`; fewer and lighter packages; font subsetting; malloc arena cap in the Linux runner; lazy engine init; Dart VM heap flags (investigate). Then re-measure. |
| Still missing after optimization | Return to the owner with the data. Options: (a) Go anyway with relaxed budgets; (b) **No-Go**: unfreeze the legacy apps and run P2–P3 with iced and Compose as engine clients (Plan B, section 12); (c) evaluate Compose Multiplatform. |
| WP1.4 fails (frb + uniffi cannot share one library) | Not a No-Go by itself. Fall back to frb for Dart plus hand-written JNI (`jni` crate) for the Kotlin service and a C ABI for Swift. Re-plan P4/P6/P9. |

**Agent brief (P1, example for WP1.2):**
```
Read docs/FLUTTER_MIGRATION_PLAN.md §0–§3, §7 and §4/P1. Execute WP1.2 on branch spike/flutter under spike/.
This is throwaway spike code: optimize for measurement fidelity, not polish. Use flutter_rust_bridge v2 with
cargokit; link the existing crates/azurose-core and crates/azurose-audio without modifying them. Never block
the Dart UI thread; pass cover file paths, never image bytes; page album lists from Rust. Report the exact
Flutter/frb versions used and any API friction.
```

---

### P2 — Core Unification and Contract Lock (3–5 weeks)

**Goal:** one `crates/azurose-core` that serves every platform, contracts protected by fixtures, and the Track ID scheme
decided.

- [x] **WP2.1 Contract fixtures (do first).**
  - Using scratch app dirs (`AZUROSE_APPDIR` on desktop; a fresh install on an emulator for Android), generate
    **synthetic** data with each frozen app (iced 1.0.0, Compose 1.0.1):
    - liked tracks, playlists with custom covers, smart playlists
    - settings, including platform-specific keys
    - listens across two years, PEQ profiles
    - a session
    - an exported backup ZIP
  - Store the results under `contracts/fixtures/{desktop-1.0.0,android-1.0.1}/`, scrubbed of personal paths.
  - Write tests in `crates/azurose-core/tests/contracts.rs`:
    - read every fixture, write it back, then diff semantically; unknown keys must survive through `extra`
    - cross-import: desktop backup → Android path mapping and back
  - The tests are expected to fail where the current desktop core cannot read Android-only fields. Capture those failures
    as the work list.
- [x] **WP2.2 Decide O-01; record O-02 and O-03 (decided, §5.3) as ADRs.** Writing the ADRs is the WP. Get the owner's approval before WP2.4.
- [x] **WP2.3 Module merges, low risk first.** Each merge is its own PR. Port the tests from both sides into the merged
  module.
  1. `ui_scheme` (identical), `listens/import/*` (near-identical), `listens/{mod,time,recap,store}` plus Android-only
     `listens/history.rs`
  2. `covers/*`, keeping Android's `covers/tests.rs`; `artist_images`; `collections`; `error_log`
  3. `peq` (diff: 1,476 lines). Keep the feature superset, and add a property test proving biquad coefficients match the
     chosen reference for all filter types.
  4. `lyrics`, `smart`, `stats`, `session`
  5. `tag_writer`, with a path- and fd-based I/O abstraction because Android writes through SAF file descriptors.
     It also carries the ReplayGain tags on every platform (ADR 0003 R3/R4): `REPLAYGAIN_*`, and Opus `R128_*` (Q7.8).
- [x] **WP2.4 Contract-critical merges.**
  - `models`, `settings`, `library`: build one struct per store holding the **superset of known fields**. Platform-only
    fields stay typed but are ignored elsewhere. Unknown fields round-trip through `extra`. Keep camelCase/PascalCase rules
    exactly.
  - Unify the storage layer on `json_store` (atomic + `.bak`), absorbing Android `fsutil.rs` where it overlaps.
  - `paths.rs`: add Android, Windows and iOS app-dir resolution (Windows per O-04, decided).
- [x] **WP2.5 Backup and playlist I/O.**
  - Target API: Android `backup/{export,import,merge,remap,path_mapper,cover_names}` semantics, implemented on top of the
    desktop **hardened** `zip_archive/` (keep every security check in Guideline invariant 5) and `playlist_io/m3u.rs`,
    reconciled with Android `m3u.rs`.
  - One `path_mapper`, which must also handle Windows separators, drive letters and case-insensitivity, plus the new
    `root:` IDs (O-02).
- [x] **WP2.6 Scanner.**
  - Introduce a `TrackSource` abstraction:
    - `DirectoryWalker` (desktop and iOS roots) with an optional `fs-watch` feature (`notify`, from `watcher.rs`)
    - `ExternalFeed` (Android MediaStore/SAF pushes entries; `UriOpener` stays)
  - Merge `discovery`, `grouping`, `metadata`, `prune` and `cover_extract`. Keep Android's `scan.rs`, `scan_tests.rs` and `scanner/tests.rs`.
- [x] **WP2.7 Android-only modules into core behind features.**
  - `dsd_file`, `dsd_pcm` behind feature `dsd`.
  - `r128` (O-03, decided: in-process `r128` on every platform).
    - Compare `r128` against `rsgain` on a synthetic sample set: track gain, album gain and peak.
    - Record the results in the handoff.
    - The desktop `rsgain` runner is deleted only if the values agree. Otherwise stop and report (house rule 7).
    - **R4 (ADR 0003): every platform writes the scan result into the file's metadata** (`REPLAYGAIN_*`, Opus
      `R128_*`), through the `tag_writer` merged in WP2.3 item 5. Android no longer keeps gains only in `library.json`.
      A failed write never damages the file and is reported per file. Tests: write-then-read per format on the path and
      the fd backend, and a failure-injection test on both.
    - Cache and permissions (ADR 0003 R4), each with a test:
      - after a scan, `library.json` holds the gain, and a later rescan takes the tag from the file, unless the last
        write failed (then the cached value stays);
      - a refused or unwritable file gives a per-file error and keeps the cached value; an unattended scan reports
        "needs permission" instead of asking;
      - an Android 1.0.1 `replayGain` value in `library.json` loads as a cache entry and is overwritten by the next
        scan; the load does not fail.
  - `library_view` goes to the engine in P3; park it in core until then.
  - Leave `playlist_import.rs` and `ytm/` in core temporarily; P3 moves them to `azurose-online`.
- [x] **WP2.8 Feature flags and dependencies.**
  - Make `tokio`, `notify` and `flate2` optional where possible.
  - Proposed features: `fs-watch`, `dsd`, `rg-scan` (Symphonia decode for ReplayGain, ADR 0003 R1), `rsgain` (Linux only, if kept), `fd-io` (Android), `ytm` (off by default until P10).
  - The default build must be the lean, portable one.
- [x] **WP2.9 Cross-target checks.**
  - `cargo check -p azurose-core` for `x86_64-unknown-linux-gnu`, `aarch64-linux-android`, `x86_64-linux-android`
    and `x86_64-pc-windows-msvc` (on CI `windows-latest`), plus `aarch64-apple-ios` (on CI `macos-latest`).
- [x] **WP2.10 Docs.** Update `Architect.md` §8 (contracts) and Guideline invariant 3 (Track ID) per the ADRs.

**Exit:**
- One core exists.
- `cargo test -p azurose-core` passes with `--all-features` and with `--no-default-features`.
- Clippy is clean with `-D warnings`.
- The fixture round-trip and cross-import tests are green.
- The cross-target checks are green.
- The ADRs are merged.

**Agent brief (P2, module merge template):**
```
Read docs/FLUTTER_MIGRATION_PLAN.md §0–§3, §5, §4/P2 and Appendix A. Execute WP2.3 item <N> (<module>) on
branch p2/wp2.3-<module>. Inputs: desktop crates/azurose-core/src/<module> and legacy/android/rust/azurose-core/src/<module>.
Produce one merged module that is a feature superset, keeps every on-disk format byte-compatible with both
fixtures in contracts/fixtures, and ports BOTH sides' tests. Do not touch other modules. If the two versions
disagree on behaviour (not just style), list each disagreement with a recommendation instead of choosing silently.
Verify: cargo test -p azurose-core --all-features && --no-default-features; contracts tests; clippy -D warnings.
```

---

### P3 — Engine Extraction and Crate Restructure (2–4 weeks)

**Goal:** a UI-agnostic `azurose-engine` that runs headless, with the crates split along the target map (section 3.5).

- [x] **WP3.1 Crate split, mechanical.**
  - `azurose-audio` becomes `azurose-audio-mpv` plus `azurose-audio-linux`.
  - `azurose-linux` becomes `azurose-platform-linux` plus `azurose-online`.
  - Move `playlist_import.rs` and `ytm/` from core to `azurose-online` (ytm behind a feature that is off by default).
  - Keep the code unchanged apart from paths and visibility.
- [x] **WP3.2 Engine crate.**
  - Move `controller/*` and `playback/{queue,crossfade,library_view}` into `azurose-engine`.
  - Replace iced types (for example `Message::Controller` plumbing) with the plain `Command`, `Event` and `Snapshot`
    types.
  - Keep the actor model, persist worker, listen writer, `seek_guard` and tick modes.
  - Lay the crate out per §3.8: `src/protocol/{command,event,snapshot}.rs` with domain submodules, and
    `src/handlers/<domain>.rs` (one per former `controller/*.rs`).
  - **Queue model (O-15).** Split the queue into a **user section** ("Play next", inserted tracks) and a **source
    context** (the album, playlist, artist or search it came from, plus a position).
    - Playback drains the user section first.
    - Shuffle and repeat apply to the source context only.
    - Add the matching `Command` / `Event` variants and `Snapshot` fields.
  - **Session migration.** The persisted session format gains the split. Loading a 1.0.x single-list session maps it to
    a source context with an empty user section. Add a contract fixture for an old session file
    (`contracts/fixtures/`) and a round-trip test; friends upgrade in place.
- [x] **WP3.3 `PlaybackBackend`.**
  - Introduce the trait and `BackendCaps` (section 3.3).
  - Wrap the existing mpv engine as `MpvBackend`, covering both the spare-instance crossfade and the Direct ALSA path.
  - Port Android `playback/tests.rs` scenarios (queue edits, navigation, session, tracker) as engine tests. They are
    the behavioural spec for mobile.
- [x] **WP3.4 `PlatformServices`.**
  - A trait for media-session publishing, tray, power tier, single-instance forwarding and system colour scheme.
  - Linux implementation from `controller/integrations.rs` plus `azurose-platform-linux`.
- [x] **WP3.5 Paged queries and snapshot.**
  - Note (2026-12-13): WP3.2 already owns `Snapshot` (seq, playback/queue/audio/library-meta fields) and attach; WP3.5 adds the paged queries and any remaining library fields.
  - Add `Snapshot` with `seq`.
  - Add paged album, track and artist queries with sort and filter, and search capped like Android (`MAX_TRACK_HITS`, …).
  - Reconcile desktop `playback/library_view.rs` with Android `library_view.rs`.
- [x] **WP3.6 `azurose-cli`.**
  - A headless harness:
    - `azurose-cli play <folder|album>`
    - `seek`, `next`
    - `--direct <hw:…>`
    - `--events` (prints the event stream)
  - Use it for engine integration tests and to verify gapless, crossfade and Direct ALSA with the USB DAC.
- [x] **WP3.7 Docs.** Rewrite the module tables in `Guideline.md` §1/§3 and `Architect.md` §1–§4 for the new crates.

**Exit:**
- No crate under `crates/` depends on iced.
- Engine tests are green.
- `azurose-cli` plays gapless, crossfades, seeks, and runs Direct ALSA bit-perfect on the owner's DAC.
- Clippy feature matrix is green.

**Agent brief (P3, WP3.2):**
```
Read docs/FLUTTER_MIGRATION_PLAN.md §0–§3, §4/P3 and Architect.md §2. Execute WP3.2 on branch p3/wp3.2-engine.
Move crates/azurose-app/src/controller/* and playback/{queue,crossfade,library_view}.rs (from legacy/desktop-iced
after G1) into crates/azurose-engine. The public API is Command, Event (with seq), Snapshot and engine_init;
no iced types may remain. Preserve behaviour exactly (gapless reconciliation, seek_guard, tick modes, persist
coalescing, clean shutdown). Do not redesign the protocol; list proposed protocol changes separately.
Exceptions that ARE in scope (decided O-15): the two-section queue (user "Play next" section + source context),
its Command/Event/Snapshot additions, and the session-format migration with a contract fixture and round-trip
test, exactly as WP3.2 describes.
Verify with cargo test -p azurose-engine and the existing controller tests moved alongside.
```

---

### P4 — Bridge, Flutter Foundation and UX Spec (3–4.5 weeks)

**Goal:** a production-grade skeleton. The Flutter Linux app opens the real library and plays it, within budget. In
addition, the UX audit and UX spec are approved (gate G2), and the code-structure rules are enforced in CI.

- [x] **WP4.1 `azurose-bridge`.**
  - frb v2 API modules: `api/engine.rs` (`init`, `send`, `events`, `snapshot`), `api/library.rs` (paged queries),
    `api/theme.rs` (seed accent from the cover palette, colour preferences), `api/peq.rs` (curve points), `api/settings.rs`.
  - Also create a stub `api/<feature>.rs` for every other bridge file in the §3.8 slice table, so parallel P5 WPs each
    own one file (§0 rule 4).
  - Build both `cdylib` and `staticlib`.
  - Release profile `release-ffi` with `panic = "unwind"` (D-11).
  - Commit the generated Dart to `app/lib/src/rust/`; CI fails if codegen is stale.
- [x] **WP4.2 App skeleton, laid out exactly as in §3.8.**
  - `app/` with cargokit, plus the `app/`, `core/` and `features/` folders and a feature README template.
  - Projection store (O-05): applies the snapshot, then events.
  - Router (O-16), lifecycle mapped to `SetPlaybackTickMode`, and the `Shortcuts`/`Actions` scaffold.
  - `flutter gen-l10n` with `core/l10n/app_en.arb`, and `analysis_options.yaml` with the §3.8 lints.
- [x] **WP4.3 Linux runner pre-init.** `app/linux/runner/main.cc` calls a Rust C-ABI `azurose_preinit(argc, argv)` before
  `gtk_init`. It must do these things in order:
  1. Single-instance check (forward file args and exit if secondary).
  2. `limit_malloc_arenas()`.
  3. GPU environment policy (PRIME/DRI variables for hybrid laptops).
  4. First-frame light/dark detection (≤ 250 ms).
- [x] **WP4.4 `packages/azurose_ui`: the M3 Expressive theme layer on official `material_ui`** (§3.6).
  - Depend on the pinned `material_ui`. `buildTheme(seed, brightness)` returns a `ThemeData` with:
    - the **Expressive style variant**
    - official `Springs` motion
    - a `ColorScheme.fromSeed(seedColor: seed, brightness: …, dynamicSchemeVariant: DynamicSchemeVariant.tonalSpot)`
      scheme, seeded from Rust `scheme_seed`
  - M3 type scale with bundled Roboto, plus a **subset** of Material Symbols Rounded containing only the glyphs used.
  - Shapes, motion and state layers come from the official tokens. Override them only through theme APIs (§3.6 rule 4).
  - Fill in the Expressive adoption table (§3.6) from the pinned version's changelog.
  - Adaptive scaffold: navigation switches between `NavigationBar`, `NavigationRail` and `NavigationDrawer` by window
    size class (§3.6 table).
  - Cross-check test, informative only until P7: compare Dart `fromSeed` with Rust `material_scheme` for a fixed set of
    seeds and report which roles differ.
  - Do **not** build a component kit, and never build an Expressive component by hand. Official widgets are used directly.
- [x] **WP4.5 Screenshot and golden harness.**
  - Widget golden tests (Linux CI only, for determinism).
  - An in-app `AZUROSE_SHOT=<dir>` plus `AZUROSE_SHOT_STEPS=…` mode that captures through `RenderRepaintBoundary.toImage`,
    replacing `devshot.rs`.
- [x] **WP4.6 Perf harness in CI.** A Linux job runs the app under Xvfb with a seed `AZUROSE_APPDIR`, records PSS and
  startup with `tools/perf/linux-measure.sh`, and posts the result to the job summary. It fails when the result exceeds
  budget + 10 %.
  - Budgets live in one file, `tools/perf/budgets.json`. Cold start under Xvfb/llvmpipe is compared but **not gated**
    (`ci_enforced: false`): the §7.2 number is for the owner's GPU session. A separate CI ceiling, taken from real
    runner runs, needs owner approval. **Owner (2026-12-13, D-23): CI timing is relaxed; no CI cold-start ceiling.**
    PSS uses the D-23 budget below.
- [x] **WP4.7 Linux CI build.** `flutter.yml`: `flutter analyze`, `flutter test`, golden tests, and `flutter build linux --release`.
- [x] **WP4.8 UX audit** (analysis only; it can start in parallel with WP4.1). Deliverable: `docs/UX_AUDIT.md`.
  - Build iced 1.0.0 from the tag `legacy-desktop-1.0.0` in a separate worktree, with a seeded `AZUROSE_APPDIR`.
    Capture every screen via `AZUROSE_SHOT`.
  - Review Compose 1.0.1 from its source, plus any screenshots the owner provides.
  - For each screen record:
    - its purpose and actions
    - which states are covered and which are missing
    - issues by severity, mapped to the four pain points
  - Measure step counts on iced for every task in the §3.7 metrics table. These are the baselines.
  - Inventory every settings field in both apps, and either place it in the §3.7 settings map or mark it as UI state.
- [x] **WP4.9 UX spec.** (Approved by the owner at G2 on 2026-12-13.) Deliverable: `docs/UX_SPEC.md`, built on WP4.8 and §3.7. It must contain:
  - the final IA and navigation per size class
  - the screen inventory
  - wireframe-level layouts for Expanded and Compact (ASCII or annotated screenshots are fine)
  - flows for the four pain points
  - the final settings map
  - the action catalogue
  - the states catalogue
  - the keyboard map
  - UX copy rules
  - which §3.7 proposals are accepted
  
  **Gate G2:** the owner approves it.
- [x] **WP4.10 Structure enforcement.**
  - `tools/lint/check_dart_imports.dart`, `tools/lint/check_crate_deps.sh` and the feature-README check (§3.8).
  - Wire all three into CI.

**Exit:**
- The Flutter Linux app, using the real `~/.azurose`, shows the album grid and plays, pauses, seeks and skips.
- Section 7 Linux budgets are met.
- CI is green, including the structure checks.
- **G2 passed:** `docs/UX_SPEC.md` is approved by the owner.

**Agent brief (P4, example for WP4.1):**
```
Read docs/FLUTTER_MIGRATION_PLAN.md §0–§3, §5, §7, §8 and §4/P4. Execute WP4.1 on branch p4/wp4.1-bridge.
Create crates/azurose-bridge exposing the frb v2 API (engine init/send/events/snapshot, paged library queries,
the cover seed accent for theming, PEQ curve points) on top of azurose-engine; crate types cdylib + staticlib; add the
release-ffi profile with panic = "unwind". Do not change azurose-engine's public API — list needed changes
instead. Commit generated Dart under app/lib/src/rust and add a CI freshness check. Never block the Dart UI
thread; no image bytes or whole-library payloads across FFI. Stop and report if frb cannot express a type
without changing engine types. Verify: cargo test -p azurose-bridge; clippy -D warnings; flutter analyze.
```

**Agent brief (P4, WP4.8 UX audit):**
```
Read docs/FLUTTER_MIGRATION_PLAN.md §0, §1, §3.6 and §3.7. Execute WP4.8 as analysis only (no app code) on branch
p4/wp4.8-ux-audit. Build iced 1.0.0 from tag legacy-desktop-1.0.0 in a separate worktree, run it with a seeded
scratch AZUROSE_APPDIR (never ~/.azurose) and capture every screen with AZUROSE_SHOT. Review the Compose 1.0.1
screens from legacy/android source. Write docs/UX_AUDIT.md: per screen — purpose, actions, states present and
missing, issues by severity mapped to the four owner pain points; step-count baselines for every §3.7 metric
task; and an inventory of every settings field in both apps placed in the §3.7 settings map or marked UI state.
Do not propose final designs; list open UX questions for WP4.9 at the end.
```

---

### P5 — Linux Parity with the New UX (6–9 weeks, the largest phase)

**Goal:** the Flutter Linux app matches iced 1.0.0 feature for feature (excluding YTM), and implements the approved UX
from `docs/UX_SPEC.md`.

**How the WPs are organised:**
- They follow the approved UX spec (§3.7) and the §3.8 layout. Each WP owns one `features/<feature>/` folder.
- iced `features/` and `overlays/` are the **behaviour reference** only.
- The WPs can run in parallel once **WP5.0** has landed.

- [x] **WP5.0 Shared composite widgets first.** Single owner. Build only what the official Material library has no component
  for, from official components and tokens (§3.6):
  - cover image (path plus `cacheWidth`)
  - album card, on `Card`
  - track row, on `ListTile`
  - now-playing surface
  - desktop title bar (moved to WP5.1 by the coordinator, 2026-12-13)
  
  Dialogs, menus, snackbars and reordering use the official widgets directly.
  
  Also in WP5.0: the **action catalogue** in `core/actions/` (§3.7 principle 9). It provides `TrackActions`,
  `AlbumActions`, `ArtistActions` and `PlaylistActions`, each with menu entries, shortcuts and command builders. Every
  feature WP uses these and never builds its own menus.
- [x] **WP5.1 Shell (`app/shell`):**
  - the unified IA destinations from `UX_SPEC.md`
  - adaptive navigation: rail or drawer on desktop, bar on compact
  - player bar with the output / bit-perfect chip
  - supporting-pane host
  - mini player
  - borderless title bar
- [x] **WP5.2 Library (`features/library`):**
  - Albums · Artists · Tracks tabs, each with filter, sort and grid/list
  - detail views
  - desktop multi-select with a contextual action bar
  - empty and scan-in-progress states
- [x] **WP5.3 Fullscreen player and synced lyrics** (click-to-seek). Tonal surfaces from the cover-seeded scheme with
  no blur (§3.6, §7.3). The cover may use an official `MaterialShapes` clip.
- [x] **WP5.4 Queue and supporting pane (`features/player`):**
  - the "Up next | Lyrics" pane
  - drag reorder and multi-select remove
  - Undo snackbar for queue edits
  - "Save queue as playlist"
  - the two-section queue: "Play next" above "Next from <source>" (O-15)
  - Play next / Add to queue through the action catalogue
- [x] **WP5.5 Settings (`features/settings`):**
  - The groups follow the §3.7 settings map, finalised in `UX_SPEC.md`, with a **settings search** field at the top.
  - Each setting has a one-line description of its effect. Capability-driven hiding.
  - The Equalizer page: PEQ editor with the response graph drawn by a `CustomPainter` from Rust curve points.
  - About, which contains the keyboard shortcuts. YTM rows stay hidden until P10.
- [x] **WP5.6 Overlays:** dialogs, popups, cover picker, lyric picker, lyrics batch, smart-playlist modal, tag editor,
  shortcuts modal.
- [x] **WP5.7 Stats and Recap:** charts drawn with `CustomPainter` (no chart packages), recap story/slides.
- [x] **WP5.8 Desktop integration wiring:** MPRIS, tray (close-to-tray), portal dialogs, single-instance forwarding,
  power tier, Discord RPC, output device and Direct ALSA settings, PipeWire bridge toggle.
- [x] **WP5.9 Keyboard shortcut parity** (README table and `SHORTCUT_GROUPS`).
- [x] **WP5.10 Linux packaging.**
  - Adapt `packaging/linux/*` to the Flutter bundle layout: `/usr/lib/azurose/{azurose,lib/,data/}` plus a
    `/usr/bin/azurose` symlink.
  - Add the GTK3 dependency. Keep the package names, desktop entry and icons so upgrades happen in place.
  - Formats: `.deb`, `.rpm`, `.pkg.tar.zst`, `.tar.gz`, and `SHA256SUMS.txt`.
- [x] **WP5.11 Parity audit.** Walk Appendix B item by item and record evidence (a screenshot step or a test name).
- [x] **WP5.18 Playlists detail (S6) and playlist cover/export/import parity** (added from WP5.11 audit): replace `PlaceholderBody` in `playlist_detail_page.dart` with full S6 detail (Favorites, Custom with drag reorder / row remove + Undo / `F2` rename / cover / export, Smart read-only + Edit rules, wide list-detail, S6 states), expose `set_playlist_cover` / `remove_playlist_cover` / `export_playlist_m3u8` / `export_playlist_zip` in `azurose-bridge` + `PlaylistActions`, and wire Playlists header import + GAP-B4 Spotify/YTM link import UI.
- [x] **WP5.12 Global search (`features/search`):**
  - grouped results with type-ahead
  - keyboard navigation (arrows, `Enter`, `Shift+Enter`)
  - `Ctrl+F` and `/` from anywhere
  - recent searches
- [x] **WP5.13 Onboarding and states (`features/onboarding`, plus a states pass on every screen):**
  - the first-run folder picker
  - a non-blocking scan banner
  - empty, error and partial states as listed in the `UX_SPEC.md` states catalogue
- [x] **WP5.14 Drag and drop (desktop):** tracks and albums can be dropped onto playlist navigation items and onto the queue pane.
- [x] **WP5.15 UX acceptance.** Measure every §3.7 metric task on the Flutter app, compare it with the WP4.8 baselines,
  and record the results in `UX_SPEC.md`.

- [x] **WP5.16 Engine, core and bridge gaps** (`docs/UX_SPEC.md` §15). One owner for the shared engine enums at a time
  (§0 rule 4), so it runs as ordered sub-WPs, each merged before the next one starts:
  - [x] **5.16a Queue** (branch `p5/wp5.16a-queue-gaps`, merged): GAP-E3 `ClearQueue(Upcoming)`, GAP-E4 single-slot
    undo journal (remove / clear / move in queue, delete custom or smart playlist; token, 8 s, valid only while the
    current queue **entry** (row) is unchanged),
    GAP-E2 cross-section moves, GAP-B1 key-based queue calls; P4 deferrals: session persisted before the audio device is
    released, early-SIGTERM latch.
  - [x] **5.16b Library queries** (branch `p5/wp5.16b-library-queries`, merged): GAP-Q1 (text and chip filters on the
    albums / artists / tracks pages, added-at and year in `TrackSummary`), GAP-C1 (diacritic + kana + width folding and
    word-AND matching, 0.1–4 ms on 20k multilingual tracks), GAP-E7 (album-scoped ReplayGain scan), GAP-B1 remainder
    (key-based `TrackScope` play/queue incl. `Albums` and `AlbumKeys`).
  - [x] **5.16c Online** (branch `p5/wp5.16c-online-gaps`, merged): GAP-B2 (single-track lyrics fetch, lyric picker,
    one-album cover fetch), GAP-B3 (artist pictures: change, reset, refresh), GAP-B4 (Spotify / YouTube Music link
    playlist import; in scope because iced 1.0.0 has it).
  - [x] **5.16d Coded status** (branch `p5/wp5.16d-coded-status`, merged): GAP-E6 (coded notices), GAP-E8 (coded
    not-bit-perfect reasons), GAP-E9 (output device lost), GAP-B5 (`inspect_backup_zip` in the bridge), GAP-U1 (UI
    state under a `ui.` prefix in the settings `extra` map, device-local in backups, including window size).
- [x] **WP5.17 Vietnamese UI and script coverage (D-24).** `app_vi.arb` for every string. The locale follows the system;
  Settings → Appearance gets "Language: System / English / Tiếng Việt", stored as `ui.locale` in the settings `extra` map
  (coordinator decision; Appearance matches §6.1's 11 groups). Add a glossary to `UX_SPEC.md` §10.3, and Vietnamese goldens for three screens to catch
  overflow. Also: a Japanese-first CJK preference in `data/fontconfig/azurose-fonts.conf` (the owner's library is mostly
  Japanese; fontconfig currently picks a Chinese-form font) with its PSS cost measured. Runs late, as a finishing pass
  after the feature WPs.

**Carried over from P4 (owners):**
- WP5.1: accent from the cover and live re-theming; snapshot platform fields and `bitPerfectStatus` in the app model;
  O-08 (Impeller vs Skia) decided from headless GPU measurements; the full-width items WP4.5 found at 1920×1080
  (player-bar seek area too wide, so use a max-width inner row; search field in the title bar on wide windows, §2.5;
  the extended rail is the official 256 dp, against 220 dp in the spec); window size persistence (with GAP-U1).
- WP5.1 (from WP5.0): the borderless desktop title bar; the player cover (the playback `TrackRef` has no cover path,
  so the bridge looks it up from the current track's album, together with the cover accent).
- WP5.2: album detail rows span the full 1920 px, so give them a max content width or a table layout.
- WP5.16b (from WP5.0): key-based "play all" for artists and playlists (GAP-B1); until then those catalogue entries
  stay hidden instead of loading every track key in Dart.
- Backlog: `azurose-core` tests leave per-process app directories in `/tmp` (`azurose-unit-tests-<pid>`,
  `azurose-contracts-<pid>`).
- WP5.6 (from WP5.13): owns the O9 missing-tracks banner and Review dialog (GAP-E5): Dart's `ProjectionEvent` drops
  the Rust `MissingTracks` DTO and there is no bridge `PruneMissing` command yet; also the §8.3 confirm dialogs and the
  states of the screens built after WP5.13 (Search, Queue/Lyrics, Full player, Playlists, Stats, Settings, overlays).
- `crates/azurose-engine/src/protocol/query.rs` is at exactly 600 lines (WP5.12): the next WP that adds to it splits it.
- WP5.8: separate mini-player window (`Ctrl+M` / S12) remains an open owner question (files forwarded from a second launch and Raise landed in WP5.8).
- WP5.9: Alt+Enter on cards, and keyboard traversal in grids.
- WP5.10: packages must keep the bundle's `data/` tree (`data/fontconfig/azurose-fonts.conf`).
- Every WP that runs the app follows D-25: headless only, through `tools/shot/run-headless.sh`, never on the owner's
  desktop.

**Execution order (coordinator):**
1. WP5.0 (`app/core` widgets and actions) in parallel with WP5.16a (crates).
2. WP5.1 shell in parallel with WP5.16b.
3. Feature waves of at most three parallel agents. The shared hotspots are `app/router.dart` and the ARB files; the
   coordinator resolves them at merge.
   - Wave A: 5.2, 5.4, 5.5 (+5.16c)
   - Wave B: 5.3, 5.12, 5.13 (+5.16d)
   - Wave C: 5.6, 5.7, 5.8
   - Wave D: 5.9, 5.14, 5.17
   - Wave E: 5.10, 5.11, 5.15
4. P5 merges into `dev` marked "awaiting dogfood" (D-24). P6 starts once wave B is merged.

**Exit:**
- Appendix B (Linux column) is complete.
- The §3.7 UX acceptance metrics are met (WP5.15).
- Section 7 budgets hold on the full app.
- The owner has used it daily for **2 weeks** with no blocker bugs.
- An upgrade over an iced 1.0.0 install keeps all data.

**Agent brief (P5, feature WP template):**
```
Read docs/FLUTTER_MIGRATION_PLAN.md §0–§3 (especially §3.6 UI direction, §3.7 UX and §3.8 code organization),
§7 and §4/P5, then the sections of docs/UX_SPEC.md for this feature (IA, layouts, flows, states, actions). Do NOT
apply Guideline.md §4 (iced-only rules). Put files exactly where §3.8 says (features/<feature>/{application,
presentation/...}, README.md); use core/actions for every menu; all strings in ARB. Execute WP5.<N> (<feature>) on branch p5/wp5.<N>-<slug>. Reference
implementation: legacy/desktop-iced/src/features/<dir> for behaviour and information layout only — not its
visual styling or code structure. Use only official material_ui components (Expressive style variant) and
official tokens, following the §3.6 mapping table. Never restyle them, and never hand-build an Expressive
component that material_ui has not shipped: use the listed baseline placeholder and log it in the adoption
table. If a composite widget is missing, stop and request it from the WP5.0 owner. State comes only from the
projection store; user actions only send Commands. Position updates must not rebuild beyond the progress
widget. Add golden tests and an AZUROSE_SHOT step for each screen. Run tools/perf/linux-measure.sh before and
after; report deltas.
```

---

### P6 — Android Parity (4–6 weeks; can start once P5 is about half done)

**Goal:** the Flutter Android app matches Compose 1.0.1 (excluding YTM). It is driven by the Rust engine and upgrades the
existing install in place.

- [x] **WP6.1 Move Android Rust.**
  - `legacy/android/rust/azurose-usb` → `crates/azurose-usb`.
  - Classify the 83 `azurose-ffi` exports: **UI-facing** → frb API (most of them); **service/backend-facing** → uniffi in
    `azurose-bridge`.
- [x] **WP6.2 `packages/azurose_platform/android`.**
  - Port `AzuroseMediaService`, `AzurosePlayer`, `PlayerFactory`, `MediaItems`, `CoverProvider`, `AudioRouteWatcher`,
    `usb/`, `dsd/` and `dsp/`.
  - Implement `MobilePlaybackBackend` as the foreign trait.
  - MediaSession commands go straight to the Rust engine.
  - The service calls `engine_init` itself when started without the UI.
- [x] **WP6.3 Engine-side mobile behaviour.**
  - Port what `PlaybackCoordinator`, `CrossfadeFsm` and `WindowReconciler` do into the engine and backend contract,
    using `BackendDriven` crossfade with the ExoPlayer media-item window.
  - Then delete them.
- [x] **WP6.4 Library source.** The MediaStore/SAF feed (Kotlin, `data/`) feeds `ExternalFeed`; keep `UriOpener`.
- [x] **WP6.5 Mobile UI.** Compact layouts come from `docs/UX_SPEC.md`, which adapts the desktop-first design. They reuse
  the same `features/` folders through `presentation/layouts/`; there is no separate mobile feature tree.
  - Compact-width layouts for every P5 screen.
  - Predictive back, edge-to-edge, notification and media permissions (Android 13+).
  - Compact UX acceptance: measure the §3.7 metric tasks on the phone against Compose 1.0.1 baselines (taken in WP4.8)
    and the compact targets in `UX_SPEC.md`.
  - Colour policy matching Compose 1.0.1 (cover seed or default accent). Android 12+ wallpaper colours stay out of
    scope (O-11, decided).
- [x] **WP6.6 Online code.** Switch artwork, lyrics and playlist lookups to Rust `azurose-online`, then delete Kotlin
  `online/{artwork,lyrics,playlist,LookupNormalize.kt}`. `online/ytm` and `YtmDataSource` stay parked for P10.
- [x] **WP6.7 Upgrade path.** (Automated contract verification `tools/android/verify-upgrade-contract.sh` + V-13 Gradle dry check + 1.0.1 → 2.0.0 runbook in `docs/DEVELOPMENT.md`; real keystore emulator run held for owner per D-31.)
  - Same `applicationId`, same keystore through CI secrets.
  - New `versionCode` scheme (section 10.2).
  - Test: install the Compose 1.0.1 release APK, add data, upgrade to the Flutter build, and confirm everything is intact.
- [x] **WP6.8 Audio verification with the DAC.** USB direct bit-perfect, DSD, gapless, crossfade, PEQ bypass in bit-perfect mode + GAP-E8 uniffi `bit_perfect_reasons` (audit, fixes, JVM/Rust tests, and hardware checklist in `docs/ANDROID_DAC_CHECKLIST.md`; physical USB DAC test held for owner per D-31).
- [x] **WP6.9 Android CI.** Build an APK (split ABIs) with the existing signing flow; run unit tests and, optionally,
  emulator integration tests.

**Exit:**
- Appendix B (Android column) is complete.
- The background test from WP1.4 passes on the real app.
- The upgrade test passes.
- Android budgets (section 7.2) are met.
- The compact UX acceptance metrics are met (WP6.5).

**Agent brief (P6, example for WP6.2):**
```
Read docs/FLUTTER_MIGRATION_PLAN.md §0–§3, §6, §8, §10 and §4/P6, plus Appendix C. Execute WP6.2 on branch
p6/wp6.2-android-backend. Port the "Keep" files of legacy/android/.../playback into
packages/azurose_platform/android and make them implement the uniffi foreign trait MobilePlaybackBackend.
MediaSession commands must call the Rust engine directly (never through Dart); the service must call
engine_init itself when started without the UI. Do not port PlaybackCoordinator/CrossfadeFsm/WindowReconciler
logic into Kotlin — that is WP6.3 in the engine. Never change applicationId, signing or versionCode logic.
Verify: plugin unit tests; on device — play, kill the Activity, control via headset/notification, reopen and
confirm the UI re-attaches with correct state; log the engine instance pointer from Kotlin and Dart (must match).
```

---

### P7 — Cutover: Azurose 2.0.0 on Linux and Android (about 1 week)

- [ ] **WP7.1** Bump the version to **2.0.0** (O-07) with `tools/version/bump`. Unify CI on `v*` tags. `release.yml`
  builds the Linux packages and the Android APKs and publishes a GitHub Release titled `Azurose 2.0.0`.
- [ ] **WP7.2** Write release notes plus an upgrade note for the friends: data is kept; YouTube Music is available
  again (ported in P10, D-27).
- [ ] **WP7.3** Delete `legacy/` (history stays reachable through the `legacy-*` tags) and the legacy workflows.
- [ ] **WP7.4** Fully rewrite `Guideline.md` and `docs/Architect.md` for the Flutter + Rust architecture, and update the README
  platform table and resource figures with fresh measurements. Replace Guideline §4 (iced UI rules) with the §3.6
  UI rules, and apply O-12.
- [ ] **WP7.5 Expressive adoption check (recurring).** On every Flutter or `material_ui` upgrade after 2.0.0, work through
  the §3.6 adoption table: swap the placeholders whose official Expressive component has shipped, and update the goldens.

**Exit:** `Azurose 2.0.0` is published. The friends have upgraded on both platforms without losing data.

**Agent brief (P7):**
```
Read docs/FLUTTER_MIGRATION_PLAN.md §0, §1, §9.2, §10 and §4/P7. Execute WP7.1–WP7.4 on branch p7/cutover.
Prepare everything but DO NOT push tags or publish the release — the owner triggers the v2.0.0 tag. Before
deleting legacy/, confirm the legacy-desktop-1.0.0 and legacy-android-1.0.1 tags exist on the remote. Confirm
the computed Android versionCode exceeds every published legacy versionCode (WP0.3 record) and report both
numbers. Rewrite Guideline.md and docs/Architect.md for the new architecture; release title must be
"Azurose 2.0.0". Report the manual steps left for the owner.
```

---

### P8 — Windows (3–5 weeks; the last phase, D-27)

**Preconditions:**
- A Windows machine or VM with Flutter, Visual Studio Build Tools (C++ workload) and the Rust MSVC toolchain.
- USB passthrough for the DAC if using a VM.

- [x] **WP8.1 Build.** `flutter build windows` with cargokit, and a `windows.yml` CI job on `windows-latest`.
- [x] **WP8.2 Audio.**
  - `MpvBackend` with a bundled `libmpv-2.dll`.
  - Shared mode via `ao=wasapi`.
  - **Exclusive mode via `audio-exclusive=yes`** (V-06).
  - Hardware-volume and bit-perfect evaluation analogous to `evaluate_bit_perfect`.
  - Record which mpv/FFmpeg build is shipped and its licence (V-09).
- [x] **WP8.3 `azurose-platform-windows`.**
  - SMTC through the `windows` crate (`ISystemMediaTransportControlsInterop::GetForWindow` with the Flutter HWND).
  - Tray icon; single instance (named mutex plus a named pipe for argument forwarding).
  - WASAPI device enumeration.
  - Discord RPC over `\\.\pipe\discord-ipc-0`.
- [x] **WP8.4 Paths and IDs.**
  - App dir (O-04).
  - `\\?\` long paths.
  - Case-insensitive Track ID handling in `path_mapper`.
  - Folder watching (`notify` with ReadDirectoryChangesW).
  - Test restoring a Linux backup on Windows.
- [x] **WP8.5 Packaging.**
  - Unsigned **Inno Setup** installer plus a portable `.zip`. MSIX is not an option without a signing certificate.
  - The release notes explain the SmartScreen "More info → Run anyway" step.
- [x] **WP8.7 YouTube Music on Windows** (moved from WP10.2 by D-27): the P10 pure-Rust YTM source, sign-in and
  music video (desktop `Texture` fed by mpv, WP10.4) on Windows.
- [x] **WP8.6** Write `tools/perf/windows-measure.ps1` (working set and private bytes, startup) and set the Windows budgets (section 7.2).

**Exit:**
- Desktop parity on Windows, excluding Linux-only features: PipeWire bridge, power profiles, GPU policy, ALSA device
  reservation.
- Bit-perfect is verified with the DAC, or its limits are documented.
- The `Azurose 2.x` release includes Windows assets.
- The §3.7 metric tasks, re-run on Windows, meet the desktop targets.

**Agent brief (P8, example for WP8.3):**
```
Read docs/FLUTTER_MIGRATION_PLAN.md §0–§3, §6, §8 and §4/P8. Execute WP8.3 on branch p8/wp8.3-platform-windows.
Create crates/azurose-platform-windows implementing the PlatformServices trait (SMTC via the windows crate using
the Flutter window HWND, tray, single instance via named mutex + named pipe, WASAPI device enumeration, Discord
RPC over the named pipe). Do not modify azurose-platform-linux or the PlatformServices trait — request trait
changes instead. Everything must be cfg(windows)-gated so Linux CI still builds. This needs a Windows machine:
if you cannot run on Windows, implement + cargo check --target x86_64-pc-windows-msvc in CI and hand the owner a
manual test checklist (media keys, SMTC flyout, tray, second-instance file forwarding).
```

---

### P9 — iOS via Free Sideload (4–8 weeks)

**Constraints from section 1:**
- No Mac, no Apple Developer account.
- Builds run only on GitHub `macos-latest`, which is free because the repo is public.
- Installs are sideloads signed with a free Apple ID: **7-day expiry**, **3 active apps**, and a limited set of
  capabilities (V-07).
- There is no Xcode debugger, so most logic must be testable on Linux.

- [x] **WP9.1 CI build.** `ios.yml` runs `flutter build ios --release --no-codesign`, packages `Payload/Runner.app` into
  `Azurose-X.Y.Z-ios-unsigned.ipa`, and attaches it to the release as "for sideloading".
- [x] **WP9.2 Sideload workflow doc.**
  - Compare SideStore (on-device refresh), AltStore with AltServer-Linux, and Sideloader (runs on Linux). Pick one.
  - Debugging from Linux: `idevicesyslog` and `idevicecrashreport` (libimobiledevice), plus the in-app error log export.
- [x] **WP9.3 Rust on iOS.**
  - A static library inside an xcframework via cargokit.
  - Dart uses `DynamicLibrary.process()`.
  - Swift uses the uniffi Swift bindings from the same binary.
- [x] **WP9.4 Swift backend (`packages/azurose_platform/ios`).**
  - `AVAudioEngine` + `AVAudioPlayerNode`:
    - **gapless** by scheduling the next file on the same node
    - **crossfade** with two nodes and mixer ramps (`BackendDriven`)
    - **PEQ** via `AVAudioUnitEQ` parametric bands (peaking, low/high shelf, low/high pass map onto the RBJ types)
    - **ReplayGain** via node volume
  - `AVAudioSession` category `.playback`, interruptions and route changes, and `preferredSampleRate` set to the file
    rate for USB DACs. This counts as "sample-rate matched", **not bit-perfect**.
  - Supported formats: FLAC, ALAC, AAC, MP3, WAV, AIFF. No Ogg Vorbis, no DSD, no APE or WavPack; the UI greys those out.
- [x] **WP9.5 Now Playing.** `MPNowPlayingInfoCenter` and `MPRemoteCommandCenter` send their commands straight to the
  engine.
- [x] **WP9.6 Library on iOS.**
  - Folders chosen through `UIDocumentPicker` are kept as security-scoped bookmarks.
  - The app's Documents folder is exposed with `UIFileSharingEnabled` and `LSSupportsOpeningDocumentsInPlace`.
  - Scanning uses `DirectoryWalker` over the accessible roots.
  - Track IDs use the `root:` scheme (O-02).
- [x] **WP9.7** Mobile UI checks on iPhone and iPad: safe areas, Cupertino-style back-swipe behaviour inside the M3 UI.

**Exit:**
- The sideloaded build plays the local library in the background with lock-screen controls.
- It survives interruptions; PEQ works.
- Memory is sane: record it and set an iOS budget.
- The §3.7 metric tasks, re-run on iPhone, meet the compact targets.

**Agent brief (P9, example for WP9.4):**
```
Read docs/FLUTTER_MIGRATION_PLAN.md §0–§3, §6, §8, §11 and §4/P9. Execute WP9.4 on branch p9/wp9.4-ios-backend.
Implement MobilePlaybackBackend in Swift under packages/azurose_platform/ios using AVAudioEngine/AVAudioPlayerNode
(gapless by scheduling on the same node, BackendDriven crossfade with two nodes, PEQ via AVAudioUnitEQ, ReplayGain
via node volume, AVAudioSession .playback with interruption and route-change handling). Keep Swift thin: no queue
or policy logic — that stays in the Rust engine. There is no Mac or Xcode: build only through the ios.yml CI job,
keep logging verbose (visible via idevicesyslog), and give the owner a device test checklist. Never claim
bit-perfect on iOS; report caps as sample-rate matched.
```

---

### P10 — YouTube Music Port (3–5 weeks; starts right after P5, alongside the rest of P6, and before the P7 cutover, D-27/D-29)

- [x] **WP10.1 Choose a base (O-10).** (Skipped separate analysis report per D-30; Android pure-Rust `ytm/` decided in D-24.)
- [x] **WP10.2** Audio streaming, sign-in (Android WebView + cookie import on Linux & Android), Home/Explore/Search/Library, YTM lyrics, Like/Library sync, and Radio/Up Next on Linux and Android. Windows gets it in WP8.7 (D-27).
  - IA placement per **D-30 (overrides O-17)**: dedicated **YT Music** destination on both Desktop (left rail, when `YtmEnabled`) and Mobile (bottom bar, replacing Stats when `YtmEnabled`, with Stats opening from the Library header). UI follows `legacy/android` `YtmScreen` / `YtmDetailScreens` / `YtmSettingsPanel`, adapted responsively for wide desktop screens.
  - Strict data isolation: YTM items play in the queue and record listening history only; never enter the local library, collections, or backups.
- [x] **WP10.3** iOS: decide whether YTM is enabled. There is no App Store review, but ToS risk remains. The default is off. *(Decided in D-24: default-off; enforced in `crates/azurose-bridge/Cargo.toml` via `[target.'cfg(not(target_os = "ios"))'.dependencies]` with opt-in `ytm` feature.)*
- [x] **WP10.4** Decide on music video: *(Required per D-24/D-30/D-31; implemented on Linux via `FlPixelBufferTexture` + direct `rgb0`→RGBA copy from `VideoFrameSlot` with zero idle overhead, and on Android via `SurfaceProducer` + Media3 `MergingMediaSource`, with runtime Cover/Video toggle + persisted `ytm_video_autoplay` default `false`.)*
  - Desktop needs a Flutter `Texture` plugin fed by mpv rendering (`video.rs`).
  - Android can use an ExoPlayer surface.
  - Deliver it only if it fits within the section 7 budgets while video is not playing.

**Agent brief (P10, WP10.1):**
```
Read docs/FLUTTER_MIGRATION_PLAN.md §0, §1, §5 and §4/P10. Execute WP10.1 as an analysis-only task on branch
p10/wp10.1-ytm-base. Compare crates/azurose-online/src/ytm (desktop: yt-dlp + Node.js + innertube) with the
Android pure-Rust ytm module (decipher, player, parse): feature coverage, external tool dependencies, test
coverage, robustness to YouTube changes, memory/CPU cost. Do not write production code. Deliver a
recommendation for O-10 with a merge outline, then stop for the owner's decision.
```

---

## 5. Decisions

### 5.1 Decided

| ID | Decision | Source |
|---|---|---|
| D-01 | Monorepo in `Okarin2507/azurose`; Android imported via `git subtree`; `azurose-android` archived | Owner |
| D-02 | `azurose-engine` is based on the desktop `controller/` + `playback/`. Android `playback/` tests and Kotlin coordinator behaviour are the mobile spec | Owner |
| D-03 | YTM (audio and video) is deferred to P10; code is preserved behind a feature | Owner |
| D-04 | macOS is out of scope | Owner |
| D-05 | Distribution is GitHub Releases only | Owner |
| D-06 | No paid services or certificates | Owner |
| D-07 | Legacy apps are frozen from P0 (hotfix-from-tag escape hatch only) | Owner |
| D-08 | P1 thresholds as in section 7.1; one optimization round if they are missed | Owner |
| D-09 | iOS ships as an unsigned IPA for free-Apple-ID sideloading | Owner |
| D-10 | Lightness and audio quality outrank feature speed; budgets are release blockers | Owner |
| D-11 | The bridge library uses `panic = "unwind"` (profile `release-ffi`) so frb and uniffi can catch panics | Plan |
| D-12 | One native library carries both frb and uniffi (pending V-01) | Plan |
| D-13 | Colour: Rust supplies the seed (`scheme_seed`: cover accent or default). Dart builds the scheme with `ColorScheme.fromSeed` (Tonal Spot). Rust `ui_scheme` remains only as a cross-check until P7. Replaces the earlier "tokens from Rust" rule | Plan (official Flutter API) |
| D-14 | **UI direction: Material 3 Expressive through official Flutter support only.** Use official `material_ui` components with the Expressive style variant and `Springs`. Use baseline placeholders until official Expressive components ship. No hand-built Expressive components, no custom kit (§3.6) | Owner |
| D-15 | The UX is optimised during the rewrite: **unified IA across desktop and mobile**; settings, queue / now playing, navigation and search are redesigned (§3.7). Gate G2 approves `docs/UX_SPEC.md` | Owner |
| D-16 | **Desktop-first** UX; no external UX feedback (the owner is the sole reviewer) | Owner |
| D-17 | Code organization standard §3.8: feature-first vertical slices, import-direction rules, file-size limits, feature READMEs, ARB strings, CI enforcement | Owner request, Plan detail |
| D-18 | **Tool-neutral multi-agent workflow:** `AGENTS.md` is the single entry point (Claude Code, opencode, Gemini CLI); any agent can take any WP; owner-picked review per WP (amended 2026-12-12, was cross-family); coordinator-only edits to the plan, `AGENTS.md` and the approved `UX_SPEC.md` (§0 rules 4, 5, 9) | Owner |
| D-19 | Shared agent docs are **tracked in the public repo**: this plan, `AGENTS.md`, `CLAUDE.md` and `GEMINI.md` (pointers only), `docs/DEVELOPMENT.md`, `docs/UX_AUDIT.md`, `docs/UX_SPEC.md`. Tool config directories and the owner's personal Claude routing (a home-directory file) stay local | Owner |
| D-20 | **Branch model:** `main` = releases only (takes `dev` at a release or the cutover); `dev` = latest checkpoint; one `phase/p<N>` branch per phase from `dev`, WP branches from the phase branch; a finished phase is merged into `dev` (`--no-ff`) and its branches deleted (2026-12-12) | Owner |
| D-21 | **G1: Go** without the optimization round. The owner accepts the Linux memory miss (Flutter idle PSS 2.34× iced, best tried 1.72×) and optimizes performance later; §7.2 Linux memory budgets are relaxed until the owner sets new ones. EQ / volume latency is measured in P4; the Android Flutter-vs-Compose comparison in P5. The iced app moved to `legacy/desktop-iced/` and the spike was deleted (2026-12-12) | Owner |
| D-22 | **Core merge base per module (O-01)** as in `docs/adr/0001-core-merge-base.md`, with: PEQ unified on the desktop shape and behaviour, Android 1.0.1 PEQ data dropped without failing the load (C1); one source-owned prune model with the desktop `PrunePolicy` on every platform (C2). ReplayGain per `docs/adr/0003-replaygain-in-process-r128.md`: Symphonia decode behind a feature (R1), clip prevention everywhere (R2), `REPLAYGAIN_*` plus Opus `R128_*` (R3), comparison within 0.1 LU / 0.1 dB / 0.001 peak (2026-12-12); **tags written into the files on every platform, Android included (R4, 2026-12-12)** | Owner |
| D-23 | **P4 owner decisions (2026-12-13):** (1) **G2 passed**: `docs/UX_SPEC.md` is approved as written, including every UX-D decision, UX-D3 (minimum window 480×560) and the recommended options for T4c and T6; (2) **Q-D3**: artist names like `A & B` keep splitting into two artists (today's core behaviour; no user exception list scheduled); (3) **Linux PSS budget**: optimise as far as practical, hard ceiling < 3 × the iced baseline (< 270 / 327 / 441 MB idle / playing FLAC / fullscreen); (4) **CI timing is relaxed**: cold start under Xvfb stays report-only with no CI ceiling | Owner |
| D-24 | **Autonomous-run owner decisions (2026-12-13):** (1) the coordinator runs P4→P10 continuously; it merges WP→phase and phase→`dev` and pushes them, never `main`, tags or releases; the owner tags `v2.0.0` at P7; (2) the P5 two-week daily-use exit is tracked separately: P5 merges into `dev` marked "awaiting dogfood", P6/P8+ continue, P7 waits for the owner's sign-off; (3) real-data checks run on a **copy** of `~/.azurose` in a scratch `AZUROSE_APPDIR`, music read-only, no tag writes; (4) Android device work uses wireless ADB and a side-by-side `.dev` applicationId debug build; the 1.0.1 → 2.0.0 upgrade test runs on an emulator; (5) Windows (P8) is tested in the owner's WinBoat Windows container plus `windows-latest` CI; (6) iOS (P9) is CI-build only (no iPhone); (7) **O-10**: Android's pure-Rust `ytm/`; **O-12**: Flutter's light `on_*_container` (tone 30); **O-06 / O-08 / O-14**: the coordinator decides from measurements (Tonal Spot unless goldens show a reason; goldens of both kept); (8) **WP10.4 music video is required**; WP10.3 iOS YTM stays default-off; (9) release notes in English only; (10) the 2.0.0 UI ships English **and Vietnamese** (ARB) | Owner |
| D-25 | **Owner requests during the P4 close (2026-12-13):** (1) the desktop app is used **maximized, full width** (1920×1080 monitors): the window opens maximized, with a work-area default size when no window manager honours maximise (bare X); layouts and goldens are tuned for 1920×1080 first; (2) scripted app runs (screenshots, perf, launch tests) must **never touch the owner's desktop**: they run headless (gamescope `--backend headless` on the GPU, Xvfb fallback) on a private D-Bus with no service activation, a private `XDG_RUNTIME_DIR` and the silent audio backend by default (`--audio` opts into real audio for the app only), and capture in-app through `AZUROSE_SHOT`; (3) launches are tested without a window manager, with a floating X WM (openbox), a floating Wayland compositor (weston) and gamescope (`tools/shot/launch-matrix.sh`) | Owner |

### 5.2 Open (Decide in the Named Phase, Then Move to 5.1)

| ID | Question | Phase | Recommendation |
|---|---|---|---|
| D-26 | **Owner rule (2026-12-13): escalate stuck fixes.** A finding or bug that is still open after 2 fix rounds by the implementation agent, or an agent that is clearly stuck (same failure repeated, a fix that adds a new blocker), goes to a stronger implementer: Claude Opus 5.5 medium, or Gemini 4 Neon medium on Antigravity when Claude is out of quota. The reviewer stays the owner's choice. Every escalation is recorded in the change log | Owner |
| D-27 | **Owner request (2026-12-14): YouTube Music earlier, Windows last.** Execution order becomes P5 → P6 → P10 (YTM) → P7 (cutover) → P9 (iOS) → P8 (Windows). Azurose 2.0.0 ships with YTM on Linux and Android; YTM on Windows moves to WP8.7. Phase numbers and WP IDs are unchanged. Supersedes the P8-before-P9 ordering and the "YTM temporarily unavailable" note in WP7.2 | Owner |
| D-28 | **Owner decisions (2026-12-14):** (1) WP6.4 keeps the **push model**: Android pushes the MediaStore/SAF feed into the engine, plus `refreshLibraryFeed` to re-gather; this replaces the §8 pull trait for the library feed. (2) §3.8 Dart rule 4 allows a `_state.dart` suffix in `application/` for pure state and helpers; the coordinator may adjust merged WP5.5 code to use it. (3) The PEQ editor is **disabled while bit-perfect (direct) output is active**, with a short explanation; this reverses the WP5.5 coordinator choice. (4) The full-player spec chip (codec · rate · depth · bitrate) shows for **local files too**, not only streamed tracks: the playback snapshot gains those fields. | Owner |
| D-29 | **Owner request (2026-12-14): YTM even earlier.** P10 starts as soon as P5 is done, before P6 is finished: WP10.1/WP10.2 on Linux first; the Android part of WP10.2 follows WP6.5 (compact UI). Remaining P6 WPs share the implementer slots. Refines D-27 | Owner |
| D-30 | **Owner decisions (2026-12-18): Legacy UI alignment, dedicated mobile-style YT Music destination, P10+P6 execution.** (1) **Desktop UI (WP5.20):** keep WP5.19's fixed compact left rail, `UX_SPEC` UX improvements (settings search, two-section queue, global search, multi-select, drag-drop), and §3.6 official `material_ui` M3 Expressive rules (no blur); align sub-screens (Library, Album/Artist detail, Playlists, Stats/Recap, Settings, Player) closer to `legacy/desktop-iced` 1.0.0 layouts and implement the separate desktop Mini-player window (`Ctrl+M` / S12). (2) **Mobile UI (WP6.5):** align Compact/Android layouts to `legacy/android` Compose 1.0.1 (shared `app/lib/features/` via `presentation/layouts/`): bottom bar `Library · Playlists · Search · YT Music/Stats · Settings` (when YTM is enabled, YT Music takes the 4th slot and Stats opens from the Library header), Compose-style `MiniBar` and `NowPlaying` (tonal backdrop, Queue/Lyrics/Audio+VolumeEq/Video controls), plus full Android native UX (predictive back, edge-to-edge, Android 13+ permissions). (3) **YouTube Music IA & UI (overrides O-17):** use the legacy Android `YtmScreen` design (top search bar, Home/Explore/Library segmented view, shelves, Collection/Artist detail pages, sign-in banner) as a **dedicated YT Music destination** on both Desktop (left rail) and Mobile (bottom bar), responsive on wide screens (multi-column grids, mouse/keyboard), with full sign-in (Android WebView + cookie import on Linux & Android) and Settings → Online sources YTM controls. (4) **P10 technical scope:** skip the separate WP10.1 analysis report (O-10 already decided in D-24: Android pure-Rust `ytm/`); implement pure-Rust YTM in `azurose-online` (no yt-dlp/Node.js), engine/bridge, audio streaming, Radio/Up Next, YTM lyrics, Like/Library sync, strict local-library isolation, and **WP10.4 Music Video** (Linux mpv `Texture` + Android ExoPlayer surface). (5) **P6 completion:** finish WP6.5, WP6.7 (upgrade path), and WP6.8 (DAC verification audit/tests + manual device checklist). (6) **Workflow:** lightweight/modular implementation delegated to `opencode-go/deepseek-v4.1-flash` (`max` variant); cross-review by 1× Gemini 4 Hydrogen (high) on Antigravity; headless Linux testing (D-25); local commits/merges only (no push, never touch `main`/tags). | Owner |
| D-31 | **Owner decisions (2026-12-19): Overnight execution, Gemini Helium reviewer, provider juggling, YTM & Android CI details.** (1) **Cross-reviewer:** switched from Gemini 4 Hydrogen (high) to **1× Gemini Helium (high)** (`antigravity_family` ↔ `antigravity` ↔ `opencode` `google/gemini-helium` high), with fallback to `claude-opus-5-5` / `claude-sonnet-5-5` on `antigravity(_family)` only if all Gemini quota is exhausted. (2) **Provider juggling:** Lead rotates `antigravity_family` ↔ `antigravity` (`gemini-4-neon` high → `gemini-helium` high → `claude-opus-5-5` / `claude-sonnet-5-5` high); Implementer rotates `opencode-go/deepseek-v4.1-flash` (`max`) → `deepseek-v4.1-flash-fast` / `free` (`max`); watcher ticks every 15 min via `t3_thread_configure` + `t3_thread_send`. (3) **Overnight scope:** finish P6 + P10 (`WP10.2c` + `WP10.4`), merge into `dev`, then continue into **P9 (iOS CI)**; hold P7 cutover and real-device tests (phone + USB DAC + emulator 1.0.1→2.0.0) for owner; local commits/merges only (no push, never touch `main`/tags). (4) **YTM details:** `ytm_enabled` defaults to `false` (opt-in in Settings → Online sources); add Library Albums & Artists parsers in `azurose-online`; Android sign-in uses embedded WebView + cookie import, Linux uses browser auto-import + cookies.txt + header; WP10.4 Music Video keeps runtime player toggle + `ytm_video_max_height` AND adds a persisted `"Auto-play music video"` setting in Settings (default `false`). (5) **P6 / Android CI:** fix uniffi `OutputStatusU`/`StreamInfoU` GAP-E8 `bit_perfect_reasons` drift on `phase/p6`, and wire `libclang-dev` + `BINDGEN_EXTRA_CLANG_ARGS` into `.github/workflows/android.yml` / Cargokit for Android `rquickjs` (YTM). | Owner |
| D-32 | **Owner request (2026-12-19): Deep Visual UI Parity Pass + Lenis Smooth Scroll & Scroll Performance (Desktop iced 1.0.0 + Mobile Compose 1.0.1).** Bring Flutter's desktop and mobile visual polish much closer to legacy Azurose while keeping §3.6 official `material_ui` M3 Expressive components only, and eliminate scroll lag on both platforms: (1) **WP-UI-0 (`packages/azurose_ui` + `app/lib/app/app.dart`)**: fix harsh default `SearchBar` / `Slider` / `InputDecoration` / `Chip` / `Card` / `NavigationRail` / `NavigationBar` theme styling in `buildTheme`, refine `AlbumCard` (`surfaceContainerLow`, strict 1:1 cover, crisp bold typography, hover play FAB only mounted on hover/focus/selection, no hidden `MenuAnchor` churn), lazy-build `ActionMenuButton` menu items, optimize `CoverImage` (`gaplessPlayback: true`, optional `decodeExtent` skipping `LayoutBuilder`), and restore **Lenis-style smooth scrolling** (`AzuroseScrollBehavior` + `LenisSmoothScroll` / `ScrollGlideScope` matching `legacy/desktop-iced/src/ui/smooth_scroll.rs` `STEP=100`, `LAMBDA=8.5`, `SETTLE_PX=0.5`, `FLING_LAMBDA=3.2`, VSync exponential damping, hover suppression during active glide, honoring `MediaQuery.disableAnimations`, native touch physics preserved on mobile); (2) **WP5.21 (Desktop iced 1.0.0 visual parity + scroll perf)**: sleek borderless pill search in `TitleBar`, balanced `DesktopPlayerBar` (Heart tucked beside track info, 52 dp cover, tonal surface + hairline divider), clean filled pill controls in `LibraryToolbar`, cohesive desktop surface hierarchy across sub-screens, and scroll-perf tuning (`cacheExtent`, fixed/prototype item extents, hoisting per-row `ref.watch`/`MediaQuery`, zero unnecessary rebuilds); (3) **WP6.10 (Mobile Compose 1.0.1 visual parity + scroll perf)**: floating rounded tonal `CompactMiniPlayer` (`MiniBar.kt`), compact mobile `LibraryScreen` header + collapsible/single-row filter/sort toolbar so 4+ album covers appear immediately on first screen, cohesive Compose-style cards/sheets, and mobile scroll-perf tuning across Library/Tracks/Artists/Detail/Playlists/YTM. Subagents: `opencode-go/deepseek-v4.1-flash` (`high`); cross-review: `gemini-helium` (`high`). | Owner |
| D-33 | **Owner request (2026-12-20): Full Legacy UI Fidelity (iced 1.0.0 Topbar & Compose 1.0.1 Mobile) + Lenis v2 Smooth Scroll Engine + Android AOT `.dev` Profile Build.** Supersedes WP5.19/UX-D2 desktop rail in favor of exact legacy Azurose layouts on official `material_ui`: (1) **WP-LENIS-2**: replace per-frame `jumpTo()` with a continuous `ScrollActivity` (`LenisScrollActivity` driving `setPixels`), resolve `ScrollPosition` via `findAncestorStateOfType<ScrollableState>()` so every scrollable works even without an explicit controller, add full Linux Wayland/X11 touchpad (`PointerDeviceKind.trackpad` 1:1 + `FLING_LAMBDA=3.2` kinetic coast) alongside mouse-wheel glides, and add an Android `profile` buildType (`applicationIdSuffix = ".dev"`, debug signing) for side-by-side AOT ARM64 builds; (2) **WP5.22 (Desktop iced 1.0.0)**: replace desktop left rail with legacy horizontal topbar (`Azurose` logo + `Albums \| Tracks \| Artists \| Playlists \| Stats \| YouTube` pills + Search pill + Add music + Settings + Mini-player + Window controls), single-row 40 dp Library header (`Play all` + `Shuffle` left, `Sort` + `Order` right, filter/chips tucked in popover), and iced 1.0.0 alignment across cards, player bar, playlists, detail, settings and fullscreen; (3) **WP6.11 (Mobile Compose 1.0.1)**: exact Compose Library (`Azurose` title + `"N albums · M tracks"` + Stats/Rescan/Sort icons, NO filter/play bar under tabs), Compose album cards (2-line title + artist + `"year · N tracks"`, no codec/bit-rate line, primary border + check badge in selection mode), and Compose alignment across detail, playlists, stats, settings, YTM and Now Playing. Subagents: `opencode-go/deepseek-v4.1-flash` (`high`); cross-review: `gemini-helium` (`high`). | Owner |
| D-34 | **Owner decisions (2027-01-01): P8 Windows Implementation Scope & Workflow.** (1) **Target & `libmpv-2.dll` (V-09):** `x86_64-pc-windows-msvc` only (no ARM64); bundle `shinchiro/mpv-winbuild-cmake` x86_64 GPL-3.0 (no `nonfree`) pinned by version + SHA-256 in CI with license notice. (2) **WASAPI & HW volume (V-06/R-08):** shared mode uses mpv software volume; exclusive mode (`ao=wasapi`, `audio-exclusive=yes`) pins mpv volume at 100% (DSP bypassed) + `IAudioEndpointVolume` hardware control when exposed by the endpoint; document any V-06 DAC limits rather than writing a custom WASAPI sink in P8. (3) **YTM sign-in (WP8.7):** embedded **WebView2** sign-in flow (mirroring Android) plus `cookies.txt` / Cookie Header fallbacks (no Chromium profile decryption). (4) **Window chrome & pickers (WP8.3):** native Win32/DWM/COM directly in `app/windows/runner/` and `crates/azurose-platform-windows` (no external Dart window/picker plugins, matching O-06). (5) **Wallpaper accent:** supported on Windows (`SPI_GETDESKWALLPAPER` → `bridge.imageSeed`, fallback `DWM\AccentColor`). (6) **YTM Music Video texture:** `FlutterDesktopPixelBufferTexture` reusing `SwVideoRenderer` / `video_ffi.rs` (D3D11 zero-copy deferred). (7) **Packaging, branch & CI:** bundle app-local VC++ runtime DLLs in Inno Setup + portable `.zip`; create `phase/p8` from `dev` (`7d3e8780`) and push `phase/p8` / `p8/*` to run `windows-latest` CI (never touch `main` or tags). (8) **Testing & cross-review:** manual testing in WinBoat container (+ `windows-latest` CI); cross-review by **Gemini Helium (high)**. | Owner |
| O-06 | Linux window chrome: `window_manager` package vs GTK calls in the runner | P4 (deferred by the owner, 2026-12-12) | **Decided by the coordinator under D-24 (2026-12-13): GTK calls in the runner** (no extra package; WP4.3/WP4.5 already size, maximise and guard the window there; WP5.1 adds the borderless title bar the same way) |
| O-08 | Linux renderer (Impeller vs Skia/GL) | WP5.1 (coordinator, D-24) | **Decided by the coordinator under D-24 (2026-12-14): Skia/GL default** (`--enable-impeller=false` in `my_application.cc`, keeping `FLUTTER_ENGINE_SWITCHES` env override). Evidence (gamescope headless GPU, 1920×1080, real app): Skia 142.5–145.6 MB idle PSS / 210–245 ms cold start vs Impeller 155.5–155.9 MB / 241–306 ms (−12.2 MB PSS / −7.8%, matching P1 spike and D-10 lightness priority) |
| O-09 | Long term: keep Media3 on Android, or a Rust pipeline (Symphonia + AAudio) | After P10 | Keep Media3; revisit only for concrete gains |
| O-10 | YTM implementation base | P10 | **Decided (D-24): Android's pure-Rust `ytm/`**; WP10.1 still records the comparison |
| O-14 | Colour scheme variant: keep Tonal Spot (1.0 continuity) or move to `vibrant` / `expressive` | P5 (owner review of goldens) | **Decided by the coordinator under D-24 (2026-12-13): keep Tonal Spot.** Evidence: `app/test/goldens/scheme_variants/` (default `#FF6B35` and a blue cover seed × 3 variants × light/dark). `expressive` shifts the accent hue (orange seed → blue buttons, blue seed → green), which breaks the cover-accent identity; `vibrant` keeps the hue and is the fallback if the owner wants more colour |

### 5.3 Resolved Open Questions (Owner, 2026-12-11)

These keep their `O-` IDs so that references elsewhere in this plan still resolve. Treat them like section 5.1.

| ID | Question | Decision |
|---|---|---|
| O-02 | Track ID scheme for sandboxed platforms | Absolute paths on Linux, Android and Windows; `root:<rootId>/<relPath>` on iOS. Core treats IDs as opaque; `TrackLocator` + `path_mapper` resolve them. ADR + `Architect.md` §8 update in P2 |
| O-03 | ReplayGain scanning: in-process `r128` (Android) vs the external `rsgain` runner (desktop) | In-process `r128` everywhere; the desktop `rsgain` runner is removed after the WP2.7 value comparison passes. Every platform writes the result into the file's metadata (ADR 0003 R4) |
| O-04 | Windows data directory | `%APPDATA%\Azurose`, with a fallback lookup of `%USERPROFILE%\.azurose` |
| O-05 | Dart state approach | Riverpod 3.x, manual providers, no codegen, over a thin projection store; `ValueNotifier` for high-frequency ticks (§3.8 Dart rule 8) |
| O-07 | Version for the cutover, and the `versionCode` scheme | Cutover version `2.0.0`; `versionCode` scheme in section 10.2 |
| O-11 | Offer Android 12+ wallpaper colours (Material You) as an extra colour source | No Android 12+ wallpaper colours before 2.0.0; revisit after |
| O-12 | Keep or delete Rust `ui_scheme.rs` once only Flutter renders | Delete `ui_scheme.rs` in P7; keep `scheme_seed` and the cover palette in core |
| O-13 | Allow a third-party Expressive package (e.g. `material_3_expressive`) for components `material_ui` lacks | No third-party Expressive packages; official `material_ui` only. Revisit only if a missing component blocks a key screen |
| O-15 | Queue model: show "Play next" items separately from "Next from <source>" (needs an engine change) or keep one list | Two-section queue: user section ("Play next") above the source context. Engine change and session migration in WP3.2; UI in WP5.4 |
| O-16 | Router | `go_router` 18.x (flutter.dev publisher, feature-complete); every route in `app/router.dart` |
| O-17 | Where YTM sits in the unified IA without a sixth compact destination | YTM is a source, not a destination: a Local / YTM filter in Library and a YTM group in Search; slots reserved in `UX_SPEC.md`; wired in WP10.2 |

---

## 6. Platform Matrix (Target)

| | Linux | Android | Windows | iOS |
|---|---|---|---|---|
| Playback backend | `MpvBackend` (Rust) | Media3 via `ForeignBackend` (Kotlin) | `MpvBackend`, `ao=wasapi` | AVAudioEngine via `ForeignBackend` (Swift) |
| Bit-perfect | ✅ ALSA `hw:` (proven) | ✅ USB direct `azurose-usb` (proven) | ⚠️ WASAPI exclusive, to verify (V-06) | ❌ sample-rate match only |
| Gapless / crossfade | ✅ / spare mpv | ✅ / backend-driven | ✅ / spare mpv | ✅ / backend-driven (V-08) |
| PEQ | mpv `af` | Kotlin `dsp/` AudioProcessor | mpv `af` | `AVAudioUnitEQ` |
| DSD | via mpv/FFmpeg | native/DoP via `azurose-usb` + `dsd` | via mpv/FFmpeg | ❌ |
| Media controls | MPRIS (Rust) | MediaSession (Kotlin) | SMTC (Rust) | NowPlaying + RemoteCommandCenter (Swift) |
| Background | tray / hidden window | foreground service, **no Flutter needed** | tray | background audio mode |
| Library source | `DirectoryWalker` + `fs-watch` | MediaStore/SAF `ExternalFeed` | `DirectoryWalker` + `fs-watch` | bookmarks + Documents, `root:` IDs |
| Track ID | absolute path | absolute path | absolute path (case-insensitive) | `root:` ID |
| YTM | P10 | P10 | P10 | P10, off by default |
| Distribution | deb/rpm/pkg.tar.zst/tar.gz | signed APK (existing keystore) | unsigned Inno Setup + zip | unsigned IPA (sideload) |

---

## 7. Performance Budgets (Release Blockers)

### 7.1 Gate G1 Thresholds (P1) — Owner-Approved

| Metric | Threshold |
|---|---|
| Linux idle PSS (album grid after startup) | ≤ ~120 MB (≈ 1.3 × the 90 MB baseline). **Missed at G1** (Flutter 224 MiB, 2.34× iced); accepted by the owner (D-21) |
| Cold start to first useful frame | ≤ iced baseline + 0.5 s |
| Seek / EQ / volume latency (command → audible change) | < ~50 ms, imperceptible. Seek inconclusive and EQ / volume not measured at G1; measured in P4 (D-21) |
| Scrolling 1,000 covers | 60 fps, p95 frame build + raster < 16 ms |
| Android background playback without Flutter | Works (WP1.4 a–d) |
| One native library, both bindings | Works (V-01) |

### 7.2 Budgets for the Real App (from P4)

| Platform | Metric | Budget |
|---|---|---|
| Linux | PSS idle / playing FLAC / fullscreen | **D-23 (owner, 2026-12-13): optimise as far as practical; hard ceiling < 3 × the iced baseline, i.e. < 270 / 327 / 441 MB.** Earlier target (G1) was ≤ 120 / 140 / 190 MB (≈ 1.3 × README 90 / 109 / 147). P1 spike reference: 224 / 244 MiB idle / playing |
| Linux | CPU idle / playing | < 1 % / ≤ 2 % of one core |
| Linux | Cold start | ≤ iced baseline + 0.5 s |
| Linux | Package size | Set when the first Flutter package is built (P7; no package was built in P1); must not grow more than 10 % per release without approval |
| Android | PSS idle (`dumpsys meminfo`), cold start (`am start -W`), APK size | ≤ 1.2 × the Compose 1.0.1 baseline from WP1.1 (adjustable after P1). Compared with a real Flutter Android UI in P5 (D-21) |
| Windows | Private bytes idle / playing, cold start | Set in WP8.6 from the first measurement; same ratios as Linux |
| iOS | Memory while playing in background | Recorded in P9; no regression after that |

### 7.3 Rules for Keeping the Flutter Code Light (Every Agent Follows These)

1. **Dependency allowlist.** Every new pub package needs a written justification in the PR: size, transitive
   dependencies, and why the SDK or Rust cannot do the job. Avoid chart, animation and state mega-packages.
2. **No `BackdropFilter` or `ImageFilter.blur` anywhere.** The UI uses tonal surfaces instead of blur, and this also keeps
   GPU cost low.
3. **Images:**
   - always pass `cacheWidth` / `cacheHeight` sized to the device pixel ratio
   - cap `PaintingBinding.instance.imageCache.maximumSizeBytes`, starting at 48 MB and tuned in P4
   - covers are thumbnails from the Rust cover cache
4. **Rebuild scoping.** High-frequency state (position, levels) goes through `ValueListenableBuilder` local to its widget.
   Never `setState` at the app root on ticks. Use `RepaintBoundary` around progress and animations.
5. **Stop work when hidden.** Use `TickerMode` for hidden routes; the tick mode drops to `Paused` when minimized.
6. **No heavy Dart work.** Sorting, searching, scanning, decoding and statistics all belong in Rust. Dart isolates are
   not a substitute.
7. **Fonts.** Subset Material Symbols. Bundle only the Roboto weights that are used.
8. **Release flags.** `--release --tree-shake-icons --split-debug-info`, with stripped binaries.

---

## 8. Bridge API Guidelines

- **Commands** are fire-and-forget (`send(Command)`). Results come back as `Event`s or as typed `Notice` errors.
- **Queries** are async and paged: `albums(page, sort, filter) -> Page<AlbumRow>`. Rows carry only what the
  list shows, plus `cover_path`.
- **Snapshots** hold everything a fresh UI needs, with `seq`.
- **Events** are additive and versioned. Never repurpose a variant; add a new one.
- **Large lists never travel in events.** Events say "library changed, version N" and the UI re-queries visible pages.
- **Errors:** bridge functions return `Result<T, BridgeError>` with stable error codes; panics are caught (D-11) and
  logged to `native-error.log`.
- **Codegen:** generated Dart is committed; CI fails if `flutter_rust_bridge_codegen generate` would change it.
- **Mobile foreign traits** (uniffi): keep them small and coarse. `MobilePlaybackBackend`, `LibraryFeed`, `UriOpener`,
  `MediaSessionSink`, and callbacks always arrive on engine worker threads.

---

## 9. Quality, Testing and CI

### 9.1 Test Layers

| Layer | Tooling | Runs on |
|---|---|---|
| Core and engine unit tests | `cargo test` (Android `playback/tests.rs` scenarios ported) | ubuntu |
| Contract fixtures | `crates/azurose-core/tests/contracts.rs` | ubuntu |
| Engine integration | `azurose-cli` scripted runs; hardware tests marked `#[ignore]` | ubuntu (hardware runs on the owner's machine) |
| Bridge | Rust tests on API functions; Dart tests against the real library in `test/` | ubuntu |
| Widgets and goldens | `flutter test` with golden files | ubuntu only |
| Screenshots | `AZUROSE_SHOT` steps | local plus CI artifact |
| Android | JVM unit tests for the plugin; optional emulator `integration_test` | ubuntu |
| Performance | `tools/perf/*` with budget checks | ubuntu (Linux); owner's devices for Android, Windows, iOS |

### 9.2 Workflows (Final)

| File | Purpose |
|---|---|
| `rust.yml` | tests, clippy feature matrix, cross-target `cargo check` (android, windows, ios) |
| `flutter.yml` | `changes` (path filter), `structure` (§3.8 lint tools and their self-tests), `frb-codegen` (codegen freshness; needs the Dart SDK), `flutter` (analyze, test, goldens), `linux-build` (release bundle artifact), `perf` (WP4.6) |
| `android.yml` | APK build (split ABIs), plugin unit tests |
| `windows.yml` (P8) | Windows build and Inno Setup |
| `ios.yml` (P9) | unsigned IPA |
| `release.yml` | on `v*`: build everything, package, publish GitHub Release **`Azurose X.Y.Z`** |

Use path filters everywhere. Cache cargo, pub and Gradle.

### 9.3 Verification Commands (Every WP, as Applicable)

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-features --all-targets -- -D warnings
cargo clippy --workspace --no-default-features --all-targets -- -D warnings
(cd app && flutter analyze && flutter test)
(cd app && flutter build linux --release) && tools/perf/linux-measure.sh   # UI-affecting WPs from P4 on
```

---

## 10. Release, Versioning and Data Safety

### 10.1 Single Version Source

- The workspace `Cargo.toml` version is the source of truth.
- `tools/version/bump X.Y.Z` updates Cargo, `app/pubspec.yaml` (`version: X.Y.Z+<code>`) and docs.
- Release titles are always `Azurose X.Y.Z`.
- Assets: `azurose-X.Y.Z-linux-x86_64.{tar.gz,deb,rpm,pkg.tar.zst}`, `azurose-X.Y.Z-android-{arm64-v8a,x86_64}.apk`,
  `azurose-X.Y.Z-windows-x64-setup.exe` / `.zip`, `Azurose-X.Y.Z-ios-unsigned.ipa`, `SHA256SUMS.txt`.

### 10.2 Android `versionCode`

- The old scheme (position among `v*` tags) breaks once desktop and Android tags share a repo.
- New scheme: `base = MAJOR*1_000_000 + MINOR*1_000 + PATCH`, and with split APKs `versionCode = base*10 + abiOffset`.
  For example, 2.0.0 gives 20,000,000 + offset.
- Before P7, confirm that `base*10` is greater than every published legacy `versionCode` (WP0.3). Android refuses
  downgrades.
- **Recorded in WP0.3 (2026-12-11):** the only published Android release is `v1.0.0` (GitHub release "Azurose 1.0.0",
  2026-12-09), so its base `versionCode` is 1. Split APKs give universal 10, x86_64 11 and arm64-v8a 12; the AAB is 1.
  The **maximum published legacy `versionCode` is 12**, far below 2.0.0's 20,000,000. Note: the owner's phone once ran
  a locally built 1.0.1 with `versionCode` 22 under the earlier Retrograde name; if that install is the same app ID, the
  floor is 22, still far below 2.0.0. These values are derived from
  the legacy release workflow and `build.gradle.kts`, not read back from the APKs.

### 10.3 Data-Safety Rules

- Same `applicationId` (`dev.okarin.azurose`) and the same release keystore. Never rotate it.
- The `~/.azurose` layout stays the same on Linux. Changing it needs an ADR plus a migration with a `.bak`.
- Any store format change requires:
  1. fixtures for the old format
  2. a migration reader
  3. a round-trip test
  4. an `Architect.md` §8 update
  
  All four land in the same PR.

### 10.4 Legacy Hotfix Escape Hatch

The legacy apps are frozen. If a **data-loss** bug in a frozen release affects the friends before P7, branch from
`legacy-desktop-1.0.0` or `legacy-android-1.0.1`, fix only that bug, and release `1.0.x`. Nothing else is allowed.

---

## 11. Risks and Items to Verify

### 11.1 Risk Register

| # | Risk | Likelihood / Impact | Mitigation | Trigger to act |
|---|---|---|---|---|
| R-01 | Flutter misses the lightness budgets | Medium / **High** | P1 gate, one optimization round, Plan B | Any section 7.1 miss. **Occurred at G1** (Linux memory); accepted, optimization deferred (D-21) |
| R-02 | Flutter Linux desktop integration is weak (Avalonia lesson) | Medium / High | WP1.3 checks before commitment | Any WP1.3 failure |
| R-03 | The UI quality bar is not met (Avalonia lesson) | Low–Medium / High | Only official `material_ui` components, maintained by the Flutter team; theme layer built first (WP4.4, WP5.0); goldens; owner review per screen | Owner rejects 2+ screens |
| R-04 | Two engine instances on mobile | Low / **High** | D-12, WP1.4(d), instance logging | Any duplicate log |
| R-05 | Android background playback breaks | Medium / High | Native-side engine; WP1.4 test repeated in P6 | Test failure |
| R-06 | A core merge breaks on-disk compatibility | Medium / **High** | WP2.1 fixtures first; contract PR rules | Any fixture diff |
| R-07 | P5 overruns | Medium / Medium | Official `material_ui` components only (no custom kit); WP5.0 first; strict parity list; YTM out | More than 8 weeks |
| R-08 | WASAPI exclusive through mpv is not bit-perfect on some DACs | Medium / Medium | V-06; fallback: own WASAPI sink | Verification fails |
| R-09 | iOS sideload limits (7-day expiry, capabilities) | High / Medium | V-07 early in P9; SideStore auto-refresh | Background audio unavailable |
| R-10 | No Xcode debugging | High / Medium | Thin Swift layer, logic in Rust tested on Linux, `idevicesyslog` | Bugs only reproducible on device |
| R-11 | Licence issues (EUPL vs bundled mpv/FFmpeg builds) | Low / Medium | V-09 before the first Windows release | Unknown licence of a DLL |
| R-12 | Friends lose data during the upgrade | Low / **High** | Section 10.3, WP6.7, WP5 upgrade test | Any upgrade test failure |
| R-13 | Agents drift from the architecture | Medium / Medium | Section 0 rules, owner-only shared files, reviewer pass on every WP | Reviewer flags a boundary violation |
| R-14 | Official Expressive coverage is partial (no button groups, split button, toolbars, FAB menu, loading or wavy indicators, or Expressive navigation yet), so parts of the app look like baseline M3 for a while | High / Low | Expressive style variant + `Springs` + `MaterialShapes` now; adoption table and WP7.5 on every upgrade; early screenshots for the owner | Owner or friends' feedback |
| R-15 | Agents restyle official components, hand-build Expressive components, or bring back iced-era custom styling | Medium / Medium | §3.6 rules in every P5/P6 brief; reviewer checks for custom styling and hardcoded values | Reviewer finding |
| R-16 | UX redesign and new proposals (multi-select, drag and drop, filter chips) delay parity | Medium / Medium | G2 decides which proposals are accepted; parity items come first inside each WP; proposals can slip to 2.x | P5 past 9 weeks |
| R-17 | Code structure erodes as many agents add code | Medium / Medium | §3.8 CI checks (imports, file size, READMEs), single owner for shared folders, reviewer pass | A structure check fails or is bypassed |
| R-18 | Agents invent UX for cases the spec does not cover | Medium / Low | §0 rule 8: stop and ask; the states catalogue in `UX_SPEC.md` | Reviewer finding |

### 11.2 To Verify (Do Not Treat as Fact Until Checked)

| ID | Item | Verified in |
|---|---|---|
| V-01 | frb v2 and uniffi 0.32 coexist in one cdylib/staticlib (symbols, init, panics) | WP1.4 |
| V-02 | Flutter Linux on the owner's Wayland session: borderless drag/resize, fractional scaling, Vietnamese IME, drag-and-drop, portal chooser | WP1.3 |
| V-03 | Renderer choice and its performance on Linux | WP1.3 / WP1.5 |
| V-04 | Android: playback continues with the Activity killed; Flutter re-attaches correctly | WP1.4 |
| V-05 | Current cargokit/frb tooling builds all four targets | WP1.2/1.4 (Linux, Android), WP8.1, WP9.3 |
| V-06 | mpv `ao=wasapi` + `audio-exclusive=yes` gives bit-perfect output (format match, no resampling, volume bypass) | WP8.2 |
| V-07 | Free-Apple-ID provisioning allows the Background Modes `audio` capability; the refresh workflow is practical | WP9.2 |
| V-08 | AVAudioEngine gapless and PEQ quality match expectations | WP9.4 |
| V-09 | Licences of the mpv/FFmpeg builds shipped on Windows are compatible with EUPL-1.2 distribution | WP8.2 |
| V-10 | MPRIS (zbus) and tray (ksni) on Rust threads coexist with the GTK main loop | WP1.3 |
| V-11 | Size of the Material Symbols subset and the subsetting tooling | WP4.4 |
| V-12 | Timing precision of Media3 crossfade driven by the engine | WP6.3 |
| V-13 | Flutter's Android Gradle tooling may apply its own split-per-ABI `versionCode` rule. Confirm the section 10.2 scheme is what actually ships, so the upgrade from Compose 1.0.1 is never treated as a downgrade | WP6.7 — **Verified** (`FlutterPlugin.kt` + live Gradle dry check: `20000000 / 20000001 / 20000002`, guarded by `tools/android/verify-upgrade-contract.sh`) |
| V-14 | `material_ui` works with the pinned Flutter (≥ 3.47) on all four targets, and its desktop behaviour (menus, focus, hover, scrollbars, `NavigationDrawer`) is good enough on Linux and Windows | WP1.2 / WP4.4 |
| V-15 | Which Expressive pieces the pinned `material_ui` actually ships (list as of 1.13.0 in §3.6), and that the Expressive `StyleVariant` applies app-wide through the theme | WP1.2, then every upgrade (WP7.5) |

---

## 12. Plan B (If Gate G1 Is a No-Go)

1. Unfreeze the legacy apps (iced stays the desktop UI, Compose the Android UI).
2. Run P2 (core unification) and P3 (engine extraction) as written. The iced app becomes the first engine client, and
   the Android app consumes the same engine through uniffi.
3. Windows is then reached through iced (already cross-platform) plus `azurose-platform-windows` and `MpvBackend`.
4. iOS would need SwiftUI over uniffi. Re-plan it separately.

---

## 13. Timeline (Rough, Full Time, Agent-Assisted)

| Phase | Estimate | Cumulative |
|---|---|---|
| P0 | 1–3 days | ~0.5 wk |
| P1 (+ optional optimization) | 1–2 wk (+1–2) | 1.5–4.5 wk |
| P2 | 3–5 wk | 4.5–9.5 wk |
| P3 | 2–4 wk | 6.5–13.5 wk |
| P4 (incl. UX audit, spec and G2) | 3–4.5 wk | 9.5–18 wk |
| P5 (parity + new UX, official components) | 6–9 wk | 15.5–27 wk |
| P6 | 4–6 wk (about half overlaps P5) | 17.5–30 wk |
| P10 (YTM, before the cutover, D-27) | 3–5 wk | |
| P7 | ~1 wk | **~5.5–8.5 months to Azurose 2.0.0 on Linux + Android, with YTM** |
| P9 | 4–8 wk | |
| P8 (Windows, last) | 3–5 wk | **~7–11.5 months for all four platforms plus YTM** |

These are estimates, not commitments. Re-estimate at every gate using actual velocity.

---

## 14. Change Log

| Date | Change |
|---|---|
| 2026-12-11 | Draft v1 created from owner Q&A and measurements of both repos. |
| 2026-12-11 | Added §3.6 UI direction. The owner briefly chose pure M3, then settled on **M3 Expressive through official Flutter support only** (`material_ui` 1.13.0 inventory recorded). Updated D-13/D-14, WP1.2, WP4.4, WP5.0/5.1/5.3, the P5 brief, WP7.4–7.5, O-11–O-14, R-03/R-07/R-14/R-15, V-14/V-15, the P5 estimate and Appendix B. |
| 2026-12-11 | Added §3.7 UX optimization track (owner chose a unified IA, desktop first, no external feedback; four pain points: settings, queue / now playing, navigation, search) and §3.8 code organization standards. New WP4.8–4.10, gate G2, WP5.12–5.15, a revised WP5.0–5.5 and P5 brief, WP3.2 layout, §0 rule 8, D-15–D-17, O-15–O-17, R-16–R-18, Appendix B UX rows; P4 and P5 estimates raised (2.0.0 now ~4.5–7.5 months). |
| 2026-12-11 | Made the workflow tool-neutral (D-18) and moved the shared agent docs into git (D-19): new §0 rule 9, revised rules 1–6 (coordinator, cross-family review, handoff), §1 rows. Resolved O-02/03/04/05/07/11/12/13/15/16/17 into §5.3; added the queue split and session migration to WP3.2, the r128 comparison to WP2.7, the YTM slots to §3.7 and WP10.2, and Riverpod/go_router style pins to §3.8 Dart rule 8. |
| 2026-12-11 | P0 on branch `p0/monorepo`: Android subtree at `legacy/android`, `exclude = ["legacy"]`, CI split (WP0.2 drafted by Muse Ember 1.1 via opencode, publish job removed in review), local freeze tags, README Platforms section, `rust-toolchain.toml` 1.99.1. Verified: root `cargo test --workspace --locked` (357 passed) and `cargo build --locked` in `legacy/android/rust`, both on 1.99.1. |
| 2026-12-11 | P0 closed: merged to `main`, `legacy-*` tags pushed, `azurose-android` archived, signing and `FANART_KEY` secrets set. CI green on `main`: Legacy Android dispatch run 48734905642 (`rust-test`, `build-apk`) and desktop Rust push run 48734883617. |
| 2026-12-12 | Owner changed the review rule (D-18, §0 rule 5, §1, `AGENTS.md`): the owner picks the reviewer model, effort and count for each review (any family) instead of a required different model family; agents never pick it. |
| 2026-12-12 | New branch model (D-20, `AGENTS.md`, §0 rules 2 and 5, §1): `dev` created from `main` at `25312ec`; local `p0/monorepo` and `p0/close` deleted (merged); `spike/flutter` is the P1 phase branch. CI also runs on `dev` and `phase/**`. |
| 2026-12-12 | P1 closed, G1 Go (D-21): report `docs/P1_REPORT.md`, baselines `tools/perf/baselines.md`; `crates/azurose-app` moved to `legacy/desktop-iced/` (out of the workspace, CI tests the shared crates only, packaging kept in `packaging/linux/` for the tag); `spike/` deleted (last state `11d1058`); `spike/flutter` merged into `dev` and deleted; `phase/p2` opened. Reviewed by one Claude Sonnet 5.5 session (high), the owner's choice. |
| 2026-12-12 | P2 start, owner answers: WP2.1 fixtures are generated with the frozen apps on the main machine (desktop session + reference phone), not on the secondary laptop; WP2.2 ADRs are written meanwhile and the owner reviews the ADR files in the repo before WP2.4; O-06 and O-08 deferred to P4; the new Linux memory budget is set in P4; P2 reviewer: one Claude Sonnet 5.5 session (high); P2 parallelism by dependency layer (WP2.3 items 1–2 in parallel after WP2.1, items 3–5 in sequence; WP2.5–2.7 in parallel after WP2.4; WP2.8 → 2.9 → 2.10 last). |
| 2026-12-12 | WP2.2 merged into `phase/p2`: ADRs 0001 (O-01 → D-22, with C1 PEQ and C2 prune decisions), 0002 (O-02 Track IDs, incl. the existing Android `/saf/` IDs and a case-insensitive `path_mapper` everywhere) and 0003 (O-03, R1–R3 and comparison criteria), all accepted by the owner. Reviewed by one Claude Sonnet 5.5 session (high): 2 blockers, 5 important, 5 nits, all fixed. WP2.8 gains the proposed `rg-scan` feature. |
| 2026-12-12 | Owner decision after the WP2.1 fixtures (ADR 0003 R4, D-22, O-03, WP2.3 item 5, WP2.7, Appendix B): ReplayGain scan results are written into the file's metadata on every platform, Android included (1.0.1 kept them only in `library.json`); the owner then answered the three follow-ups (ADR 0003 R4): `library.json` keeps a gain cache for speed; write permission is requested where possible (Android SAF write grant, iOS security-scoped read-write access), with a per-file error and the cached value as the fallback; legacy Android `replayGain` data needs no migration. |
| 2026-12-12 | WP2.1 merged into `phase/p2` (ticked): fixtures from the frozen desktop 1.0.0 and Android 1.0.1 under `contracts/fixtures/`, `crates/azurose-core/tests/contracts.rs` (24 pass, 7 `#[ignore]` with the WP2.3/2.4/2.5 work list). Reviewed by one Claude Sonnet 5.5 session (high): no blockers. The two ADR 0003 R4 commits were cross-reviewed by an Antigravity Claude Sonnet 5.5 session (high), the owner's choice: no blockers, 5 important, 3 nits, fixed (fd-backend write safety, MediaStore and SAF permissions, the Opus tag-form correction, cache/mtime rules, testable WP2.7 items). Owner decision: Opus files get `R128_*` only (ADR 0003 R3 correction). |
| 2026-12-12 | WP2.3 merged into `phase/p2` (ticked), one branch per item, each reviewed by one Claude Sonnet 5.5 session (high; item 5 on Claude Code after the Antigravity quota ran out, owner's choice); all findings fixed, no blockers. Owner decisions (ADR 0001 rule 6): covers: per-platform decode limit (64 MP desktop, 25 MP Android/iOS), the sweep leaves referenced legacy/oversized covers untouched, unreadable-mtime files are kept and saved covers are always decoded first (desktop behaviour); PEQ: APO `kHz` read as Android does, a `GraphicEQ:` line still rejects the file; lyrics: both save locations, the platform picks (beside the file on desktop, app `lyrics_cache/` on Android/iOS); smart: matching stays case-insensitive only; tag_writer: the 20 MiB cover cap and sanity check on every platform. tag_writer now has the path backend (temp copy + sync + rename) and the fd backend (backup, write back, restore; `RestoreFailed` keeps the backup), ReplayGain per ADR 0003 R3 (Opus `R128_*` only, old `REPLAYGAIN_*` carried over then removed), write-then-read on both backends for FLAC, MP3, Opus, Ogg Vorbis, AAC/ALAC M4A, WAV, AIFF and ADTS AAC (WMA is not writable and stays untouched). Open for later WPs: codec label for a track with no codec and no extension (`""` desktop vs `"AUDIO"` Android, WP2.4); `ReplayGainTags` (f64) vs Android `models::ReplayGain` (f32) (WP2.4); the release profile has `panic = "abort"`, so `catch_unwind` in tag_writer only works in unwinding builds, Android 1.0.1 used `unwind` (WP2.8); the fd backend needs 2× file size of scratch space and the caller should sweep the scratch dir at start-up after a kill (WP2.8). `cargo test -p azurose-core`: 224 lib + 27 contracts pass, 4 ignored (WP2.4/2.5). |
| 2026-12-12 | WP2.4 merged into `phase/p2` (ticked). Reviewed by one Claude Sonnet 5.5 session (high) on Claude Code, the owner's choice: no blockers, 3 important and 8 nits; fixed except the inherited ones noted below. Owner decisions: `EqEnabled` keeps the desktop meaning (PEQ on); Android `EqPreset`/`EqGains` stay typed and sanitised, and whether 2.0 keeps a graphic EQ (with its own on/off key) is decided in UX_SPEC/P3; quality labels in desktop style (`FLAC / 24BIT / 96KHZ`), DSD as `DSD64 / 2.8MHZ`; a track with no codec and no extension labels as `""`; `Track` gains `src` (`play_uri()` on demand) and the `replay_gain` cache, the Android `ytm` field waits for P10. Done: C1 drop of Android PEQ keys/profiles on settings load (logged once per process), `json_store` absorbs `fsutil` (`Restored` status, recovery under the store lock, unique temp names, atomic restore), `library.json` `replayGain` cache and `set_tracks_replay_gain`/`set_album_cover`/track index, `CoverPaths::set_app_dir` for Android/iOS and the O-04 Windows dir. Incident: test runs since WP2.3 item 1 had written `~/.azurose/native-error.log` (127 test lines, nothing else touched); the file was removed and unit tests now always resolve to a temp app dir. Inherited Android behaviour left as is: a transient read error on a store's primary file restores the `.bak` over it; `set_album_cover` saves the cover before checking the album (the next sweep removes it). Android test `peq_settings_round_trip_with_pascal_case_keys_and_lenient_fallback` not ported (C1). `cargo test -p azurose-core`: 254 lib + 28 contracts pass, 3 ignored (WP2.5). |
| 2026-12-12 | WP2.5 merged into `phase/p2` (ticked): new `backup/` module (export, staged import, merge, remap) on the hardened `zip_archive`/`playlist_io`; `zip_import.rs` replaced; listens in backup ZIPs; one `path_mapper` with `root:` IDs (ADR 0002); M3U reconciled. Owner decisions: (1) full backup on every platform (collections, stats, settings, `listens/<year>.jsonl`); (2) device-local settings keys (one list, `backup::DEVICE_LOCAL_SETTINGS_KEYS`, incl. personal tokens) are never exported and are ignored on import, `LibraryFolders` is exported only as a path-mapping hint; (3) playlist covers keep their stored name (`c_<hash>` or `native_pl_*`), are image-sanity checked, written raw and never overwrite an existing file, export writes `coverArt` as `covers/<name>`; (4) any recognised part is a valid backup, corrupt settings are skipped and reported, preview and import share one rule; (5) post-scan remap of foreign IDs (collections, stats and listens) on every platform incl. case-only matches, backup source roots persisted (cap 32, device-local); (6) replace import recreates the default smart playlists; (7) M3U uses the Android text rules (CR/LF to space, 80-char filename, NUL rejected) on desktop file reading, no probing of `root:`/`content:`/`/saf/` IDs. Coordinator calls: smart-playlist merge keeps local unknown keys; core runs cover GC after import (candidate covers only, skipped when `library.json` cannot be loaded); settings import keeps local values for keys the backup lacks; one 500-cover cap for export and read. Reviewed by one Claude Sonnet 5.5 session (high): 0 blockers, 4 important, 5 nits, fixed (settings reset on missing keys, unrestorable ZIP at the cover cap, unsafe replace-mode cover sweep, listens remap). Engine wiring of the post-scan remap is P3. |
| 2026-12-12 | WP2.6 merged into `phase/p2` (ticked): `scanner::TrackSource` with `DirectoryWalker` (desktop/Windows/iOS folders), `ExternalFeed` (Android MediaStore/SAF, `UriOpener`) and `Sources`; ADR 0001 C2 per-root prune evidence (`RootStatus`, `suspect_tracks`, `PrunePolicy` everywhere); `dsd_file` behind the new core feature `dsd` (moved from WP2.7). Owner decisions (all recommendations accepted): `common_artist` uses `models::split_artists`; desktop deferred album-level AlbumArtist/year update; album year follows tags; desktop ReplayGain reader plus the Android R128 i16 range check, cached in `extra.replayGain`; `scanSchema` 2 (1.x libraries are re-parsed once on the first 2.0 scan, release-notes item); AIFF codec label `AIFF`; Android unparseable rule (stamped, not retried until the file changes; `force` re-parses); an existing track keeps its album key while its album tag still matches (collision key only when the suffix is its artist/album artist); remembered Android volume roots (`AndroidKnownVolumeRoots`, device-local) make a vanished volume Absent, so its tracks are suspect and only ForceAll removes them; MediaStore tracks count as gone only when the file is absent on disk (ADR 0001 C2.2 wording fixed). Coordinator call: a re-parse that finds no ReplayGain tag keeps the existing cache (Android 1.0.1 gains live only in `library.json`). Reviewed by one Claude Sonnet 5.5 session (high): 0 blockers, 3 important (per-track folder listing, O(n^2) re-parse apply, Android gain cache loss), nits; all fixed. `ScanResult` now reports opaque `added_ids`/`updated_ids`. |
| 2026-12-12 | WP2.7 merged into `phase/p2` (ticked): `r128` (all platforms), `dsd_pcm` behind `dsd` (`dsd_file` landed with WP2.6), `library_view` parked as `pub mod`, decoder-agnostic ReplayGain apply pipeline (`replaygain::apply_replay_gain_results`, `RgWriteAccess` gate, tag write via path or fd backend, one `library.json` save with cache, `replayGainWriteFailed` marker and stamps; scanner keeps the cache while the marker is set). Owner decisions (all recommendations accepted): r128 channel weights mirror libebur128 (4 ch 1,1,1.41,1.41; channels 6+ ignored); tracks without a 400 ms block or loudness behave like rsgain (track gain 0, peak 0, no album contribution, album tags still written); no [-40,+24] gain clamp; rsgain `-c p` clip prevention; write-failed marker in `TrackDto.extra`; album gain pooled from successful tracks, a failing track gets a per-file error; `library_view` without root re-exports; the rsgain runner is KEPT for now: Symphonia cannot decode Opus, WMA, WavPack, APE, TAK, MPC or DSF, so the decoder and scan driver move to WP2.8 (`rg-scan`) / P3 and the runner is deleted only after an end-to-end comparison. Comparison r128 vs rsgain 3.8 (libebur128 1.2.6), ffmpeg n9.1-decoded PCM, sample peak on both sides, 4 synthetic albums (stereo 44.1/48/96 kHz, mono, quad, 5.1, 7.1, MP3/AAC/Vorbis, short/quiet/silent edges, one clip-prevented track): every track and album within 0.01 LU / 0.01 dB / 3e-5 peak (ADR tolerance 0.1 / 0.1 / 0.001); harness `tests/r128_vs_rsgain.rs` (ignored, needs ffmpeg + rsgain). Reviewed by one Claude Sonnet 5.5 session (high): 1 blocker (SAF fd write never cleared the marker nor refreshed stamps), 1 important (silent tracks were skipped instead of rsgain-style zero tags), nits; all fixed. |
| 2026-12-12 | WP2.8 merged into `phase/p2` (ticked): `azurose-core` features `fs-watch` (notify + tokio), `dsd`, `rg-scan` (Symphonia 0.6.1), `rsgain`, `fd-io`, `ytm`; default build is lean (no notify, tokio or Symphonia); `flate2` stays required (backup ZIPs); `azurose-linux` enables `fs-watch`, `rg-scan`, `rsgain` (`ytm` through `youtube-music`); CI tests core with `--all-features` and `--no-default-features`. Owner decisions: release `panic = "unwind"` on every platform (core guards parser panics; no panic may cross a future FFI boundary); `rg-scan` = `replaygain::measure_file` (Symphonia decode into r128, no batch driver: engine P3); the rsgain runner is KEPT as an optional fallback behind `rsgain` for formats Symphonia cannot decode (Opus, WMA, WavPack, APE, TAK, MPC, DSF; HE-AAC is rejected). End-to-end comparison (Symphonia-decoded files vs rsgain 3.8, same synthetic albums plus ALAC and AIFF): every track and album within 0.01 LU / 0.01 dB / 2.8e-5 peak. Coordinator call: YTM contract types used by settings stay ungated (`ytm_contract.rs`). `tag_writer::sweep_scratch` removes stale fd-backend work/backup copies, never `.tag-keep.*` (a backup kept after a failed restore). Reviewed by one Claude Sonnet 5.5 session (high): 0 blockers, 3 important (chained Ogg measured on the first link only, silent HE-AAC, orphan backups never swept), nits; all fixed. |
| 2026-12-12 | WP2.9 merged (ticked): `cargo check` + `clippy -D warnings` of `azurose-core` (default and `--all-features`) pass locally for `x86_64-unknown-linux-gnu`, `aarch64-linux-android`, `x86_64-linux-android`, `x86_64-pc-windows-msvc` and `aarch64-apple-ios`; CI gains `core-cross-android` (ubuntu), `core-cross-windows` (windows-latest) and `core-cross-ios` (macos-latest) jobs (first run on the owner's push). Small CI/docs diff, merged without a separate review session. WP2.10 merged (ticked): Guideline invariant 3 and Architect §8 (Track IDs, settings, missing tracks) follow ADRs 0001 and 0002. |
| 2026-12-12 | **P2 closed.** Exit criteria checked on `phase/p2`: one core; `cargo test -p azurose-core` green with `--all-features` and `--no-default-features`; `cargo test --workspace` green; clippy `-D warnings` clean (workspace default and `--no-default-features`, core `--all-features`); fixture round-trip and cross-import contract tests green (31, 0 ignored); cross-target checks green locally; ADRs 0001–0003 merged. Tests never wrote to `~/.azurose` after the WP2.3 incident fix. `phase/p2` merged into `dev` with `--no-ff`; merged WP branches deleted. Carried to P3: engine wiring of the post-scan remap (collections, stats, listens), ReplayGain batch driver over `measure_file`/MediaCodec + `apply_replay_gain_results`, fd-backend `sweep_scratch` call at startup, `library_view` move, `playlist_import`/`ytm` move to `azurose-online`. |
| 2026-12-12 | **P3 started** (branch `phase/p3` from `dev`). WP3.1 merged (ticked): `azurose-audio` → `azurose-audio-mpv` + `azurose-audio-linux` (new edge mpv → audio-linux: `mpv_engine` uses the `alsa_direct` format helpers; WP3.3 must cfg-gate it for Windows); `azurose-linux` → `azurose-platform-linux` + `azurose-online`; core `ytm.rs` moved to `azurose-online` (`ytm/shared.rs`, feature `ytm`, off by default), core `ytm` feature removed, `encode_capped_jpeg` public; CI adds workspace `--all-features` test and clippy. Reviewed by Antigravity Sonnet 5.5 high: no blockers, 2 doc nits fixed. WP3.2 owner decisions (all recommendations): engine temporarily depends on audio/platform crates until WP3.3/3.4; O-15 semantics (Play next kept across source change, Add to queue = end of user section, Repeat One loops the current track in either section, Repeat All wraps the source only, reorder within a section only until WP4.9, insert into an empty player → user section, user section persisted); ReplayGain handler uses in-process `r128` with `rsgain` as optional fallback; protocol = nested domain enums, coordinator is the single event sequencer, WP3.2 owns `Snapshot`/`seq`/attach and WP3.5 the paged queries, session v2 = `native-queue-user.json` + optional session keys with byte-identical 1.0 round trip, YTM handlers feature-gated with variants always present, `Library::CancelScan` added. |
| 2026-12-13 | WP3.2 merged (ticked): new `crates/azurose-engine` copied from the frozen desktop controller. Nested domain `Command` / `Event { seq }` / `Snapshot`; the coordinator actor is the only event emitter (workers send internal messages); `Snapshot` is answered inside the actor so `snapshot.seq` is exact; `attach`/`subscribe` over a 1024-event broadcast, lagging subscribers get `ResyncRequired`. O-15 two-section queue with a source insertion boundary; played Play-next items are pruned when playback moves to the source; `MoveInQueue` within a section. Session v2: `native-queue-user.json` + optional `CurrentSection`/`SourceCursor`/`UserPos`/`SourceKind`/`SourceTitle`/`SourceKey`/`SourceBoundary`; a 1.0-equivalent state writes exactly the 1.0 keys (core `serde_json` `float_roundtrip`); 1.0 migrates CurrentId-first; fixture `contracts/fixtures/session-v2`. ReplayGain measures in process and applies per album batch (cancel keeps written batches; files that start playing are deferred); new core `RgAlbumJob::album_mode` so track-only batches (Unknown Album) write no album tags; `rsgain` is an optional engine feature. `Library::CancelScan` (queued full work stays queued), `Library::ScanFinished { cancelled }`, `Audio::ReplayGainStatus { available }`. `PlaybackSnapshot.origin` is the current track's `QueueRef`; the source identity is `QueueSnapshot.source`. Engine temporarily depends on audio-mpv, audio-linux, platform-linux and online (removed in WP3.3/WP3.4); feature `ytm` off by default. Reviewed by Claude Sonnet 5.5 high (Antigravity quota exhausted mid-review): 0 blockers, 3 important + 5 nits fixed. Carried: post-scan listens remap needs a safe `ListenStore` replace API; `core/src/replaygain/apply_tests.rs` is 800 lines (split later). |
| 2026-12-13 | WP3.3 and WP3.4 merged (ticked). **Owner decision:** the `PlaybackBackend` and `PlatformServices` traits and their data types live in `azurose-core` (`core::backend`, `core::platform`, always compiled, std-only); audio/platform crates depend only on core, the engine only on core + `azurose-online`; hosts (azurose-cli, the P4 bridge) build the implementations and pass them in `EngineOptions` (`EngineOptions::new(backend)`, `with_platform`, default `NullPlatform`; `SilentBackend` for no audio). WP3.3: `MpvBackend` (audio-mpv) runs a worker thread that pushes main/spare/bridge events (no polling) and owns main + spare mpv, Direct ALSA (USB-only, card reservation, mixer staging, card-busy holders), the PipeWire bridge and default-sink recovery, outputs, bit-perfect verdict, PEQ/RG/volume and ReplayGain tag reads; audio-linux is a Linux-only edge; the engine keeps the crossfade decision and 40 ms steps for `EngineSpare`, `BackendEvent::CrossfadeCompleted` finishes `BackendDriven` fades; trait refined for foreign backends (`MediaSource::Uri`, required `toggle_pause`, `cancel_crossfade(&mut)`, `follow_system_volume`). WP3.4: `LinuxPlatform` (MPRIS, tray, power profile, colour scheme, single instance with launch-arg forwarding) on one panic-guarded task; `shutdown` blocks ≤ ~1.1 s and is called from `spawn_blocking` before `ShutdownComplete`; neutral power tier deferred until the first profile or 500 ms; Discord stays engine → `azurose-online`; a platform without a tray never sends `TrayAvailable`. Reviews (Claude Sonnet 5.5 high): WP3.3 3 blockers + 7 important (polling starvation, bridge gain under Direct, startup DSP, crossfade sync, shutdown teardown, …) fixed and re-reviewed; WP3.4 4 important (tray teardown, launch args, tray death, awaited shutdown) fixed. Coordinator decided overnight (owner asleep): push-based backend events, bounded blocking platform shutdown. |
| 2026-12-13 | WP3.5 and WP3.6 merged (ticked). WP3.5: paged library queries (`albums_page`, `artists_page`, `tracks_page`, `search`, `queue_page` capped at 500, library pages at 10 000), bounded `collections()`/`stats()`, recap cache (LRU 8). Queries run on the engine runtime (no caller Tokio context needed), are cancelled when the future is dropped, and never let a stale library feed replace newer orders; smart playlists are evaluated once per generation set. `AlbumSummary.key` is `name + U+001F + album artist` (hosts send the key back, never the name); `PlaylistHit` carries `cover_path`; `Collections::Updated`/`StatsUpdated` carry no payload (hosts re-query). WP3.6: `azurose-cli` headless harness (`play`, `devices`; silent or mpv backend; JSON/line event trace). It refuses the real app dir unless `--allow-real-app-dir`, installs its signal latch before anything else, never panics on bad numbers or a closed stdout, and only reports `--direct` success after a fresh `DirectStatus { direct_active: true }`. Reviews (Claude Sonnet 5.5 high): WP3.5 3 important + nits, WP3.6 5 important + 6 nits, all fixed. **P3 hardware exit verified** by the coordinator on the owner's USB DAC (scratch app dir, `~/.azurose` untouched): Direct ALSA bit-perfect at 96 kHz/24-bit (S32_LE) and 44.1 kHz/16-bit (S16_LE) per `/proc/asound` hw_params; gapless across three tracks; 2 s crossfade across albums (same-album/Direct correctly skip); seek and next; clean shutdown on every run. FRB DTOs for `CollectionsSnapshot`/`RecapSummary`/`PlaylistHit.cover_path`/`QueryError::Cancelled` are carried to WP4.1. |
| 2026-12-13 | WP3.7 merged (ticked): `Guideline.md` §1/§2/§3, `Architect.md` §1–§6, `DEVELOPMENT.md` and the README tree describe the seven P3 crates; legacy rows reduced to a frozen note; every cited path checked by script (docs-only, no cross-review; coordinator-verified). **P3 closed** into `dev` by the coordinator overnight (owner asleep, autonomous mandate). All exit criteria met: no crate depends on iced, engine tests green, clippy feature matrix green in CI, `azurose-cli` gapless/crossfade/seek/Direct bit-perfect verified on the owner's DAC. Run setup for P3: implementation by OpenCode DeepSeek v4.1 flash (max); cross-review by Claude Sonnet 5.5 high because Antigravity's quota ran out (resets around 2026-12-19). P4 started on `phase/p4`; WP4.8 (UX audit) was run early from `phase/p3` and is merged into P4. |
| 2026-12-13 | WP4.8 merged into `phase/p4` (ticked): `docs/UX_AUDIT.md` + 28 iced 1.0.0 frames from a synthetic seed (headless Xvfb, lavapipe); Compose reviewed from source only, its step counts are inferred. Docs-only, coordinator-verified (every frame checked for personal or device data by a vision pass, PNG metadata clean), no cross-review. Coordinator decisions, pending owner review at G2: `Volume` and `YtmVideoPanelHidden` are UI state; YTM settings sit in Online sources; `DiscordClientId` is file-only; Compose baselines stay inferred (no device overnight). **Open for the owner:** Q-D3 artist splitting (`A & B`): keep splitting plus a user-editable exception list is recommended; it changes core data, so nothing in P4 implements it. |
| 2026-12-13 | WP4.4 merged (ticked): `packages/azurose_ui` on `material_ui` 1.13.0 (exact). In 1.13.0 the Expressive `StyleVariant` exists only on the icon, filled, elevated and outlined button themes, so `buildTheme` sets it there (no app-wide switch yet); `Springs` are exposed as a `ThemeExtension`; Tonal Spot `fromSeed`; Roboto and Material Symbols Rounded subsets (172 KB total) built by pinned, byte-reproducible scripts (fonttools 4.69.1, source SHA-256). `AdaptiveScaffold` keeps its body at a stable tree position across size classes; size classes use exclusive bounds (fractional widths). Hand-copied shape and state-layer tokens were removed (§3.6 rule 4). Informative cross-check: dark schemes match Rust on all 31 roles; light `on_*_container` differs (Flutter tone 30 vs Rust `material-colors` tone 10) — the owner decides at P7 (O-12) which wins; coordinator leans Flutter. Review (Claude Sonnet 5.5 high): 3 important + 6 nits fixed. WP4.9 drafted and merged: `docs/UX_SPEC.md` with decisions UX-D1…UX-D42+ made by the coordinator's delegate overnight, all **pending owner approval at G2**; review (Claude Sonnet 5.5 high) 9 important + nits fixed (Bit-perfect label only for Perfect, crossfade choices {Off,2…12}, Ctrl+Space, one back rule, ZIP kind check before Replace, dialogs/sheets instead of menus for O3/O4). §3.6 size-class table updated for UX-D2 (extended rail on Large). The spec's §15 gaps (GAP-Q1 query filters, GAP-C1 diacritic search, GAP-E3 clear without stopping, GAP-E4 undo journal, GAP-E8/E9, GAP-B1…B5 bridge) must be scheduled into P5 by the coordinator; the UX-D24 decision closes the WP2.4 graphic-EQ question (no graphic EQ in 2.0.0). |
| 2026-12-13 | WP4.1 merged (ticked): `crates/azurose-bridge` (frb 2.13.0, generated Dart in `app/lib/src/rust/`, freshness check `tools/ci/check_frb_codegen.sh` in CI). `events()` uses `Engine::attach()`: the first stream item is the snapshot, then only `seq > snapshot.seq`; a resync is its own item with a fresh snapshot; a newer `events()` call retires the old stream. Events are flat per-domain DTOs (`api/event/*.rs`), parameterised commands are typed functions (no `freezed`/`build_runner`, §3.8). Coordinator-authorised **additive** engine API (owner to review): `Engine::tracks_by_keys`/`album_tracks` (in-memory feed instead of re-reading `library.json`, 34–45 ms per play at 20k tracks), `Engine::settings()` actor query (bridge holds no settings cache), `apply_updated_settings` keeps `extra`, and `Snapshot` gains devices, `DirectStatus`, `StreamInfo`, system dark flag, tray, accent and power tier (late attach is complete). Bridge pages capped at 500 rows, cover-path lists at 256 (else `covers_all`). Reviews (Claude Sonnet 5.5 high): first pass 1 blocker + 6 important + 7 nits, re-review 2 important + 3 nits, all fixed; WP4.1 finished on HwLaptop after the machine move. Known flaky test carried: `azurose-engine` `attach::a_lagging_subscriber_gets_a_resync_signal_and_attach_recovers` (rare `ShutdownComplete` timeout). |
| 2026-12-13 | **G2 passed** (owner): UX spec approved as written; Q-D3 keep splitting; Linux PSS ceiling < 3 × iced (D-23); CI cold start relaxed (no ceiling). `UX_SPEC.md` status and §13/§14 updated; it is now coordinator-owned. |
| 2026-12-13 | WP4.2 + WP4.3 merged (ticked): Flutter Linux app (projection store on the snapshot-first `events()` stream with seq filtering, gap re-subscribe and in-place resync; go_router shell on `AdaptiveScaffold` with the full-width `bottomBar` player slot; album grid → album page, ▶ plays; two-tier shortcuts per UX_SPEC §9.1; clean exit on SIGTERM and window close after `ShutdownComplete`; `AZUROSE_PERF_LOG` first-frame hook) and the Linux runner pre-init (single instance with forwarded absolute paths, memory limits, GPU env, stored Dark/Light or probe, `LC_NUMERIC=C` before and after GTK). New bridge fn `startup_color_preferences()` (themeSetup 491 → 7 ms). Reviews (Claude Sonnet 5.5 high): 1 blocker + 8 important + 7 nits, then 1 blocker + 4 important + 5 nits, then 6 nits; all fixed (app 66 tests, azurose_ui 25). Deferred to P5: accent from cover and live re-theming, forwarded-file consumer + Raise, Alt+Enter grid traversal, snapshot platform fields in the app model, engine "persist before releasing audio", early-SIGTERM latch (< ~0.5 s). Work moved between machines twice (WIP commits kept in history). |
| 2026-12-13 | WP4.7 + WP4.10 + WP4.6 merged (ticked): `flutter.yml` (`changes`, `structure`, `frb-codegen`, `flutter`, `linux-build`, `perf`); `tools/lint/` (Dart import/naming/size, crate deps via `cargo metadata`, feature READMEs; stale allowlist entries fail); `tools/perf/` (Xvfb measurement, `budgets.json`, `check_budgets.py`). Review (Claude Sonnet 5.5 high): 3 important + 5 nits fixed. At the merge the coordinator fixed both pre-existing Dart findings instead of allowlisting them (renamed `library_playback.dart` and `search_focus.dart` to `*_controller.dart`; the album-card import was already gone), so `dart_allowlist.txt` is empty, and set the D-23 PSS ceilings in `budgets.json` (idle report-only in CI because llvmpipe inflates PSS; playing/fullscreen by hand). Owner's autonomous-run answers recorded as D-24. |
| 2026-12-13 | WP4.5 merged (ticked): Linux-only widget goldens with the real Roboto/Material Symbols subsets (1920×1080 primary + compact/medium/large; O-14 evidence under `test/goldens/scheme_variants/`), in-app `AZUROSE_SHOT` / `AZUROSE_SHOT_STEPS` harness (`app/lib/app/shot/`, `RenderRepaintBoundary.toImage`, orderly engine shutdown, non-zero exit on any failed step, refuses `~/.azurose` in the C++ runner before pre-init with a component-wise resolver), `tools/shot/` (headless wrapper, private session env, four-case launch matrix), `linux-measure.sh --headless`, CI silent smoke in `flutter.yml`. Runner: opens maximized, work-area size without a WM (D-25). Fonts: the bundle ships `data/fontconfig/azurose-fonts.conf` (system config + reject non-scalable fonts; set via `FONTCONFIG_FILE` unless the user set one) because fontconfig picked bitmap PCF fonts that Skia paints blank (Thai, Devanagari, Ethiopic); 12 scripts render. Album detail Play is a `FilledButton.icon` (the `IconButton.filled` glyph took the AppBar action colour). Reviews (Claude Sonnet 5.5 high, 4 rounds): 10 important + nits, then 1 blocker (portal processes leaking into the owner's session) + 3 important, then 3 important, then 1 important + 4 nits, all fixed (last round by the coordinator). Coordinator decisions: O-14 Tonal Spot, O-06 GTK runner calls, O-08 moved to WP5.1. **P4 exit on a copy of the owner's library (D-24):** album grid, album page, play/pause/seek/next (MPRIS) all work; idle PSS 228 MB on the Wayland GPU session (ceiling 270), 237 MB playing FLAC (ceiling 327), CPU idle ~0 % / playing 0.98 %; cold start 187–245 ms headless on the GPU (budget 639 ms); SIGTERM exits in 0.3 s with the session saved. Fullscreen PSS is measured when WP5.3 lands. |
| 2026-12-13 | **P4 closed**: `phase/p4` merged into `dev` (`4042a88`) after green Rust and Flutter CI (the goldens are deterministic on ubuntu); P4 branches deleted. **P5 started**: `phase/p5` from `dev`. Planning added WP5.16 (UX_SPEC §15 gaps as ordered sub-WPs a–d), WP5.17 (Vietnamese UI, D-24, plus CJK font preference), the P4 carry-over list and the execution order. WP5.16a started early from `bd5873e` (crates only). |

---
| 2026-12-13 | **WP5.16a merged** into `phase/p5` (`fba27fe`): `ClearQueue(Upcoming)`, single-slot undo journal (`Command::Undo{token}`, `UndoAvailable` / `UndoExpired`; remove / clear / move in queue, delete custom or smart playlist; 8 s), cross-section queue moves, key-based album queue calls in the bridge, session persisted before the audio release, early-SIGTERM latch, `EngineStopped` terminal bridge item. Rule refined by the coordinator: an Undo is valid only while the current queue **entry** (row) is unchanged; repeat-one replay, retries, resume and session-restored Play keep it, and the queue itself decides entry moves. The playing source row dragged into "Play next" re-anchors the user section (played user items above it stay played; coordinator chose this over dropping them). Reviews (Claude Sonnet 5.5 high, 5 rounds): 2 blockers + 4 important, then 1 blocker + 4 important, then 1 blocker + 2 important, then 1 blocker + 4 important, then 2 doc nits (fixed by the coordinator). **First D-26 escalation:** round 5 was implemented by Claude Opus 5.5 medium after four DeepSeek rounds kept missing current-entry paths. 880 Rust tests (976 with all features), 117 Flutter tests on the merged tree. |
| 2026-12-14 | **WP5.0 merged** into `phase/p5` (ticked): shared composite widgets in `packages/azurose_ui` (`CoverImage` with `cacheWidth`, `AlbumCard`, `TrackRow`, `NowPlayingSurface`, `ActionMenuButton` on official `material_ui` components) and the `app/lib/core/actions/` catalogue (`TrackActions`, `AlbumActions`, `ArtistActions`, `PlaylistActions`, `QueueActions`, `SelectionActions`, `ActionSnackBarService`/`Host`, `UndoCoordinator` binding `UndoAvailable`/`UndoExpired` tokens); library/player/shell adopted the composites; goldens added and updated. Reviews: round 1 (Claude Sonnet 5.5 high) fixed in `40b85e8`, merged WP5.16a + Undo wiring (`fc571dd`); round 2 (Gemini 4 Hydrogen high) 1 blocker (Undo snackbar shown before `UndoAvailable` token) + 3 important (`_paused` latch split, `DismissDirection.none`, empty menu guard) + 4 nits, fixed in `d1e8361`; round 3 (Gemini 4 Hydrogen high) 0 blockers, 0 important, 1 nit (`!alt` guard on `AlbumCard` `Enter` fallback, fixed by coordinator at merge). |
| 2026-12-14 | **WP5.16b merged** into `phase/p5` (`2e5099e`, ticked): closes GAP-Q1 (`AlbumFilter`, `ArtistFilter`, `TrackFilter`, chip filters, `TrackSummary.year`/`added_at`), GAP-C1 (NFKC width + case + Latin/Vietnamese diacritics `đ/Đ → d` + hiragana⇄katakana search/sort folding per 2026-12-13 owner decision; multilingual 20k-track index 2.0 MiB / 23 ms, search 0.1–4 ms vs 50 ms budget), GAP-E7 (`Library::ScanReplayGainAlbum`), and GAP-B1 remainder (`play_scope`/`insert_play_next_scope`/`add_scope_to_queue` with optional `LibrarySort` natural order, `TrackScope::Albums { sort, filter }` and `TrackScope::AlbumKeys`). Coordinator decisions: artist identity (`artist_key`/`group_artists`) stays 1.0 `to_lowercase` so persisted artist pictures never orphan; sort order uses the fold; liked source title `"Favorites"`, `Albums`/`AlbumKeys` source title `"Albums"`; track "Recently added" uses the album's `added_at`. Pre-existing `end_to_end` flake fixed. Reviews: round 1 (Claude Sonnet 5.5 high) 1 blocker + 2 important + 5 nits + flake, fixed in `1f21b91`; round 2 (Gemini 4 Hydrogen high) 0 blockers, 1 important (`TrackScope::Albums` unknown `filter.artist` fallback) + 2 nits (`end_to_end.rs` snapshot poll, `FakeBridge` natural sort / negative `start`), all fixed by coordinator at merge. |
| 2026-12-14 | **WP5.16c merged** into `phase/p5` (ticked): closes GAP-B2 (`search_online_lyrics`, `apply_lyrics` with explicit `LyricsSaveTarget::{Sidecar, Cache}` and local-file sidecar guard + cache-first reload, `search_online_album_covers`, `SetAlbumCoverFromUrls` with `(name, artist)` `resolve_library_key`), GAP-B3 (artist pictures `change`/`reset`/`refresh`/`refresh_all` + `artist_picture` query + `ArtistPictureChanged` event on 1.0 `to_lowercase` keys), and GAP-B4 (`preview_playlist_link_import` + `CreatePlaylistFromLinkImport`). Reviews (Gemini 4 Hydrogen high): round 1 0 blockers + 3 important (duplicate-title album cover key, sidecar path guard, cache-first lyrics reload), fixed in `3f24d45`; round 2 1 one-token `#[cfg(feature = "ytm")]` compile fix (`doc: Some(doc)` at `lyrics.rs:192`), fixed by coordinator at merge and verified with `--all-features`. |
| 2026-12-14 | **WP5.1 merged** into `phase/p5` (`0e99607`, ticked): unified IA shell (`AppShell`), adaptive navigation (extended 256 dp rail with temporary auto-collapse when pane opens), supporting-pane host ("Up next \| Lyrics", inline ≥920 dp, modal overlay 840–919 dp scoped to content area, hidden <840 dp), borderless GTK title bar (`my_application.cc`, O-06, wide search field §2.5), desktop player bar (1440 dp max inner row for D-25 1920×1080, output/bit-perfect chip, `track_cover_path` + `CurrentCoverController`), compact mini player, live cover accent & re-theming (`AppThemeController`, Tonal Spot), full snapshot platform fields, `RepaintBoundary` on tick progress. **O-08 decided (coordinator, D-24): Skia/GL default** (−12.2 MB PSS / −7.8%, 142.6 MB idle PSS / 211 ms cold start headless GPU; `FLUTTER_ENGINE_SWITCHES` override kept; 4/4 `launch-matrix.sh` pass). Reviews (Gemini 4 Hydrogen high): round 1 0 blockers + 7 important + 6 nits, fixed in `17a530d`; round 2 0 blockers + 3 important (`Esc` yielding to `PopupRoute`/`Drawer`, title-bar search tap refocus, `FocusNode.enclosingScope` guard) + 1 nit (`AppShell` initial settings generation seed), all fixed by coordinator at merge. 201 app tests + 60 `azurose_ui` tests + 16 bridge tests green. |
| 2026-12-14 | **WP5.16d merged** into `phase/p5` (`bff9e09`, ticked — **all of WP5.16 a–d complete**): closes GAP-E6 (47 stable `NoticeCode` variants + `params` + `text` fallback across engine, bridge, Dart, CLI), GAP-E8 (`BitPerfectReason` across `azurose-core`, `azurose-audio-linux`, `azurose-audio-mpv`, engine, bridge, Dart), GAP-E9 (`Audio::OutputDeviceLost` coded event + `ProjectionState.outputDeviceLost` auto-clear on output switch or device return), GAP-B5 (`inspect_backup_zip` → `ZipArchiveSummary`), and GAP-U1 (`ui.*` UI-state entries in `Settings.extra`, prefix-validated and device-local in backups). Review (Gemini 4 Hydrogen high): 0 blockers, 4 important (clearing `outputDeviceLost` in `ProjectionController`, consistent `matched`/`unmatched` params on `PlaylistImported`, `error` param on `ListensImportFailed`, coding 4 remaining error notices) + doc nits, all fixed by coordinator at merge. All 45 Rust test suites, `--all-features` clippy, FRB, lints, and 205 Flutter tests green. |
| 2026-12-14 | **WP5.2 merged** into `phase/p5` (`1f22265`, ticked): Library Albums · Artists · Tracks tabs (filter, sort, grid/list), album and artist detail views, desktop multi-select with a contextual action bar, empty and scan-in-progress states (scan banner expiry owned by the projection store). Reviews (Gemini 4 Hydrogen high): round 1 9 findings, fixed in `f55af37`; round 2 2 important (stale artist-row key-handler context, artist-detail retry awaits) + 1 size nit, fixed by the coordinator at merge; `ProjectionStatus`/`ProjectionState` moved to `projection_state.dart` to keep `projection.dart` under the 500-line hard limit. Verified on the merged tree: `flutter analyze` clean, 245 Flutter tests, import and README lints 0 violations. Lead failover: the Gemini lead hit its Antigravity quota mid-merge; the Opus lead took over and pushed. |
| 2026-12-14 | **WP5.13 merged** into `phase/p5` (ticked): `features/onboarding` (`/welcome` outside the shell with a router gate driven only by projection state: ready ∧ `library_folder_count == 0` ∧ no tracks ∧ no scan ∧ not skipped; skip in `ui.onboarding_skipped`), additive `library_folder_count` on `LibraryMeta`/`Library::Changed`, bridge `pick_music_folders` (portal, typed `FolderPickError`; new appended bridge code `FolderPickerUnavailable` only for a missing portal) and `scan_folders` (persists folders, queues the scan while one runs), scan banner moved to `app/shell` with a localized phase, Library empty/error states (Add music, Try again + Copy details via `formatBridgeError`), one-time restored-from-backup dialog. Reviews (Claude Sonnet 5.5 high, Antigravity out of quota): round 1 5 important + 3 nits; round 2 1 important (picker failures misclassified by message text) + 2 nits; fixed in `1de3d79` and checked by the coordinator. Copy decisions by the coordinator (owner may revise): Settings stays behind the gate on first run; FilledButton "Try again" + "Copy details"; shorter `libraryLoadErrorBody`. Verified on the merged tree: 932 Rust tests, 281 Flutter tests, analyze, import/crate/README lints, FRB up to date. |
| 2026-12-14 | **WP5.12 merged** into `phase/p5` (ticked): `features/search` with grouped type-ahead results (200 ms debounce, stale-answer drop, Enter on a pending query searches now and activates only the matching answer), type chips, Show all, the §8 states (previous results kept under a failure banner; only the field's Enter is inert then), recent searches in `ui.search.recents` (recorded on activation), keyboard per §9.3 with an IME composing guard and two-press Esc (clear, then leave), tap = play on Compact and touch Medium, select-then-play on Expanded. Additive engine `artist_key: Option<String>` on `TrackSummary`/`AlbumSummary` (`single_artist_key`, kept only when an artist page exists) replaces Dart-side key derivation in search. Reviews (Claude Sonnet 5.5 high): round 1 1 blocker (Enter on stale results) + 5 important + 5 nits; round 2 3 important + 5 nits; fixed in `607c065`, checked by the coordinator. UX choices made by the coordinator (owner may revise): recents on activation, two-press Esc, tap rules above. Verified on the merged tree: 934 Rust tests, clippy, 319 Flutter tests, analyze, lints, FRB up to date. |
| 2026-12-14 | **WP5.4 merged** into `phase/p5` (ticked): `features/player` supporting pane with Up next (two-section queue: "Play next" above "Next from <source> · k of n", drag/drop with a drop-target resolver, multi-select, row menu, keyboard Delete/Alt+↑/↓ scoped to the focused row and never while its menu is open, save queue as playlist, clear upcoming) and Lyrics (synced view with active-line follow and a bounded mid-song scroll estimate, plain lyrics). Engine: authoritative queue source summary (a known source with no title clears it) and `upcoming_source_start` = 0 while nothing plays. Reviews (Claude Sonnet 5.5 high): three rounds; the menu-Delete finding was still open after two implementer rounds, so per D-26 Opus 5.5 medium fixed round 3 (`3028b58`, `5bc9dfc`, `a52eb9f`), checked by the coordinator. Verified on the merged tree (identical to `a52eb9f`): 936 Rust tests, clippy, 360 Flutter tests, analyze, lints, FRB up to date. |
| 2026-12-14 | **WP5.5 merged** into `phase/p5` (ticked): `features/settings` (all sections per UX_SPEC, settings search, PEQ editor with Rust-sampled response curve, live debounced apply, saved profiles/presets/import). Engine: `ListensCount` query (parked until the listen history loads), `PeqCurve { points, effective_preamp }`. Settings "Add folders" uses the shared `Bridge.scanFolders` from WP5.13. The PEQ editor stays enabled on direct output (coordinator decision); it follows an external change of the live profile (backup import) by comparing with the profile last read from the engine, never the last one sent. Reviews (Claude Sonnet 5.5 high): three rounds; findings still open after two implementer rounds, so per D-26 Opus 5.5 medium fixed round 3 (`bfe13bd`), checked by the coordinator. The coordinator also fixed a race in the WP5.16b test `album_scoped_scan_tags_only_that_album_with_the_usual_events` (the scan's own completion notice follows `ScanFinished`). Verified on the merged tree: 938 Rust tests, clippy, 403 Flutter tests, analyze, lints, FRB up to date. Open owner question: allow a `*_state.dart` suffix for pure state/helpers in `application/` (§3.8 rule 4; `peq_controller.dart` is 385 lines, over the 300-line soft limit). |
| 2026-12-14 | **D-27 (owner): order changed** to P5 → P6 → P10 (YTM) → P7 (2.0.0 with YTM) → P9 (iOS) → P8 (Windows, last). Status board note, ordering logic, WP7.2, WP10.2 (Linux + Android), new WP8.7 (YTM on Windows) and the timeline updated. |
| 2026-12-14 | **D-28 (owner):** WP6.4 push model confirmed; `_state.dart` suffix allowed in `application/` (§3.8 rule 4 and `check_dart_imports.dart` updated); PEQ editor disabled under bit-perfect output (follow-up WP5.5b after WP5.8 merges, since both touch `features/settings`); spec chip for local files (added to WP5.3's next fix round, additive playback-snapshot fields). |
| 2026-12-14 | **D-29 (owner):** P10 (YTM) starts right after P5, in parallel with the rest of P6 (Android YTM after WP6.5). |
| 2026-12-14 | **WP5.8 merged** into `phase/p5` (ticked): Linux desktop integration wiring — borderless title-bar close routed through `handleRequestAppExit` (close-to-tray, first-close prompt with single-flight guard, concurrent quit dismissal, fresh settings re-read on Remember, orderly engine shutdown + session/queue save), GTK runner window hide/show/minimise visibility sync, portal file/folder pickers (`crates/azurose-bridge/src/api/pickers.rs`) with graceful fallback + error snackbars, condvar-backed single-instance launch forwarding (`OpenUris` + `Raise`), power-tier animation disable override (`AnimationsAwarePageTransitionsBuilder`, zero-duration close prompt, `snapshotProvider.select` at app root), and `docs/Architect.md` sync. Reviews: round 1 (Claude Sonnet 5.5 high) 1 blocker (title-bar Close bypassing cancelable exit) + 6 important + 6 nits, fixed in `46e8411`/`ed3da33`; round 2 (Gemini 4 Hydrogen high fallback while Claude was rate-limited) MERGEABLE with no findings. Verified on the merged tree: workspace `cargo test`, `clippy -D warnings`, `flutter analyze`, 425 Flutter tests, Dart/Rust/README lints, FRB up to date. Open owner question: separate mini-player window WP before P7 (`ToggleMiniPlayer` currently falls back to raising the main window). |
| 2026-12-14 | **WP5.3 merged** into `phase/p5` (ticked): fullscreen player and synced lyrics — wide content-area layer (UX-D7, `FullPlayerLayer` + `fullPlayerProvider`) and Compact/Medium `/player` route (UX-D21, four tabs), tonal cover-seeded surfaces with no blur (`MaterialShapes` cover clip), click-to-seek synced lyrics, single `AppSnackBarHost` above the `Navigator`, player-bar output chip → Settings audio group, and **D-28 local-file spec chip** (additive `codec`/`sample_rate`/`bits_per_sample`/`bitrate_kbps` on engine playback `TrackRef`, normalized via `Track::short_codec()` with `"AUDIO"` filtered out). Fullscreen headless PSS 178.2 MB (well under D-23 ceiling 441 MB). Reviews: round 1 & 2 (Claude Sonnet 5.5 high) fixed in `6dcd85c` and `ad44a06`; round 3 (Gemini 4 Hydrogen high fallback) verified all round-2 findings fixed with 0 blockers, 1 one-line important (`Track::short_codec()` in `types.rs`) + 3 nits (`ref.mounted`, `README.md`), fixed by the coordinator at merge (`cff9a3d`) with unit tests. Verified on the merged tree: workspace `cargo test`, `clippy -D warnings`, `flutter analyze`, `flutter test`, Dart/Rust/README lints, FRB up to date. Carried to WP5.6: heart/+playlist/⋮ Go-to keys and O4 audio panel. |
| 2026-12-14 | **WP5.5b merged** into `phase/p5` (D-28 follow-up): PEQ editor disabled under bit-perfect/direct output with official `Card`+`ListTile` notice (`settingsPeqDirectOutputNotice/Hint`), controller write guards + pending/in-flight apply cancellation, and pure state/helpers split into `features/settings/application/peq_state.dart`. Review round 1 (Gemini 4 Hydrogen high): 0 blockers, 2 important (resync `draft`/`curve` from engine when direct output cancels a pending apply; unfocus + revert uncommitted text in focused band `TextField`s on disable) + 2 nits (`snapshotProvider.select(directOutputActive)` in `equalizer_section.dart`, early `_directActive` guard in `resetDraft`), all fixed by the coordinator at merge with 2 regression tests (480 Flutter tests, `flutter analyze`, Dart/README lints clean). |
| 2026-12-14 | **WP5.7 merged** into `phase/p5` (ticked): `features/stats` (Stats overview with Lifetime/Month/Year/4-week periods, custom-painted bar charts with no chart packages, Top lists, Rankings, Listener persona, History with all-time per-source removal + import/export dialogs, and full Recap story/slides with keyboard & scrollable tap zones, goldens + `AZUROSE_SHOT` steps, `api/stats.rs` bridge + FRB). Reviews: round 1 (Claude Sonnet 5.5 high) 3 blockers + 7 important + nits, fixed in `234e276a`; round 2 (Gemini 4 Hydrogen high fallback) 0 blockers + 3 important (`_onRecapReady` failure guard with existing summary, scrollable tap zones, no period-count fallback in all-time source delete) + 3 nits, fixed in `2fc8bbb8` via D-26 escalation to Gemini 4 Neon medium (while Muse Ember endpoint was briefly unavailable and Claude hit its 5h limit); round 3 (Gemini 4 Hydrogen high) MERGEABLE with no findings. Verified on the merged tree: workspace `cargo test`, `clippy -D warnings`, `flutter analyze`, 524 Flutter tests, Dart/Rust/README lints, FRB up to date. |
| 2026-12-14 | **WP5.10 merged** into `phase/p5` (ticked): Linux packaging adapted to the Flutter bundle layout (`/usr/lib/azurose/{azurose,lib/,data/}` keeping `data/fontconfig/azurose-fonts.conf`, plus `/usr/bin/azurose -> ../lib/azurose/azurose`), GTK3 runtime deps across `.deb` (`libgtk-3-0t64 \| libgtk-3-0`), `.rpm` and `.pkg.tar.zst` (`gtk3`), `SHA256SUMS.txt`, atomic staging swap in `install.sh`, `StartupWMClass=dev.okarin.azurose`, rootless `packaging/linux/verify-packaging.sh` + `package-layout.py` (26 checks), and docs sync (`docs/Architect.md`, `docs/DEVELOPMENT.md`, `Guideline.md`, `README.md`, `packaging/linux/README.md`). Reviews: round 1 (Claude Sonnet 5.5 high, verified in Debian/Fedora Docker) 0 blockers + 1 important (`package-deb.sh` scanning `lib/*.so` for `GLIBC_*`) + 8 nits, fixed in `f4df6c84`; round 2 (Gemini 4 Hydrogen high) 0 blockers + 2 important (`pipefail`+`grep -q` `SIGPIPE` on large `objdump -T`, portable RPM owning shared `/usr/bin` & `/usr/lib`) + 1 nit, all fixed by the coordinator at merge with 2,500-line `SIGPIPE` and RPM dir-ownership regression checks in `verify-packaging.sh`. |
| 2026-12-14 | **WP5.6 merged** into `phase/p5` (ticked): Overlays — O9 missing-tracks banner & Review dialog (GAP-E5, `prune_missing`), O5 cover/artist/lyric pickers (`pick_cover_image` portal + typed-path fallback, `SetAlbumCoverFromFile`, `ResetAlbumCover`), O6 lyrics batch dialog & progress banner, new `features/tag_editor` (`Tags::Saved` monotonic `tagSavedSeq` guard, `PopScope` discard confirm, only changed numeric fields written), S7 smart-playlist modal + S5 playlists list (Undo-only delete via `PlaylistActions.menu`, O3 add-to-playlist picker), O10 shortcuts sheet, O4 `AudioPanel` (BitPerfect verdict + reasons, crossfade disabled under direct output, wired from player-bar `OutputChip`), and full-player header actions (heart/+playlist/⋮ with additive validated `album_key`/`artist_key` on playback `TrackRef`, `HashMap`-indexed `queue_page`). Reviews (Gemini 4 Hydrogen high): round 1 4 blockers + 13 important + 5 nits, fixed in `3ff08140`; round 2 0 blockers + 4 important (seeded unchanged numeric tag fields, `AudioPanel` verdict/reasons + `refreshDevices` error via `actionSnackBarProvider`, post-await `ref` guards in `playlists_page.dart`) + 3 nits, all fixed by the coordinator at merge with 2 regression tests. Verified on the merged tree: workspace `cargo test`, `clippy -D warnings`, `flutter analyze`, 545 Flutter tests, Dart/Rust/README lints, FRB 2.13.0 up to date. |
| 2026-12-14 | **WP5.14 merged** into `phase/p5` (ticked): desktop drag and drop — `CatalogueDrag` (single track, multi-selection, single/multi-album `albumKeys`), `CatalogueDragSource` (desktop-gated via `capabilitiesProvider.isDesktop`), `CatalogueDropTarget`, drag sources on `AlbumEntry` and `AlbumTrackRow` (`AlbumTrackListSection` multi-select), drop targets on `PlaylistsPage` (Favorites filters already-liked keys; custom playlists add + refresh; smart playlists reject) and `UpNextTab`/`QueueEntriesView` (Play next header maps to `pane.playNextStart`, source-playing prefix shift matches Rust `drop_played_user_items()`, internal `ReorderableListView` reorder intact). Reviews (Gemini 4 Hydrogen high): round 1 1 blocker (`playNextStart` & `drop_played_user_items()` offset) + 4 important + 3 nits, fixed in `d1de97ff`; round 2 MERGEABLE with no findings. Verified on the merged tree: `flutter analyze`, 578 Flutter tests, Dart/README lints clean (all touched files ≤ 300 lines). Follow-up after WP5.9 merges: 3-line `AlbumGridSection` multi-album drag pass-through; spring-loaded Playlists rail item deferred to WP5.15. |
| 2026-12-14 | **WP5.9 merged** into `phase/p5` (ticked): keyboard shortcut parity — `CharacterActivator('?')` shortcuts sheet, transport extras (`Ctrl+ArrowUp/Down`, `M`, `S`, `R`, `Ctrl+Shift+M`, etc.), `Alt+1..3` library tab switching via `libraryTabProvider` (strict `/library` route guard), `CatalogueKeyShortcuts` (`Ctrl+L/P/E`, `Alt+Enter`, `Ctrl+Enter`, `Shift+Enter`, `Shift+Delete`) across `TracksSection`, `AlbumGridSection`, `AlbumTrackRow`, `ArtistDetailSection`, `ArtistTrackRow`, `SearchTrackTile`, grid traversal, and modal/text-field `focus_guards.dart` in `core/actions/`. Reviews (Gemini 4 Hydrogen high): round 1 1 blocker (`CharacterActivator('?')`) + 3 important + 1 nit, fixed in `2db112bb`; round 2 MERGEABLE with 2 nits (`TracksSection` single-row menu target vs multi-select shortcuts; `ArtistTrackRow` redundant `onToggleFavorite`), fixed by the coordinator at merge alongside post-parallel WP5.14/WP5.9 glue (`AlbumGridSection` multi-album `dragAlbumKeys`/`dragCount` and `AlbumTrackRow` `CatalogueKeyShortcuts`). Verified on the merged tree: `flutter analyze`, 598 `app` + 60 `azurose_ui` tests, Dart/Rust/README lints clean. |
| 2026-12-14 | **WP5.17 merged** into `phase/p5` (ticked): Vietnamese UI & CJK fontconfig (`3d132490`) — full 795-message `app_vi.arb` + `arb_coverage_test.dart`, `AppLanguageController` (`ui.locale` via `setUiState`, live `MaterialApp.router` locale, Settings → Appearance `SegmentedButton`, searchable in en/vi), 3 Vietnamese wide goldens (`app/test/goldens/vi/`), Japanese-first `app/linux/azurose-fonts.conf` (headless A/B PSS delta +2.2 MB median, within ±5 MB noise; cold start unchanged), docs sync (`Architect.md`, `DEVELOPMENT.md`), and Vietnamese glossary added to `UX_SPEC.md` §10.3. Review r1 (Gemini 4 Hydrogen high): MERGEABLE with 1 important (`AppLanguageController.select()` `_writeGeneration`/`_confirmed` race-safe rollback) + 2 nits (skip redundant startup `uiState()` read on initial snapshot; rollback/race unit tests), all fixed by the coordinator at merge. Verified on the merged tree: `flutter gen-l10n`, `flutter analyze`, full `app` test suite, Dart/README lints clean. |
| 2026-12-14 | **WP5.11 merged** into `phase/p5` (ticked): Appendix B Linux parity audit (`9e60e67d`) — removed the `libraryArtistKey` Dart mirror carry-over across all 4 library surfaces in favour of the engine `artist_key` DTO, added 18 parity regression tests in `app/test/parity/`, and filled the Appendix B Linux column. Audit surfaced a real P5 parity gap: S6 `PlaylistDetailPage` is still a `PlaceholderBody`, plus 4 unexposed playlist bridge calls (`set/remove_playlist_cover`, `export_playlist_m3u8/zip`) and Playlists header import / GAP-B4 link-import UI → spawned **WP5.18** to close rows 10/12/28/34/35 before P5 exit. Review r1 (Gemini 4 Hydrogen high): 1 one-line important (`album_detail_header_section.dart:72` `summary != null ? summary.artistKey : first.artistKey` so collaboration albums don't fall back to the first track's solo artist) + 1 nit (header + `TracksSection` tests in `artist_key_test.dart`), both fixed by the coordinator at merge. Verified on the merged tree: `flutter analyze`, full `app` test suite, Dart/README lints clean. |
| 2026-12-14 | **WP5.15b merged** into `phase/p5` (UX T3a/T3b/T3c polish, `ef6a86b1`): added heart & `(+pl)` buttons to `DesktopPlayerBar` (overflow-free across 840–1920 dp; volume slider breakpoint adjusted 1100→1200 dp; `AzuroseIcons.playlistPlay` used until `playlist_add` is added to the symbol subset), global `Ctrl+P`/`Ctrl+L`/`Ctrl+E` current-track fallback (focused catalogue items keep precedence), hover `(+)` on `TracksSection` rows, un-gapped `SelectionActions` (`addToFavorites`/`addToPlaylist`/`editTags`) + `QueueActions.addToPlaylist`, added explicit "Add to playlist…" button to `SelectionBar`, and regenerated affected player-bar goldens. Review r1 (Gemini 4 Hydrogen high): 0 blockers, 1 important (`QueueRowTile` `Ctrl+P` `CatalogueKeyShortcuts` wrap so focused queue rows don't bubble to the current track) + 1 nit (1100/1200 dp & `current: null` disabled tests), both fixed by the coordinator at merge. Verified: `flutter analyze`, `up_next_tab_test` + `player_bar_test` (51/51), Dart/README lints clean. |
| 2026-12-14 | **WP5.18 merged** into `phase/p5` (ticked; closed Appendix B rows 10/12/23/28/34/35): full S6 Playlist Detail (Favorites with `SetLikedOrder` + unlike, Custom with drag/`Alt+↑↓` reorder, `Delete` row remove + Undo, `F2` rename, cover change/remove, M3U8/ZIP export via `pick_playlist_export_file(is_zip)`, `Ctrl+E` edit tags; Smart read-only + Edit rules; wide master-detail defaulting to Favorites; loading/empty/not-found/error states), 7 new Rust bridge calls (`set/remove_playlist_cover`, `export_playlist_m3u8/zip`, `set_playlist_order`, `set_liked_order`, `pick_playlist_export_file`) + FRB 2.13.0 regen, S5 header import menu + GAP-B4 Spotify/YTM link import dialog, S5 row `CatalogueKeyShortcuts` (`Enter` Play, `Alt+Enter` Open, `Shift+F10` menu, `F2`, `Delete`, `Ctrl+Enter`, `Shift+Enter`, `Ctrl+E`), and 37 ARB keys in both `en` and `vi`. Reviews (Gemini 4 Hydrogen high): round 1 5 important + 3 nits fixed in `0dc07c75`; round 2 1 important (sanitize `suggestedName` + `.m3u8`/`.zip` extension before portal picker while keeping portal `dest` unchanged) + 2 nits (`playlistLinkImportFailed` on `!created`; plain `Enter` plays focused S5 rows), all fixed by the coordinator at merge. Verified on the merged tree: workspace `cargo test`, `clippy -D warnings`, `check_frb_codegen.sh`, `flutter analyze`, full `app` test suite, Dart/Rust/README lints clean. |
| 2026-12-14 | **WP5.15 merged & P5 closed** (`phase/p5` → `dev`, awaiting dogfood per D-24): UX acceptance (`app/test/ux_acceptance/ux_metrics_test.dart`, 13/13 passed, 0 skipped; all 11/11 §3.7 tasks pass on Expanded 1920×1080, recorded in `UX_SPEC.md` §5.1; T7 non-tautological real keyboard/menu verification across all 6 catalogue surfaces + detail/player; coordinator wired `queue.goToAlbum`/`queue.goToArtist` in `queue_row_tile.dart` for 53/53 entry coverage and scoped `playlist_management_test.dart`). §7 release build (headless GPU, Skia/GL, 983 tracks): cold start 432.5 ms (≤639), idle PSS 221.2 MB (<270), playing FLAC PSS 237.0 MB (<327), fullscreen PSS 178.2 MB (<441), idle CPU 0.00%, bundle 45.95 MiB. Review r2 (Gemini 4 Hydrogen high): MERGEABLE with no findings. Appendix B Linux column 100% complete (only S12 mini-player window remains an open owner question). Next: start **P10 (YouTube Music, Linux first, D-29)** on `phase/p10` and merge `dev` → `phase/p6` for **WP6.5** mobile UI in parallel. |
| 2026-12-14 | **WP5.19 merged** into `dev` (`1e13760a`): desktop UI polish — fixed compact left rail without Search, `AzuroseLogo` title bar, zero-overlap tabs, skeleton loaders, balanced 3-column player bar, 1-block fullscreen player, Material Symbols `FILL` axis. |
| 2026-12-18 | **D-30 recorded** (owner): legacy desktop (iced 1.0.0) sub-screen alignment + S12 mini-player window (`WP5.20`) on WP5.19 rail & §3.6 M3 Expressive; Compose 1.0.1 mobile UI (`WP6.5`) + `WP6.7`/`WP6.8`; dedicated mobile-style **YT Music** destination on both Desktop & Mobile (overriding O-17), pure-Rust `ytm/` (`WP10.1` analysis skipped), full P10 audio/radio/lyrics/sync + `WP10.4` Music Video on Linux & Android; delegate lightweight/modular work to `opencode-go/deepseek-v4.1-flash` (`max`), cross-review with 1× Gemini 4 Hydrogen (high). |
| 2026-12-18 | **WP5.20a + WP5.20b merged** into `dev`: desktop sub-screens aligned closer to iced 1.0.0 (`album_grid_metrics.dart`, Library/Album/Artist hero headers, Playlists 2×2 mosaic hero & 320 dp master pane, Stats/Recap ranked-row layout, Settings 880 dp wide card layout; reviewed by Gemini 4 Hydrogen high, 0 blockers / 0 important / 4 nits fixed) and desktop Mini-player window (`Ctrl+M` / S12: GTK `enterMiniMode`/`exitMiniMode` with workarea clamping & Wayland-safe position reporting, `TitleBar` button + desktop-only overflow menu entry, `MiniPlayerModeController` with `ui.mini_x`/`ui.mini_y` persistence and in-flight/shutdown latch, `DesktopMiniPlayerSurface`, route & shortcut guards, `about_shortcuts_controller.dart` `Ctrl+M` row, `Architect.md` §2 sync; reviewed 2 rounds by Gemini 4 Hydrogen high, all findings fixed; Flutter tests, goldens, lints and `flutter build linux --release` green). |
| 2026-12-19 | **D-31 recorded** (owner): switched cross-reviewer to **1× Gemini Helium (high)** with multi-provider juggling (`antigravity_family` ↔ `antigravity` ↔ `opencode`, Claude fallback only if all Gemini quota exhausted), 15-min watcher active; overnight run covers P6 + P10 (`WP10.2c` + `WP10.4`) → `dev` → P9 (iOS CI), local-only (no push/P7); YTM `ytm_enabled` default `false`, Library Albums/Artists parsers, Android WebView sign-in, runtime + persisted Auto-play video setting; GAP-E8 uniffi `bit_perfect_reasons` drift & Android `libclang`/`rquickjs` CI wiring approved. **WP6.7** and **WP6.8** (incl. GAP-E8 uniffi fix, R1 + R2 Gemini Helium high reviews) merged into `phase/p6`. |
| 2026-12-19 | **P6 closed & merged into `dev`** (`0207bced`, awaiting real-device DAC & 1.0.1→2.0.0 hardware checks per D-31): **WP6.5** (Compose 1.0.1 compact parity, 5-slot `NavigationBar` with `ytmEnabledProvider` slot-4 swap, `CompactMiniPlayer`, `FullPlayerPage` compact tonal backdrop & scrollable tabs, O4 `AudioPanel` EQ profile & D-28(3) direct-output disable, Android edge-to-edge/predictive-back/`SystemBackScope`/`AzurosePlatformPlugin` permissions & `azurose_platform` pubspec wiring, compact T1–T6 acceptance & Vietnamese 360×800 @ 2× overflow sweep; R1 + R2 Gemini Helium high reviews fixed), **WP6.7** (`verify-upgrade-contract.sh` + V-13 verified + 1.0.1→2.0.0 runbook), and **WP6.8** (USB Direct bit-perfect/DSD/PEQ-bypass/crossfade audit, GAP-E8 uniffi `BitPerfectReasonU` regen, JVM/Rust tests, `docs/ANDROID_DAC_CHECKLIST.md`; R1 + R2 Gemini Helium high reviews fixed). Full P6 gate green: `verify-upgrade-contract.sh` (--self-test + tree), `check_crate_deps.sh`, `check_dart_imports.dart`, `check_feature_readmes.sh`, workspace `cargo test` & `clippy -D warnings`, `flutter analyze`, 778/778 `flutter test`, Gradle JVM tests. Next: merge `dev` → `phase/p10` and complete **WP10.2c** (YTM UI Desktop + Mobile) and **WP10.4** (Music Video). |
| 2026-12-19 | **P10 closed & merged into `dev`** (`91012de1`): **WP10.2a** (pure-Rust `azurose-online::ytm` with QuickJS embedded solver, multi-client Innertube cascade, decipher, video stream resolver; reviewed by Gemini 4 Hydrogen high), **WP10.2b + WP10.2b-ext** (`Engine::ytm_*` queries, Library Albums/Artists parsers with `MPLAUC…`→`UC…` normalization, dedicated `Ytm*` `BridgeErrorCode`s, FRB bindings, Dart projection sync, persisted `ytm_video_autoplay` default `false`, Android `libclang-dev` + Cargokit `BINDGEN_EXTRA_CLANG_ARGS` wired and verified on `arm64-v8a` & `x86_64`; reviewed R1/R2 + ext by Gemini Helium high), **WP10.2c** (dedicated mobile-style **YT Music** destination on Desktop left rail & Mobile bottom bar, Home/Explore/Library 4-section/Search/Collection/Artist views, Settings → Online sources YTM controls searchable in en/vi, Android embedded WebView `YtmSignInActivity` with Android 15 insets + predictive back + cookie hardening, 114 en/vi ARB keys; reviewed R1 + R2 by Gemini Helium high), **WP10.3** (iOS YTM default-off enforced in `azurose-bridge/Cargo.toml`), and **WP10.4** (Music Video: Linux mpv `FlPixelBufferTexture` with direct zero-scratch `rgb0`→RGBA copy and finalize-safe lifetime, Android ExoPlayer `SurfaceProducer` + `MergingMediaSource`, FullPlayer Cover/Video toggle & `ytmSetVideoView` lifecycle with zero idle overhead; reviewed R1 + R2 by Gemini Helium high). Full P10 gate green: `verify-upgrade-contract.sh`, crate/Dart/README/FRB codegen lints, Cargo test/clippy matrix (`--all-features` & `--no-default-features`), `cargo ndk` `arm64-v8a` & `x86_64` clippy `-D warnings`, `flutter analyze`, **840/840 `flutter test`**, `flutter build linux --release`, Android Gradle JVM tests. Next per D-31: start **P9 (iOS CI)** on `phase/p9` while holding **P7 cutover** for owner approval. |
| 2026-12-19 | **P9 closed & merged into `dev`** (`2f7605b8`, awaiting macOS CI IPA build & real iPhone/iPad sideload verification per D-24/D-31): **WP9.1–WP9.3** (Flutter iOS Runner `dev.okarin.azurose` iOS 15+, `Info.plist` audio background + `UIFileSharingEnabled` + `LSSupportsOpeningDocumentsInPlace`, `app/rust_builder/ios/rust_lib_azurose.podspec` Cargokit `-force_load` single binary, `tools/ios/generate-uniffi-bindings.sh`, `.github/workflows/ios.yml` with `rust-ios` + `swift-bindings` + unsigned `ipa` + YTM default-off check, `docs/IOS_SIDELOAD.md`; reviewed R1 by Gemini Helium high), **WP9.4–WP9.6** (`packages/azurose_platform/ios/`: `AzuroseIosBackend.swift` `AVAudioEngine` gapless/equal-power crossfade/32-band `AVAudioUnitEQ`/ReplayGain/sample-accurate reschedule/graph recreation on `mediaServicesWereReset` and never claiming bit-perfect, `IosAudioSession.swift`, `IosNowPlaying.swift` live-state `MPNowPlayingInfoCenter`/`MPRemoteCommandCenter` + retryable metadata/artwork, `IosLibraryRoots.swift` `UIDocumentPicker` security-scoped bookmarks + async restore + `Documents/`, `azurose_platform.podspec` linking `s.dependency 'rust_lib_azurose'`, committed Swift uniffi bindings under `Classes/Generated/`; reviewed R1 + R2 by Gemini Helium high, all findings fixed), and **WP9.7** (iOS UI polish: `ExternalLibrary.process(iKnowHowToUseIt: true)` in `frb_bridge.dart`, Cupertino back-swipe, safe areas, unsupported-format grey-out & playback/selection/queue gating across Ogg/Opus/DSD/APE/WavPack, `ios_platform.dart` soft `ensureEngine` + error-propagating picker/roots, 26 `ios_ui_test.dart` tests; reviewed R1 + R2 by Gemini Helium high, all findings fixed). Synced `docs/Architect.md`. Full P9 gate green: `tools/ios/generate-uniffi-bindings.sh --check` (byte-identical), `verify-upgrade-contract.sh` (0 violations), YTM default-off verified on `aarch64-apple-ios`, `check_crate_deps.sh`, `check_dart_imports.dart`, `check_feature_readmes.sh`, `check_frb_codegen.sh`, `cargo clippy/test -p azurose-bridge`, `dart analyze` (`azurose_platform`), `flutter analyze`, **866/866 `flutter test`**, Android Gradle JVM tests. Per D-31, holding **P7 (2.0.0 cutover)**, push, `main`, tags, and real-device checklists for the owner. |
| 2026-12-19 | **Real-device Android 17 + USB DAC TP35 Pro test & Fullscreen Player polish (`3cfac100`, `b4cd9838`) + D-32 started:** Verified `TTGK Technology TP35 Pro` bit-perfect 44.1/16 (`-8 ppm`) and 48/24 (`0 ppm`) FLAC, DAC hardware volume & HW ReplayGain, D-28 EQ/crossfade bypass, and live Direct ↔ Shared (`reconnectKernel=true`) switching; caught & fixed Android 17 `ForegroundServiceDidNotStartInTimeException` in `AzurosePlatformPlugin.kt` (`3cfac100`); aligned Desktop & Mobile Fullscreen Player (`b4cd9838`). Per **D-32**, starting deep UI Visual Parity + Lenis Smooth Scroll & Scroll Perf pass (**WP-UI-0** shared `azurose_ui` theme/cards/Lenis scroll → **WP5.21** Desktop iced 1.0.0 parity + **WP6.10** Mobile Compose 1.0.1 parity) on `phase/ui-parity`. |
| 2026-12-20 | **D-32 completed & merged into `dev`:** Merged `phase/ui-parity` (`a94fbc55`) covering **WP-UI-0** (scheme-role `buildTheme` for borderless pill `SearchBar`, clean `Slider`, filled rounded `InputDecoration`, tonal `Card`/`Chip`/`NavigationRail`/`NavigationBar`/`TabBar`/`Scrollbar`, `AlbumCard` `surfaceContainerLow` flush-top 1:1 cover, `CoverImage` `decodeExtent` + `gaplessPlayback`, lazy `ActionMenuButton` with `sectionsBuilder` & focus restoration, `TrackRow` hover suppression, `AdaptiveScaffold` hairline divider, and **Lenis-style smooth scrolling** `lenisStep`/`lenisWheelDelta`/`LenisSmoothScroll`/`AzuroseScrollBehavior`/`ScrollGlideScope` with zero idle tickers; reviewed by Gemini Helium high), **WP5.21** (Desktop iced 1.0.0 parity: unified `surfaceContainerLow` `TitleBar` with bottom hairline & centered 38 dp search pill, `DesktopPlayerBar` Heart tucked beside shrink-wrapped `NowPlayingSurface` + `MaterialShapes.square` cover clip, `ScrollCacheExtent.pixels(640)` + hoisted `itemBuilder` lookups + lazy menus across Library/Playlists/Settings; reviewed by Gemini Helium high), and **WP6.10** (Mobile Compose 1.0.1 parity: floating rounded tonal `CompactMiniPlayer` with hairline border & clipped bottom progress bar, compact Library header with live summary + fill tabs + collapsible single-row toolbar & badge, detail/Search/YTM `ScrollCacheExtent.pixels(640)` + lazy menus + `YtmArtwork` `gaplessPlayback`; reviewed by Gemini Helium high). Visual goldens regenerated & inspected (`shell_compact.png`, `album_grid_{light,dark,compact_light}.png`, `player_bar_playing.png`, `settings_index_{wide,compact}.png`, `stats_compact.png`, `vi/library_albums_wide.png`). Verification: `azurose_ui` 91+/91, `app` 868/870 → fixed `library_toolbar_test.dart` (`ui.locale` JSON encoding & scoped `Close` tooltip) and `playlists/README.md` (30-line limit), all checks & lints green. |
| 2026-12-20 | **D-33 completed & merged into `dev`:** Merged `phase/legacy-parity` (`63e9f9c3`) covering **WP-LENIS-2** (continuous `LenisScrollActivity`/`LenisTrackpadActivity` calling `delegate.setPixels()` instead of per-frame `jumpTo()`, universal `ScrollableState` ancestor resolution, Linux Wayland/X11 mouse wheel `LAMBDA=8.5` + touchpad 1:1 & `FLING_LAMBDA=3.2` kinetic coast, `PointerScrollInertiaCancelEvent`/`PointerPanZoomStartEvent` cancel, and Android `profile` buildType with `.dev` suffix + debug signing for AOT ARM64 builds; reviewed by Gemini Helium high, 3 important fixed), **WP5.22** (Desktop iced 1.0.0 parity: `AdaptiveScaffold.useRail=false` on desktop, 64 dp horizontal `DesktopTopNav` + `DesktopTopSearch` with brand `?` shortcuts, `Albums \| Tracks \| Artists \| Playlists \| Stats \| YT Music` pills, search pill, Add music, Settings, mini-player toggle & window controls, single-row `DesktopLibraryHeader`, `PlaylistsHeaderBar` with backup/restore shortcut, 92 dp player bar, Settings/Stats/Fullscreen alignment; reviewed by Gemini Helium high, 5 important fixed), and **WP6.11** (Mobile Compose 1.0.1 parity: `CompactLibraryHeader` with `Azurose`, summary, Stats/Rescan/Sort `MenuAnchor` & `AzuroseIcons.refresh`, collapsed compact `LibraryToolbar` with atomic `onClearAll`, Compose `AlbumCard` 2-line title + `"year · N tracks"` & selection border, Compose `DetailHero` tonal gradient, hairline `CompactMiniPlayer`, YTM/Search compact headers; reviewed by Gemini Helium high, 2 blockers + 3 important fixed). Full verification green: `azurose_ui` 108/108, `app` 826/826 non-golden + 62/62 goldens (visually inspected), `flutter analyze`, Dart/README/upgrade-contract lints all 0 violations. |
| 2027-01-01 | **P8 started** (branch `phase/p8` from `dev` + **D-34** recorded): owner confirmed Windows scope — x64-only `shinchiro` GPL-3.0 `libmpv-2.dll` (SHA-256 pinned), WASAPI shared + exclusive (`IAudioEndpointVolume` when available), WebView2 YTM sign-in + cookie fallbacks, native Win32/DWM/COM chrome & pickers, Windows Wallpaper accent, `FlutterDesktopPixelBufferTexture` video, app-local VC++ runtime DLLs, `phase/p8` / `p8/*` CI pushes authorized, WinBoat manual testing, Gemini Helium (high) cross-review. |
| 2027-01-01 | **WP8.1 merged into `phase/p8`:** Flutter Windows x64 runner (`app/windows/`, `PerMonitorV2` + `longPathAware` manifest, 7-size PNG-in-ICO), Cargokit `release-ffi` Windows CMake (`IS_ABSOLUTE` junction workaround), `.github/workflows/windows.yml` (SHA-pinned actions, `cargo clippy -D warnings` + `cargo test` for 5 Windows crates, `flutter build windows --release` + layout verify), cross-platform `ShutdownSignals` (`tokio::signal::windows::CtrlC`), Discord RPC Windows named pipes (`\\.\pipe\discord-ipc-0..9`), Windows `tag_writer` write-handle `sync_all`, `canonicalize_clean` + RFC 8089 `file:///C:/` cover URLs + `TrackPathMapper` separator normalization. Cross-reviewed R1–R3 by Gemini Helium (High), all findings fixed; `windows.yml` and Linux `rust.yml` CI green. |
| 2027-01-01 | **WP8.2 merged into `phase/p8`:** Windows `MpvBackend` (`libmpv-2.dll` exe-dir-first loading, `ao=wasapi`, `audio-exclusive=yes/no`, `d3d11va-copy`), `WASAPI_EXCLUSIVE_OUTPUT_PREFIX` (`wasapi-exclusive/`) mapped to `OutputId::Direct`, WASAPI endpoint enumeration + coalesced COM `IAudioEndpointVolume` hardware volume/mute with safe fallback/downgrade (`direct_windows/{mod,com}.rs`) and cross-platform bit-perfect evaluator (`wasapi.rs`), Windows `MpvBackend` wired in `azurose-bridge`, and pinned `shinchiro/mpv-winbuild-cmake` `20261210` GPL-3.0 `libmpv-2.dll` (SHA-256 verified) + `LICENSES.txt` + `LICENSE-GPL-3.0.txt` + `LICENSE-EUPL-1.2.txt` bundled in `windows.yml` (V-09). Cross-reviewed R1–R2 by Gemini Helium (High), all findings fixed; `windows.yml` and Linux `rust.yml` CI green. |
| 2027-01-01 | **WP8.3 merged into `phase/p8`:** New `crates/azurose-platform-windows` crate implementing `PlatformServices` (WinRT SMTC via `ISystemMediaTransportControlsInterop::GetForWindow` with event token cleanup, Win32 `Shell_NotifyIconW` tray icon, single instance via named mutex + overlapped named pipe with `PIPE_REJECT_REMOTE_CLIENTS`, Registry theme watcher, STA COM `IFileOpenDialog`/`IFileSaveDialog` pickers), Windows pre-init (`preinit_windows.rs`), borderless Win32/DWM window chrome + `azurose/window` channel + Windows wallpaper accent (`SPI_GETDESKWALLPAPER` + DWM AccentColor fallback), and `ytm_open_in_browser` on Windows. Cross-reviewed R1–R2 by Gemini Helium (High), all findings fixed; `windows.yml` (6 crates + Flutter Windows release) and Linux `rust.yml` CI green. |
| 2027-01-01 | **WP8.4 merged into `phase/p8`:** Windows `\\?\` / `\\?\UNC\` extended-length path I/O (`to_windows_long_path_str`, `os_fs_path` >= 248 UTF-16 code units across scanner, cover_extract, covers/encode, tag_writer, lyrics, json_store::write_atomic, m3u/util, watcher, engine), canonical uppercase drive stripping (`strip_windows_verbatim_str`), platform-aware `paths_equal`/`path_starts_with`, `path_mapper` verbatim/UNC stripping in `normalize_path_segments`, `FolderWatcher` `ReadDirectoryChangesW` verbatim stripping + case-insensitive root matching + live create/delete async test, and `crates/azurose-core/tests/windows_paths.rs` (frozen Linux 1.0.0 backup ZIP + full Linux backup ZIP restore before/after scan + >275-char NTFS scan/cover/tag/lyrics/M3U integration tests). Cross-reviewed R1–R2 by Gemini Helium (High), all findings fixed; `windows.yml` and Linux `rust.yml` CI green. |
| 2027-01-01 | **WP8.5 merged into `phase/p8`:** Unsigned Inno Setup 6.3+ installer ([packaging/windows/azurose.iss](packaging/windows/azurose.iss), fixed `AppId`, `PrivilegesRequired=lowest`, `[InstallDelete]` for `data\flutter_assets` on upgrades, preserves `%APPDATA%\Azurose`), packaging script ([packaging/windows/package.ps1](packaging/windows/package.ps1)) bundling app-local VC++ Runtime DLLs (D-34) + `azurose-<version>-windows-x64.zip` + `azurose-<version>-windows-x64-setup.exe` + `SHA256SUMS.txt`, SmartScreen ("More info → Run anyway") & build docs ([packaging/windows/README.md](packaging/windows/README.md)), updated [packaging/windows/LICENSES.txt](packaging/windows/LICENSES.txt), and end-to-end packaging + byte-level checksum verification in `windows.yml`. Cross-reviewed by Gemini Helium (High) APPROVED + all 4 Important hardening items applied; `windows.yml` CI green. |
| 2027-01-01 | **WP8.7 merged into `phase/p8`:** YouTube Music on Windows: `FlutterDesktopPixelBufferTexture` (`app/windows/runner/azurose_video_texture.{h,cpp}`) via Flutter's `FlutterDesktopTextureRegistrar*` C API + OOM-safe pooled `PixelBuffer` + `PostMessageW` frame push (`dev.okarin.azurose/video`), embedded WebView2 sign-in window (`app/windows/runner/azurose_ytm_signin.{h,cpp}`, ephemeral `%TEMP%` profile wiped on close + reparse-point-safe stale sweep, HTTPS-only top-level/subframe/popup guards, RFC 6265 `SAPISID`/`__Secure-3PAPISID` capture + `DeleteAllCookies`), pinned `Microsoft.Web.WebView2` `1.0.4443.33` SDK (SHA-256 verified) + `WebView2Loader.dll` bundled in CMake/CI/packaging, `PlatformCapabilities.supportsEmbeddedYtmSignIn` + `webview2_unavailable` UX mapping + Windows widget tests, split `paths_tests.rs` (0 `check_crate_deps.sh` violations), and drained startup scan in `library_undo.rs` eliminating Windows CI test flake. Cross-reviewed R1–R2 by Gemini Helium (High) APPROVED; `windows.yml`, `flutter.yml`, and `rust.yml` CI all green. |
| 2027-01-01 | **WP8.6 merged into `phase/p8` (Phase 8 code & CI complete):** Added [tools/perf/windows-measure.ps1](tools/perf/windows-measure.ps1) (PS 5.1 & `pwsh` 7+, 1 Hz Private Bytes / Working Set / CPU % / thread sampling, `AZUROSE_PERF_LOG` + `-WaitFirstWindow` cold start, `\\?\`-safe & drive-relative `AZUROSE_APPDIR` guards refusing `%APPDATA%\Azurose` and `%USERPROFILE%\.azurose`), `"windows"` section in [tools/perf/budgets.json](tools/perf/budgets.json) (§7.2 / D-23 ratios), `--platform windows` + Windows UTF-8 stdout/stderr reconfiguration + 12/12 `--self-test` in [tools/perf/check_budgets.py](tools/perf/check_budgets.py), `%APPDATA%\Azurose` guard + UTF-8 write in [tools/perf/gen_library.py](tools/perf/gen_library.py), fail-fast AST/safety/live-smoke perf verification in `.github/workflows/windows.yml`, synced `docs/Architect.md` & `docs/DEVELOPMENT.md`, and added [docs/WINDOWS_TEST_CHECKLIST.md](docs/WINDOWS_TEST_CHECKLIST.md) for owner WinBoat & USB DAC (V-06) verification. Cross-reviewed R1–R2 by Gemini Helium (High) APPROVED; `windows.yml` CI (`53127417097`) green. All 7 Phase 8 WPs (WP8.1–WP8.7) are complete on `phase/p8`, ready for owner WinBoat/DAC testing and merge into `dev`. |

## Appendix A — Core Divergence Table and Recommended Merge Base

Line counts: desktop `crates/azurose-core/src` vs Android `rust/azurose-core/src`. "diff" is the number of changed lines
(`diff | grep -c '^[<>]'`).

### A.1 Shared Paths

| File | Desktop | Android | Diff | Recommended base / notes |
|---|---|---|---|---|
| `ui_scheme.rs` | 208 | 208 | 0 | Identical; contract |
| `listens/import/{csv,export}.rs` | 116 / 91 | 116 / 91 | 0 | Identical |
| `listens/import/{apple,lastfm,listenbrainz,mod,spotify,youtube}.rs` | — | — | 2–4 each | Trivial reconcile |
| `listens/mod.rs` | 121 | 123 | 2 | Trivial |
| `listens/time.rs` | 431 | 406 | 25 | Small reconcile |
| `listens/recap.rs` | 995 | 960 | 37 | Small reconcile |
| `listens/store.rs` | 707 | 764 | 89 | Android likely superset; verify |
| `covers/mod.rs` | 38 | 39 | 15 | Trivial |
| `covers/hash.rs` | 152 | 100 | 52 | **Contract** (`hash_name`); must be byte-identical in output |
| `covers/palette.rs` | 267 | 210 | 89 | Compare; also feeds the pre-blur (section 7.3) |
| `covers/encode.rs` | 172 | 170 | 160 | Compare |
| `covers/store.rs` | 286 | 263 | 245 | Compare; keep Android `covers/tests.rs` (454) |
| `covers/gc.rs` | 312 | 240 | 304 | Desktop probably superset |
| `collections.rs` | 174 | 215 | 97 | Android probably superset |
| `artist_images.rs` | 278 | 345 | 269 | Android probably superset |
| `error_log.rs` | 64 | 110 | 52 | Android probably superset |
| `lib.rs` | 90 | 84 | 104 | Rewritten during the merge |
| `paths.rs` | 242 | 247 | 207 | Merge, plus Windows and iOS |
| `session.rs` | 79 | 193 | 132 | Android probably superset |
| `stats.rs` | 132 | 307 | 283 | Android probably superset; **contract** (PascalCase) |
| `lyrics.rs` | 308 | 461 | 451 | Android probably superset |
| `tag_writer.rs` | 271 | 439 | 410 | Android (fd-based I/O); add a path backend |
| `smart.rs` | 726 | 811 | 859 | Compare rule sets; superset |
| `peq.rs` | 884 | 924 | 1,476 | Largest diff; superset plus coefficient property tests |
| `library.rs` | 605 | 605 | 648 | **Contract**; field superset |
| `models.rs` | 510 | 744 | 526 | **Contract**; field superset |
| `settings.rs` | 513 | 733 | 766 | **Contract**; field superset, `extra` round-trip |
| `scanner/mod.rs` | 703 | 238 | 771 | Desktop walker + Android feed under `TrackSource` |
| `scanner/discovery.rs` | 376 | 114 | 402 | Desktop (filesystem walk) |
| `scanner/grouping.rs` | 418 | 325 | 241 | Compare; grouping must give identical album keys |
| `scanner/metadata.rs` | 112 | 292 | 256 | Android probably superset (fd reads) |
| `scanner/prune.rs` | 244 | 120 | 290 | Compare |
| `scanner/cover_extract.rs` | 107 | 169 | 114 | Android probably superset |

### A.2 Desktop Only

| File(s) | Lines | Fate |
|---|---|---|
| `json_store.rs` | 126 | Keep; the storage foundation for all platforms |
| `zip_archive/{mod,reader,writer,zip64}.rs` | 1,011 | Keep; the hardened ZIP layer under `backup/` |
| `playlist_io/{mod,m3u,cover_names,path_mapper,zip_export,zip_import,zip_read}.rs` | 2,278 | Merge with Android `backup/` and `m3u.rs` |
| `watcher.rs` | 374 | Keep behind `fs-watch` |
| `replaygain.rs` (rsgain runner) | 1,238 | O-03 |
| `listen_art_cache.rs` | 192 | Keep |
| `ytm.rs` | 584 | Moves to `azurose-online` in P3; merged in P10 |
| `test_util.rs` | 72 | Merge with Android `testing.rs` |

### A.3 Android Only

| File(s) | Lines | Fate |
|---|---|---|
| `backup/*` | 2,601 (incl. 1,145 tests) | Target API for backups, built on `zip_archive` |
| `m3u.rs` | 865 | Reconcile with `playlist_io/m3u.rs` |
| `playback/*` | 1,699 (incl. 749 tests) | Tests become the engine spec (P3); logic reconciled into the engine |
| `library_view.rs` | 545 | Engine paged queries (P3) |
| `listens/history.rs` | 593 | Merge into listens |
| `dsd_file.rs`, `dsd_pcm.rs` | 1,837 | Feature `dsd` |
| `r128.rs` | 600 | O-03 |
| `fsutil.rs` | 286 | Fold into `json_store` / I/O helpers |
| `playlist_import.rs` | 1,123 | `azurose-online` (P3), reconciled with desktop `azurose-linux/playlist_import.rs` |
| `ytm/*` | ~5,860 | `azurose-online` (P3); likely YTM base in P10 |
| `scanner/scan.rs`, `scanner/tests.rs`, `scan_tests.rs` | 1,331 | Keep (`ExternalFeed` path and tests) |
| `covers/tests.rs` | 454 | Keep |
| `testing.rs` | 212 | Merge with `test_util.rs` |

---

## Appendix B — Parity Checklist (Derived from `Architect.md` §2 and iced/Compose Features)

Tick each column when the feature has evidence (a golden test, `AZUROSE_SHOT` step, or test name). YTM rows are
excluded until P10.

| Area | Feature | Linux | Android | Windows | iOS |
|---|---|---|---|---|---|
| Transport | play track list, jump, play next, enqueue, remove, clear | ☑ | ☐ | ☐ | ☐ |
| Transport | play/pause, next/previous, shuffle, repeat cycle, seek with `seek_guard` | ☑ | ☐ | ☐ | ☐ |
| Transport | gapless; crossfade 2–12 s with same-album bypass | ☑ | ☐ | ☐ | ☐ |
| Transport | session restore on start | ☑ | ☐ | ☐ | ☐ |
| Audio | volume, mute, device select/refresh | ☑ | ☐ | ☐ | n/a |
| Audio | Direct / bit-perfect mode with status (`DirectStatus`) | ☑ | ☐ (USB) | ☐ | n/a |
| Audio | PEQ: enable, apply/save/delete profile, APO/AutoEQ import/export, response graph | ☑ | ☐ | ☐ | ☐ |
| Audio | ReplayGain off/track/album; scanning (in-process `r128` everywhere, result written into the file's tags on every platform; desktop drops the external `rsgain` runner, O-03, after the WP2 value comparison) | ☑ | ☐ | ☐ | ☐ |
| Audio | PipeWire bridge (Linux), DSD (Android) | ☑ | ☐ | n/a | n/a |
| Collections | like, playlists CRUD and rename, add/toggle/remove tracks, ordering, playlist cover | ☑ | ☐ | ☐ | ☐ |
| Collections | smart playlists (rules editor) | ☑ | ☐ | ☐ | ☐ |
| Collections | M3U and backup ZIP import/export (cross-platform) | ☑ | ☐ | ☐ | ☐ |
| Library | scan folders/files, import paths, remove folder, rescan, prune missing | ☑ | ☐ | ☐ | ☐ |
| Library | folder watcher (desktop) / MediaStore refresh (Android) | ☑ | ☐ | ☐ | n/a |
| Library | browse albums/artists/tracks, detail views, search | ☑ | ☐ | ☐ | ☐ |
| Library | delete albums, resync covers, cover picker, artist pictures | ☑ | ☐ | ☐ | ☐ |
| Tags | tag editor save | ☑ | ☐ | ☐ | ☐ |
| Lyrics | synced lyrics with click-to-seek; reload; lyric picker; batch fetch | ☑ | ☐ | ☐ | ☐ |
| History | listening history, Stats tab, Recap (due/ready/seen), import/export/clear listens | ☑ | ☐ | ☐ | ☐ |
| Shell | top bar, player bar, mini player, fullscreen player, queue panel | ☑ | ☐ | ☐ | ☐ |
| Shell | toasts/notices, dialogs, context menus, tooltips | ☑ | ☐ | ☐ | ☐ |
| Settings | general, library and online settings (YTM hidden), shortcuts page and `?` modal | ☑ | ☐ | ☐ | ☐ |
| Desktop | keyboard shortcuts (README table) | ☑ | n/a | ☐ | n/a |
| Desktop | borderless window, tray/close-to-tray, single instance with file args, drag-and-drop | ☑ | n/a | ☐ | n/a |
| Integrations | MPRIS / MediaSession / SMTC / NowPlaying | ☑ | ☐ | ☐ | ☐ |
| Integrations | Discord RPC, power tier, GPU policy | ☑ | n/a | ☐ (Discord) | n/a |
| Theme | M3 Expressive theme (official `material_ui`, Expressive style variant); scheme from the cover seed (Tonal Spot) with default-accent fallback; System/Dark/Light | ☑ | ☐ | ☐ | ☐ |
| Layout | Window size classes: navigation bar / rail / drawer; list-detail and supporting pane on wide windows | ☑ | ☐ | ☐ | ☐ |
| UX (§3.7) | Unified IA: same destinations, names and order on every platform | ☑ | ☐ | ☐ | ☐ |
| UX (§3.7) | Settings grouped per the settings map, with settings search; no UI-state fields shown | ☑ | ☐ | ☐ | ☐ |
| UX (§3.7) | "Up next \| Lyrics" pane (desktop) / full-player tabs (compact); Undo for queue edits; Save queue as playlist | ☑ | ☐ | ☐ | ☐ |
| UX (§3.7) | Global search with grouped type-ahead and keyboard navigation; filter, sort and view in every library view | ☑ | ☐ | ☐ | ☐ |
| UX (§3.7) | Output / bit-perfect status chip in the player bar | ☑ | ☐ | ☐ | n/a |
| UX (§3.7) | First run, plus empty, error and partial states for every screen | ☑ | ☐ | ☐ | ☐ |
| UX (§3.7) | Desktop multi-select, drag and drop, 100 % keyboard coverage of the action catalogue | ☑ | n/a | ☐ | n/a |
| UX (§3.7) | Acceptance metrics met (Linux: WP5.15; Android: WP6.5; Windows: P8 exit; iOS: P9 exit) | ☑ | ☐ | ☐ | ☐ |
| YTM (P10) | streaming, sign-in, radio, video | — | — | — | — |

---

## Appendix C — Android Kotlin Keep/Replace/Delete Map

| Path (`legacy/android/android/app/src/main/kotlin/dev/okarin/azurose/…`) | Lines | Fate | Phase |
|---|---|---|---|
| `playback/{AzuroseMediaService,AzurosePlayer,PlayerFactory,MediaItems,CoverProvider,AudioRouteWatcher}.kt` | part of 5,849 | **Keep** → `packages/azurose_platform/android`, driven by the engine | P6 |
| `playback/{usb,dsd,dsp}/` | part of 5,849 | **Keep** (glue to `azurose-usb`, DSD, PEQ AudioProcessor) | P6 |
| `playback/{PlaybackCoordinator,CrossfadeFsm,WindowReconciler,PlaybackHub,PlaybackClient,PlaybackCommands}.kt` | part of 5,849 | **Replace** with engine plus backend contract (behaviour ported first) | P6 |
| `playback/YtmDataSource.kt`, `online/ytm/` | — | **Park** for P10 | P10 |
| `online/{artwork,lyrics,playlist,LookupNormalize.kt}` | most of 4,863 | **Delete**; use Rust `azurose-online` | P6 |
| `data/` (MediaStore/SAF) | 1,710 | **Keep** the feed and `UriOpener` parts; delete the rest | P6 |
| `feature/` | 14,638 | **Delete** (Flutter) | P7 |
| `ui/` | 3,271 | **Delete** (Flutter) | P7 |
| `app/` (Activity, Application) | 822 | **Replace** with `FlutterActivity` plus a minimal `Application` | P6 |
| `java/uniffi/azurose_ffi/azurose_ffi.kt` (generated) | 17,507 | **Regenerate** from `azurose-bridge` (service-facing API only, much smaller) | P6 |

---

## Appendix D — Measurement Procedures

**Linux (`tools/perf/linux-measure.sh`):**
1. Use a scratch `AZUROSE_APPDIR` seeded with the same library. Report the track count.
2. Start the app, wait for the first frame of the album grid, then idle 60 s and sample PSS, RSS and anon from
   `smaps_rollup` once per second. Report the median.
3. Play a 16/44.1 FLAC for 60 s and sample again.
4. Open the fullscreen player for 60 s and sample again.
5. CPU % of one core from deltas of `utime+stime`; thread count from `/proc/<pid>/status`.
6. Cold start: drop caches if permitted (otherwise note warm start), then measure process exec → first-frame
   timestamp logged by the app (`AZUROSE_PERF_LOG`).

**Android (`tools/perf/android-measure.sh`):**
- `adb shell am force-stop`, then `am start -W` (TotalTime) for cold start.
- `dumpsys meminfo dev.okarin.azurose` TOTAL PSS at idle and while playing.
- APK size per ABI.

**Frame timing:** with `AZUROSE_PERF_LOG` set, record `FrameTiming` (build + raster) during a scripted scroll over
1,000 covers, and report p50, p95 and p99 plus dropped frames.

**Seek latency:** log a monotonic timestamp when the command is sent, and another when the backend confirms (mpv
`playback-restart`, ExoPlayer `onPositionDiscontinuity`, AVAudioEngine schedule callback). Report the p95 of 50 seeks.

---

## Appendix E — Glossary

| Term | Meaning |
|---|---|
| frb | flutter_rust_bridge v2: generates Dart ↔ Rust bindings |
| uniffi | Mozilla's binding generator for Kotlin and Swift ↔ Rust; already used by the Android repo |
| cargokit | Build glue that compiles Rust crates during `flutter build` for each platform |
| Foreign trait | A Rust trait implemented in Kotlin or Swift and called from Rust (`#[uniffi::export(with_foreign)]`) |
| Projection store | Dart-side state rebuilt only from the engine snapshot and events; never authoritative |
| Bit-perfect | Output samples reach the DAC unchanged: no resampling, mixing, DSP or software volume |
| G1 | The go/no-go gate at the end of P1 |
| WP | Work package: the unit of agent work |
