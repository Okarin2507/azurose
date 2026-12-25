# Azurose — Contributor & Agent Guideline

> Fast-onboarding reference and quick-research index for human contributors and AI coding agents.
> For the full system design, data flows, and diagrams, see [`docs/Architect.md`](docs/Architect.md).
>
> **Migration status (G1, 2026-12-12; P3 complete; WP4.1 bridge; WP6.1 USB crate):** the workspace has nine crates
> (`azurose-core`, `azurose-engine`, `azurose-bridge`, `azurose-cli`, `azurose-audio-mpv`,
> `azurose-audio-linux`, `azurose-online`, `azurose-platform-linux`, `azurose-usb`); `azurose-engine` owns the
> authoritative `Command`/`Event{seq}`/`Snapshot` protocol, `azurose-cli` is the headless host,
> `azurose-bridge` is the Flutter (frb v2) host and `azurose-usb` is the Android/Linux USB audio backend.
> The iced app moved to `legacy/desktop-iced/` and the
> Compose app to `legacy/android/`; both are frozen, out of the Cargo workspace and built only from
> their tags (`legacy-desktop-1.0.0`, `legacy-android-1.0.1`). Everything below about the iced app,
> `cargo build -p azurose-app` and the iced `AZUROSE_SHOT` (`devshot.rs`) harness applies to such a
> checkout; `packaging/linux/*` now packages the Flutter bundle (WP5.10). The Flutter app replaces
> iced across P4–P5 (`docs/FLUTTER_MIGRATION_PLAN.md`); its own screenshot mode lives in
> `app/lib/app/shot/` and `tools/shot/`.

---

## 1. Quick Mental Model

Azurose is a **native Linux music player** written in Rust 2024 (`1.89+`) on `libmpv`, `PipeWire` and `ALSA`. One
UI-agnostic owner (`azurose-engine`) holds all authoritative state: a host sends `Command`s, reads sequenced
`Event`s and starts from a `Snapshot`. A host wires the platform pieces itself: `azurose-cli` today, the Flutter
bridge from P4. The 1.0 UIs (iced desktop, Compose Android) are frozen under `legacy/` and are not built.

