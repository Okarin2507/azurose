# Azurose — Contributor & Agent Guideline

> Fast-onboarding reference and quick-research index for human contributors and AI coding agents.
> For the full system design, data flows, and diagrams, see [`docs/Architect.md`](docs/Architect.md).
> Historical 1.0→2.0 migration documents are archived under [`docs/archive/`](docs/archive/).

---

## 1. Quick Mental Model

Azurose is a **cross-platform music player** (Linux, Windows, Android, iOS) built on a shared
**Rust 2024 (`1.89+`) core/engine** and a **Material 3 Expressive Flutter UI**. One UI-agnostic owner
(`azurose-engine`) holds all authoritative state: a host sends `Command`s, reads sequenced `Event`s, and
starts from a `Snapshot`. Platform audio and OS services plug in through traits (`PlaybackBackend`,
`PlatformServices`): `azurose-bridge` hosts the Flutter app (FRB v2 for Dart + UniFFI for Android Kotlin /
iOS Swift), and `azurose-cli` is the headless reference host. Frozen 1.0 releases remain in git history under
tags `legacy-desktop-1.0.0` (iced) and `legacy-android-1.0.1` (Compose).

| Crate / Package | Owns | Forbidden Dependencies |
|---|---|---|
| `crates/azurose-core` | Domain models, atomic JSON stores (`.bak`), parallel scanner (`scanner/`), cover cache (`covers/`), M3U/ZIP64 & backup I/O, smart playlists, lyrics parser, crash-safe tag writer (`lofty`; path backend always, `fd-io` backend for mobile descriptors), folder watcher (`fs-watch`), 32-band PEQ math (`peq.rs`), Unicode folding & word-AND search (`library_view/`), in-process `r128` + Symphonia/`symphonia-opus` decoder (`rg-scan`), DSD containers/decimation (`dsd`), listening history/recaps, Material 3 `ui_scheme`, the **audio backend contract** (`backend/`), and the **platform contract** (`platform.rs`, std only). Uses `regex-lite`. | `iced`, audio implementation, D-Bus, network |
| `crates/azurose-engine` | Authoritative playback/queue/settings state: `Command`/`Event{seq}`/`Snapshot` protocol (`protocol/`), coordinator actor (`coordinator.rs`) with O(1) track-to-album index, domain handlers (`handlers/`), two-section queue (`queue/`), crossfade policy & active-fade state (`crossfade/`), paged/filtered queries & key-based scopes (`queries/`), online & YouTube Music queries/handlers, persist worker, listen writer, tick/seek policy, attach (`subscribe` → snapshot → `seq > snapshot.seq`, `ResyncRequired` on lag). Desktop folder watching (`fs-watch`) is cfg-gated off Android/iOS and starts asynchronously without blocking startup. | `iced`, UI/bridge types, audio crates, `azurose-platform-*` |
| `crates/azurose-audio-mpv` | `MpvBackend` (desktop `PlaybackBackend`): push-based worker thread over `libmpv`, spare-instance crossfade, Direct ALSA + PipeWire bridge + hardware mixer (Linux), WASAPI Shared/Exclusive + `IAudioEndpointVolume` (Windows), output menu, bit-perfect verdict, PEQ/ReplayGain/volume staging, and software video frame slot (`video.rs`). | `iced`, `azurose-engine` (`azurose-audio-linux` under `cfg(target_os = "linux")` only) |
| `crates/azurose-audio-linux` | Direct ALSA probing/output (`alsa_direct.rs`), hardware mixer (`alsa_mixer.rs`), PipeWire virtual volume bridge (`pipewire_bridge.rs`, feature `pipewire-bridge`), ALSA D-Bus device reservation (`device_reservation.rs`). | `azurose-core`, `iced` |
| `crates/azurose-online` | Discord Rich Presence (`discord_rpc/`: Unix socket / Windows named pipe), online artwork/lyrics/public-playlist lookups, YouTube Music (`ytm/`: Innertube, pure-Rust `PureRustResolver` with embedded QuickJS, browser cookie import; feature `ytm`, off by default in crate). | `iced` |
| `crates/azurose-platform-linux` | `LinuxPlatform` (`PlatformServices`): MPRIS2, StatusNotifierItem tray (`tray`), single-instance socket, power-profile render tiers, XDG colour scheme, XDG portals (`portal`), hybrid GPU policy, glibc malloc arena cap. | `iced`, `azurose-engine` |
| `crates/azurose-platform-windows` | `WindowsPlatform` (`PlatformServices`): WinRT SMTC, lazy Win32 system tray, Registry dark/light theme watcher, single-instance named mutex + overlapped pipe, HWND handoff, and STA COM file pickers. | `iced`, `azurose-engine` |
| `crates/azurose-usb` | Android/Linux userspace USB Audio Class 1.0/2.0 over `usbdevfs`: bit-exact PCM, native DSD/DoP, async feedback, UAC hardware volume. Leaf crate. | `iced`, `azurose-core`, `azurose-engine` |
| `crates/azurose-bridge` | One native library, two faces: FRB v2 (Dart) + UniFFI (Kotlin/Swift `uniffi_api/`) sharing a single engine slot, plus Linux/Windows `preinit` and desktop video C-ABI (`video_ffi.rs`). Paths (never image bytes) and pages (never whole libraries) cross FFI. | `iced`, UI types, `azurose-audio-linux`, `azurose-online` |
| `crates/azurose-cli` | Headless engine host (`play`, `devices`, `--events`, `--backend mpv\|silent`, `--platform null\|linux`), refusing `~/.azurose` without `--allow-real-app-dir`. | — |
| `packages/azurose_ui` | Material 3 Expressive theme (`buildTheme`), adaptive scaffold, shared dumb composites (`CoverImage`, `AlbumCard`, `TrackRow`, `NowPlayingSurface`, `ActionMenu`, `SkeletonBox`, `StateMessage`), Lenis smooth scrolling, Material Symbols & Roboto font subsets. | `app/`, bridge, engine, third-party widget kits |
| `packages/azurose_platform` | Mobile native plugin: Android Media3/ExoPlayer/USB/SAF/YTM WebView + Kotlin UniFFI bindings; iOS `AVAudioEngine`/`IosRustPcmPump`/`AVQueuePlayer`/Files bookmarks + Swift UniFFI bindings. | Queue/playback policy, duplicate native libs |
| `app/` | Flutter app (Linux, Windows, Android, iOS runners + Cargokit `rust_builder/`): composition root (`lib/app/`), typed core layers (`lib/core/{bridge,state,actions,platform,l10n,util}/`), and vertical feature slices (`lib/features/`). | `src/rust/` imports outside `core/bridge/` |

