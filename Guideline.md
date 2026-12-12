# Azurose — Contributor & Agent Guideline

> Fast-onboarding reference and quick-research index for human contributors and AI coding agents.
> For the full system design, data flows, and diagrams, see [`docs/Architect.md`](docs/Architect.md).
>
> **Migration status (G1, 2026-12-12; P3 engine extraction in progress):** the iced app (`azurose-app`) moved to
> `legacy/desktop-iced/`; it is out of the Cargo workspace and is not built. The workspace now has six crates
> (`azurose-core`, `azurose-engine`, `azurose-audio-mpv`, `azurose-audio-linux`, `azurose-online`,
> `azurose-platform-linux`); `azurose-engine` owns the authoritative `Command`/`Event{seq}`/`Snapshot` protocol.
> Everything below about the iced app,
> `cargo build -p azurose-app`, the `AZUROSE_SHOT` harness and
> the Linux packages applies to a checkout of the tag `legacy-desktop-1.0.0`, where the app is at `crates/azurose-app`
> (paths below use its new location, `legacy/desktop-iced/`). The Flutter app replaces it (`docs/FLUTTER_MIGRATION_PLAN.md`).

---

## 1. Quick Mental Model

Azurose is a **single-binary native Linux music player** built with Rust 2024 (`1.89+`), `libmpv`, `PipeWire`, and
`ALSA`; the shipping 1.0 UI is the frozen iced 0.14 app in `legacy/desktop-iced/`, which Flutter replaces (P4+).

| Crate | Owns | Forbidden Dependencies |
|---|---|---|
| `crates/azurose-core` | Domain models, atomic JSON stores (`.bak`), scanner, cover cache, M3U/ZIP64 I/O, smart playlists, lyrics parser, tag writer (path backend always, fd backend behind `fd-io`), folder watcher (`fs-watch`), 32-band PEQ math, in-process `r128` with the Symphonia decoder (`rg-scan`) and the legacy `rsgain` runner (`rsgain`), listening history/recaps, Material 3 `ui_scheme`, the **`backend` contract** (`PlaybackBackend`, `BackendCaps`, `MediaItem`, `DspChain`, `BackendEvent`, output ids) that every audio implementation follows, and the **`platform` contract** (`PlatformServices`, `PlatformEvent`, `NullPlatform`). | `iced`, audio implementation, D-Bus, network |
| `crates/azurose-engine` | Authoritative playback/queue/settings state: `Command`/`Event{seq}`/`Snapshot` protocol, coordinator actor, domain handlers, two-section O-15 queue, crossfade *policy*, persist worker, listen writer, tick/seek policy, attach (`subscribe` → snapshot → `seq > snapshot.seq`). Audio reaches it only through `core::backend::PlaybackBackend`; platform I/O only through `core::platform::PlatformServices`. Depends on `azurose-core` and `azurose-online` (Discord RPC and online lookups). | `iced`, any UI/app type, the audio crates, `azurose-platform-linux` |
| `crates/azurose-audio-mpv` | `MpvBackend` (the desktop `PlaybackBackend`: main `libmpv` engine, spare-instance crossfade execution, Direct ALSA + PipeWire bridge + hardware mixer, output menu, bit-perfect verdict, PEQ/ReplayGain/volume staging), `libmpv` engine (`mpv_engine/`), software video render slot (`video.rs`). | `iced`; the engine (`azurose-audio-linux` only under `cfg(target_os = "linux")`) |
| `crates/azurose-audio-linux` | Direct ALSA output & hardware mixer, PipeWire virtual volume bridge, ALSA D-Bus device reservation. | `azurose-core`, `iced` |
| `crates/azurose-online` | Discord RPC, online artwork/lyrics/playlist lookups, YouTube Music (feature `ytm`, off until P10). | `iced` |
| `crates/azurose-platform-linux` | `LinuxPlatform` (`core::platform::PlatformServices`): MPRIS2, StatusNotifierItem tray, single-instance socket, power profiles, XDG colour scheme; plus XDG portals, hybrid GPU policy, glibc malloc arena cap. | `iced`, `azurose-engine` |
| `legacy/desktop-iced` | `azurose` binary: modular iced UI (`features/`, `overlays/`, `ui/`, `theme/`, `motion/`), media caches (`media/`), playback queue (`playback/`), and async coordinator (`controller/`). | — |

---

## 2. Non-Negotiable Invariants