| Crate | Owns | Forbidden Dependencies |
|---|---|---|
| `crates/azurose-core` | Domain models, atomic JSON stores (`.bak`), parallel scanner (`scanner/`), cover cache (`covers/`), M3U/ZIP64 and backup I/O, smart playlists, lyrics parser, tag writer (path backend always, fd backend behind `fd-io`), folder watcher (`fs-watch`), 32-band PEQ math (`peq.rs`), Unicode folding and word-AND search keys (`library_view/search.rs`, `unicode-normalization`), in-process `r128` with the Symphonia decoder (`rg-scan`) and the legacy `rsgain` runner (`rsgain`), DSD containers/decimation (`dsd`), listening history/recaps, Material 3 `ui_scheme`, the **audio backend contract** (`backend/`: `PlaybackBackend`, `BackendCaps`, `MediaItem`, `DspChain`, `OutputRequest`, `BackendEvent`, `SilentBackend`) and the **platform contract** (`platform.rs`: `PlatformServices`, `PlatformEvent`, `MediaSession`, `RenderTier`, `NullPlatform`, std only). | `iced`, audio implementation, D-Bus, network |
| `crates/azurose-engine` | Authoritative playback/queue/settings state: `Command`/`Event{seq}`/`Snapshot` protocol (`protocol/`), the coordinator actor (`coordinator.rs`), domain handlers (`handlers/`), the two-section O-15 queue (`queue/`), crossfade policy and active-fade state (`crossfade/`), paged and filtered queries (`queries/`, GAP-Q1) with key-based scope resolution for playback (`scope_tracks` and natural/album-grid orders, GAP-B1), online lyrics/cover searches, the artist-picture path read and the playlist-link preview (`queries/online.rs`, WP5.16c: GAP-B2/B3/B4), YouTube Music queries (`Engine::ytm_*` in `queries/ytm.rs`, WP10.2b: `QueryRequest::YtmAuth`, `ReportAuthExpired`, `YtmQueryError`) plus the matching apply/set/change/reset/refresh/create commands in the lyrics, library and playlists handlers, persist worker, listen writer and tick/seek policy, attach (`subscribe` → snapshot → `seq > snapshot.seq`, `ResyncRequired` when a subscriber falls behind). The snapshot carries the YTM fields `ytm_compiled`, `ytm_auth` (`YtmAuthUiState.account_name`), `ytm_auth_importing`, `ytm_resolving` and `ytm_video`. Audio reaches it only through `core::backend::PlaybackBackend`; platform I/O only through `core::platform::PlatformServices`. Depends on `azurose-core` and `azurose-online` (Discord RPC and online lookups). | `iced`, any UI/app or bridge type, the audio crates, `azurose-platform-linux` |
| `crates/azurose-audio-mpv` | `MpvBackend` (the desktop `PlaybackBackend`: one push-based worker thread owning the main `libmpv` engine, the spare-instance crossfade, Direct ALSA + PipeWire bridge + hardware mixer, the output menu, the bit-perfect verdict, PEQ/ReplayGain/volume staging), the `libmpv` engine (`mpv_engine/`) and the software video frame slot (`video.rs`). | `iced`, the engine (`azurose-audio-linux` only under `cfg(target_os = "linux")`) |
| `crates/azurose-audio-linux` | Direct ALSA probing and output (`alsa_direct.rs`), hardware mixer (`alsa_mixer.rs`), PipeWire virtual volume bridge (`pipewire_bridge.rs`, feature `pipewire-bridge`), ALSA D-Bus device reservation (`device_reservation.rs`). | `azurose-core`, `iced` |
| `crates/azurose-online` | Discord Rich Presence (`discord_rpc/`), online artwork/lyrics/public-playlist lookups, YouTube Music (`ytm/`: Innertube discovery, pure-Rust `PureRustResolver` stream resolution, browser cookie import; feature `ytm`, off by default — `azurose-bridge` auto-enables `azurose-engine/ytm` on non-iOS targets, iOS opts in). | `iced` |
| `crates/azurose-platform-linux` | `LinuxPlatform` (`core::platform::PlatformServices`): MPRIS2 (`mpris.rs`), StatusNotifierItem tray (`tray.rs`, feature `tray`), single-instance socket, power-profile render tiers, XDG colour scheme; plus XDG portals (`portal.rs`, feature `portal`), hybrid GPU policy (`gpu_policy.rs`) and the glibc malloc arena cap (`malloc_tuning.rs`). | `iced`, `azurose-engine` |
| `crates/azurose-usb` | Android/Linux userspace USB Audio Class 1.0/2.0 (`descriptors.rs`, `uac.rs`, `format.rs`, `stream.rs`, `timing.rs`, `usbfs.rs`): bit-exact PCM, native DSD/DoP, asynchronous feedback and UAC hardware volume over `usbdevfs`. The Android service supplies the claimed file descriptor; a host build runs its parser/format tests. | `iced`, `azurose-core`, non-Linux/Android OS |
| `crates/azurose-bridge` | The one native library, two faces: the Flutter (frb v2) host (`init` with the `MpvBackend` + `LinuxPlatform` wiring on Linux, silent elsewhere unless a foreign backend is registered; the attach stream starting with a snapshot and re-attaching on lag; transport/queue commands; paged library/queue/search/stats reads; collections, recap, cover seed, PEQ profiles, typed settings, the WP5.16c online surface, and the WP10.2b YouTube Music surface `api/ytm.rs` auto-enabling `azurose-engine/ytm` on non-iOS targets) and the uniffi face (`src/uniffi_api/`: `MobilePlaybackBackend` foreign trait + `ForeignBackend`, engine twins for the Android media service, USB/DSD/R128 wrappers). Both faces share the one engine slot. Engine/core types are mirrored or projected into thin DTOs; paths (never image bytes) and pages (never whole libraries) cross the FFI. | `iced`, any UI type, `azurose-audio-linux`, `azurose-online`; changing engine state directly; calling the blocking uniffi twins from backend callbacks |
| `crates/azurose-cli` | Headless host for the engine (`azurose-cli` binary): builds `MpvBackend` or the deterministic silent backend and `NullPlatform`/`LinuxPlatform`, runs `play` and `devices`, prints `--events` as `seq=<n> <domain>.<event> {json}`, and refuses the real `~/.azurose` without `--allow-real-app-dir`. | — |
| `legacy/desktop-iced`, `legacy/android` | Frozen 1.0 apps (iced `azurose-app` 1.0.0, Compose 1.0.1). Out of the workspace; built only from their tags. | — |

---

## 2. Non-Negotiable Invariants