---

## 2. Non-Negotiable Invariants

1. **Never block the UI thread.** Flutter widgets and providers must never perform disk I/O, network requests,
   audio calls, or heavy CPU work. Send an engine `Command` or call an async engine query; the engine runs
   blocking work on its own runtime (`spawn_blocking`).
2. **Coordinator is the single source of truth.** The UI never mutates authoritative playback, queue, library,
   collection, stats, settings, or session state directly. Send a `Command` and fold sequenced `Event`s on top
   of the attached `Snapshot` via `core/state/projection.dart`.
3. **`Track.id` is a stable, opaque local ID (ADR 0002).** Linux, Windows, and Android keep absolute paths
   (Android SAF uses `/saf/<documentId>` with `content://` in `src`); iOS uses `root:<rootId>/<relPath>`.
   Core never parses an ID to open a file: `scanner::TrackSource` owns keys/opening/existence and
   `playlist_io::TrackPathMapper` remaps foreign IDs. YouTube Music items stay isolated at the `PlayableTrack`
   boundary.
4. **Preserve on-disk & cross-platform upgrade contracts.**
   - `library.json` and `native-collections.json` use `camelCase`; settings, stats, and session files use
     `PascalCase` (unknown keys round-trip through `extra`).
   - All core stores use `core::json_store` atomic writes + `.bak` recovery.
   - Keep `crates/azurose-core/src/ui_scheme.rs` golden schemes, ZIP backup entry names, `CoverPaths::hash_name`,
     and Android in-place upgrade invariants (`tools/android/verify-upgrade-contract.sh`).
5. **Preserve archive & playlist security boundaries.** Keep CRC32 checks, path-traversal/absolute-path
   rejection, entry/size/compression-ratio limits, and encryption rejection in `core::{zip_archive,playlist_io,backup}`.
6. **Respect Cargo feature flags & `panic = "unwind"`.** `azurose-core` defaults to no features (`fs-watch`,
   `dsd`, `rg-scan`, `fd-io`); its default tree must never pull `notify`, `tokio`, or `symphonia`. Every
   feature combination must compile and pass `clippy -D warnings`. Keep `panic = "unwind"` in release/FFI
   profiles so `catch_unwind` parser guards and FFI panic hooks work.