1. **Never block the UI thread.** `App::update` and `App::view` must never perform disk I/O, network requests, audio calls, or heavy CPU work. Dispatch via `Task::perform`, `spawn_blocking`, or a `ControllerCommand`.
2. **Coordinator is the single source of truth.** The UI never mutates authoritative playback, queue, library, collection, stats, settings, or session state directly. In the new engine, send a `Command` and apply `Event`s on top of the attached `Snapshot`; in the frozen iced app, wire `Message → ControllerCommand → Coordinator → ControllerEvent → App` mirror update.
3. **`Track.id` is a stable, opaque local ID (ADR 0002).** Linux, Windows and Android keep the absolute path (Android SAF documents keep the frozen `/saf/<documentId>` form, with the `content://` URI in `src`); iOS uses `root:<rootId>/<relPath>`. It keys playlists, favorites, stats, sessions, listens, and backup ZIPs. Core never parses an ID to open a file: `scanner::TrackSource` (the ADR's `TrackLocator`) owns keys, opening and existence, and `playlist_io::TrackPathMapper` (case-insensitive on every platform) maps foreign IDs on import and after a scan. Never introduce synthetic IDs for local tracks (YouTube Music items stay strictly isolated at the `PlayableTrack` playback boundary).
4. **Preserve on-disk & Android contracts.**
   - `library.json` and `native-collections.json` use `camelCase`; settings, stats, and session files use `PascalCase` (unknown keys round-trip through `extra`).
   - All core stores use `core::json_store` atomic writes + `.bak` recovery.
   - `crates/azurose-core/src/ui_scheme.rs` and its golden test stay identical with **Azurose for Android**.
   - Keep Android-compatible ZIP backup entry names (`native-collections.json`, `native-stats.json`, `native-settings.json`, `listens/<year>.jsonl`, `native_pl_*`, `c_<hex>.*`) and `CoverPaths::hash_name`.
5. **Preserve archive & playlist security boundaries.** Keep CRC32 checks, path-traversal/absolute-path rejection, entry/size/compression-ratio limits, and encryption rejection in `core::zip_archive`, `core::playlist_io` and `core::backup`.
6. **Respect Cargo feature flags.** `azurose-core` defaults to **no features** (the lean, portable build): `fs-watch`, `dsd`, `rg-scan`, `rsgain`, `fd-io`. `azurose-audio-mpv` and `azurose-audio-linux` default to `pipewire-bridge`, `azurose-platform-linux` to `tray` and `portal`, `azurose-engine` to `rg-scan` (it has no audio- or platform-crate dependency to forward), and `azurose-online` to no features (`ytm` is opt-in until P10). Every combination must compile and pass `clippy -D warnings`, and the default core tree must not contain `notify`, `tokio` or `symphonia` (hence the std-only `core::platform`).
7. **Tests never touch `~/.azurose`.** Use `AZUROSE_APPDIR` or `paths::with_test_app_dir`. Hardware/network tests remain `#[ignore]`.
8. **Release naming.** Always `Azurose X.Y.Z` — never append `(Linux)` or `(Linux x64)`.
9. **Keep docs synchronized.** Any change to module boundaries, message flow, storage formats, or subsystem behavior must update `docs/Architect.md` (and `Guideline.md` / `README.md` if user- or contributor-facing) in the same commit.

---

## 3. Quick-Research Index (Where to Look)

Use this table to jump straight to the right module before searching the repo:

| Area / Task | Start Here |
|---|---|
| **Engine protocol & coordinator** | `crates/azurose-engine/src/{lib,runtime,coordinator,attach,emit}.rs`, `protocol/{command,event,snapshot}.rs`, `handlers/` |
| **Paged queries, search & snapshot** | `crates/azurose-engine/src/protocol/query.rs` (DTOs, caps), `src/queries/` (published feed, cache, pages), `src/coordinator/snapshot.rs`, `crates/azurose-core/src/library_view/` (sort/fold/search/artist grouping) |
| **Platform boundary (`PlatformServices`)** | `crates/azurose-core/src/platform.rs` (trait, `PlatformEvent`, `NullPlatform`), `crates/azurose-engine/src/handlers/integrations.rs` (publish + event mapping), `crates/azurose-platform-linux/src/linux_platform.rs` |
| **Queue (two-section O-15) & sessions** | `crates/azurose-engine/src/queue/`, `crates/azurose-core/src/session.rs`, `contracts/fixtures/session-v2/` |
| **Entrypoint & module map (frozen iced app)** | `legacy/desktop-iced/src/main.rs` |
| **App state, messages & shortcuts** | `legacy/desktop-iced/src/app/{mod,message,types,shortcuts,window,controller_events}.rs` |
| **Update handlers by domain** | `legacy/desktop-iced/src/app/update_{playback,collections,settings,stats,tags,ytm}.rs` |
| **Coordinator & persistence** | `legacy/desktop-iced/src/controller/{mod,types,persist}.rs` |
| **Playback backend contract** | `azurose-core/src/backend/` (`PlaybackBackend`, `BackendEvent`, `BackendCaps`, `MediaItem`, `DspChain`, outputs); `azurose-engine/src/backend.rs` re-exports it and wraps it in `Player` |
| **Transport, queue & crossfade** | `azurose-engine/src/handlers/playback{,/events,/crossfade,/gapless}.rs`, `crossfade/{policy,state}.rs` → `azurose-audio-mpv/src/backend/{mod,crossfade}.rs` |
| **Output devices, Direct ALSA, PipeWire bridge** | `azurose-engine/src/handlers/audio/` (settings, notices, protocol) → `azurose-audio-mpv/src/backend/{devices,direct}/*` → `azurose-audio-linux/src/{alsa_direct,alsa_mixer,pipewire_bridge}.rs` |
| **32-band Parametric EQ** | `azurose-core/src/peq.rs`, `features/settings/equalizer.rs`, `controller/audio.rs` |
| **Library scan, watcher & tags** | `controller/{library,tags}.rs`, `azurose-core/src/{scanner/,watcher.rs,tag_writer.rs}` (`watcher.rs` behind `fs-watch`, fd backend behind `fd-io`) |
| **ReplayGain (r128 + apply)** | `azurose-core/src/{r128/,replaygain/}` (`replaygain::decode` behind `rg-scan`, runner behind `rsgain`); playback gain in `models::ReplayGain` |
| **Covers, artist art & online fetchers** | `azurose-core/src/covers/`, `media/{covers,cover_fetch,artist_art,listen_art,lyrics_fetch,ytm_art}.rs` |
| **Playlists, smart rules & M3U/ZIP** | `controller/playlists.rs`, `azurose-core/src/{collections.rs,smart.rs,backup/,playlist_io/,zip_archive/}`, `azurose-online/src/playlist_import.rs` |
| **Listening history, Stats & Recaps** | `controller/listens.rs`, `azurose-core/src/listens/`, `features/stats/`, `features/recap/` |
| **YouTube Music (audio, MV, cookies, lyrics)** | `controller/{ytm,ytm_video}.rs`, `azurose-online/src/ytm/` (feature `ytm`), `features/ytm/` |
| **M3 Expressive UI kit & design tokens** | `theme/{mod,tokens,animator,font}.rs`, `ui/{mod,buttons,layout,slider,switch,checkbox,play_button,progress,dropdown,icons,smooth_scroll,reorder,video_surface}.rs`, `motion/` |
| **Window chrome & navigation registry** | `features/mod.rs`, `features/shell/{topbar,player_bar,mini_player,titlebar,widgets,format}.rs` |
| **Settings & Keyboard Shortcuts** | `features/settings/{mod,general,library,online,equalizer,shortcuts}.rs`, `overlays/shortcuts_modal.rs` |
| **Full-Screen player & synced lyrics** | `features/fullscreen/{mod,view,lyrics,reveal}.rs` |
| **Modals, popups, context menus & toasts** | `overlays/{dialogs,popups,context_menu,toasts,cover_picker,lyric_picker,lyrics_batch,smart_modal,tag_editor,shortcuts_modal}.rs` |
| **Desktop integration (MPRIS, tray, GPU, RPC)** | `azurose-core/src/platform.rs`, `azurose-platform-linux/src/{linux_platform,mpris,tray,portal,gpu_policy,power_profile,single_instance}.rs`, `azurose-engine/src/handlers/integrations.rs`, `azurose-online/src/discord_rpc/`, `azurose-audio-linux/src/device_reservation.rs` |
| **Screenshot harness & packaging** | `legacy/desktop-iced/src/devshot.rs`, `packaging/linux/` |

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

Run before every commit or pull request:

```bash
# 1. Unit tests across the 3 workspace crates
cargo test --workspace

# 2. Strict lint across all feature combinations
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-features --all-targets -- -D warnings
cargo clippy --workspace --no-default-features --all-targets -- -D warnings

# 3. Visual verification via built-in screenshot harness (tag legacy-desktop-1.0.0 only; always use a scratch AZUROSE_APPDIR)
cargo build -p azurose-app
AZUROSE_APPDIR=/tmp/az-seed AZUROSE_SHOT=/tmp/az-shots \
  AZUROSE_SHOT_STEPS="lib,detail,settings,settingslibrary,settingsonline,eqpage,settingsshortcuts,fs" \
  ./target/debug/azurose
```

### Building Distribution Packages

```bash
# Tag legacy-desktop-1.0.0 only. Builds target/release/azurose once and produces .tar.gz, .deb, .rpm, .pkg.tar.zst + SHA256SUMS.txt in dist/
packaging/linux/package-all.sh

# Reuse an existing release binary:
SKIP_BUILD=1 packaging/linux/package-all.sh
```