1. **Never block the UI thread.** UI code (Flutter widgets and providers; in the frozen iced app `App::update`/`App::view`) must never perform disk I/O, network requests, audio calls, or heavy CPU work. Send an engine `Command` or call an async engine query; the engine runs blocking work on its own runtime (`spawn_blocking`).
2. **Coordinator is the single source of truth.** The UI never mutates authoritative playback, queue, library, collection, stats, settings, or session state directly. In the new engine, send a `Command` and apply `Event`s on top of the attached `Snapshot`; in the frozen iced app, wire `Message → ControllerCommand → Coordinator → ControllerEvent → App` mirror update.
3. **`Track.id` is a stable, opaque local ID (ADR 0002).** Linux, Windows and Android keep the absolute path (Android SAF documents keep the frozen `/saf/<documentId>` form, with the `content://` URI in `src`); iOS uses `root:<rootId>/<relPath>`. It keys playlists, favorites, stats, sessions, listens, and backup ZIPs. Core never parses an ID to open a file: `scanner::TrackSource` owns keys, opening and existence (`scanner::TrackLocator` resolves a `root:` ID; file access goes through `Track::local_path()`), and `playlist_io::TrackPathMapper` (case-insensitive on every platform) maps foreign IDs on import and after a scan. Never introduce synthetic IDs for local tracks (YouTube Music items stay strictly isolated at the `PlayableTrack` playback boundary).
4. **Preserve on-disk & Android contracts.**
   - `library.json` and `native-collections.json` use `camelCase`; settings, stats, and session files use `PascalCase` (unknown keys round-trip through `extra`).
   - All core stores use `core::json_store` atomic writes + `.bak` recovery.
   - `crates/azurose-core/src/ui_scheme.rs` and its golden test stay identical with **Azurose for Android**.
   - Keep Android-compatible ZIP backup entry names (`native-collections.json`, `native-stats.json`, `native-settings.json`, `listens/<year>.jsonl`, `native_pl_*`, `c_<hex>.*`) and `CoverPaths::hash_name`.
5. **Preserve archive & playlist security boundaries.** Keep CRC32 checks, path-traversal/absolute-path rejection, entry/size/compression-ratio limits, and encryption rejection in `core::zip_archive`, `core::playlist_io` and `core::backup`.
6. **Respect Cargo feature flags.** `azurose-core` defaults to **no features** (the lean, portable build): `fs-watch`, `dsd`, `rg-scan`, `rsgain`, `fd-io`. `azurose-audio-mpv` and `azurose-audio-linux` default to `pipewire-bridge`, `azurose-platform-linux` to `tray` and `portal`, `azurose-engine` to `rg-scan` (it has no audio- or platform-crate dependency to forward), and `azurose-online` to no features (`ytm` is opt-in in the engine/online crates; `azurose-bridge` auto-enables `azurose-engine/ytm` on non-iOS targets while iOS opts in per D-24). Every combination must compile and pass `clippy -D warnings`, and the default core tree must not contain `notify`, `tokio` or `symphonia` (hence the std-only `core::platform`).
7. **Tests never touch `~/.azurose`.** Use `AZUROSE_APPDIR` or `paths::with_test_app_dir`. Hardware/network tests remain `#[ignore]`.
8. **Release naming.** Always `Azurose X.Y.Z` — never append `(Linux)` or `(Linux x64)`.
9. **Keep docs synchronized.** Any change to module boundaries, message flow, storage formats, or subsystem behavior must update `docs/Architect.md` (and `Guideline.md` / `README.md` if user- or contributor-facing) in the same commit.

---

## 3. Quick-Research Index (Where to Look)

Use this table to jump straight to the right module before searching the repo:

