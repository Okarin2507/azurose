# Azurose — Architecture

> **Scope:** Azurose 2.0 cross-platform monorepo (Linux, Windows, Android, iOS) built on a shared
> Rust 2024 engine (`crates/azurose-*`) and Flutter UI (`app/`, `packages/azurose_ui/`, `packages/azurose_platform/`).
> For quick contributor rules and file lookup, see [`Guideline.md`](../Guideline.md).
> For cross-platform on-disk and upgrade contracts, see [§8 Cross-Platform On-Disk & Upgrade Contracts](#8-cross-platform-on-disk--upgrade-contracts).
> Historical 1.0 releases (iced Linux 1.0.0 and Compose Android 1.0.1) are retired from the active tree and
> preserved under git tags `legacy-desktop-1.0.0` and `legacy-android-1.0.1`; migration records live in
> [`docs/archive/`](archive/).

---

## 1. System Overview

Azurose is a cross-platform music player powered by a shared Rust 2024 workspace and a Flutter client. The Cargo workspace is organized into ten crates with a strict, acyclic dependency flow so domain logic, the engine protocol, the FFI bindings, audio backends, online lookups, and desktop integrations (Linux and Windows) stay cleanly decoupled. A host — `azurose-bridge` for the Flutter app (FRB v2 + UniFFI), `azurose-cli` for the headless harness — is the only crate that wires an audio backend and a platform implementation together. The Flutter app also consumes two local packages: `packages/azurose_ui` (Material 3 Expressive theme, adaptive scaffold, composites, Lenis scroll, bundled font subsets) and `packages/azurose_platform` (Android Media3/USB/SAF & iOS AVAudioEngine/Files native plugin):

```mermaid
flowchart TB
    CLI["azurose-cli<br/>Binary azurose-cli<br/>Headless host: play · seek · next · devices<br/>--events · --backend mpv or silent · --platform null or linux"]
    FLUTTER["Flutter app (app/, Linux · Windows · Android · iOS)<br/>Dart projection store + widgets<br/>commands · event stream · paged queries"]
    BRIDGE["azurose-bridge<br/>frb v2 (Dart): init · send · events · snapshot<br/>paged queries · cover seed · PEQ curve<br/>cdylib + staticlib, D-11 release-ffi"]
    ENGINE["azurose-engine<br/>Command/Event{seq}/Snapshot protocol<br/>Coordinator · two-section queue · paged queries<br/>persist · listens · crossfade policy"]
    AUDIO_MPV["azurose-audio-mpv<br/>MpvBackend (core::backend::PlaybackBackend)<br/>Push worker · libmpv engine · crossfade<br/>Direct ALSA (Linux) · WASAPI Shared/Exclusive (Windows)<br/>PEQ/ReplayGain staging · SW video"]
    AUDIO_LINUX["azurose-audio-linux<br/>Direct ALSA probing & output · hardware mixer<br/>PipeWire volume bridge · device reservation"]
    ONLINE["azurose-online<br/>Discord RPC (Unix socket / Windows named pipe)<br/>artwork, lyrics & playlist lookups<br/>YouTube Music (feature ytm, pure-Rust PureRustResolver)"]
    PLATFORM["azurose-platform-linux<br/>LinuxPlatform: core::platform::PlatformServices<br/>MPRIS2 · tray · power tiers · colour scheme<br/>single instance · portals · GPU policy"]
    PLATFORM_WIN["azurose-platform-windows<br/>WindowsPlatform: core::platform::PlatformServices<br/>WinRT SMTC · Win32 tray · Registry theme<br/>single instance (mutex+pipe) · COM pickers"]
    USB["azurose-usb<br/>Userspace UAC1/UAC2 over usbdevfs<br/>bit-exact PCM · native DSD/DoP<br/>Android/Linux leaf crate (P6)"]
    CORE["azurose-core<br/>Domain models · atomic JSON stores · scanner<br/>covers · smart playlists · ZIP64/M3U I/O<br/>PEQ · R128/ReplayGain · listens & recaps<br/>PlaybackBackend + PlatformServices contracts"]

    ENGINE --> ONLINE
    ENGINE --> CORE
    AUDIO_MPV -->|"Linux only (cfg-gated)"| AUDIO_LINUX
    AUDIO_MPV --> CORE
    ONLINE --> CORE
    PLATFORM --> CORE
    PLATFORM_WIN --> CORE
    CLI --> ENGINE
    CLI --> AUDIO_MPV
    CLI --> PLATFORM
    CLI --> CORE
    FLUTTER --> BRIDGE
    BRIDGE --> ENGINE
    BRIDGE --> CORE
    BRIDGE -.->|"Android uniffi (WP6.2)"| USB
    BRIDGE -->|"EngineOptions.backend"| AUDIO_MPV
    BRIDGE -->|"EngineOptions.platform (Linux)"| PLATFORM
    BRIDGE -->|"EngineOptions.platform (Windows)"| PLATFORM_WIN
```

The frozen 1.0 releases (iced desktop 1.0.0 and Compose Android 1.0.1) are retired from the active tree and preserved under tags `legacy-desktop-1.0.0` and `legacy-android-1.0.1`. `azurose-usb` lives inside the workspace and is exposed to Android Kotlin through `azurose-bridge`'s UniFFI face.

| Crate / package | Core Responsibilities | Forbidden Dependencies |
|---|---|---|
| **`azurose-core`** | Pure domain models, atomic JSON stores (`.bak`), parallel metadata scanner, content-addressed cover cache, hardened ZIP64 & M3U I/O, smart playlist rules, `.lrc` lyrics, crash-safe lofty tag writer (path backend: temp copy + rename in every build; fd backend for SAF descriptors behind `fd-io`: backup, write back, restore on failure; ReplayGain tags per ADR 0003 R3, Opus `R128_*` only; DSD read-only; embedded covers capped at 20 MiB), folder watcher (feature `fs-watch`), 32-band RBJ biquad PEQ math, in-process EBU R128 analysis (`r128/`) and the decoder-agnostic ReplayGain apply pipeline (`replaygain/`: tags + `library.json` cache on every platform, ADR 0003 R4), in-process Symphonia decoding for the scan (`replaygain::decode`) and the Opus decoder added to Symphonia (`opus`), both behind the feature `rg-scan`, DSD container parsing (`dsd_file/`) and DSD→PCM decimation (`dsd_pcm/`) behind the `dsd` feature, YTM contract types always (the YTM code bubble lives in `azurose-online` behind `ytm`), `library_view/` sort, Unicode folding and word-AND search (`unicode-normalization` NFKC/NFKD) and artist-grouping primitives for the engine's paged queries, listening history & recaps, Material 3 `ui_scheme`, the **audio backend contract** (`backend/`: `PlaybackBackend`, `BackendCaps`, `MediaItem`, `DspChain`, `OutputRequest`, `BackendEvent`, plus the no-audio `SilentBackend`; no platform implementation), and the **platform contract** (`platform.rs`: `PlatformServices`, `PlatformEvent`, `PlatformEventSender`, `MediaSession`, `RenderTier`, `NullPlatform`, std only). `flate2` is required in every build because backups need deflate. | `iced`, any audio implementation, D-Bus, network |
| **`azurose-engine`** | UI-agnostic authoritative state: `Command`/`Event{seq}`/`Snapshot` protocol (`protocol/`), the coordinator actor (`coordinator.rs`), handlers per domain (`handlers/`), the two-section O-15 queue (`queue/`), crossfade *policy* and the active-fade state (`crossfade/`), paged queries (`queries/`), persist worker, listen writer and tick/seek policy. Single event sequencer; snapshot/attach with `ResyncRequired`; session v2 mapping. Audio and the output hardware are reached only through `core::backend::PlaybackBackend` (built by the host, started by the coordinator, §2); OS integration only through `core::platform::PlatformServices` (built by the host, started once by the coordinator, §2). Depends on `azurose-core` and `azurose-online` (Discord RPC and online lookups). | `iced`, any UI/app or bridge type, `azurose-audio-mpv`, `azurose-audio-linux`, `azurose-platform-linux`, `azurose-platform-windows` |
| **`azurose-audio-mpv`** | The desktop `PlaybackBackend`: `MpvBackend` (`backend/`) owns one push-based worker thread (`backend/worker.rs`) over the main in-process `libmpv` engine (`mpv_engine/`), executes the engine's crossfades on a spare instance (`backend/crossfade.rs`), owns Direct ALSA on Linux (`backend/direct/`: card reservation, hardware mixer staging, PipeWire volume bridge, output menu, bit-perfect verdict) and WASAPI Shared + Exclusive on Windows (`backend/direct_windows/`: `ao=wasapi`, `audio-exclusive=yes`, `IAudioEndpointVolume` hardware volume/mute with safe downgrade, `backend/wasapi.rs` bit-perfect verdict, `d3d11va-copy` video hwdec), applies PEQ/ReplayGain/volume, and holds the software video frame slot (`video.rs`). Loads `libmpv` (`libmpv-2.dll` exe-dir-first on Windows) dynamically at runtime and uses `azurose-audio-linux` only under `cfg(target_os = "linux")`. | `iced`, `azurose-engine` |
| **`azurose-audio-linux`** | Direct ALSA probing and exclusive output (`alsa_direct.rs`), hardware DAC mixer (`alsa_mixer.rs`), PipeWire virtual-sink bridge (`pipewire_bridge.rs`, feature `pipewire-bridge`) and the ALSA D-Bus device reservation (`device_reservation.rs`). Loads `libasound` dynamically at runtime. | `azurose-core`, `iced` |
| **`azurose-online`** | Network lookups (artwork, artist photos, lyrics, public playlists), Discord Rich Presence (Unix socket on Linux/macOS, `\\.\pipe\discord-ipc-0..9` named pipe on Windows), and YouTube Music (Innertube discovery, pure-Rust `PureRustResolver` stream resolution, browser cookie import) behind the `ytm` feature (off by default in `azurose-online`; the engine forwards it and `azurose-bridge` enables it across Android, iOS, Linux and Windows, while `ytm_enabled` defaults to `false` in user settings). | `iced` |
| **`azurose-platform-linux`** | Linux desktop integration: `LinuxPlatform`, the `core::platform::PlatformServices` implementation (MPRIS2, StatusNotifierItem tray, single-instance Unix socket, power-profiles-daemon tiers, XDG colour scheme), plus XDG portals, hybrid iGPU/dGPU policy and glibc malloc arena cap. | `iced`, `azurose-engine` |
| **`azurose-platform-windows`** | Windows desktop integration (WP8.3): `WindowsPlatform`, the `core::platform::PlatformServices` implementation (WinRT SMTC via `ISystemMediaTransportControlsInterop::GetForWindow`, lazy Win32 `Shell_NotifyIconW` system tray spawned only when enabled, single-instance named mutex + overlapped named pipe with `PIPE_REJECT_REMOTE_CLIENTS`, Registry dark/light theme watcher), HWND handoff (`hwnd.rs`), and STA COM `IFileOpenDialog`/`IFileSaveDialog` pickers (`pickers.rs`). | `iced`, `azurose-engine` |
| **`azurose-usb`** | Android/Linux userspace USB Audio Class 1.0/2.0 output (`descriptors`, `uac`, `format`, `stream`, `timing`, `usbfs`): descriptor parsing, exact-rate clock switching, bit-exact PCM packing, multi-URB isochronous transfers with async feedback, UAC hardware volume, native DSD and DoP. Talks to `usbdevfs` through `libc`; the Android service supplies the claimed file descriptor. Moved from `legacy/android/rust/azurose-usb` in WP6.1. | `iced`, `azurose-core`, `azurose-engine`, any non-Linux/Android OS |
| **`azurose-bridge`** | The Flutter host (P4–P10): the frb v2 API the Dart app calls — `init` (builds `MpvBackend` + `LinuxPlatform` on Linux, `MpvBackend` + `WindowsPlatform` on Windows, `SilentBackend` + `NullPlatform` elsewhere unless a foreign backend is registered), filtered platform logging (`logging.rs`: Android `android_logger` + `tracing/log` and iOS/macOS `oslog`, suppressing `ureq_proto`/`rustls` trace dumps, invoked idempotently from both Dart `init_app` and UniFFI `engine_init`), `send`/transport/queue commands, `events` as a sequenced `StreamSink`, `snapshot`, paged library/queue/search/collections/stats/recap queries, the cover-palette seed, PEQ curve points with the effective preamp (`PeqCurve`) and the typed settings read/save (including persisted `ytm_video_autoplay`) — plus the WP5.5/WP5.16c/WP5.18 settings/online/playlist surfaces, the WP10.2b YouTube Music surface (`api/ytm.rs`: auth commands, `Engine::ytm_*` queries, `YtmQueryError` → dedicated `BridgeErrorCode`s), the desktop video texture C-ABI (`video_ffi.rs`: `azurose_video_generation`, `azurose_video_aspect`, `azurose_video_set_surface_size`, `azurose_video_copy_rgba` over the active `VideoSurface`, panic-guarded and dynamically resolved by the Linux and Windows runners), Windows pre-init (`preinit_windows.rs`: early single-instance claim, HWND handoff for SMTC, Registry first-frame colour scheme), and the uniffi face (`src/uniffi_api/`) for Android (Kotlin) and iOS (Swift, including `MobilePlaybackBackend::enable_video`/`disable_video` for ExoPlayer video output). Engine and core types are mirrored or projected into thin DTOs; paths (never image bytes) and pages (never whole libraries) cross the FFI. Holds no state of its own beyond the engine handle: settings and PEQ reads go through `Engine::settings()`, never a bridge-side cache. | `iced`, any UI type, `azurose-audio-linux`, `azurose-online`; changing engine state directly |
| **`azurose-cli`** | The headless host and reference wiring for the engine: `play` (paths, `--start`, `--shuffle`, `--repeat`, `--crossfade`, `--direct`, `--device`, `--replaygain`, `--seek`, `--next-after`), `devices` (the backend's output menu), `--events` (one line per sequenced event), `--backend mpv\|silent` and `--platform null\|linux`. It owns no state: it builds the backend and platform, sends `Command`s and applies `Event`s. | `iced`, writing engine state directly |
| **`packages/azurose_platform`** (Flutter plugin) | The mobile native platform plugin for Android (WP6.2–WP6.8) and iOS (WP9.4–WP9.6): `android/` hosts the Media3 foreground `AzuroseMediaService`, `AzuroseMobileBackend` (ExoPlayer + `GooglevideoDataSource` chunked 4 MiB range/client-header HTTP source with `GooglevideoPreloadCoordinator` 256 KiB RAM head + on-disk audio buffering, transient chunk retry, and background next-track preloading suppressed during `StreamWithVideo` MV playback + deduplicated `MediaSession` state invalidation + USB Direct bit-perfect/DSD + DSP), `CoverProvider`, permissions, `AndroidDocumentPicker` (SAF `ACTION_OPEN_DOCUMENT` with `ACTION_GET_CONTENT` fallback for HyperOS/MIUI/OEM ROMs, background cache staging with MIME/magic-byte extension recovery, `ACTION_CREATE_DOCUMENT` with `FileObserver` export relay, and `ACTION_OPEN_DOCUMENT_TREE`), embedded YTM WebView sign-in (`YtmSignInActivity`), and uniffi Kotlin bindings; `ios/` hosts the Swift `AzurosePlatformPlugin`, `AzuroseIosBackend` (`AVAudioEngine` gapless/crossfade/`AVAudioUnitEQ`/ReplayGain, never claiming bit-perfect; CoreAudio files and Ogg Vorbis/Opus/DSD tracks decoded by the Rust `IosPcmDecoder` through `IosRustPcmPump` share one gapless queue when their sample rate and channel count match, and consecutive DSD tracks carry the decimator state over with `continue_from`), `IosStreamPlayer` + `IosGooglevideoLoader` (YTM streams: `AVQueuePlayer` gapless/promoted transitions, 4 MiB ranges + 256 KiB RAM head buffer handed to `AVPlayer` as bytes arrive, resumed from the last byte after a dropped connection), `IosAudioSession`, `IosNowPlaying` (`MPNowPlayingInfoCenter`/`MPRemoteCommandCenter`), `IosDocumentPicker` (one `UIDocumentPicker` at a time, every pick ends even when iOS never answers), `IosLibraryRoots` (security-scoped folder bookmarks, picked audio files copied into `Documents/`, other documents and export folders), `IosDiagnostics` (`Documents/azurose-ios-log.txt`), and committed Swift uniffi bindings (`Classes/Generated/`, checked in CI via `tools/ios/generate-uniffi-bindings.sh --check` and linked against the single `rust_lib_azurose` dynamic framework); `lib/azurose_platform.dart` exposes only the thin `dev.okarin.azurose/platform` method channel. | `iced`, queue/playback policy (owned by Rust engine), duplicate static `libazurose_bridge.a` copies |
| **`packages/azurose_ui`** (Flutter) | The Flutter app's Material 3 Expressive theme layer (P4–P7): `buildTheme` (the Expressive `StyleVariant` on the official button themes, the Tonal Spot scheme from the Rust seed, bundled Roboto), the adaptive navigation scaffold by window size class (UX-D2), the shared composites from WP5.0 (`lib/widgets/`: `CoverImage`, `AlbumCard`, `TrackRow`, `NowPlayingSurface`, the lazy `ActionMenu` presenter), the Lenis-style smooth wheel/touchpad scroll (continuous `ScrollActivity`, 1:1 trackpad + kinetic coast, `ScrollGlideScope`) (`lib/scroll/`), the Material Symbols Rounded constants, and the committed Roboto / Material Symbols subsets with their pinned, reproducible tooling (`tool/subset_roboto.sh`, `tool/subset_symbols.sh`). | `iced`; any engine, bridge or platform type; a third-party component kit. It depends only on Flutter and `material_ui`. |
| **`app/`** (Flutter) | The Flutter app on Linux (P4–P5), Windows (P8), Android (WP6.9) and iOS (WP9.1/WP9.3): `main.dart` bootstraps the bridge and the theme; `app/` is the composition root (router, shell, shortcuts, lifecycle); `core/bridge/` wraps frb and is the **only** importer of `lib/src/rust/`, `core/state/` is the projection store (snapshot + events), `core/actions/` is the one action catalogue (player/app groups plus the Track/Album/Artist/Playlist/Queue/Selection item menus and the Undo snackbar queue; every surface renders it), and `features/<feature>/{application,presentation}` are the vertical slices. `linux/runner/` calls the Rust `azurose_preinit` before GTK and hosts the `dev.okarin.azurose/video` channel (`azurose_video_texture.{h,cc}`: `FlPixelBufferTexture` + push frame callback, active only while a music video is shown); `windows/runner/` (P8) calls `azurose_preinit` / `azurose_preinit_initial_dark` + `azurose_register_hwnd` for single-instance/SMTC, implements borderless Win32/DWM chrome, mini-player (`azurose/window`), and wallpaper/DWM accent (`SPI_GETDESKWALLPAPER` + `DWM\AccentColor` in `flutter_window.cpp`), hosts `FlutterDesktopPixelBufferTexture` (`azurose_video_texture.{h,cpp}` on `dev.okarin.azurose/video`), and embeds the ephemeral WebView2 YouTube Music sign-in window (`azurose_ytm_signin.{h,cpp}` on `dev.okarin.azurose/platform`); `android/` is the Flutter Android runner (`MainActivity` registers `AndroidVideoTextureChannel`'s `SurfaceProducer`, plus the Gradle signing and multi-APK versionCode semantics carried from the legacy app); `ios/` is the Flutter iOS runner (`dev.okarin.azurose`, minimum iOS 15.0, `Info.plist` declaring `UIBackgroundModes = [audio]`, `UIFileSharingEnabled` and `LSSupportsOpeningDocumentsInPlace`; `ios.yml` builds the unsigned IPA for free-Apple-ID sideloading documented in `docs/IOS_SIDELOAD.md`); and `rust_builder/` builds `crates/azurose-bridge` with vendored Cargokit (release profile `release-ffi`) for Linux, Windows, Android and iOS (the iOS podspec force-loads the single static library carrying both the frb and uniffi faces into the Runner binary). | `dart:ffi` or generated types outside `core/bridge`; engine/Rust types in widgets; `legacy/` |

### Cargo Feature Flags

`azurose-core` defaults to **no features** (the lean, portable build); `azurose-engine` enables core's `fs-watch`
on desktop targets only (omitted on Android and iOS),
defaults to `rg-scan`, and forwards nothing to the audio or platform crates: `pipewire-bridge` lives in
`azurose-audio-mpv`/`azurose-audio-linux`, and since WP3.4 the engine has no `tray`/`portal` features (they live in
`azurose-platform-linux`). The engine sees the audio only through `core::backend` and the platform only through
`core::platform`. `ytm` stays off by default in `azurose-online`/`azurose-engine`; `azurose-bridge`
enables `azurose-engine/ytm` across all mobile and desktop targets (while runtime `ytm_enabled`
defaults to `false`). Core's own feature matrix still covers the
same combinations, and both `--all-features` and `--no-default-features` must build cleanly and pass clippy.

| Feature | Crate(s) | Default | Purpose |
|---|---|---|---|
| `fs-watch` | `azurose-core` | off (the engine enables it on desktop targets only) | Folder watching (`notify` + `tokio`); gates `watcher.rs` and its re-exports. |
| `dsd` | `azurose-core` | off | DSF/DFF container probing and DSD→PCM decimation (`dsd_file/`, `dsd_pcm/`). |
| `rg-scan` | `azurose-core`, `azurose-engine` | off in core, on in the engine | In-process Symphonia decoding for ReplayGain (`replaygain::decode::measure_file`): FLAC, WAV, MP3, AAC-LC m4a, ALAC m4a, Vorbis, AIFF, and Opus through `symphonia-opus` (`opus.rs`, also used by the iOS `IosPcmDecoder`). ADR 0003 R1. The engine forwards it. |
| `fd-io` | `azurose-core` | off | The tag_writer fd backend (`write_fd`, `RewriteTarget`, `sweep_scratch`) and the ReplayGain apply fd path for Android SAF / iOS security-scoped files. |
| `pipewire-bridge` | `azurose-audio-mpv`, `azurose-audio-linux` | on | PipeWire virtual volume bridge sink for Direct ALSA mode (links `libpipewire`). `azurose-audio-mpv` forwards it to `azurose-audio-linux`. |
| `tray` | `azurose-platform-linux` | on | StatusNotifierItem system tray icon (`ksni`) for background playback. |
| `portal` | `azurose-platform-linux` | on | XDG Desktop Portals (`ashpd`) for native file pickers and live color-scheme tracking. |
| `ytm` | `azurose-online`, `azurose-engine` | off | YouTube Music streaming, official music videos, timed lyrics, Innertube discovery, pure-Rust `PureRustResolver` stream resolution, and browser cookie import. Off by default in `azurose-online`/`azurose-engine`; `azurose-bridge` enables `azurose-engine/ytm` on all mobile and desktop targets (on iOS `ytm_enabled` remains off by default and enabling it requires confirming a responsibility warning dialog). The settings/cache contracts (`YtmQuality`, `YtmVideoMaxHeight`, `is_valid_video_id`) stay in every core build. |

**Panic policy.** The release profile uses `panic = "unwind"` on every platform. Core guards third-party parser
panics with `catch_unwind` (lofty in scanner metadata, cover extraction, lyrics and tag writing; Symphonia in
`replaygain::decode`), and no panic may cross a future FFI boundary: the bridge catches panics and logs them to
`native-error.log` (§8). Never switch a profile to `panic = "abort"`.

---

## 2. Runtime Topology & Message Flow

Azurose isolates hosts from I/O, audio and desktop services using a strict **unidirectional actor
architecture**. Since P3 the authoritative state lives in `azurose-engine`, a UI-agnostic crate:
hosts send `Command`s, read sequenced `Event`s and start from a `Snapshot`. `azurose-cli` is the
first host; the Flutter bridge follows in P4. Nothing under `crates/` depends on iced; the legacy 1.0 iced desktop and Compose Android trees were retired from the working tree (preserved at git tags `legacy-desktop-1.0.0` / `legacy-android-1.0.1`).

```mermaid
flowchart LR
    subgraph HOST["Hosts"]
        Cli["azurose-cli (WP3.6)<br/>Command · Event{seq} · Snapshot"]
        Flutter["Flutter bridge (P4)<br/>Command · Event{seq} · Snapshot"]
    end

    subgraph RT["azurose-engine · Tokio 'azurose-rt' (3 workers, 2s bounded shutdown)"]
        Coord["Coordinator actor<br/>single sequencer · snapshot builder"]
        Persist["Persist Worker<br/>(coalesced atomic writes)"]
        ListenW["Listen Writer<br/>(in-order JSONL append)"]
        Pool["spawn_blocking Pool<br/>(rayon scans, covers, tags, recaps)"]
    end

    subgraph EXT["Native / OS Threads"]
        BACK["MpvBackend (PlaybackBackend)<br/>libmpv main + crossfade spare<br/>Direct ALSA reservation · PipeWire bridge · mixer"]
        PLAT["PlatformServices impl (host)<br/>MPRIS2 · Tray · Power · Colour scheme · Single instance"]
        ONLINE["Discord RPC IPC · online lookups"]
        WATCH["Folder watcher (core fs-watch)"]
    end

    Cli -- "Command (mpsc)" --> Coord
    Coord -- "Event{seq} (broadcast)" --> Cli
    Cli -. "attach: subscribe → Snapshot → drop seq ≤ snapshot.seq" .-> Coord
    Flutter -- "Command (mpsc)" --> Coord
    Coord -- "Event{seq} (broadcast)" --> Flutter
    Coord --> Persist
    Coord --> ListenW
    Coord --> Pool
    Coord -- "commands / MediaItem (mpsc)" --> BACK
    BACK -- "BackendEvent (pushed)" --> Coord
    Coord <-->|"publish / PlatformEvent"| PLAT
    Coord <--> ONLINE
    WATCH --> Coord
```

### Engine Protocol (`crates/azurose-engine`)

- **One sequencer.** Every `Event` carries a `seq` assigned by the coordinator's single `Emitter`.
  Handlers mutate state; off-thread workers send internal result messages to the coordinator and
  never emit protocol events. `seq` is strictly increasing across handlers, workers and
  subscribers.
- **Commands** are grouped in domain enums (`Transport`, `Audio`, `Collections`, `Playlists`,
  `Library`, `Tags`, `Lyrics`, `History`, `Settings`, `Ytm`, `Engine`) and never carry reply
  channels: a command is plain data the P4 bridge can serialize.
- **Attach protocol.** A host calls `Engine::subscribe()`, then `Engine::snapshot()` (or
  `Engine::attach()`, which does both), applies the snapshot and drops buffered events with
  `seq <= snapshot.seq`. `Attached::recv` yields only `seq > snapshot.seq`. The snapshot is built
  inside the actor loop from the state that produced the last event, so `snapshot.seq` is exactly
  the last emitted sequence number; subscribing first guarantees every newer event is buffered for
  the hand-off.
- **Multi-subscriber.** Events fan out through one `tokio::sync::broadcast` buffer
  (`EVENT_BUFFER`, 1024 events). Each host gets its own receiver. A subscriber that falls behind
  receives `EventStreamError::ResyncRequired { skipped }` instead of silently losing events and
  must attach again for a fresh snapshot.
- **Snapshot shape** (`protocol::snapshot`): playback (current `TrackRef` + its `QueueRef` origin,
  playing, position, duration, buffering; `TrackRef` also carries the local file's spec fields —
  codec, sample rate, bits per sample, bitrate kbps, zero/empty for streams — for the full player's
  spec chip, D-28, plus `album_key`/`artist_key` (WP5.6: the library route keys, so the full player's
  Go to album/artist works; the coordinator resolves the album's own artist from its albums, so a
  compilation track never builds a key from the track artist), and every live `CurrentChanged`
  carries the same), queue summary (revision, `play_next_len`/`pos`,
  source kind/title/len/cursor, shuffle, repeat, can-next/previous), audio (volume, muted, output
  id/label, direct, bit-perfect kind and coded reasons), library meta (generation, album/track counts,
  configured library-folder count — zero means no library source exists, which the Flutter UI uses
  with the track count for first-run detection so upgraded installs are never mistaken for a first
  run — restored-from-backup), `settings_generation` (bumped with every `Settings::Saved`),
  `collections_generation` (bumped with every `Collections::Updated`), `stats_generation` (bumped
  with every `Collections::StatsUpdated`), `tick_mode`, and the last platform/audio state the
  actor announced: `devices` (the last `DevicesUpdated` list), `direct_status` (the output chip,
  always computable from the settings and the backend's last status), `stream_info` (the last
  YouTube Music stream), `system_dark` (last `SystemColorScheme`), `tray_available` (last
  `TrayAvailable`), `accent` (last `AccentPaletteChanged`: palette plus queue entry) and `power`
  (last announced `PowerTierChanged`). The snapshot also carries the YouTube Music state:
  `ytm_compiled`, `ytm_auth` (`YtmAuthUiState`: signed-in flag, `account_name`, re-auth reason and
  auth epoch), `ytm_auth_importing`, `ytm_resolving` and `ytm_video`. Sporadic events are recorded
  by the coordinator's single `emit`, so a late attach sees the last value even if the event never
  fires again. Queue lists, library contents, collections, stats, settings structs and recaps are
  **not** in the snapshot; they use the paged queries (WP3.5).
- **Coded status (WP5.16d).** `Engine::Notice` carries an optional stable `NoticeCode` plus named
  `NoticeParam`s (scan/ReplayGain/lyrics/cover/artist-picture/backup/playlist/output/playback and
  similar results; `text` stays the English fallback) and `Coordinator::notice_coded` is the single
  emitter. `DirectStatus`, `StreamInfo` and `AudioSnapshot` carry coded `BitPerfectReason`s next to
  the verdict text (core `backend::BitPerfectStatus::reasons`, classified in
  `azurose-audio-linux::evaluate_bit_perfect`, carried by the mpv backend). When the selected device
  vanishes from a `DevicesChanged`/`RefreshDevices` list, the coordinator emits
  `Audio::OutputDeviceLost { device_id, device_name }` plus a coded notice and leaves the selection
  unchanged for the user to pick another output.
- **Paged queries (WP3.5, `protocol::query`).** Lists are never pushed: a host fetches the rows it
  renders and every page says which generation it was computed from.
  - **Library pages** (`Engine::albums_page`, `Engine::artists_page`, `Engine::tracks_page`,
    `Engine::search`) are answered from an immutable `LibraryFeed` the coordinator publishes
    *before* the matching event is emitted (`Library::Changed`, `Collections::Updated`,
    `Collections::StatsUpdated`), so a query issued after a host saw an event reads a feed at least
    as new as that event. The feed is three `Arc`s (albums, play stats, collections) plus their
    generations and one monotonic `feed_id`; publishing costs only pointer clones plus the id
    increment. An older feed never prunes or replaces orders derived from a newer one.
  - The heavy work runs on the engine runtime's blocking pool (`Handle::spawn_blocking`), never on
    the coordinator and never on the caller's executor: a host may drive a query future from its
    own runtime or a plain thread. Artist grouping (`group_artists`), sorted orders
    (`library_view::sort_albums`/`sort_artists`/`sort_tracks`) and the folded search index are
    built once per library generation and memoised per sort key and stats generation in a query
    cache; smart-playlist evaluations are memoised per (library, stats, collections) generation,
    smart id and local day, so a second page never re-evaluates the rules. A play invalidates the
    played/plays orders only; a `Library::Changed` that carries a new album slice rebuilds the
    dataset and every order, a generation bump with the same slice keeps them. A 25 000-track
    `Tracks` page sorts once (measured 21 ms debug / 4 ms release; a warm page is 0.2 ms) and each
    later page copies one page of DTOs.
  - A query future that a host drops (typically after firing it again for a newer event) sets a
    cancellation flag; a blocking task that has not started yet checks it once and does no work. A
    feed that was replaced between load and hand-off is reloaded in favour of the newest one.
  - **YouTube Music queries (WP10.2b).** `Engine::ytm_*` (`ytm_home`, `ytm_explore`,
    `ytm_library`, `ytm_search`, `ytm_album_detail`, `ytm_playlist_detail`, `ytm_artist_detail`,
    `ytm_set_like_status`, `ytm_detect_browsers`, `ytm_open_in_browser`, `ytm_play_tracks`,
    `ytm_play_next`, `ytm_add_to_queue`) run Innertube/network work on the blocking pool and
    answer `YtmQueryError` (`Disabled` in a build without the `ytm` feature). Each query reads the
    coordinator's current auth context and epoch through `QueryRequest::YtmAuth` (cookie material
    never leaves the engine) and reports an expired session back with
    `Command::Ytm(ReportAuthExpired)`, which drops the session and announces the re-auth notice.
    `ytm_library` fetches liked songs, playlists, saved albums (`FEmusic_liked_albums`) and saved
    artists (`FEmusic_library_corpus_track_artists`) in parallel; an `AuthExpired` from any
    branch is reported, while a non-auth album/artist shelf failure degrades to an empty list.
    The persisted `ytm_video_autoplay` setting seeds Video mode at startup and when updated; the
    runtime Cover/Video toggle stays per-session.
  - `albums_page(sort, filter, offset, limit)`, `artists_page(sort, filter, offset, limit)` and
    `tracks_page(scope, sort, filter, offset, limit)` where `scope` is `All`, `Album(key)`,
    `Artist(key)`, `Playlist(id)`, `Liked` or `SmartPlaylist(id)`, and `search(query)` capped like
    Android 1.0.1 (`MAX_ALBUM_HITS` 60, `MAX_ARTIST_HITS` 60, `MAX_TRACK_HITS` 200) with
    `truncated` flags per group. `sort` orders `All`/`Album`/`Artist`; playlists, the liked list and
    smart playlists keep their collection order (drag order, saved smart sort/limit).
    - **Filters (GAP-Q1, UX-D10).** `AlbumFilter` carries the artist scope, the text field and the
      Favorites / Hi-res / Lossless / DSD / Recently-added chips; `ArtistFilter` has the text field;
      `TrackFilter` has text plus the same five chips. Text matches the tab's own fields — album
      name and album artist, artist name, or track title/artist/album — and every selected chip also
      has to match (chips AND with the text). Recently added means the album's `added_at` (Unix ms)
      is inside 30 days. Hi-res is a lossless file above 16 bit or 48 kHz; the lossless codecs are
      FLAC, ALAC, WAV/PCM, AIFF, WV and APE; DSD has its own chip. Per-track quality flags and
      album-relative track offsets are computed once with the `Dataset`, so a chip page never
      re-parses a codec.
    - **Search and folding (GAP-C1, UX-D17).** `library_view::fold` applies NFKC (full-width Latin,
      half-width katakana, compatibility forms), lowercases, then strips combining marks from Latin
      bases only and maps `đ`/`ø`/`ß`-style letters; hiragana and katakana fold to one form
      (owner decision 2026-12-13: `さくら` matches `サクラ`), while kanji and romaji are never
      transliterated and Thai, Arabic and other non-Latin marks stay significant. `folded_terms`
      splits a query on whitespace and `matches_terms` requires
      every term to match some field (word-AND, substring per term): `beyonce` finds `Beyoncé`,
      `tieng viet` finds `Tiếng Việt`, and `beyonce lemonade` may match one term in the artist and
      the other in the title or album. The folded index is built once per library generation and
      stores album names/album artists, artist names and track title/artist; a track's album name is
      referenced through the album entry instead of copied. A warm 20k–25k-track search is under
      the 50 ms release budget (see the query perf test).
    - **Artist identity stays on the 1.0 key (owner decision 2026-12-14).** `artist_key` and
      `group_artists` use a separate `identity_fold` = `to_lowercase` only, exactly like iced 1.0
      and Android 1.0.1. `Beyonce`/`Beyoncé` and `さくら`/`サクラ` stay distinct artists; artist
      pictures (`artists/{a_,c_}<sha256(key)>.jpg`) and `misses.json` keep finding their files.
      Sort orders *may* use the search `fold` (better reading order, nothing persisted), so
      `Élan` orders as `elan` and hiragana/katakana compare equal; the query tests pin this.
    - **Key-based playback (GAP-B1).** `Engine::scope_tracks(scope, sort, filter)` resolves a scope
      to every `PlayableTrack` in play order plus its `SourceDescriptor` (the display title comes
      from the library). The bridge uses it for `play_scope`, `insert_play_next_scope` and
      `add_scope_to_queue`, so an artist key, playlist id or smart-playlist id crosses the FFI and
      no track list is ever sent in. A null `sort` is the natural order: album → stored disc/track;
      artist → albums oldest first (unknown year last, ties by added time, the iced detail order),
      each in stored order; All → library order; playlists/favorites/smart keep their stored or
      rule order. `TrackScope::Albums { sort, filter }` plays the Albums tab's filtered/sorted grid
      (an album shown by the Favorites or quality chip plays all of its tracks) and
      `TrackScope::AlbumKeys` plays an explicit album selection in the caller's order. The
      favorites source title is "Favorites".
    - An album key is unique within a generation even when two artists share an album name (or
      several albums are `Unknown Album`): it is `name + U+001F + album artist`, and
      `TrackScope::Album` takes exactly that key.
  - **Track resolution for playback** (`Engine::tracks_by_keys(keys)` and
    `Engine::album_tracks(album_key)`) also reads the published feed: the `Dataset`'s
    `Track.id -> (album, track)` map and `album_key -> album` map resolve in library order without
    re-reading `library.json`. Ids that no longer exist are skipped (an unknown album key yields an
    empty list), so a host mimics "play these rows" with one small async call instead of a 34–45 ms
    JSON parse per command.
  - **Actor reads**: `queue_page(section, offset, limit)` (`Page<QueueItem>` with `QueueRef`
    positions, `generation` = queue revision), `recap(request)` (the `RecapSummary` the off-thread
    `ComputeRecap` cached under that request id before `RecapReady`; the cache keeps the newest 8
    summaries and evicts only the oldest), `ui_state()` (the `ui.*` entries of `settings.extra`
    as `(key, JSON text)` pairs, GAP-U1), `collections()` and `stats()` (the payloads the retired
    `Updated(CollectionsData)` / `StatsUpdated(Arc<PlayStats>)` events carried, now fetched on
    demand with their generation), `listens_count()` (the `ListenStore` length — every
    recorded listen, parked until the history has loaded because the store is empty before
    that; the count the clear-history confirmation names), and `settings()` (a clone of the coordinator's authoritative
    `AppSettings`, including `extra` keys and PEQ profiles this build does not edit). These are
    small, must match `seq` exactly, and are answered inside the actor between two events.
    `collections()` returning the whole collections payload is
    a deliberate exception to paging: the collection set is bounded and small (playlists, their
    members and the liked list), unlike the library. Smart-playlist search hits carry `None` for
    their count, and custom playlist hits count only ids still present in the library and carry the
    playlist cover path.
  - **Online queries and commands (WP5.16c, GAP-B2/B3/B4).** Searches are async reads on the
    engine's blocking pool, like the pages: `search_online_lyrics(OnlineLyricsQuery)` runs the
    enabled `azurose-online::lyrics_lookup` providers concurrently and returns deduped
    `OnlineLyricCandidate`s in the iced picker's order (synced first, then a provider's best, then
    LRCLIB/NetEase/KuGou/Lyrics.ovh), each carrying the text applying it would save;
    `search_online_album_covers(artist, album)` does the same over the `artwork_lookup`
    providers (iTunes, Deezer, MusicBrainz, Discogs) in provider order. A search every provider
    answered with nothing is `Ok(vec![])`; failures surface as `OnlineLookupError` only when
    nothing was found. Dropping the future sets the providers' cancellation flag. The mutations
    are commands: `Lyrics::ApplyLyrics { track_id, text, target }` writes the sidecar `.lrc`
    beside the file (`LyricsSaveTarget::Sidecar`, desktop) or the app-private `lyrics_cache/`
    entry (`Cache`, mobile — the host picks, the engine never guesses) and re-emits
    `Lyrics::Updated` when the track is playing. The sidecar target accepts only an existing
    local audio file — SAF (`/saf/…`), `root:…` of a closed root, `content:` URIs, relative
    paths and missing files are rejected without writing — and the lyrics load path checks the cache first
    (`LyricsLoader::load_cached`, the Android `lyrics()` precedence), so a cache-applied entry
    survives `ReloadCurrent`, replays and restarts ahead of sidecar/tag lyrics.
    `Library::SetAlbumCoverFromUrls { album_key,
    urls }` downloads the picker's chosen cover (`download_first`) and stores it through core's
    `LibraryStore::set_album_cover_for(name, artist, …)` (decode + sanity inside core; resolved
    by `(name, artist)` via `resolve_library_key`, so two same-title albums never overwrite
    each other), then reloads the library. WP5.6 adds the picker's local-file and reset paths:
    `Library::SetAlbumCoverFromFile { album_key, image_path }` applies the same core decode and
    size limits to a picked image, and `Library::ResetAlbumCover { album_key }` clears that
    album's cached cover through `LibraryStore::clear_covers` (playlist covers stay pinned), both
    reloading the library and reporting a coded `CoverSet`/`CoverFailed` notice. The lyrics batch
    runs from the bridge too: `Lyrics::StartBatch { job_id, targets, save_mode, skip_existing,
    providers }` takes the live provider switches from the engine's settings and streams
    `Lyrics::BatchProgress`/`BatchFinished`; `CancelBatch` stops it. `Library::PruneMissing { roots }`
    is the O9 Review action (GAP-E5): the engine rescans the reported roots and drops the entries
    whose files are gone.
    `preview_playlist_link_import(url)` validates the URL first, fetches the public Spotify /
    YouTube Music playlist and matches it against the published feed's albums, returning a
    structured `RemotePlaylistPreview` (source, name, matched/unmatched items);
    `Playlists::CreatePlaylistFromLinkImport { name, track_ids }` creates the matched playlist
    through the shared create-with-tracks path, emitting `Collections::Updated`.
  - **Artist pictures (GAP-B3).** `Engine::artist_picture(key)` resolves the on-disk picture
    (custom `c_…` before auto `a_…`) after canonicalizing the input with the 1.0 `artist_key`
    (trim + Unicode lowercase only, never the folded search key — the WP5.16b invariant, so
    1.0.0 `artists/{a_,c_}<sha256(key)>.jpg` files keep resolving). Commands:
    `ChangeArtistPicture { artist_key, image_path }` (path sanity check, then core's
    `save_custom_artist_image`, miss forgotten), `ResetArtistPicture` (custom removed, auto
    fallback reported), `RefreshArtistPicture { artist_key, artist_name }` (that artist's miss
    forgotten, then re-fetched online and stored as the auto picture; a customized picture still
    wins), and `RefreshAllArtistPictures` (the Settings action: every auto picture and miss
    cleared, customized kept). All four emit `Library::ArtistPictureChanged { artist_key, path,
    custom }` (refresh-all emits only its notice) on completion.
  - `Page<T> { items, offset, total, generation }`: `total` counts the whole scope before
    `offset`/`limit`, `offset` is echoed even past the end, `limit == 0` is an empty page, and no
    library page returns more than `MAX_PAGE_LIMIT` (10 000) rows. Queue pages clamp to
    `MAX_QUEUE_PAGE_LIMIT` (500) rows; the queue can hold a whole source, but a host renders a
    screenful.
  - DTOs are plain data (no `Arc`, no player/platform handles): `AlbumSummary` (key, name, artist,
    **artist key** (the single-artist page key, `None` for a collaboration credit; WP5.12),
    year, added, track count, duration, cover paths, quality line), `ArtistSummary` (folded key,
    name, album/track counts, newest added), `TrackSummary` (id, display fields, **artist key**
    (same rule, from the track artist), codec/quality,
    format, **album year and added-at** for the Recently-added chip and the Year/Date-added sorts,
    cover), `QueueItem` (`QueueRef` + `TrackRef`), `PlaylistHit`, `SearchResults`. P4's FRB
    bridge must expose `CollectionsSnapshot` and `RecapSummary` as DTOs (they are fetched on demand
    now and are not pushed events), alongside the paged query types.
- **Playback backend.** The engine never touches mpv, ALSA or PipeWire. The host builds a
  `core::backend::PlaybackBackend` (`MpvBackend` on Linux) and passes it in
  `EngineOptions::backend`; the coordinator starts it with an event sink and hands it `MediaItem`s
  (`load`, `set_next`), transport calls, `DspChain`s and output requests. **Events are pushed, not
  polled**: the backend awaits the main and spare mpv streams and the PipeWire bridge on its own
  worker thread and forwards position, duration, pause, EOF/advance, buffering, stream info,
  output status, devices, volume echoes, failures and `Exited` through the sink as they happen.
  The coordinator keeps one `select!` arm for them and calls `tick` (1 s housekeeping) only for
  genuinely periodic work. Crossfades are split: the engine decides the pair and, for
  `CrossfadeMode::EngineSpare`, starts the 40 ms step (`CrossfadeMath`), the backend fades and
  swaps the spare stream and reports the promoted item; a `CrossfadeMode::BackendDriven` backend
  executes the fade itself after `begin_crossfade` and reports its end with
  `BackendEvent::CrossfadeCompleted` (never through `complete_crossfade`, which is the
  `EngineSpare` path; a stray `Ended` mid-fade is ignored engine-side so the queue cannot
  advance twice, and a backend-originated `Pause` mid-fade cancels the fade, re-arms gapless
  and lets a later position start a new fade — seek/skip/queue edits/output switches cancel
  through the same `cancel_crossfade` the engine already used for `EngineSpare`). Direct
  outputs come in two spellings, both recognised by `OutputId::from_setting` on every
  platform and both gated by `is_direct()` for crossfade/DSP: `DirectAlsa` (`alsa/hw:…`,
  desktop) and `Direct` (a backend-declared direct device, Android's `usb-direct`). A backend
  that does not own a direct id refuses it (`Unsupported`), so the engine's startup/switch
  fallback behaviour is identical whichever platform declared the id; `saved_output_replacement`
  still lets a backend swap a vanished saved device for the system default before selection.
  The trait also exposes
  `MediaSource::Uri` for platform URIs (`content://…`) and
  `OutputRequest::follow_system_volume`, the backend-specific "keep the system volume/media keys
  on the app volume" stage (the mpv desktop path uses the PipeWire bridge). Direct ALSA, the
  hardware volume stage, ReplayGain on the DAC's control and the PipeWire bridge all live in the
  backend; the engine keeps settings, notices, protocol events and session/housekeeping state.
  A host without audio passes `core::backend::SilentBackend`.
- **Two-section queue (O-15).** The user "Play next" section (`play_next`, position) drains before
  the source context (album/playlist/artist/search/radio: descriptor, play order, pre-shuffle
  order, cursor, shuffle). Shuffle and repeat apply to the source only; `Repeat::One` loops the
  current track of either section and `Repeat::All` wraps the source only. Indices are `QueueRef
  { PlayNext(u32) | Source(u32) }`; queue events carry counts and the revision, never the list.
  The user items already played are dropped when the current track leaves the user section for a
  new source, a new insert or a source jump: they are history of a source that is no longer
  playing. A natural advance into the source (or a crossfade into it) keeps the just-played item
  reachable with Previous, as the 1.0 hand line did.
  - **Clearing.** `ClearQueue(All | PlayNext | Source)` keeps its 1.0 meaning: the current track
    goes idle when its section is cleared. `ClearQueue(Upcoming)` (WP5.16a, GAP-E3) keeps the
    current track playing and drops everything that would play after it — the unplayed user items
    and the source tail after the current position — while the played history stays reachable with
    Previous. With nothing playing it equals `All`. The UI's "Clear queue" sends `Upcoming`.
  - **Cross-section moves.** `MoveInQueue` accepts a destination in the other section, whose index
    may be the target section's length (drop at the end). A source item moved into "Play next"
    becomes a user item and re-anchors the user section behind the playing source track; a user
    item moved into the source joins the source context at the drop position (before the
    user-section gap it becomes history, at or after it, upcoming). Moving the current row keeps
    it current and playing; the playing source row dragged into "Play next" re-anchors the user
    section where that row was, so the source track that followed it plays after the section.
    Dropped at the top of "Play next", Previous returns to the source track before it; dropped
    below waiting user items, those items count as played (above the playing row) and Previous
    goes to the last of them.
  - **Undo journal (GAP-E4).** One slot in the coordinator (`crate::undo`) remembers the state a
    remove, clear or move replaced, or a deleted custom or smart playlist (data and list index;
    for a custom playlist also its cover path), for 8 s (`UNDO_WINDOW`; the snackbar is 6 s). Both
    playlist kinds use `UndoKind::DeletePlaylist`. A queue slot records the current *entry* (the
    queue row, not the track id) as it was right after the edit and is valid only while that entry
    is still current. The queue module alone decides when the current entry moves:
    `PlaybackQueue::select` (navigation) flags a move only for another row, and a removed or
    replaced current row (`remove`, `clear`, a library/YTM removal, a new source, a start from
    idle, a session restore, an undo restore) is flagged even when the next row slides into the
    same index; re-indexing the same row (edits elsewhere, drags, shuffle toggles) is not. The
    coordinator folds that flag into `entry_gen` in one place (`sync_entry_gen`, run by
    `emit_queue`, `arm_undo` and `Undo`). So a second copy of the same id counts as a change
    (Next, an error skip, a gapless advance, a crossfade swap), while retries, resumes, resolve
    completions, backend restarts, a session-restored Play and repeat-one (or one-track
    repeat-all) replays, gapless or not, keep the slot. The slot is dropped by expiry, a newer
    journaled edit, shutdown, an entry change, an explicit user queue edit (insert, remove, clear,
    move, a new source, shuffle toggle), a collections change for a playlist delete (including a
    backup restore), or a library change that removed a track the slot's snapshot references (an
    album purge/rescan; an additive rescan keeps it). A playlist id that was never in the library
    (`ytm:` streams, an unplugged drive) is not such a removal. Automatic changes that leave the
    current entry alone (radio `append_auto`, a repeat toggle) keep the slot. `Engine::Undo
    { token }` applies it once; a stale token, an entry generation that moved, or a queue
    current/loaded track that no longer matches the post-edit current is refused with
    `Engine::UndoExpired` and leaves the live queue untouched. The UI learns about the slot through
    `Engine::UndoAvailable { kind, token, expires_at_ms }` and withdraws a stale button on
    `Engine::UndoExpired { token }`. Queue undo restores both sections, the current index and the
    played boundary and keeps the live repeat mode. It never jumps the audio unless the original
    edit changed the current track and playback is playing at undo time; otherwise the restored
    queue adopts the loaded/resolving track. An edit that stopped playback restores the queue, its
    position and the current-track announcements without resuming and without starting a listen
    for the silent track. A deleted playlist's cover stays pinned in the live set until its slot is
    dropped, so a shared content-addressed cover survives a replacement and the undo. No on-disk
    format changes.
- **Session v2.** `native-queue-user.json` holds the user section; the optional split keys on
  `native-session.json` carry the current section, source cursor, user position and source
  identity. `UserPos` counts the saved local user ids and is mapped through the library check like
  the source cursor. A 1.0 session loads as a source context with an empty user section and saves
  back byte-identically (§6).

### Flutter Bridge (`crates/azurose-bridge`, P4)

The frb v2 host is a thin projection of the engine. It owns no state beyond the process-wide
`Arc<Engine>`; every call sends one command or asks the engine for a page or a small actor read.
`init` serialises concurrent callers (the Dart isolate, an Android service) and
rejects a restart after `ShutdownComplete` with `EngineClosed`.

- **Attach contract, in one call.** `events()` starts `Engine::attach` and takes the
  broadcast subscription *synchronously* before it returns (it polls the attach future once, which
  is where `attach` subscribes; the snapshot round-trip finishes on `azurose-rt`). The stream's
  first item is `kind = Snapshot` with the full `SnapshotDto`; every following `kind = Event` item
  already has `seq > snapshot.seq`, because the engine's `Attached` filters them. A lagging
  subscriber is re-attached in the same task and gets one `kind = Resync` item carrying the fresh
  snapshot (and `resync_skipped` for logs) — Dart applies it and continues without calling
  anything. `snapshot()` stays for ad-hoc reads only. **Dart switches on `kind` first**; `seq == 0`
  never means "resync". An `events()` call against an engine that already stopped (an early SIGTERM
  before Dart attached, a tray quit) is not an error: the stream's first and only item is
  `kind = engineStopped`, which Dart maps to `engineStopped` and quits through its normal shutdown
  observer. An attach that races the shutdown gets the same item instead of the engine-closed error.
- **Event projection.** Each engine `Event` becomes one flat `BridgeEvent` with a `kind` and
  optional domain payloads (transport, audio, collections, library, tags, lyrics, history,
  settings, YTM, engine, platform); exactly one is set for `kind = Event`. This keeps `freezed` and
  `build_runner` out of the app (§3.8 Dart rule 8) and makes new engine variants additive. Events
  carry a change plus a generation/revision, never a growable list. Cover lists are capped at 256
  paths; a larger `CoversInvalidated`/`CoversResynced` sets `covers_all = true` and sends no list.
  The projection is split per domain under `api/event/*.rs` so a P5 package edits only its file.
- **Commands and queries.** Transport/queue commands live in `api/player.rs`; a command that needs
  `PlayableTrack`s resolves ids through `Engine::tracks_by_keys` / `Engine::album_tracks`, and the
  `start` index is remapped to the resolved track (a start id that is gone fails with
  `NothingToPlay` instead of playing a neighbour). `insert_play_next_album` and
  `add_album_to_queue` resolve the whole album in Rust, so only the opaque album key crosses FFI.
  The WP5.16c online surface follows the same split: `api/lyrics.rs` (`search_online_lyrics`,
  `apply_lyrics`, and `reload_lyrics` for `Lyrics::ReloadCurrent`, WP5.4),
  `api/library.rs` (`search_online_album_covers`, `set_album_cover_from_urls`,
  `artist_picture`, `change_artist_picture`, `reset_artist_picture`, `refresh_artist_picture`,
  `refresh_all_artist_pictures`) and `api/playlists.rs` (`preview_playlist_link_import`,
  `create_playlist_from_link_import`, and `create_playlist_with_tracks` for
  `Collections::CreatePlaylistWithTracks`, WP5.4's save-queue-as-playlist) are thin projections of the engine commands/queries above. WP5.6 completes the overlay surface: `api/library.rs`
  adds `set_album_cover_from_file`/`reset_album_cover`/`prune_missing`/`delete_albums`;
  `api/pickers.rs` adds `pick_cover_image` (the same XDG portal dialog, image filter) and
  `pick_playlist_export_file(suggested_name, is_zip)` (the playlist M3U8 / ZIP save dialog; the
  portal-granted path is handed back to the engine unchanged);
  `api/tags.rs` exposes `save_tags` with a path-based `TagEditDto` (no bytes cross FFI);
  `api/playlists.rs` adds `collections()`, `create_playlist`, `rename_playlist`,
  `add_tracks_to_playlist`, `toggle_playlist_tracks`, `remove_track_from_playlist`,
  `toggle_like_tracks` and `save_smart_playlist`; WP5.18 completes S6 with
  `set_playlist_order`, `set_liked_order`, `set_playlist_cover`, `remove_playlist_cover`,
  `export_playlist_m3u8` (a fieldless `PlaylistExportKind` + id, because FRB would need
  `freezed` for the engine's variant-with-fields target) and `export_playlist_zip`.
  `api/lyrics.rs` adds `start_lyrics_batch`/
  `cancel_lyrics_batch`. The Dart projection store folds
  `Lyrics::Updated` into its state (cleared on a track change, kept across a resync only when
  it belongs to the snapshot's current track). `QueueSnapshot` and `Transport::QueueChanged`
  carry `upcoming_source_start` (the user-section boundary while a user track plays, `cursor + 1`
  while a source track plays, 0 while nothing plays) and the event also carries `source_cursor`/`source` (WP5.4 review), so the
  queue pane's source title and listing start stay current without a fresh snapshot;
  lookup failures map to the additive `BridgeErrorCode::OnlineFailed` (invalid queries/links stay
  `InvalidArgument`), and `Library::ArtistPictureChanged` projects as a library event payload.
  The same `api/library.rs` carries WP5.13's `scan_folders(folders)`
  (`Library::ScanFolders`: persist the folders, then scan — queueing a
  full rescan behind a running scan instead of dropping the pick) and
  `pick_music_folders()` (Linux XDG FileChooser portal via
  `azurose-platform-linux`, Windows STA COM `IFileOpenDialog` via
  `azurose-platform-windows`; empty list when cancelled; no portal on Linux answers with
  `BridgeErrorCode::FolderPickerUnavailable`). On iOS the Dart bridge
  never calls these Rust pickers: `FrbPickersBridge` and `pickMusicFolders` ask the Swift document
  picker through `core/platform/ios_pickers.dart` (WP9.6), so every screen keeps one picker API.
  An iOS folder is a `root:<rootId>` library folder (ADR 0002): the plugin hands the IDs out and
  tells core where each one is in this run (`engine_open_library_root` /
  `engine_close_library_root`, uniffi), and removing one (`forgetIosMusicFolder`) drops its tracks.
  Audio files shared from another iOS app are copied into `Documents/` by the Swift plugin;
  `app/ios_shared_files.dart` then sends `scan_folders` for that folder.
  `clear_queue` takes the `Upcoming` scope and `undo(token)` names the engine's single undo slot;
  `EngineEventDto` carries `UndoAvailableDto { kind, token, expires_at_ms }` and the withdrawn
  token. Library, queue and stats pages are clamped to
  500 rows at the bridge (`MAX_PAGE_ROWS`) on top of the engine caps; collections and recaps are
  bounded payloads. The bridge never reads `library.json`. The WP5.7 stats surface in
  `api/stats.rs` adds `compute_recap(request, period)` (`History::ComputeRecap`; the summary is
  read back with `recap(request)` after `History::RecapReady`), `mark_recap_seen(period)`
  (`History::MarkRecapSeen`), and `clear_listens_from(source)` (the per-source
  `History::ClearListens` filter the Stats History tab removes with), alongside the existing
  paged `stats()`, `import_listens`/`export_listens` and whole-history `clear_listens`. The
  Dart projection store folds the bridge's `history` event payload
  (`api/event/history.rs`: `ListensChanged`, `RecapDue`, `RecapReady`, `ListenImportDone`)
  into its state, so the Stats page and recap story reload and offer recaps from events
  alone; aggregation stays off-thread in the engine (`RecapSummary`), and Dart only formats.
- **Settings.** `settings()`, `peq_profiles()`, `peq_enabled()` and `color_preferences()` read
  through `Engine::settings()`, an actor query answered from the coordinator's in-memory
  `AppSettings`; `response_curve` returns `PeqCurve { points, effective_preamp }` (the sampled
  bands-only response plus the preamp actually applied, computed auto preamp included), and
  `listens_count` (`api/stats.rs`) reads the loaded history length rather than the stats rows;
  there is no bridge-side settings cache, so a detach, a lag or a save while no
  event stream is attached cannot leave a stale copy. Volume is deliberately not authoritative
  there: the live value is the snapshot's `audio.volume` plus `Audio.VolumeChanged`, which also
  carries hardware/system echoes. `save_settings` sends only DTO fields; the coordinator keeps
  `extra` (unknown keys) and the PEQ profiles from its live settings, so a save cannot drop a
  newer build's data even when `native-settings.json` is missing or damaged. UI state rides the
  same `extra` map under the `ui.` prefix (GAP-U1): `ui_state()` reads it and `set_ui_state(patch)`
  (JSON texts, `None` deletes) writes it through `Settings::UpdateUiState`; the bridge rejects a
  non-`ui.` key or invalid JSON with `InvalidArgument` before sending, and the engine re-checks.
  `ui.*` keys are device-local by prefix (`backup::is_device_local_key`): export strips them and
  import ignores them. Device-local UI preferences use this map:
  - `ui.locale` (WP5.17): `"en"` or `"vi"`, absent = system locale (`AppLanguageController`,
    `app/lib/core/state/app_language.dart`).
  - `ui.accentSource`: `"default"`, `"cover"`, or `"wallpaper"`, absent = falls back to
    `settings.accentFromCover` (`AccentSourceController`, `app/lib/core/state/accent_source.dart`).
    Wallpaper accent resolution (`app/lib/core/platform/wallpaper_accent.dart` +
    `linux_wallpaper.dart`) reads Material You / `WallpaperManager` via `AzurosePlatform` on
    Android, locates the desktop wallpaper image (passing it through `Bridge.imageSeed` /
    `cover_seed`) or falls back to the XDG Desktop Portal `accent-color` on Linux, queries
    `SPI_GETDESKWALLPAPER` → `Bridge.imageSeed` with `HKCU\Software\Microsoft\Windows\DWM\AccentColor`
    fallback via `azurose/window` on Windows, and falls back to the default Azurose seed on iOS.
  - `ui.appScale`: `0.80`–`1.25` in `0.05` steps, absent = `1.0` (`AppScaleController`,
    `app/lib/core/state/app_scale.dart`), applied above `MaterialApp.router` by
    `ScaledAppViewport` (`app/lib/app/scaled_app_viewport.dart`) with safe minimum logical
    dimensions (`320×240`) so overlays, hit-testing and responsive breakpoints stay intact.
  `inspect_backup_zip(path)` (GAP-B5) wraps the core inspector on a blocking
  thread and returns the `ZipArchiveSummary` the import dialog follows (UX-D14).
- **Threading.** frb's worker pool runs the async calls, the bridge's event forwarder runs on the
  engine runtime (`Engine::spawn`), and `MpvBackend` owns its worker threads. The bridge adds no
  runtime and no thread of its own; no call blocks the Dart UI thread.

### Android Bridge Surface (WP6.1)

The frozen Android `azurose-ffi` exports are classified against the target frb + uniffi split in
[`docs/android/ffi-classification.md`](android/ffi-classification.md). Counts: **83 `#[uniffi::export]`
declarations** expand to **217 callables** — **94 frb**, **37 uniffi** (USB, DSD, R128 and the Media3 service
twins) and **86 delete** (superseded by the engine, the Rust online/lookup code or P10's YTM parking). Kotlin
callers were searched in `legacy/android/android/app`; the generated `uniffi/azurose_ffi` binding is not a
caller. Three frb rows also need a service-side uniffi twin (browse tree and settings read).

The USB implementation now lives in `crates/azurose-usb` (WP6.1); the legacy `azurose-ffi` keeps a path
dependency so the in-tree legacy build still compiles (hotfixes branch from the frozen tag).

WP6.2 adds the uniffi face to `azurose-bridge` (`src/uniffi_api/`): one native library now carries both
binding systems (D-12/V-01 — `cargo ndk` builds `aarch64-linux-android` and `x86_64-linux-android` with
disjoint `frbgen_azurose_bridge_*` / `uniffi_azurose_bridge_*` symbols). The 37 classified uniffi callables
land as: USB/DSD wrappers (`usb.rs`/`dsd.rs`, the `azurose-usb` dependency gated to `target_os = "android"`),
the `R128BatchScanner` MediaCodec PCM path (`replaygain.rs`, ADR 0003 R1), and the engine twins
(`engine.rs`: `engine_init`/`engine_register_backend`, the `send`/seek/volume family, `snapshot`,
`engine_events`, paged `albums_page`/`artists_page`/`tracks_page`, `album_detail`, `track_by_id`,
`load_settings`). `MobilePlaybackBackend` (`backend.rs`) is the uniffi foreign trait mirroring
`azurose_core::backend::PlaybackBackend`; Rust's `ForeignBackend` wraps the Kotlin object and forwards
engine calls across uniffi, offloading blocking foreign calls to a spawned thread, with events returning
through the sink handed to `start` (also reachable via `engine_backend_event`). Both faces funnel through
the one bridge engine slot (`api::engine::init_bridge`): the Kotlin plugin registers its backend from
`onAttachedToEngine` (before Dart runs, so frb `init` adopts it as `BridgeBackend::Foreign`), and the
media service calls `engine_init` itself when started without the UI — `engine_instance_id` (uniffi) and
`instance_id` (frb) return the same value in-process, pinned by the `tests/uniffi_engine_identity.rs` identity test.
Blocking twins must never be called from backend callbacks (they block on the engine runtime).

The Kotlin side lives in `packages/azurose_platform/android`: the ported Keep files (`playback/` incl.
`usb/`, `dsd/`, `dsp/`) plus `AzuroseMobileBackend` (the foreign trait + session hooks) and
`AzurosePlatformPlugin`. `PlaybackCoordinator`/`CrossfadeFsm`/`WindowReconciler` were **not** ported
(WP6.3, engine-side — see below); the legacy files stay frozen under `legacy/` until WP7.3.

WP6.3 lands the mobile behaviour on that split. Engine side (`azurose-engine`): the
`BackendDriven` lifecycle above, plus the gapless contract the window relies on — `set_next`
is re-synced after every queue edit/shuffle/repeat change (`mpv_next` is the intended slot;
a backend advance into any other item is followed only when it is still the intended next,
else the intended track is reloaded), and while a fade applies (`crossfade_applies`: not
direct, not repeat-one, not a same-album in-order advance, local tracks, long enough) the
gapless slot stays empty. Kotlin side (`AzuroseMobileBackend`, caps `gapless = true`,
`crossfade = BackendDriven`): the main ExoPlayer holds a two-item window `[current, next?]`;
`setNext` only inserts/replaces/removes the item after the current one (enriched off the main
thread, installed in place; a `setNext` recorded during a fade is applied on abort and
dropped on commit, when the engine syncs the new current's next), auto-advance trims played
items and reports `advanced` with the item actually entered, and controller
`onSetMediaItems` returns the same `[previous?, current, next?]` slice instead of the
caller's whole list. `beginCrossfade` starts a second ExoPlayer (the spare) on the next item;
the equal-power curve (the core formula, reimplemented in Kotlin) starts when the spare is
ready, re-based by the wait so it still ends with the outgoing track, ticks every 40 ms, and
commits by swapping the players and emitting `crossfade_completed` — on the outgoing track's
end it commits immediately and suppresses `ended`. Pause (any path), player error, a spare
that never readies (3 s stall) or fails all abort the fade: the spare is dropped, the
outgoing volume restored, and failure is reported as `crossfade_failed` (engine falls back
to gapless); `beginCrossfade` itself refuses USB-direct and DSD-rate currents. Output
switches carry the whole window to the new player, `RELOAD_CURRENT` re-prepares the window
at the same position in the backend, and `OutputStatusU` carries the cached ExoPlayer format
as input and the USB stream spec (or `Perfect` verdict once the DAC clock locks) as output
on the direct path. Generated uniffi
Kotlin (`uniffi/azurose_bridge/`) is committed and regenerated by
`tools/android/generate-uniffi-bindings.sh` from the Android build (the USB module only exists there).

WP6.4 lands the Android library source on that split. Kotlin side
(`packages/azurose_platform/android/.../data/library/`): `MediaStoreSource` (music files +
DSF/DFF by name, volume roots as prune evidence), `SafSource`/`SafPaths` (persisted tree
walks keyed by the frozen `/saf/<document id>` logical path), `AppPermissions`,
`LibraryFeedGatherer` (settings → one `LibraryFeedU` snapshot; a tree that cannot be walked
contributes nothing, so its tracks are kept), the blocking `ReplayGainScanner` (MediaCodec
PCM into `R128BatchScanner`, ADR 0003 R1) and
`TagWriteAccess` (the MediaStore write-grant IntentSender + row lookup Rust cannot do;
the legacy `SafeRewrite`/`TagFileWriter` edit loops are superseded by core's fd backend).
Bridge side (`uniffi_api/library_feed.rs`): the `UriOpener` foreign trait (`openFd` /
`openRwFd`, detached-fd ownership, every call under `guard_panic`), registered before
engine start exactly like the backend (parked, adopted by the winning init into
`EngineOptions::with_uri_opener`; after start it replaces the engine's opener), and
`engine_set_library_feed` pushing the gathered snapshot. Engine side
(`handlers/library/{scan,external}.rs`): the snapshot is stored as core's `ExternalFeed`
and folded into every scan as a second `TrackSource` next to the folder walker (SAF ids
filtered out of the walker; `root:` folders go to core's `RootWalker`, and iOS, which declares a
feed and never pushes one, scans only those and real folders); volume-root memory (`remember_volume_roots`, ADR 0001 C2.6)
runs on each successful MediaStore snapshot. Tag writes and platform-measured ReplayGain
(`engine_apply_replay_gain`, carrying R128 block energies so the engine re-pools album gain
exactly) route SAF logical ids and MediaStore rows through the opener's read-write
descriptors into core's `TagWriter::write_fd` backend (engine enables core `fd-io`); the
legacy Kotlin tag-edit loop and `applyReplayGainResults` setter are deleted, not ported.
Push model, not a `LibraryFeed` pull trait: the SAF walk is slow and cancellable on the
Kotlin side and must not run inside a foreign call on the scan worker. The plugin pushes
the feed in `ensureEngine` (then Rescan) and re-gathers before every user rescan
(`refreshLibraryFeed` channel method; the service's start-up push gathers on its own
executor so session commands never wait behind the walk); the media service registers the
opener and pushes the feed without rescanning. Scan roots on a feed host are
`settings.library_folders` only (declared via `EngineOptions::with_external_feed_expected`
at init, before the first snapshot): deriving them from stored track parents would prune
on a revoked MediaStore permission, downgrade a deleted folder to suspect, and import
files MediaStore excluded. Prune evidence on a feed host:
- A feed volume root whose directory is gone (ejected card) counts as *absent* at walk
  time, even when a stale snapshot still says complete, so its tracks are suspect.
- An empty configured folder is never decisive: a folder that lists but shows no audio
  (Android 11+ without media permission) is downgraded to empty-suspect, also in the
  start-up window before the first snapshot arrives.
- A manual scan's `MissingTracks` on a feed host fires when suspect tracks remain;
  `count` is the suspect count (the safe-missing ones were already removed by that `Safe`
  scan), and `roots` are the scan roots plus every feed volume root. Desktop keeps its
  rule (`count` = safe-missing).
- The `PruneMissing` (`ForceAll`) confirmation never walks a feed volume root with the
  folder walker (that would import every file MediaStore excluded, e.g. ringtones); the
  feed's evidence decides those roots. A volume root the user configured as a library
  folder is still walked, as in regular scans.

Post-tag-write rescans use a narrowed feed (edited SAF items
only, fresh stamps, no roots). Runtime permission prompts stay WP6.5's; the plugin
manifest declares the media-read permissions plus the API 28–29 storage write (with
`requestLegacyExternalStorage`) the legacy tag editor relied on.

WP6.5 wires the plugin into `app/` (`azurose_platform: path: ../packages/azurose_platform`
in `app/pubspec.yaml`; the plugin manifest's permissions merge into the app APK, so the
app manifest only keeps INTERNET and `enableOnBackInvokedCallback="true"`). The Dart
surface lives in `packages/azurose_platform/lib/azurose_platform.dart`, re-exported by
`app/lib/core/platform/android_platform.dart`, and the `dev.okarin.azurose/platform`
channel now carries `ensureEngine`, `engineInstanceId`, `refreshLibraryFeed`,
`checkPermissions` and `requestPermissions` (the last two return `{audio, notifications}`
through `ActivityAware` and `PluginRegistry.RequestPermissionsResultListener`). A
configuration change unregisters the listener and clears the Activity binding while
keeping a pending prompt alive; reattach re-registers it, and only a real Activity detach
or engine teardown completes the pending result with the current state. Onboarding asks
for media access and calls `refreshLibraryFeed`, persisting `ui.android_onboarded` and
marking itself complete only when the refresh returns true; Settings → Library reports
permission denial and feed-refresh failure separately.

**YouTube Music sign-in WebView (WP10.2c).** The same channel adds `signInYtm`, which launches
`YtmSignInActivity`: an in-app HTTPS-only WebView (file/content access disabled) whose root
applies system-bar, display-cutout and IME window insets, which registers an API 33+ predictive
`OnBackInvokedCallback` that walks WebView history before cancelling, shows the active host
beneath the title, and clears stale cookies/web storage in the `removeAllCookies` callback
before loading the first URL. Every exit wipes the WebView session; only the cookie header
returns through the Activity result (never logged or rendered) and Dart forwards it to
`ytmImportCookiesHeader`.

WP6.6 switches the online lookups to Rust `azurose-online` and deletes the Kotlin copies.
There were no online callers in `packages/azurose_platform/android` (WP6.2 ported none), so
the switch is: the engine already drives the Rust lookups (artwork providers and artist
sources are pushed onto the shared resolver from settings at bootstrap and on every settings
change; the lyrics batch and the per-track fetch call `OnlineLyricsResolver::fetch_best`;
public-playlist matching uses `match_remote_tracks_many`), the parity audit below closed the
gaps, and the legacy Kotlin modules are deleted rather than ported. Deleted:
`online/{artwork,lyrics,playlist,LookupNormalize.kt}` under `legacy/android` (3,146 lines;
the legacy Compose app no longer compiles from this tree — it stays frozen and is built only
from its tag, WP7.3 removes `legacy/`). `online/ytm` and `YtmDataSource` are untouched and
stay parked for P10. Parity findings: the Rust providers were already canonical — iTunes
(with JP storefront fallback), Deezer, MusicBrainz/CAA and Discogs covers; LRCLIB, NetEase,
KuGou and Lyrics.ovh lyrics with the same `MIN_AUTO_SCORE`/`SYNCED_SCORE_BONUS`; Spotify and
YouTube/YTM playlist import (the Kotlin transport said so, with the same continuation/track
caps); artist pictures in NetEase → TheAudioDB → fanart.tv → Discogs → Deezer order; and core
already owns the artist-image and listen-art stores with their miss books
(`core::{artist_images,listen_art_cache}`) that the Kotlin managers duplicated. Ported from
`LookupNormalize.kt` into `azurose_online::artwork_lookup::normalize`: `clean_track_title`
(feat./remaster/live bracket and trailing-dash stripping, used as an extra last-resort search
term in the LRCLIB/NetEase/KuGou lyrics searches and the iTunes/Deezer song-mode cover
searches when the raw-title search comes back empty), plus case-insensitive
`http://` upgrading in `normalize_https` and the `untitled`/`no album`/`download` album and
`v/a`/`compilation` artist generic titles. Intentional divergences kept: Rust scoring (the
Kotlin token-similarity scores and artwork year tie-breaker stay deleted with the Kotlin) and
sequential provider order in `resolve`/`fetch_best` (the Kotlin `searchAll` parallelism
returns if WP5.16c's picker commands want it). Those commands — single-track lyrics fetch
and picker, one-album cover fetch, artist pictures, remote playlist import (GAP-B2/B3/B4) —
are WP5.16c on `phase/p5`; they reach `phase/p6` only when the coordinator merges `dev` into
it, so no caller exists on `phase/p6` yet and this WP still closes: the Rust lookups
themselves are in the Android build today, and the picker/import commands land on top of
them when 5.16c arrives. TLS/networking on Android needs no platform verifier:
`ureq` is built with `rustls` + `webpki-roots` (pure Rust, no OpenSSL), and the arm64-v8a
`cargo ndk` build of `azurose-bridge` compiles `azurose-online` unchanged. One build-time
note for WP6.9: the fanart.tv project key reaches Rust through the `AZUROSE_FANART_KEY`
compile-time environment variable (the legacy `FANART_KEY` secret fed `BuildConfig`); the
Android CI must set it when building the APK or fanart.tv needs the user's personal key.

### Platform Boundary (WP3.4)

The engine never talks to MPRIS, the tray, power-profiles-daemon, the colour-scheme portal or the
single-instance socket directly. Since WP3.4 the boundary lives in `azurose-core::platform`
(always compiled, std only, owner decision 2026-12-13), so `core ← engine ← bridge` stays true:

- **Outbound** — `PlatformServices`: `publish_media_session(MediaSession)`, `publish_position`,
  `publish_seek`, `publish_tray_title`, `publish_tray_toggles`, `set_tray_enabled`, `start` and
  `shutdown`. The engine decides *what* to publish from queue/playback/settings state; the
  implementation maps it to the OS (MPRIS2 on Linux, SMTC on Windows, Now Playing on iOS).
- **Inbound** — `PlatformEvent` delivered through the `PlatformEventSender` handed over in
  `start`: media keys/MPRIS commands, tray actions, power-profile changes, light/dark scheme
  changes, second-instance URIs and window actions. The engine wraps its own
  `tokio::sync::mpsc` sender in the typed handle, so core needs no async runtime; the coordinator
  drains it in one `select!` arm, and `handlers/integrations.rs` maps each event
  (`MediaCommand::Next` calls the same `next_track()` as `Transport::Next`; a power change runs
  `RenderTier::resolve` and emits `Platform::PowerTierChanged`; the neutral `Unknown` tier is
  announced only if the platform reports no profile within 500 ms; second-launch URIs go through
  `open_uris` and raise the window).
- **Wiring** — `EngineOptions::platform: Box<dyn PlatformServices>` defaults to `NullPlatform`
  (tests, headless runs). The host builds the implementation: `azurose-cli` in WP3.6, the Flutter
  bridge in P4. `LinuxPlatform::new(app_dir, open_args)` claims single-instance ownership before
  `engine_init`, passing the launching command line's paths / `file://` URIs: a secondary launch
  forwards them as `OPEN:<uri>` lines to the running primary and the host exits on
  `PlatformServices::is_primary() == false`.
- **Tray absence** — a platform with no tray never sends `PlatformEvent::TrayAvailable`: absence
  means "no tray", not "not probed yet" (mobile has no tray at all). A tray host that goes away
  sends `TrayAvailable(false)` after the tray service was shut down, so a UI never keeps a dead
  tray affordance; enabling and disabling the tray at runtime is the same path.
- **Shutdown** — `PlatformServices::shutdown` is synchronous but blocks its (blocking) caller
  until the platform's own teardown finished (tray shutdown awaited, MPRIS dropped), bounded to
  about one second even when the platform task is wedged or panicked. The engine runs it on
  `spawn_blocking` after the Discord session and before `ShutdownComplete`; the
  single-instance guard outlives it until the platform implementation drops, after the engine
  finished shutting down.
- **Not platform** — Discord Rich Presence stays an engine → `azurose-online` call: it is a
  network service that behaves the same on every platform.

`azurose-platform-linux` therefore implements `core::platform::PlatformServices` and depends only
on core plus its D-Bus/tray libraries; `azurose-engine` has no platform-crate dependency. The
engine's `tray`/`portal` features moved to `azurose-platform-linux`.

### Startup Sequence

`engine_init(app_dir, backend)` (or `engine_init_with(app_dir, EngineOptions)`) is idempotent behind a
`OnceLock`: it builds the `azurose-rt` runtime (three workers, two-second bounded shutdown), starts the
coordinator, loads `library.json`, collections, stats and the session off-thread, starts the host's
`PlaybackBackend` on the saved output and the host's `PlatformServices` implementation, then serves commands.
Before that load starts, `Engine::start` reads the process-start latch, registers the SIGTERM/SIGINT streams, then
consumes (and disarms) the latch (`early_signal`), so a signal that lands during the load still ends in an orderly
shutdown with the session saved. A signal that landed in the registration window is drained once from Tokio before
the shutdown starts; a signal already latched before registration is not drained, so a genuine second signal still
goes through the one signal-shutdown path and force-exits with 143/130. Tokio can coalesce same-numbered standard
signals, which is the documented residual limit. Once Tokio owns the signals the latch never acts again.
`EngineOptions` carries the backend, the platform (default `NullPlatform`), the startup settings and the cold-open
URIs; a host without audio passes `core::backend::SilentBackend`. `engine_start_in_dir` and
`engine_start_in_dir_with` are the non-global test/embedding constructors.

`azurose-cli` is the reference wiring (`crates/azurose-cli/src/host.rs`); `azurose-bridge::api::engine::init`
repeats it for Flutter (`MpvBackend` + `LinuxPlatform` on Linux, `MpvBackend` + `WindowsPlatform` on Windows, registered foreign UniFFI backend on Android/iOS, `SilentBackend`/`NullPlatform` for tests):

1. **App dir:** `--app-dir`, or `$AZUROSE_APPDIR`, otherwise a fresh temporary directory removed on exit. It refuses the real `~/.azurose` unless `--allow-real-app-dir` is given, so a harness run never touches the owner's library.
2. **Backend and platform:** `MpvBackend::new()` (output selected by `--device` / `--direct` / the stored `audio_device`), or the deterministic `SimBackend` for `--backend silent` (virtual playhead, `Ended` at the track duration); `NullPlatform` for `--platform null`, `LinuxPlatform::without_single_instance` for `--platform linux`.
3. **Engine start:** `engine_init_with` starts the `azurose-rt` runtime, the coordinator, the settings/library/session load, and the host's backend and platform. The CLI then sends `Command`s (`PlaySource`, transport, queue edits) and drains `Event`s through `subscribe` + `attach`.
4. **Cold open:** paths from the command line become album-like sources in command-line order (`--start`, `--shuffle`, `--repeat` apply to the first one); a kept app dir loads its own `native-settings.json` and only the flags given override it.

**Flutter app start (P4).** The Linux runner does its pre-GTK work before Flutter exists, and the Dart side then attaches to the engine the same way the CLI does:

1. **Locale.** `main.cc` pins `LC_NUMERIC` to `C`; libmpv refuses to create a client under a decimal-comma locale (`mpv_create` returns null and the engine reports "the audio engine could not be started"). GTK resets the locale in `gtk_init`, so `my_application_activate` pins it again before the engine starts.
2. **`azurose_preinit(argc, argv)`** (`crates/azurose-bridge/src/preinit.rs`), before `gtk_init`: the first statement installs the early SIGTERM/SIGINT latch (`azurose_engine::install_early_shutdown_latch`), so a signal during the GTK/Flutter start still saves the session; then the single-instance check claims the per-app-dir lock (a secondary launch resolves its relative paths against its own cwd, forwards them over the Unix socket and exits; the guard lives for the process), `limit_malloc_arenas()`, the hybrid-GPU/display environment from `native-settings.json`, and the first-frame colour scheme. When the stored `ColorScheme` setting is `Dark` or `Light` it wins and no portal round-trip runs; only `System` asks the XDG portal with the 250 ms timeout. The result drives the initial window background, so the first frame is light or dark without a flash.
3. **Dart bootstrap.** `main(List<String> args)` passes the launch paths/URIs as cold-open URIs, calls `Bridge.init`, reads the theme inputs (`cover_seed` and the colour preferences) and `runApp`s. The bridge builds `LinuxPlatform::without_single_instance` on Linux and `WindowsPlatform::without_single_instance` on Windows (pre-init already owns the single-instance lock/channel): launches a second instance forwarded between pre-init and `init` merge into the cold-open list, and an async forwarder task spawned on `azurose-rt` by `init` (`preinit::spawn_forwarded_launch_forwarder`) injects later ones into the running engine through `Engine::inject_platform_event` (`PlatformEvent::OpenUris`, which also raises the window, or `WindowAction::Raise` for a bare second launch) with zero extra OS threads (WP5.8). Settings file dialogs go through the desktop picker bridge (`api/pickers.rs`: XDG portal on Linux, STA COM dialogs on Windows, with the typed-path dialog as the no-portal fallback). The colour preferences come from `startup_color_preferences()`, which reuses the values cached during `azurose_preinit` on Linux and Windows (avoiding a duplicate `native-settings.json` disk read) and reads `AppSettings::load()` directly on mobile: the first frame therefore does not wait for the coordinator's library load and audio setup. Since WP5.1 the theme is live: `AppThemeController` (`app/lib/app/app_theme.dart`) derives its seed from `AccentSource` (`Default` / `Cover` / `Wallpaper`, persisted in `ui.accentSource` with fallback to `accentFromCover`), re-seeds from the snapshot's last `AccentPaletteChanged` palette per Rust's `scheme_seed` (a palette for another track is held) or from `wallpaperAccentProvider` (refreshed on app resume), re-reads `color_preferences()` on `Settings::Saved`, and follows the snapshot's `system_dark` for the System preference — all through the projection store, so a track change never waits for a settings round-trip. The UI language (`ui.locale`, WP5.17) and uniform interface scale (`ui.appScale`, wrapped above `MaterialApp.router` by `ScaledAppViewport`) ride the same live `ui.*` path.
4. **Attach.** The projection store calls `events()` once: the stream's first item is the snapshot, followed by events already filtered to `seq > snapshot.seq`; a lagging subscriber gets one `resync` item that carries the fresh snapshot. The store applies the snapshot, folds events in `seq` order, ignores items at or below the applied `seq`, and re-subscribes on a gap (every subscription starts with a snapshot; there is no separate startup `snapshot()` call). App focus/lifecycle map to `setTickMode` (`Active`/`Unfocused`/`Paused`). A stream that ends without a shutdown shows one state surface with a retry that re-subscribes.
5. **Shutdown and window requests (WP5.8; mini player WP5.20b).** A window close arrives as the embedder's cancelable `System.requestAppExit`; `app/lib/app/shutdown.dart` first resolves the close (`app/lib/app/close_to_tray.dart`, legacy parity): if the desktop mini-player mode is active, it exits mini mode first (restoring the normal window geometry and persisting `ui.mini_x`/`ui.mini_y` before prompting, hiding or stopping the engine); with a tray available, `MinimizeToTray=true` hides the runner window (`hideWindow`) and cancels the exit with the engine running, `null` (never asked) shows the first-close "Background play" prompt (O11, "Remember my choice" persists the answer), and everything else — and every close without a tray — sends `Command::Engine(Shutdown)` and keeps the window up until `Engine::ShutdownComplete`, then lets the embedder quit. Engine `Platform::WindowCommand` requests other than Quit (tray click, MPRIS Raise, second launch) arrive through the projection store as numbered edges (`windowActionSeq`) and drive the same channel: Raise presents the window, Toggle hides/shows by the runner's reported visibility, ToggleMiniPlayer toggles the desktop mini-player mode on desktop hosts (falling back to Raise off-desktop). SIGTERM/SIGINT take the engine's own path: it emits `Platform::WindowCommand(Quit)` and, after flushing the session/listens/settings, `Engine::ShutdownComplete`; the app exits on the latter (persisting mini-player position before engine shutdown when active). An app-initiated exit first waits for the frame triggered by `ShutdownComplete` to finish rasterising plus a short settle delay, because tearing the GTK view down mid-raster crashed in libgallium. Exiting on the quit request alone would drop the flush and keep the single-instance lock until the process was force-killed.
6. **Shell and borderless title bar (WP5.1, O-06; window channel WP5.8; mini player WP5.20b).** The runner removes the system title bar (`remove_system_title_bar`): normally with `gtk_window_set_decorated(window, FALSE)`; on a Wayland compositor that prefers server-side decorations (KWin), where GTK3 would still be given one, with a never-shown GTK title bar widget, which keeps a client-side shadow holding the edge resize area (the shadow has a fixed width that `apply_window_size_limits` adds back to the size limits). It registers the `azurose/window` method channel on the view's binary messenger: `minimize`, `toggleMaximized`, `isMaximized`, `startMove`, `raiseWindow` (show + deiconify + present), `hideWindow` (hide without destroying, for close-to-tray), `enterMiniMode` (saves normal geometry/maximized state, clamps to 340×128…520×220, enables keep-above, clamps remembered X11 coordinates onto a monitor work area and presents the window) and `exitMiniMode` (restores 480×560 min-size, normal geometry/maximized state, and returns X11 `(x, y)` — `null` on Wayland — for `ui.mini_x`/`ui.mini_y`), plus native `windowStateChanged` and `windowVisibilityChanged` pushes. In mini mode (`MiniPlayerModeController`), `AppShell` swaps the full chrome for `DesktopMiniPlayerSurface` (`Ctrl+M`, wide player bar / overflow menu, or tray `ToggleMiniPlayer`; `Esc` or "Open Azurose" exits). The power tier's animation half lands in the composition root: `MediaQuery.disableAnimations` is forced when the `EnableAnimations` setting is off or the announced render tier (power saver) disables animations (the engine already applies the tier's poll interval and scan threads). The Dart title bar (`app/lib/app/shell/title_bar.dart`, via `window_controls.dart`) carries the drag region (pan → `startMove`, double-click → toggle maximisation), the wide-window search field and the window buttons (`window_buttons.dart`, shared with the wide `DesktopTopNav`); its close button runs the embedder's cancelable request itself (`WidgetsBinding.handleRequestAppExit`, then `exitApplication(AppExitType.required)` only on an exit answer — `SystemNavigator.pop` on Linux would quit the GTK app directly and bypass step 5, review r1), never a raw GTK close; the final post-flush exit from the shutdown observer still uses `SystemNavigator.pop`. Maximise-on-start and the bare-X work-area sizing are unchanged (D-25). The shell hosts the supporting pane (`app/lib/app/shell/supporting_pane.dart`): inline at ≥ 920 dp, a modal side sheet below that, auto-collapsing the Large extended rail while open (UX-D30). Since WP5.3 the shell also hosts the wide full player as a content-area layer over the page (UX-D7; `features/player`'s `FullPlayerLayer`, state in `fullPlayerProvider`): the rail and title bar stay, the player bar and pane hide, navigating to a destination closes it, and below 840 dp the Compact/Medium `/player` route (four tabs, UX-D21) takes over — one implementation of the Up next/Lyrics bodies serves pane, layer and route. The current track's cover path is not in `TrackRef`; the bridge's `track_cover_path(track_key)` (`api/theme.rs`) resolves local keys from the library feed (`Engine::tracks_by_keys` → the track's album cover paths) and `ytm:<videoId>` keys from the engine's `ytm-art/` cache (`Engine::ytm_track_cover_path`, downloading and caching on demand while the coordinator also caches playing YTM track artwork for dynamic accent and MPRIS), and the player feature caches resolved paths per track key (`currentCoverProvider`). Window-size and mini-player position persistence stay with GAP-U1 (WP5.16d, `ui.` keys); no shell state writes ad-hoc settings keys. System back (WP6.5) wraps the shell in `SystemBackScope` (`app/lib/app/shell/system_back_scope.dart`) with a `PopScope` on Android and Compact widths: the transient stack (`TransientBackController`, `app/lib/core/state/transient_back_controller.dart`: selection, search focus), the wide full-player layer and the supporting pane close before detail routes pop, another top-level destination returns to Library, and only the Library root exits on Android.
7. **Installed bundle (WP5.10).** Packages install the Flutter bundle unchanged at `/usr/lib/azurose/{azurose,lib/,data/}` and point `/usr/bin/azurose` at it; a per-user `install.sh` uses `~/.local/opt/azurose` the same way. The kernel resolves `/proc/self/exe` to the real `azurose` file, so the pre-GTK `data/fontconfig/azurose-fonts.conf` lookup and Flutter's `data/` (ICU, AOT snapshot, fonts, shaders) work through the symlink. That fontconfig policy also ranks Japanese-form CJK families (`Noto Sans CJK JP`, `Noto Sans JP`, `IPAexGothic`, `IPAGothic`, `VL Gothic`, `TakaoGothic`) ahead of the Chinese-form faces for untagged CJK, so the owner's Japanese library renders Japanese glyph forms; the Latin families stay ahead of them, and a family the theme or the host names still wins (WP5.17). The whole `data/` tree and every `lib/` library (`libapp.so`, `libflutter_linux_gtk.so`, `libazurose_bridge.so`) are part of the contract: changing the bundle layout means updating `packaging/linux/*` and `verify-packaging.sh` in the same change.

### Legacy Boundaries (frozen iced app)

The iced 1.0 app keeps its own coordinator and its `ControllerCommand` / `ControllerEvent` pair under
`legacy/desktop-iced/src/controller/`; it is a separate program that `azurose-engine` does not serve. The engine's
`Command`/`Event` domains supersede them, with collection payloads replaced by generations/revisions and the
two-section queue (see the protocol above). Nothing under `crates/` imports iced or a legacy type.

- **Tick throttling (`PlaybackTickMode`):** `Active` (focused or mini player: a tick at least every 250 ms or on a second change), `Unfocused` (once per whole second), `Paused` (none). Explicit state changes always bypass the throttle. A 1.5 s `seek_guard` drops an in-flight position that predates the last seek, so the seek bar never snaps back (2 s near the target ends it early).
- **Clean shutdown:** `Engine::shutdown()` sends `Shutdown`; the coordinator snapshots the session and flushes the persist worker **before** stopping the backend, so a slow or wedged audio release cannot lose the queue and position. It then stops the backend (which frees mpv, the spare crossfade stream, the ALSA PCM, `ReserveDevice1` and the pinned PipeWire default sink), drains the tag/import/ReplayGain workers, flushes what they changed, ends the Discord session, runs `PlatformServices::shutdown` on a blocking task, then emits `Engine::ShutdownComplete`. Every stage has its own bound, so a wedged backend or platform cannot hang the host.

---

## 3. Modular Crate Layout

The workspace is split by responsibility, and dependencies only point downwards in the
[§1 graph](#1-system-overview): `azurose-core` (domain + the two contracts) ←
`azurose-online` / `azurose-audio-*` / `azurose-platform-*` ← `azurose-engine` (protocol + actor) ←
`azurose-cli` and `azurose-bridge` (the two hosts). `azurose-usb` is a leaf: the
Android/Linux USB backend that `azurose-bridge` wraps for Kotlin (P6). The Flutter UI lives in `app/` (P4–P5); the
bridge crate only exports its frb surface.

```text
crates/
├── azurose-core/src/            # Domain + contracts. Always portable; std-only traits.
│   ├── backend/                 #   PlaybackBackend, BackendCaps, MediaItem, DspChain,
│   │                            #   OutputRequest, BackendEvent, SilentBackend
│   ├── platform.rs              #   PlatformServices, PlatformEvent, MediaSession, RenderTier
│   ├── scanner/                 #   TrackSource (DirectoryWalker, ExternalFeed, ...), scan phases
│   ├── covers/ · listens/ · playlist_io/ · zip_archive/ · backup/
│   ├── replaygain/ · r128/      #   R128 analysis, tag/cache apply, Symphonia decode (`rg-scan`)
│   ├── library_view/            #   sort, fold, search, artist grouping for the paged queries
│   └── json_store.rs · paths.rs · paths_windows.rs · settings.rs · session.rs · stats.rs · peq.rs · lyrics.rs · tag_writer.rs
├── azurose-engine/src/          # UI-agnostic state owner. Depends on core + online only.
│   ├── runtime.rs · coordinator.rs · attach.rs · emit.rs
│   ├── protocol/{command,event,snapshot,query,types}.rs
│   ├── handlers/<domain>.rs     #   port of the old controller/*.rs, one module per domain
│   ├── queue/ · crossfade/ · queries/
│   └── persist.rs · listen_writer.rs · playback_policy.rs
├── azurose-audio-mpv/src/       # Desktop PlaybackBackend: backend/{mod,worker,crossfade,direct,direct_windows,wasapi,devices}
│   ├── mpv_engine/              #   libmpv engine (Linux & Windows), event stream, PEQ equalizer
│   └── video.rs                 #   software video frame slot
├── azurose-audio-linux/src/     # alsa_direct · alsa_mixer · pipewire_bridge · device_reservation
├── azurose-online/src/          # artwork_lookup · lyrics_lookup · discord_rpc · playlist_import
│   └── ytm/                     #   feature `ytm`: Innertube, PureRustResolver, auth, streams
├── azurose-platform-linux/src/  # linux_platform · mpris · tray · portal · power_profile
│   └── single_instance.rs · gpu_policy.rs · malloc_tuning.rs
├── azurose-platform-windows/src/# windows_platform · smtc · tray · theme · single_instance · protocol (WP8.3)
│   └── hwnd.rs · pickers.rs     #   main HWND handoff for SMTC, STA COM file/folder dialogs
├── azurose-usb/src/             # Android/Linux UAC1/UAC2 over usbdevfs (P6)
│   ├── descriptors.rs · uac.rs  #   descriptor parse, clock probe, hardware volume
│   ├── stream.rs · usbfs.rs     #   iso URBs, feedback, ring, suspend control
│   └── format.rs · timing.rs · wire.rs · ring.rs
├── azurose-bridge/src/          # Flutter host: frb v2 API + generated bindings
│   ├── api/engine.rs            #   init · send · events · snapshot · error type
│   ├── api/stream.rs            #   attach forwarder, resync and stream retirement
│   ├── api/snapshot.rs          #   SnapshotDto and the projection DTOs
│   ├── api/player.rs            #   transport/queue commands and id resolution
│   ├── api/library.rs           #   paged album/artist/track/queue/search reads
│   ├── api/playlists.rs         #   collections, smart playlists and the liked list
│   ├── api/stats.rs             #   paged play stats and recaps
│   ├── api/settings.rs          #   typed settings read (Engine::settings) and save
│   ├── api/theme.rs · peq.rs    #   cover seed/colour prefs, PEQ curves/profiles + edit commands (WP5.5)
│   ├── api/audio.rs             #   output selection + DSP setters (WP5.5)
│   ├── api/tags.rs · ytm.rs · search.rs  # feature slices (ytm: queries, auth, queue, WP10.2b)
│   ├── api/event.rs             #   BridgeEvent projection entry
│   ├── api/event/<domain>.rs    #   one projection file per protocol domain
│   ├── preinit.rs · preinit_windows.rs # C ABI pre-init for Linux/Windows (async launch forwarder, cached theme prefs)
│   ├── video_ffi.rs             #   C ABI video frame bridge for Linux/Windows pixel-buffer textures (WP10.4/WP8.7)
│   └── frb_generated.rs         #   generated, committed; tools/ci/check_frb_codegen.sh
└── azurose-cli/src/             # Headless host: args · host · run · devices · event_line · signal

app/                             # Flutter app: Linux, Windows, Android and iOS runners
├── lib/main.dart                #   bootstrap: Bridge.init, theme inputs, runApp
├── lib/app/                     #   composition root: app.dart · router.dart · shell/ · shortcuts/ · lifecycle.dart · shot/
├── lib/core/                    #   bridge/{api,models,frb}/ (only src/rust importer) · state/ (projection store) ·
│                                #   actions/ (unified catalogue, drag/drop, Undo) · platform/ · l10n/ · util/
├── lib/features/<feature>/      #   library · player (widgets/{bar,full_player,queue}) · playlists · search · stats ·
│                                #   settings · onboarding · tag_editor · ytm
├── lib/src/rust/                #   frb-generated Dart, committed, never edited
├── linux/runner/                #   main.cc → azurose_preinit before gtk_init · my_application.cc · azurose_video_texture.{h,cc}
├── windows/runner/              #   main.cpp → azurose_preinit · win32_window/flutter_window (azurose_register_hwnd,
│                                #   borderless DWM chrome, azurose/window, wallpaper/DWM accent) ·
│                                #   azurose_video_texture.{h,cpp} · azurose_ytm_signin.{h,cpp} (WebView2)
├── android/                     #   Flutter Android runner: MainActivity · app/build.gradle.kts (R8, signing, split-APK codes)
├── ios/                         #   Flutter iOS runner: Info.plist (audio background, Files sharing) · Podfile 15.0 · Runner.xcodeproj
└── rust_builder/                #   vendored Cargokit → crates/azurose-bridge (profile release-ffi; Linux/Windows/Android/iOS)

packages/
├── azurose_platform/            # Mobile native plugin (Android & iOS)
│   ├── android/                 #   Kotlin: Media3 service, ExoPlayer/USB/DSD backend, YTM WebView, uniffi bindings
│   ├── ios/                     #   Swift: AVAudioEngine backend, AVAudioSession, Now Playing, bookmarks, uniffi bindings
│   └── lib/azurose_platform.dart#   thin `dev.okarin.azurose/platform` method-channel facade
└── azurose_ui/                  # Flutter theme layer; no Rust, no app code
    ├── lib/theme/               #   build_theme · color · typography · motion · shapes (MaterialShapes re-export)
    ├── lib/adaptive/            #   window_size_class · adaptive_scaffold
    ├── lib/widgets/             #   shared composites: cover, album card, track row, now-playing, action menu, skeleton, state message
    ├── lib/scroll/              #   Lenis-style smooth wheel/touchpad scroll (`ScrollGlideScope`)
    ├── lib/icons/               #   Material Symbols Rounded constants
    ├── fonts/                   #   Roboto + Material Symbols subsets (Apache-2.0, licences beside them)
    └── tool/                    #   subset_roboto.sh · subset_symbols.sh (pinned sources, fontTools 4.69.1)
```

`packages/azurose_ui` depends only on Flutter and `material_ui`. The app imports it through one
barrel, `azurose_ui.dart`, including the WP5.0 composite widgets (which take plain data and
callbacks, never bridge types), and gets every Material widget from `material_ui` directly. Fonts
are committed binaries
generated by the two `tool/subset_*.sh` scripts, which pin the upstream files by commit and SHA-256 and pin
fontTools 4.69.1, so a regeneration is byte-identical.

**YouTube Music destination (WP10.2c, D-30/D-31).** `app/lib/features/ytm/` is the vertical
slice for `/ytm`: `application/` holds `YtmAuthController` (sign-in dialog/banner state and
cookie import; raw cookies are only forwarded to the bridge and never logged or displayed),
`YtmFeedController` (Home/Explore/Library, debounced multi-filter search with per-filter
continuations, and auth-epoch/generation guards discarding stale responses), and
`YtmDetailController` (album/playlist/artist detail with continuation, liked-id seeding, and
every YTM play/queue/radio/like/browser action through the bridge only — local library
mutations are never called). Dumb pages/sections/widgets in `presentation/` read the projection
store (`ytmAuth`, playing key, liked ids) and mounted detail pages re-trigger loads from an
auth-epoch listener. `ytmEnabledProvider` gates the destination on `projection.ytm_compiled &&
settings.ytm_enabled`; enabling YT Music adds `/ytm` to the compact bar's slot 4 (replacing
Stats only there) and a fifth desktop-rail item, and the desktop `Ctrl+1…5` chords follow the
visible rail order. Settings → Online sources exposes the persisted YTM fields.

**Onboarding gate (WP5.13).** `features/onboarding/` owns S16 at the `/welcome`
route (outside the shell). The router gates every location to `/welcome` while
first run is required — projection ready, `library_folder_count == 0`, no tracks,
no scan running, skip flag loaded and false, no folders chosen this session — and
back to Library once it ends; a router listener applies the flip when the
requirement changes under a stationary location. First run is never a marker
file: an upgraded install has folders configured, so it never gates. "Skip for
now" persists as `ui.onboarding_skipped` in the settings `extra` map. iOS
offers a folder or single files, because its two system pickers are separate. On
Android (WP6.5) the same gate asks for media access and persists completion as
`ui.android_onboarded` only after the library feed refresh succeeds. The
non-blocking scan banner (§8.4) is a shell-level global state since WP5.13:
`app/shell/scan_banner.dart`, rendered above every destination's content.

**Playlist source keys.** A playlist or smart-playlist `SourceDescriptor` carries
`key = playlistId.toString()`; Favorites uses `SourceKind::liked` with no key. The app's
`PlaySource`/`PlaylistActions` follow this format.

**Queue and undo.** `QueueScope::Upcoming` clears everything unplayed while the current track keeps
playing, and `MoveInQueue` crosses the two sections. A queue edit or a playlist delete opens the
single undo slot: the engine emits `UndoAvailable { kind, token, expires_at_ms }`, the app shows
Undo, `undo(token)` restores it, and `UndoExpired` withdraws the action. The confirmation is queued
before the send and shown only when the token arrives, so an engine no-op (nothing to clear) never
shows a dead Undo action; `UndoExpired(token)` withdraws only that token's bar. The projection store
keeps the live token; `ProjectionStatus::Stopped` is the early-SIGTERM terminal state before a
snapshot.

`legacy/desktop-iced/src/` (iced 1.0.0) and `legacy/android/` (Compose 1.0.1) keep the old app layout —
`app/`, `controller/`, `playback/`, `media/`, `theme/`, `motion/`, `ui/`, `overlays/`, `features/` — and are
reference material only. They are not workspace members and nothing under `crates/` imports them.

### Extensibility & Platform Portability

The extension points are traits and plain data, not a UI toolkit:

- **`PlaybackBackend`** (`crates/azurose-core/src/backend/player.rs`): the only audio boundary. The engine gates features on `BackendCaps` (`bit_perfect`, `gapless`, `crossfade`, `peq_stage`, `dsd`, `hw_volume`, `video`) instead of `cfg`s, so a new platform adds a backend and nothing else. `MpvBackend` is the desktop one; `SilentBackend` is the no-audio one.
- **`PlatformServices`** (`crates/azurose-core/src/platform.rs`): the only OS boundary (media session, tray, power tier, colour scheme, single instance). `LinuxPlatform` and `WindowsPlatform` implement it on desktop; `NullPlatform` is the headless/mobile default.
- **Plain protocol data:** `Command`, `Event` and `Snapshot` carry no handles, futures or UI types, so the P4 bridge can serialize them and a host in another language can drive the same actor.
- **Host-owned wiring:** a host (the CLI or `azurose-bridge`) constructs the backend and platform, passes them in `EngineOptions`, and decides what to render. The engine never constructs a backend or a platform on its own. The bridge wires `MpvBackend` + `LinuxPlatform::without_single_instance` on Linux, `MpvBackend` + `WindowsPlatform::without_single_instance` on Windows, adopts a UniFFI-registered `MobilePlaybackBackend` on Android/iOS, and falls back to `SilentBackend` + `NullPlatform` in tests.

---

## 4. Audio Engine & DSP Pipeline

```mermaid
flowchart LR
    Src["Local File / HTTPS Stream"] --> MPV["libmpv Engine"]
    MPV --> Shared{"Output Mode"}
    Shared -- "Shared" --> DSP["32-Band PEQ (af) · ReplayGain · Crossfade Spare"]
    DSP --> PW["PipeWire / PulseAudio / ALSA"]
    Shared -- "Direct Bit-Perfect" --> Bypass["DSP & Software Vol Bypassed<br/>(verified by evaluate_bit_perfect)"]
    Bypass --> ALSA["alsa/hw: DAC<br/>(D-Bus Device Reservation)"]
    ALSA <--> Bridge["Hardware AlsaMixer<br/>↔ Optional PipeWire Virtual Bridge"]
```

- **Gapless playback:** the engine hands the next item to the backend through `PlaybackBackend::set_next` (`crates/azurose-engine/src/handlers/playback/gapless.rs`); `MpvBackend` pre-appends it to `libmpv`'s playlist and reports the transition as a `BackendEvent`, and the engine reconciles the queue from `MpvAdvance` instead of assuming anything about mpv's internal list.
- **Equal-power crossfade:** the decision lives in `crates/azurose-engine/src/crossfade/policy.rs` (2–12 s, no fade for Direct ALSA, non-local streams, `Repeat::One`, a same-album run in order, or a track too short to overlap) and the 40 ms step follows from `crossfade/state.rs`; `crates/azurose-audio-mpv/src/backend/crossfade.rs` owns the spare `MpvEngine` that is faded in and swapped into the main slot at 1.0.
- **Direct ALSA & PipeWire bridge (`crates/azurose-audio-linux/`):** `alsa_direct.rs` probes the card and checks exclusive access, `device_reservation.rs` reserves it via D-Bus (`org.freedesktop.ReserveDevice1`), and `alsa_mixer.rs` routes volume to the DAC's hardware mixer (`AlsaMixer` + `CoalescedHwWriter`). The optional virtual sink (`pipewire_bridge.rs`, node `azurose-direct-bridge`, feature `pipewire-bridge`) relays desktop volume sliders and media keys two-way and records the previous default sink in `direct-default-sink.json` so it is restored cleanly on exit or crash.
- **Windows WASAPI Shared & Exclusive (`crates/azurose-audio-mpv/src/backend/{direct_windows/,wasapi.rs}`):** on Windows x64, `MpvBackend` loads the bundled GPL-3.0 `libmpv-2.dll` (resolved from the executable directory first) and uses `ao=wasapi`. Shared outputs use mpv software volume, PEQ, ReplayGain and crossfade; Exclusive outputs (`wasapi-exclusive/<id>`, `OutputId::Direct`) pass `audio-exclusive=yes`, lock mpv software volume to 100%, bypass PEQ/crossfade, evaluate bit-perfect status via `backend/wasapi.rs`, and control `IAudioEndpointVolume` when the DAC exposes a hardware endpoint volume (safely downgrading to fixed-100% if the endpoint does not support hardware volume; pending V-06 verification on real USB DAC hardware per `docs/WINDOWS_TEST_CHECKLIST.md`).
- **32-band Parametric EQ (`crates/azurose-core/src/peq.rs`):** RBJ biquad peaking, low/high shelf, and low/high pass filters with auto-preamp headroom calculation, 5 built-in presets, custom profiles (unknown keys kept through `extra`, at most 64 after sanitizing), Equalizer APO / AutoEQ `.txt` import/export (Hz/kHz units), and public normalized `biquad_coeffs` / `biquad_mag_db` for the DSPs and for any renderer that draws the response curve. The backend applies the chain (`crates/azurose-audio-mpv/src/mpv_engine/equalizer.rs` builds the libmpv `af` filters); the engine owns the profiles and the protocol events (`crates/azurose-engine/src/handlers/audio/dsp.rs`). Every platform uses this desktop shape; Android 1.0.1 PEQ data is dropped (ADR 0001 C1).
- **ReplayGain:** Off / Track / Album playback (using DAC hardware dB gain in Direct mode when supported) plus ReplayGain 2.0 scanning. Loudness is measured in process by `core::r128` (ITU-R BS.1770-4, `-18 LUFS`, pooled album gain) with clip prevention (`-c p` semantics). Desktop and iOS decode in process with Symphonia, plus `symphonia-opus` for Opus (`replaygain::decode::measure_file`, feature `rg-scan`); Android keeps its `MediaCodec` path through the same analyzer. Chained Ogg links are measured end to end when their sample rate and channel count match (a different format is a typed `UnsupportedContainer` error), and corrupt packets are skipped like rsgain/ffmpeg, with more than 5% (or more than 50) rejected as "too many corrupt packets"; a truncated file ends at its last complete packet. HE-AAC (SBR/PS) is rejected with `UnsupportedCodec` when the container signals it (MP4/M4A AudioSpecificConfig or AAC profile); ADTS `.aac` whose SBR is only signalled in-band is measured as its band-limited AAC-LC core, because Symphonia cannot see it before decoding. The purely in-process end-to-end comparison against rsgain 3.8 passes the ADR 0003 tolerances (0.1 LU, 0.1 dB, 0.001 peak) for FLAC, WAV, MP3, AAC-LC m4a, ALAC m4a, Vorbis and AIFF. `replaygain::apply` writes the result into the file's own tags through `tag_writer` on every platform (`REPLAYGAIN_*`, Opus `R128_*`; ADR 0003 R3) and caches it in `library.json` in one save; a failed or unwritable file gets a per-file outcome and the `replayGainWriteFailed` marker keeps the cache over the stale tag until a write succeeds. An album batch skips only when every file already carries the tags; otherwise the whole album is measured so the pooled values cover it. `Unknown Album` tracks are track-only jobs: they write and cache the track values only and leave any album tags already in the file untouched (rsgain track mode). The engine applies one album batch at a time right after measuring it, so a cancel keeps the batches already written and reports the partial outcome; each batch re-checks the active playback paths and defers a file that started playing instead of rewriting it under the player. A decoded track with no loudness (shorter than one 400 ms block, or fully gated) is written as track gain 0.00 dB / peak 0.000000 with the job's pooled album tags (an all-silent album gets album gain 0.0 / peak 0), like rsgain; only decode failures or unresolvable tracks are skipped. A successful write refreshes the stored `(mtime, size)` stamps, including through the fd backend, so a rescan does not re-parse the file. Permissions go through a platform `RgWriteAccess` gate (SAF/MediaStore/iOS security scope); core never prompts and an unattended scan reports "needs permission". `Library::ScanReplayGainAlbum(album_key)` (GAP-E7) runs the same plan/worker/apply pipeline over one album's files: it emits the same `ScanProgress { phase: "replaygain" }` and `ScanFinished` events, writes tags exactly like the library-wide scan (no new write mode), and queues behind a running scan or tag write as a manual scoped job.

- **Tag writes on phones (`fd-io`):** `TagWriter::write_fd` streams the file to the app-private scratch dir, so peak disk use is 2× the file size and the file is never held in RAM; peak heap is the tag data plus the cover bytes (capped at 20 MiB). Android and iOS call `tag_writer::sweep_scratch(dir)` at start-up, before the first write: it removes `.tag-work.*` copies and `.tag-backup.*` copies older than one hour left by a killed process. A failed restore renames its kept original to `.tag-keep.*` and reports that path; `.tag-keep.*` is never swept and stays for the user. The path backend (temp copy + rename beside the file) is always compiled.

---

## 5. Subsystems Summary

| Subsystem | Key Modules | Highlights |
|---|---|---|
| **Library Scanner & Watcher** | `core/scanner/`, `core/watcher.rs` (feature `fs-watch`), `engine/handlers/library{,.rs}` | Three-phase parallel scan (`Discovering` → `Scanning` via `rayon` + `lofty` → `Covers`) over platform `TrackSource`s (`DirectoryWalker` for Linux/Windows/iOS folders, `ExternalFeed` for Android MediaStore/SAF, `Sources` for several at once). Handles multi-disc albums, compilations, split albums, and per-track artists. ReplayGain tags (`REPLAYGAIN_*`, Opus `R128_*`) are read into each track's `extra`; DSF/DFF containers are read behind the `dsd` feature. Source-owned prune evidence (ADR 0001 C2): a track missing from a completely walked root that the source confirms gone is safe to remove, an absent or empty-suspect root is suspect, and unreadable or partial roots never prune. A scan cancelled before the tracks are applied saves nothing; cancelled while fetching covers it keeps the parsed tracks. 4 s debounced `notify` watcher, compiled only with `fs-watch`. iOS never starts it: `notify` uses kqueue there, one descriptor per file and directory, so changes are found by rescans. |
| **Cover Art & Media Caches** | `core/covers/`, host image caches (Flutter, P4+) | SHA-256 content-addressed album & playlist covers (`c_<hex>.<ext>`), background GC sweep (also of the derived blurred-backdrop files `<stem>_blur.jpg` / `blur_<hash>.jpg`), a decode limit of 64 MP on desktop and 25 MP on Android/iOS, Material accent palette extraction, off-thread UI image LRU caches, and 28 MiB disk LRU for YTM thumbnails. |
| **Collections, Smart Rules & I/O** | `core/{collections,smart}.rs`, `core/{backup,playlist_io,zip_archive}/`, `online/playlist_import.rs` | Liked Songs, manual-order playlists (drag-to-reorder), rule-based Smart Playlists, `.m3u`/`.m3u8` (incl. CP1252 `.m3u`), hardened in-house ZIP64 reader/writer (CRC, traversal, ratio-bomb & encryption guards), full backups (collections, stats, portable settings, listening history) with Android 1.0.1 import/merge/remap semantics, and keyless Spotify / YouTube public playlist matching. |
| **Listening History, Stats & Recaps** | `core/listens/`, `engine/handlers/listens{,.rs}`, `engine/src/listen_writer.rs` | Strictly local yearly `listens/<year>.jsonl` logs with metadata snapshots; imports from Spotify, Apple Music, Last.fm, ListenBrainz, and YouTube Music Takeout; off-thread `RecapSummary` aggregation powering Stats charts, monthly cards, and yearly stories. |
| **Lyrics** | `core/lyrics.rs`, `online/lyrics_lookup/`, `engine/handlers/lyrics{,.rs}` | Local `.lrc` sidecars and embedded tags with smooth click-to-seek highlight; fetched lyrics are saved beside the audio file on desktop and in the app's `lyrics_cache/` on Android/iOS (the platform picks); toggleable online lookup (LRCLIB, NetEase, KuGou, Lyrics.ovh) per track or in batch; timed Musixmatch lyrics via Innertube for YouTube Music tracks. |
| **YouTube Music & Music Videos** | `online/ytm/` (feature `ytm`), `engine/handlers/{ytm,ytm_video}{,.rs}`, `engine/queries/{ytm,ytm_convert}.rs`, `online/ytm/stream.rs` (`PureRustResolver`), `audio-mpv/src/video.rs`, `core::backend::VideoSurface`, `bridge/src/video_ffi.rs`, `app/linux/runner/azurose_video_texture.{h,cc}`, `packages/azurose_platform/.../{GooglevideoDataSource,AndroidVideoTextureChannel}.kt`, `player/{application/{video_texture_controller,ytm_video_panel_controller}.dart,presentation/{layouts/full_player_video_layout,widgets/music_video_surface}.dart}` | Shared keep-alive Innertube client, pure-Rust `PureRustResolver` stream resolution (no external resolver tool; `YtDlpResolver` remains a compatibility alias; `resolve_fallback` and `resolve_music_video_fallback` prefer signed-in `WEB_REMIX` on playback-failure/EOF retries), per-file client-matched `googlevideo.com` HTTP headers (`user-agent`, `referrer`, `http-header-fields`) and full-track demuxer buffering (`demuxer-readahead-secs=1800`, target-scoped `demuxer-max-bytes` (`HttpStream` vs `HttpStreamWithVideo`), `prefetch-playlist=yes`, with explicit `playlist-next` fast-path promotion on manual skip) in `azurose-audio-mpv` matching Android `GooglevideoDataSource` / `GooglevideoStreamCache` and iOS `IosGooglevideoLoader` / `IosStreamTempBuffer`, HTTP EOF auto-retry, Autoplay Radio, on-demand square `ytm-art/` cover caching for playing YTM tracks (driving player covers, blurred backdrop, dynamic accent and MPRIS), cross-distro browser cookie import (Chromium + Firefox families, native/Flatpak/Snap, D-Bus keyring probing), and embedded Full-Screen official music videos rendered via `libmpv` software render context (`VA-API` copy-first hwdec, automatic letterbox/pillarbox crop applied in `copy_rgba_frame` after bar-detection settles, zero-flicker reveal). Linux feeds Flutter's `FlPixelBufferTexture` through the panic-guarded `azurose_video_*` C-ABI (push `g_idle_add_full` frame callback via `VideoSurfaceCell` replacing the 8 ms / 125 Hz timer, pushing surface-independent `frameMetrics` (`hasFrame`, `aspect`) over `dev.okarin.azurose/video` with 1.5% hysteresis so layout never oscillates against rendered pixel rounding; texture/timer/pixel buffer exist only between the full player's `attach` and `detach`); Android streams `googlevideo.com` URLs through `GooglevideoDataSource` (pooled HTTP/2 `OkHttpDataSource` + 4 MiB `Range` chunks + client-matching browser headers, 256 KiB zero-disk-I/O RAM head buffer spilling lazily to disk in `StreamTempBuffer`, prefill started immediately on `load()` with `postAtFrontOfQueue` dispatch and `DefaultLoadControl` 250 ms shared / 500 ms USB Direct streaming playback start threshold), plays adaptive video+audio pairs through Media3 `MergingMediaSource` (with parallel 2 MiB video + 1 MiB audio head pre-buffering while suppressing next-track audio preloads), and renders into a `TextureRegistry.SurfaceProducer` bound to `AzuroseMobileBackend`'s ExoPlayer surface (preserved across player swaps, with `MediaCodecVideoRenderer` surface-swap re-init for `OMX.qcom.*` preventing Qualcomm OMX `native_setSurface` crashes). Guest OMV lookups run `/next` and Videos `/search` concurrently with deterministic studio-MV scoring, `InnertubeClient` and `PureRustResolver` share `shared_ytm_api_agent()` with parallel `music.youtube.com`/`www.youtube.com` TLS pre-warming, a 384 MiB embedded QuickJS heap across desktop and mobile (`-O3` in dev and release, immediate post-extract/error GC, 5 min per-`player_id` failure cooldown), and a 16 MiB-capped `ytm-player-cache.json` disk cache for the ~4.5 MB preprocessed `base.js` solver, and MV stream prefetch overlaps song load (with direct-to-MV start when Video mode resolves before Cover finishes). On desktop wide full player, `FullPlayerHeader` hosts the Cover | Video `SegmentedButton` (when `ytmVideo.available`) and Lyrics & Queue Cinema-mode toggle, and Video mode switches into `FullPlayerVideoLayout` (exact aspect-ratio stage, glass cover+spinner placeholder until first frame, double-click / `T` Cinema mode persisted in `AppSettings.ytm_video_panel_hidden`). `azurose-online`'s YTM code sits behind the `ytm` feature (off by default in `azurose-online`/`azurose-engine`; enabled by `azurose-bridge` across Linux, Windows, Android and iOS, while runtime `ytm_enabled` defaults to `false`); its settings/path contract types stay in every core build. |
| **Desktop & Power Integration** | `azurose-platform-linux/`, `azurose-platform-windows/`, `azurose-online/discord_rpc/`, `azurose-audio-linux/device_reservation.rs`, `engine/handlers/integrations.rs` | Linux: MPRIS2 (`org.mpris.MediaPlayer2.azurose`), StatusNotifierItem tray, XDG portals, single-instance Unix socket, hybrid iGPU/dGPU Vulkan pinning, `power-profiles-daemon` render tiers (Performance / Balanced / Power Saver). Windows (WP8.3): WinRT SMTC (`ISystemMediaTransportControlsInterop`), Win32 `Shell_NotifyIconW` tray, single-instance named mutex + overlapped named pipe (`PIPE_REJECT_REMOTE_CLIENTS`), Registry dark/light watcher, STA COM file dialogs (`azurose-platform-windows`), plus `SPI_GETDESKWALLPAPER` + DWM AccentColor theme seed and borderless DWM window chrome + mini-player (`app/windows/runner/flutter_window.cpp`). Cross-desktop: opt-in Discord Rich Presence (Unix socket / `\\.\pipe\discord-ipc-0..9`). Windows YTM music videos use `FlutterDesktopPixelBufferTexture` (`app/windows/runner/azurose_video_texture.{h,cpp}`) and embedded sign-in uses an ephemeral WebView2 popup (`app/windows/runner/azurose_ytm_signin.{h,cpp}`, `Microsoft.Web.WebView2` `WebView2Loader.dll`). |

**Scanner sources (ADR 0001 C2, ADR 0002).** A scan runs through `scanner::TrackSource`s and core never probes a
track ID itself:
- `DirectoryWalker` (Linux, Windows) wraps the 1.x discovery rules: symlinked roots keep their
  stored IDs, hidden files are scanned, symlink loops are skipped, unreadable sub-folders make the root partial, and
  an empty folder that looks like an unmounted mount point (mountinfo/fstab) is empty-suspect. On Windows (WP8.4),
  stored `Track.id` values never carry the `\\?\` verbatim prefix and always normalize drive letters to uppercase
  (ADR 0002), while `core::paths::os_fs_path` transparently adds `\\?\` / `\\?\UNC\` when paths reach ≥ 248 UTF-16
  code units across scanning, cover extraction/encoding, tag writing, lyrics, atomic JSON writes, M3U I/O, and
  `ReadDirectoryChangesW` folder watching; path comparisons and deduplication use `paths_equal` / `path_starts_with`.
- `RootWalker` (iOS) walks the `root:<rootId>` library folders through `DirectoryWalker` and reports `root:` IDs.
  `TrackLocator` (`scanner/source/roots.rs`) is the only code that turns such an ID into a path: a
  process-wide table of the roots that are open now. A folder that does not open is unreadable, so its
  tracks stay; a folder the user removed is decisive (`engine/handlers/library/roots.rs`), so its tracks
  go. Absolute paths stored by earlier iOS builds are renamed in place on the next scan
  (`scanner/adopt.rs`), which also keeps playlists, favourites and stats.
- `ExternalFeed` is the Android platform feed: explicit MediaStore files, their volume roots, SAF documents with the
  frozen path-shaped `/saf/<documentId>` ID (the `content://` URI goes to the track's `src`) and a `UriOpener` for tag
  and cover reads. A revoked SAF grant is *unreadable*, not absent.
- Each source owns the identity key (verbatim on Linux/iOS, lowercased on Windows/Android shared storage), the play
  URI, opening, `(mtime, size)`, folder cover images, and `confirm_gone`. Each walk reports per-root evidence:
  complete, partial, unreadable, absent or empty-suspect. A track under a partial or unreadable root is kept; under
  an absent or empty-suspect root it is *suspect*; under a complete root the source is asked whether it is gone, and
  only then is it safe-missing. `PrunePolicy` (`Never` / `Safe` / `ForceAll`) applies on every platform (Android
  1.0.1's `prune_missing = true` maps to `Safe`), and `ScanResult` reports both `missing_tracks` (safe-missing) and
  `suspect_tracks` (removable only by the one-off `ForceAll`).
- Owner decision 9: an ejected SD card or an unmounted volume must not empty the library. The Android adapter
  remembers the volume roots a successful MediaStore query could see in the device-local
  `AndroidKnownVolumeRoots` setting (`settings::KEY_KNOWN_VOLUME_ROOTS`, helpers `known_volume_roots` /
  `remember_volume_roots` in `scanner::source`) and feeds vanished roots back as absent evidence. The key is
  device-local: the WP2.5 backup layer must never copy it from another device. A remembered volume root whose
  directory has vanished is reported absent even under a stale complete snapshot.

---

## 6. Persistence & On-Disk Data (`~/.azurose`)

All user state lives in the app dir (`core::paths::CoverPaths::app_dir`), resolved in this order: the dir the host sets at startup with `CoverPaths::set_app_dir` (Android `Context.filesDir`, iOS Application Support); `$AZUROSE_APPDIR` (also isolates the single-instance lock); otherwise `%APPDATA%\Azurose` on Windows (an earlier `%USERPROFILE%\.azurose` stays in use while it holds `library.json` or `native-settings.json` and the new dir holds neither, O-04; resolved once per process) and `~/.azurose` on Linux. Unit tests without a thread-local override use a per-process temp dir, never `~/.azurose` or `$AZUROSE_APPDIR`:

| Path | Format | Owner |
|---|---|---|
| `library.json` | `camelCase` — indexed albums & tracks; per-track `replayGain` {`trackGain`, `trackPeak`, `albumGain`, `albumPeak`} is the gain cache (ADR 0003 R4), filled by the scanner from the file's tags and replaced by the apply pipeline after a scan; a re-parse that finds no ReplayGain/R128 tag keeps the cached value, and `replayGainWriteFailed: true` (absent = false) keeps it even over a stale tag until a write succeeds; `scanSchema` records the scanner's tag schema (value 2 re-parses older entries once); `src` is the play URI (SAF `content://`) when present | `core::library` |
| `native-collections.json` | `camelCase` — playlists, Liked Songs, smart playlists | `core::collections` |
| `native-settings.json` | `PascalCase` — lenient per-key parse; unknown keys preserved in `extra`; superset of both apps' keys (Android `EqPreset`/`EqGains` and device-local `Android*` keys, including `AndroidKnownVolumeRoots`, included); Android 1.0.1 PEQ keys and profiles are dropped on load with a log line (ADR 0001 C1). Device-local keys never travel in a backup, including `AndroidBackupSourceRoots` and every `ui.*` UI-state key (GAP-U1, stripped by prefix on export, ignored on import): up to 32 path hints learned from imported backups for the post-scan track-ID remap, persisted on every platform and never exported. | `core::settings` |
| `native-stats.json` | `PascalCase` — play counts and last-played timestamps; unknown keys preserved in `extra` | `core::stats` |
| `native-session.json`, `native-queue.json`, `native-queue-original.json`, `native-queue-user.json` | `PascalCase` — restored local queue, pre-shuffle order, user "Play next" order and playback position; unknown keys preserved in `extra`. A 1.0 session has no user file and no split keys (`CurrentSection`, `SourceCursor`, `UserPos`, `SourceKind`, `SourceTitle`, `SourceKey`, `SourceBoundary`); every split key is optional and absent means the 1.0 value, so an old session saves back byte-identically. `Index` keeps the 1.0 meaning (non-YouTube-Music tracks before the source cursor) for old readers. | `core::session` |
| `lyrics_cache/<sha256>.lrc` | UTF-8 LRC text of online-fetched lyrics, keyed by a hash of the track id (Android/iOS save location; desktop writes `<audio>.lrc` beside the file) | `core::lyrics` |
| `listens/<year>.jsonl` | Append-only JSON Lines with metadata snapshots | `core::listens::store` |
| `covers/`, `artists/`, `listen-art/`, `ytm-art/` | Content-addressed covers (`c_<hex>.<ext>`) and their derived blurred backdrops (`*_blur.jpg`, `blur_<hash>.jpg`), artist portraits, history & YTM art caches | `core::covers` (host UI caches read them) |
| `ytm-auth.json`, `ytm-cookies.txt` | Mode `0600` YTM auth metadata & Netscape cookie jar (excluded from backups) | `azurose_online::ytm::auth` |
| `discord-art-cache.json`, `direct-default-sink.json` | Discord artwork URL cache; saved PipeWire default sink for crash recovery | `azurose_online::artwork_lookup`, `azurose-audio-mpv` (`backend/direct/bridge.rs`) |
| `native-error.log` | Unexpected errors and panic backtraces | `core::error_log` |
| `azurose-ios-log.txt` (iOS only, in the Files-visible `Documents/`, not the app dir) | One line per file pick and startup problem, no file names; starts over at 64 KiB | `IosDiagnostics.swift` |

**Atomic `.bak` durability (`core::json_store`, which absorbed the Android `fsutil`):** Every store write writes a unique hidden sibling temp file, hard-links the current file to `<file>.bak`, and atomically renames the temp file into place. On load, a damaged or missing primary is restored from `.bak` (written back atomically, under the store's write lock so it never races a save) while the unreadable file is kept as `.corrupt`; `library.json` remembers that it was restored (`LibraryStore::restored_from_backup`).

---

## 7. Rendering, Theme & Motion (Flutter + `azurose_ui`)

- **Material 3 Expressive (`packages/azurose_ui/`):** `buildTheme` configures official `material_ui`
  component themes with the Expressive `StyleVariant` (including `menuTheme`, `menuButtonTheme`,
  `dropdownMenuTheme`, `popupMenuTheme`, `bottomSheetTheme`, and `dialogTheme`), Tonal Spot
  `ColorScheme.fromSeed` derived from the playing cover's Rust accent seed (or desktop wallpaper), bundled
  Roboto and Material Symbols Rounded subsets, and `AzuroseMotion` spring, duration, and curve tokens.
  `AzuroseApp` caches light and dark `ThemeData` lazily per active brightness with
  `themeAnimationDuration: Duration.zero` to avoid full-tree rebuild storms on track change. Small action
  menus converge on `ActionMenuButton` (`MenuAnchor` on wide windows, `showAzuroseBottomSheet` on compact),
  and dialogs share `showAzuroseAdaptiveDialog` / `azuroseDialogAnimationStyle`.
- **Non-Blocking Floating Progress & Notices (`app/lib/app/shell/app_snackbar_host.dart`):** Long-running
  operations run off the UI thread in Rust and surface in a unified bottom-right floating card stack
  (`SnackBarHost` with `AnimatedPositioned` tracking the supporting pane): `ScanBanner` (library scan,
  cover resync, and ReplayGain with dedicated cancel), `LyricsBatchBanner`, `BackgroundJobsBanner`
  (`backgroundJobsProvider` tracking listen history import/export, backup/playlist import/export, and
  artist-picture refreshes), and single-slot Undo/notice snackbars (including unhandled engine `Notice`
  events via `ProjectionState.noticeSeq`).
- **Bounded GPU & Image Memory:** `ImageCache` is capped at 48 MB on desktop and 32 MB on mobile and cleared
  when the window hides or backgrounds. `CoverImage` decodes into fixed width buckets (64–1024 px), with a
  fixed 64 px cap (`maxCacheWidth: 64`) for `FullPlayerBackdrop`. Each blurred cover lives inside its own
  `RepaintBoundary` child of `AnimatedSwitcher` so Gaussian blur runs once per cover instead of every frame.
- **Tick Isolation, Shared Motion & Smooth Scrolling:** Playback position ticks route through
  `playbackPositionProvider` (`ValueNotifier<double>`) directly into `RepaintBoundary`-isolated seek/progress
  bars. Shell panes, floating banners, and hover controls share spring-driven `AzuroseAnimatedPresence`,
  while page/tab/search/recap switches share `PaneSwitcher` and `AzuroseMotion` tokens. Desktop mouse-wheel
  and trackpad scrolling uses Lenis-style continuous `ScrollActivity` physics (`packages/azurose_ui/lib/scroll/`).
  All route transitions (including iOS via `AnimationsAwarePageTransitionsBuilder`), dialogs, sheets, and
  micro-animations honor `EnableAnimations`, system reduce-motion, and `power-profiles-daemon` Power Saver tier.

---

## 8. Cross-Platform On-Disk & Upgrade Contracts

Linux, Android, iOS, and archived 1.0.x releases share the following interoperability and in-place upgrade
contracts — **never break them unilaterally**:

| Contract | Requirement |
|---|---|
| **Material 3 Scheme** | `crates/azurose-core/src/ui_scheme.rs` and its golden test are identical across both repositories. |
| **Collections Backup ZIP** | Entry names (`native-collections.json`, `native-stats.json`, `native-settings.json`, `listens/<year>.jsonl`, playlist covers `native_pl_*` / `c_<hex>.*`) must remain bidirectionally compatible. Export strips device-local settings (tokens, audio/GPU/window/Android storage keys) and writes `coverArt` as relative `covers/<name>`; import keeps the stored cover name, writes raw bytes and never overwrites an existing non-empty cover, leaves local values for every settings key the backup does not carry (an Android backup has no desktop PEQ profile), appends the backup's path hints to the device-local `AndroidBackupSourceRoots` list (cap 32, never exported), and runs the post-scan remap for foreign track IDs in collections, stats and listens. |
| **Settings Round-Trip** | Unknown platform-specific keys round-trip through `extra`; never rename existing keys. `native-settings.json` is a superset of both 1.x apps; Android 1.0.1 PEQ keys and profiles are dropped on load (ADR 0001 C1), device-local keys (`backup::DEVICE_LOCAL_SETTINGS_KEYS` and every `ui.*` key, GAP-U1) never travel in a backup. |
| **Artist Pictures & Cover Hashing** | Shared `artists/a_<hash>.jpg`, `c_<hash>.jpg`, `misses.json` layout and `CoverPaths::hash_name` (UTF-16 code-unit base36 hash). |
| **Library JSON** | `camelCase` keys; unknown keys survive `extra`. Per-track `replayGain` is the shared gain cache (ADR 0003 R4); `scanSchema` is 2 and an entry whose value differs is re-parsed once. The scanner overwrites `scanSchema` always and `replayGain` only when the file carries a tag, so a cached computed gain survives an untagged re-parse; while `replayGainWriteFailed` is true it keeps the cache even over a tag, because the last write to the file failed. |
| **Track IDs** | ADR 0002. Linux, Windows and Android IDs are absolute paths (Windows: one spelling per file, checked in P8); Android SAF documents use the frozen path-shaped `/saf/<documentId>` logical ID (the `content://` URI is the track's `src`); iOS uses `root:<rootId>/<relPath>` (P9), where `rootId` is the folder's name (`documents` for the app's own). Core treats IDs as opaque and resolves keys, opening and existence through `scanner::TrackSource`; `scanner::TrackLocator` (ADR 0002) turns a `root:` ID into the path it has in this run, and `Track::local_path()` is what every file access uses; identity comparison is verbatim on Linux and iOS and case-insensitive on Windows and Android (ADR 0001 C2.3). `TrackPathMapper` is case-insensitive everywhere and remaps foreign IDs (Unix, `/saf/`, Windows, `root:`) by trailing segments on import and after a scan. No synthetic IDs for local tracks. |
| **Missing tracks** | ADR 0001 C2: a track is removed only when its root was walked completely and its source confirms it gone (MediaStore and real paths: file absent on disk; `/saf/`: not listed by a complete walk). Absent or empty-looking roots (unmounted disks, ejected SD cards, remembered Android volumes) make tracks *suspect*; unreadable or partial roots never prune. `PrunePolicy {Never, Safe, ForceAll}` on every platform. |