7. **Tests never touch `~/.azurose`.** Use `AZUROSE_APPDIR` or `paths::with_test_app_dir`. Hardware/network
   tests remain `#[ignore]`.
8. **Release naming.** Always `Azurose X.Y.Z` — never append `(Linux)` or `(Linux x64)`.
9. **Keep docs synchronized.** Any change to module boundaries, message flow, storage formats, or subsystem
   behavior must update `docs/Architect.md` (and `Guideline.md` / `README.md` when applicable) in the same change.

---

## 3. Quick-Research Index (Where to Look)

| Area / Task | Start Here |
|---|---|
| **Engine protocol, runtime & attach** | `crates/azurose-engine/src/{lib,runtime,attach,emit}.rs`, `protocol/{command,event,snapshot,types}.rs` |
| **Coordinator, handlers & persistence** | `crates/azurose-engine/src/coordinator.rs`, `coordinator/{bootstrap,shutdown,snapshot}.rs`, `handlers/`, `persist.rs`, `undo.rs`, `early_signal.rs`, `listen_writer.rs` |
| **Paged queries, search & snapshot** | `crates/azurose-engine/src/protocol/query.rs`, `src/queries/`, `crates/azurose-core/src/library_view/` |
| **Platform boundary (`PlatformServices`)** | `crates/azurose-core/src/platform.rs`, `crates/azurose-engine/src/handlers/integrations.rs`, `crates/azurose-platform-linux/src/linux_platform.rs`, `crates/azurose-platform-windows/src/windows_platform.rs` |
| **Queue & sessions** | `crates/azurose-engine/src/queue/`, `crates/azurose-core/src/session.rs`, `contracts/fixtures/session-v2/` |
| **Headless host** | `crates/azurose-cli/src/{main,args,host,run}.rs` |
| **Flutter bridge (FRB v2 + UniFFI)** | `crates/azurose-bridge/src/{lib,preinit,preinit_windows,video_ffi}.rs`, `api/*.rs`, `uniffi_api/*.rs`, `app/lib/src/rust/` (generated), `flutter_rust_bridge.yaml` |
| **Playback backend contract & mpv** | `crates/azurose-core/src/backend/`, `crates/azurose-audio-mpv/src/{backend/,mpv_engine/,video.rs}`, `crates/azurose-audio-linux/src/` |
| **Windows runner, audio & packaging** | `app/windows/runner/`, `crates/azurose-platform-windows/src/`, `crates/azurose-audio-mpv/src/backend/{direct_windows/,wasapi.rs}`, `packaging/windows/`, `docs/WINDOWS_TEST_CHECKLIST.md` |
| **Android USB audio & platform plugin** | `crates/azurose-usb/src/`, `packages/azurose_platform/android/src/main/kotlin/dev/okarin/azurose/{data/library,platform,playback}/` |
| **iOS audio & platform plugin** | `packages/azurose_platform/ios/Classes/`, `app/ios/`, `docs/IOS_SIDELOAD.md` |
| **32-band PEQ & ReplayGain** | `crates/azurose-core/src/{peq.rs,r128/,replaygain/}`, `crates/azurose-engine/src/handlers/{audio/dsp.rs,replaygain/}` |
| **Library scan, watcher & tags** | `crates/azurose-core/src/{scanner/,watcher.rs,tag_writer.rs}`, `crates/azurose-engine/src/handlers/library/` |
| **Covers, playlists, listens & lyrics** | `crates/azurose-core/src/{covers/,collections.rs,smart.rs,backup/,playlist_io/,zip_archive/,listens/,lyrics.rs}`, `crates/azurose-online/src/` |
| **YouTube Music (audio, MV, auth)** | `crates/azurose-online/src/ytm/`, `crates/azurose-engine/src/{handlers/ytm*,queries/ytm*}`, `crates/azurose-bridge/src/{api/ytm.rs,video_ffi.rs}`, `app/lib/features/ytm/`, `app/lib/features/player/presentation/widgets/full_player/music_video_surface.dart` |
| **Flutter theme & shared UI (`azurose_ui`)** | `packages/azurose_ui/lib/{theme,adaptive,widgets,icons,scroll}/`, `packages/azurose_ui/README.md` |
| **Flutter app (`app/`)** | `app/lib/main.dart`, `app/lib/app/`, `app/lib/core/{bridge/{api,models,frb},state,actions,platform,l10n,util}/`, `app/lib/features/<feature>/{application,presentation}/`, `app/lib/features/player/presentation/widgets/{bar,full_player,queue}/` |
| **Screenshot smoke, perf & packaging** | `app/lib/app/shot/`, `tools/shot/`, `tools/perf/`, `tools/lint/`, `packaging/{linux,windows}/` |