| Area / Task | Start Here |
|---|---|
| **Engine protocol, runtime & attach** | `crates/azurose-engine/src/{lib,runtime,attach,emit}.rs`, `protocol/{command,event,snapshot,types}.rs`, `protocol/command/*.rs`, `protocol/event/*.rs` |
| **Coordinator, handlers & persistence** | `crates/azurose-engine/src/coordinator.rs`, `coordinator/{bootstrap,shutdown,snapshot}.rs`, `handlers/`, `persist.rs`, `undo.rs` (single-slot undo), `early_signal.rs` (SIGTERM latch), `listen_writer.rs` |
| **Paged queries, search & snapshot** | `crates/azurose-engine/src/protocol/query.rs` (DTOs, caps), `src/queries/{dataset,cache,pages,filters,scope,search,requests}.rs` (published `LibraryFeed`, cache, filtered pages, the folded search index, `scope_tracks`), `src/coordinator/snapshot.rs`, `crates/azurose-core/src/library_view/` (sort/fold/search/artist grouping) |
| **Platform boundary (`PlatformServices`)** | `crates/azurose-core/src/platform.rs` (trait, `PlatformEvent`, `MediaSession`, `RenderTier`, `NullPlatform`), `crates/azurose-engine/src/handlers/integrations.rs` (publish + event mapping), `crates/azurose-platform-linux/src/linux_platform.rs` |
| **Queue (two-section O-15) & sessions** | `crates/azurose-engine/src/queue/`, `crates/azurose-core/src/session.rs`, `contracts/fixtures/session-v2/` |
| **Headless host & wiring** | `crates/azurose-cli/src/{main,args,host,run}.rs` (`play`, `devices`, `--events`, `--backend`, `--platform`) |
| **Flutter bridge (frb v2, Dart API)** | `crates/azurose-bridge/src/lib.rs`, `api/mod.rs`, `api/{engine,stream,snapshot,player,library,lyrics,playlists,search,stats,settings,theme,peq,tags,audio,ytm}.rs`, `api/event.rs`, `api/event/{audio,collections,engine,history,library,lyrics,platform,settings,tags,transport,ytm}.rs`, `app/lib/src/rust/` (generated; never edit), `flutter_rust_bridge.yaml` |
| **Playback backend contract** | `crates/azurose-core/src/backend/` (`PlaybackBackend`, `BackendCaps`, `BackendEvent`, `MediaItem`, `DspChain`, `OutputRequest`, `SilentBackend`); `crates/azurose-engine/src/backend.rs` re-exports it |
| **Android/Linux USB audio** | `crates/azurose-usb/src/{lib,descriptors,uac,format,stream,usbfs,timing,wire,ring}.rs`; the frb/uniffi split is in [`docs/android/ffi-classification.md`](docs/android/ffi-classification.md); Kotlin glue ported in WP6.2 to `packages/azurose_platform/android/.../playback/{usb,dsd,dsp}` (legacy copies remain frozen under `legacy/`) |
| **Android library source** | `packages/azurose_platform/android/.../data/library/` (MediaStore/SAF feed, `UriOpener`, MediaCodec R128) → `crates/azurose-bridge/src/uniffi_api/library_feed.rs` → engine `handlers/library/{scan,external}.rs` over core `scanner::ExternalFeed` (WP6.4) |
| **Transport, queue & crossfade** | `crates/azurose-engine/src/handlers/playback{,/events,/crossfade,/gapless,/queue}.rs`, `crossfade/{policy,state}.rs` → `crates/azurose-audio-mpv/src/backend/{mod,crossfade,worker}.rs` |
| **Output devices, Direct ALSA, PipeWire bridge** | `crates/azurose-engine/src/handlers/audio/` (settings, notices, protocol) → `crates/azurose-audio-mpv/src/backend/{devices.rs,direct/}` → `crates/azurose-audio-linux/src/{alsa_direct,alsa_mixer,pipewire_bridge}.rs` |
| **32-band Parametric EQ** | `crates/azurose-core/src/peq.rs`, `crates/azurose-audio-mpv/src/mpv_engine/equalizer.rs`, `crates/azurose-engine/src/handlers/audio/dsp.rs` |
| **Library scan, watcher & tags** | `crates/azurose-engine/src/handlers/library{,/maintenance}.rs`, `crates/azurose-core/src/{scanner/,watcher.rs,tag_writer.rs}` (`watcher.rs` behind `fs-watch`, fd backend behind `fd-io`) |
| **ReplayGain (r128 + apply, library-wide and album-scoped)** | `crates/azurose-core/src/{r128/,replaygain/}` (`replaygain::decode` behind `rg-scan`, runner behind `rsgain`), `crates/azurose-engine/src/handlers/replaygain/` (`ScanReplayGain`, `ScanReplayGainAlbum`); playback gain in `models::ReplayGain` |
| **Covers, artist art & online fetchers** | `crates/azurose-core/src/covers/`, `crates/azurose-core/src/{artist_images.rs,listen_art_cache.rs}`, `crates/azurose-online/src/artwork_lookup/`, `crates/azurose-online/src/lyrics_lookup/` |
| **Playlists, smart rules & M3U/ZIP** | `crates/azurose-engine/src/handlers/playlists.rs`, `crates/azurose-core/src/{collections.rs,smart.rs,backup/,playlist_io/,zip_archive/}`, `crates/azurose-online/src/playlist_import.rs` |
| **Listening history, Stats & Recaps** | `crates/azurose-engine/src/handlers/listens/`, `crates/azurose-core/src/{listens/,stats.rs}` |
| **Lyrics** | `crates/azurose-engine/src/handlers/lyrics{,/batch}.rs`, `crates/azurose-core/src/lyrics.rs`, `crates/azurose-online/src/lyrics_lookup/` |
| **YouTube Music (queries, audio, MV, cookies, lyrics)** | `crates/azurose-engine/src/queries/{ytm,ytm_convert}.rs`, `protocol/query_ytm.rs`, `handlers/{ytm,ytm_video}.rs`, `crates/azurose-online/src/ytm/` (feature `ytm`: `InnertubeClient`, pure-Rust `PureRustResolver` in `stream.rs`), `crates/azurose-bridge/src/{api/ytm.rs,video_ffi.rs}`, `crates/azurose-audio-mpv/src/video.rs`, `app/lib/features/player/{application/video_texture_controller.dart,presentation/widgets/music_video_surface.dart}`, `app/linux/runner/azurose_video_texture.{h,cc}`, `packages/azurose_platform/android/src/main/kotlin/dev/okarin/azurose/playback/AndroidVideoTextureChannel.kt`, `crates/azurose-core/src/ytm_contract.rs` |
| **Desktop integration (MPRIS, tray, power, portals, GPU, RPC)** | `crates/azurose-platform-linux/src/{linux_platform,mpris,tray,portal,gpu_policy,power_profile,single_instance,malloc_tuning}.rs`, `crates/azurose-engine/src/handlers/integrations.rs`, `crates/azurose-online/src/discord_rpc/`, `crates/azurose-audio-linux/src/device_reservation.rs` |
| **Flutter theme layer (`azurose_ui`, P4–P7)** | `packages/azurose_ui/lib/{theme,adaptive,widgets,icons,scroll}/` (theme, adaptive scaffold, WP5.0 composites: cover, album card, track row, now-playing, action menu, Material Symbols constants), `packages/azurose_ui/README.md`, bundled font subsets with `tool/subset_roboto.sh` and `tool/subset_symbols.sh` |
| **Flutter app (`app/`, P4–P7)** | `app/lib/main.dart` (bootstrap), `app/lib/app/` (router, shell, shortcuts, lifecycle, clean exit), `app/lib/core/{bridge,state,actions,platform,l10n,util}/` (the one catalogue for every row/card/queue menu and the Undo snackbar queue), `app/lib/features/<feature>/{application,presentation}/`, `app/lib/src/rust/` (generated; never edit), `app/linux/runner/` (`azurose_preinit` before GTK), `app/android/` (Flutter Android runner), `app/ios/` (Flutter iOS runner: Info.plist background audio + Files sharing, Podfile 15.0; see `docs/IOS_SIDELOAD.md`), `app/rust_builder/` (Cargokit, including the iOS podspec) |
| **Frozen 1.0 apps (iced desktop, Compose Android)** | `legacy/desktop-iced/src/`, `legacy/android/` — reference only; not built from `dev` |
| **Screenshot harness & packaging** | `app/lib/app/shot/` (Flutter `AZUROSE_SHOT`, WP4.5), `tools/shot/` (headless runner + launch matrix), `app/test/goldens/` (widget goldens), `legacy/desktop-iced/src/devshot.rs` (tag `legacy-desktop-1.0.0` only), `packaging/linux/` |

---

## 4. UI / UX & Modular Extension Standards

Azurose uses a **borderless Material 3 Expressive** aesthetic tuned for crisp GPU rendering without MSAA (`.antialiasing(false)`):

- **Compose from `crate::ui` and `crate::theme::t()`** — never construct raw `iced::widget::button` (always use `crate::motion::button` via `ui::*` helpers) and never hardcode hex colors.
- **No jagged 1px rounded borders at rest.** Secondary actions use `ui::surface_button` (`surface_container_high`), filter chips use `ui::filter_chip` (borderless capsules), destructive actions use `ui::danger_button` (`error_container` / `error`), and segmented controls use `ui::segmented_buttons` / `ui::media_segmented_buttons` (floating pill track with symmetric equal-width segments). Reserve stroke borders for active focus rings (`1.5px primary`) and rectangular window chrome.
- **Always provide hover tooltips.** Wrap every icon button, action pill, and control in `ui::m3_tooltip`, including keyboard shortcut hints where applicable (e.g. `Play (Space)`, `Shuffle: On (Ctrl+S)`).
- **Adding a new Setting:** add the field to `azurose-core::settings::AppSettings` (PascalCase serde, lenient fallback), wire `Message` → `ControllerCommand::UpdateSettings`, and place the row in the matching module under `features/settings/{general,library,online}.rs` using `ui::setting_row(label, inline_subtitle, full_tooltip, control)`.
- **Adding a new Keyboard Shortcut:** wire the handler in `app/shortcuts.rs` and add the entry to `SHORTCUT_GROUPS` in `features/settings/shortcuts.rs` (automatically reflected in both **Settings → Shortcuts** and the `?` overlay modal).
- **Adding a new Feature / Future Plugin Tab:** create a self-contained module under `features/<name>/`, register its navigation metadata in `features/shell/topbar.rs::visible_nav_tabs`, and route its page view in `features/mod.rs::render_app`.