---

## 4. UI / UX, Architecture & Performance Standards (Flutter + Rust)

These rules are mechanically enforced by `tools/lint/` in CI:

### Material 3 Expressive & UI Rules
- **Official Material components only.** Every Material widget comes from the pinned `material_ui` package;
  never hand-build Material controls or import third-party component kits. Styling, shapes, motion, and state
  layers come from `packages/azurose_ui/lib/theme/build_theme.dart` and `ColorScheme` roles — no hardcoded
  colours or font sizes.
- **Dumb presentation widgets.** Widgets under `packages/azurose_ui/` and `features/*/presentation/` receive
  plain data and callbacks; business logic, paging, and bridge calls live in `application/` controllers.
- **Unified actions & localization.** Every track/album/artist/playlist/queue menu dispatches through
  `app/lib/core/actions/`. Every user-visible string lives in `app/lib/core/l10n/app_en.arb` and `app_vi.arb`.

### Code Structure & Layering Rules
- **Dart import direction (`tools/lint/check_dart_imports.dart`):** `app/ -> features/ -> core/ & azurose_ui`.
  - `core/` never imports `app/` or `features/`.
  - `azurose_ui/` never imports `app/`.
  - A feature imports another feature only through its `<feature>.dart` barrel.
  - Only `app/lib/core/bridge/` imports `app/lib/src/rust/`.
  - Always use `package:` imports outside generated code.
- **Dart file placement, naming & size:** `snake_case.dart`; `presentation/pages/*_page.dart`;
  `presentation/sections/*_section.dart`; `application/*_{controller,notifier,state}.dart`. Soft limit 300
  lines, hard limit 500 lines. Every feature slice keeps a concise ≤ 30-line `README.md` (`check_feature_readmes.sh`).
- **Riverpod style:** `flutter_riverpod` 3.x with manual provider declarations (no `freezed` / `build_runner`).
  Always narrow subscriptions with `.select(...)` so unrelated snapshot fields never trigger rebuilds.
- **Rust crate DAG & file size (`tools/lint/check_crate_deps.sh`):** Acyclic 10-crate dependency graph; only
  `azurose-bridge` carries `flutter_rust_bridge` and `uniffi`; 600-line soft limit for new/edited Rust files.

### Performance Discipline
- **Bounded image & blur cost:** Decode covers via `CoverImage` width buckets (`maxCacheWidth: 64` for blurred
  backdrops); keep `ImageFiltered` blurs inside per-child `RepaintBoundary` layers; clear `ImageCache` on
  background/hide.
- **Tick isolation:** Route playback position ticks through `playbackPositionProvider` (`ValueNotifier<double>`)
  into local `ValueListenableBuilder`s inside `RepaintBoundary` widgets — never rebuild bars or pages per tick.
- **Lazy builds & scrolling:** Cache light/dark `ThemeData` lazily per active brightness; set
  `addAutomaticKeepAlives: false` on large scrollable lists; avoid allocating temporary collections inside
  `build()`.

---

## 5. Verification Workflow

Verify via CI (`.github/workflows/{rust,flutter,windows,android,ios}.yml`) or, when running locally:

```bash
export PATH="$HOME/develop/flutter/bin:$PATH"

# 1. Rust lints & tests
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --locked --all-features -- -D warnings
cargo clippy --workspace --all-targets --locked --no-default-features -- -D warnings
cargo test --workspace --locked
cargo test --workspace --locked --all-features

# 2. Flutter analyze & tests (zero warnings)
(cd app && flutter analyze && flutter test)
(cd packages/azurose_ui && flutter analyze && flutter test)

# 3. Structure, contract & FRB freshness checks (lightweight, runnable locally)
dart tools/lint/check_dart_imports.dart --self-test && dart tools/lint/check_dart_imports.dart
tools/lint/check_crate_deps.sh --self-test && tools/lint/check_crate_deps.sh
tools/lint/check_feature_readmes.sh --self-test && tools/lint/check_feature_readmes.sh
tools/android/verify-upgrade-contract.sh --self-test && tools/android/verify-upgrade-contract.sh
python3 tools/perf/check_budgets.py --self-test
tools/ci/check_frb_codegen.sh

# 4. Linux release build & distribution packages
(cd app && flutter build linux --release --split-debug-info=build/debug-info)
packaging/linux/package-all.sh
packaging/linux/verify-packaging.sh
```