---

## 5. Standard Verification Workflow

Run before every commit or pull request on `dev` / `phase/**` (the Flutter app is the product tree;
see `docs/DEVELOPMENT.md` §2–§3 for the full setup):

```bash
export PATH="$HOME/develop/flutter/bin:$PATH"   # Dart and Flutter

# 1. Rust tests and clippy (the rust.yml matrix; the iced app is not part of the workspace)
cargo test --workspace --locked
cargo test --workspace --locked --all-features
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --locked --all-features -- -D warnings
cargo clippy --workspace --all-targets --locked --no-default-features -- -D warnings

# 2. Flutter analysis and tests (CI allows zero warnings in both packages)
(cd app && flutter analyze && flutter test)
(cd packages/azurose_ui && flutter analyze && flutter test)

# 3. Linux release build (Cargokit builds the bridge; bundle in app/build/linux/x64/release/bundle/)
(cd app && flutter build linux --release)

# 4. §3.8 structure checks, with their fixture self-tests (tools/lint/README.md)
dart tools/lint/check_dart_imports.dart --self-test
tools/lint/check_crate_deps.sh --self-test
tools/lint/check_feature_readmes.sh --self-test
dart tools/lint/check_dart_imports.dart
tools/lint/check_crate_deps.sh
tools/lint/check_feature_readmes.sh

# 5. Committed frb bindings must match the pinned codegen (2.13.0)
tools/ci/check_frb_codegen.sh

# 6. Performance: the budget checker's self-test, then a real measurement (tools/perf/README.md)
python3 tools/perf/check_budgets.py --self-test
python3 tools/perf/gen_library.py --out /tmp/azurose-perf --albums 200 --tracks 3
AZUROSE_APPDIR=/tmp/azurose-perf \
  tools/perf/linux-measure.sh --cmd "$PWD/app/build/linux/x64/release/bundle/azurose" \
  --label idle --duration 30 --summary /tmp/azurose-perf/idle.summary --out /tmp/azurose-perf/idle.csv
python3 tools/perf/check_budgets.py --summary /tmp/azurose-perf/idle.summary
```

Every checker has a `--self-test`; run it when you change the checker or its fixtures. Never point
a measurement or a manual run at `~/.azurose`: use `AZUROSE_APPDIR` or a scratch directory.

The iced app (`azurose-app`) is frozen under tag `legacy-desktop-1.0.0` in `legacy/desktop-iced/`
and its `AZUROSE_SHOT`/`devshot.rs` screenshot harness only applies to a checkout of that tag; do
not build `cargo build -p azurose-app` from `dev`. The same holds for the frozen Compose app in
`legacy/android/` (tag `legacy-android-1.0.1`). The Flutter app's screenshot mode and goldens are
documented in `docs/DEVELOPMENT.md` §6 and `tools/shot/README.md`.

### Building Distribution Packages

```bash
# Flutter bundle (WP5.10). Builds the bundle once and produces .tar.gz, .deb, .rpm,
# .pkg.tar.zst + SHA256SUMS.txt in dist/, laid out as /usr/lib/azurose + /usr/bin/azurose.
packaging/linux/package-all.sh

# Reuse an existing app/build/linux/*/release/bundle:
SKIP_BUILD=1 packaging/linux/package-all.sh

# Verify the layout, bundle tree, GTK3 dependency and install/uninstall path (no root):
packaging/linux/verify-packaging.sh
```

The tag release job (title `Azurose X.Y.Z`) still comes back at P7; until then these scripts
produce the packages locally.
