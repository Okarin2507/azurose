<div align="center">

<img src="packaging/linux/icons/hicolor/scalable/apps/azurose.svg" width="96" alt="Azurose logo">

# Azurose

**A cross-platform, bit-perfect music player powered by a shared Rust engine and a Material 3 Expressive Flutter UI.**

[![Release](https://img.shields.io/github/v/release/Okarin2507/azurose?style=flat-square&color=4FD6BE&label=release)](https://github.com/Okarin2507/azurose/releases/latest)
[![Platforms](https://img.shields.io/badge/platforms-Linux%20·%20Windows%20·%20Android%20·%20iOS-E8C060?style=flat-square)](#platforms)
[![Rust](https://img.shields.io/badge/Rust-2024%20·%201.89+-FF6B35?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Flutter](https://img.shields.io/badge/Flutter-3.50+-02569B?style=flat-square&logo=flutter&logoColor=white)](https://flutter.dev/)
[![License](https://img.shields.io/badge/license-EUPL--1.2-6E7781?style=flat-square)](LICENSE)

Gapless & bit-perfect playback (`libmpv` + Direct ALSA on Linux · `libmpv` + WASAPI Exclusive on Windows · Media3 + userspace USB Audio on Android · `AVAudioEngine` + Rust PCM on iOS) ·
32-band parametric EQ · in-process ReplayGain 2.0 · optional pure-Rust YouTube Music streaming · Material 3 Expressive interface.

[Overview](#overview) · [Platforms](#platforms) · [Features](#features) · [Performance & Footprint](#performance-and-footprint) · [Installation](#installation) · [Build from Source](#build-from-source) · [Usage](#usage) · [Data & Privacy](#data-and-privacy) · [Architecture](docs/Architect.md)

</div>

> [!NOTE]
> Screenshots for the Azurose 2.0 Flutter interface will be added once the 2.0 release build is finalized.
> The archived 1.0 releases (iced Linux 1.0.0 and Compose Android 1.0.1) remain preserved under git tags
> `legacy-desktop-1.0.0` and `legacy-android-1.0.1`.

---

## Overview

Azurose is a local-first music player engineered around one UI-agnostic Rust core (`azurose-engine`) paired
with an adaptive Material 3 Expressive Flutter client. Every platform shares the exact same playback state
machine, two-section queue, library scanner, 32-band parametric equalizer math, ReplayGain 2.0 analyzer,
backup format, and listening history — while delegating audio output and OS integration to native backends.

- **Audio fidelity first.** True gapless playback, equal-power crossfade, in-process ReplayGain 2.0 scanning
  and playback, a 32-band RBJ biquad parametric equalizer, Direct ALSA bit-perfect output on Linux, WASAPI
  Exclusive output with hardware endpoint volume on Windows, and a userspace USB Audio Class 1.0/2.0 driver
  (`azurose-usb`) for bit-exact PCM and native DSD/DoP on Android.
- **Engineered to stay light.** Paged FFI queries (only visible rows and file paths cross the bridge),
  zero-allocation `library.json` parsing, O(1) track indexing, bucketed cover decoding with bounded image
  caches, subsetted fonts, R8/LTO/symbol-stripped release artifacts, and power-profile-aware rendering.
- **Adaptive Material 3 Expressive UI.** Official Material 3 components with Tonal Spot palettes derived
  from the active album cover or desktop wallpaper, dark/light/system themes, adaptive desktop/tablet/phone
  navigation, configurable interface scaling, and English & Vietnamese localization.
- **Local first, online strictly opt-in.** Smart multi-disc and compilation grouping, inline tag editing
  (including crash-safe file-descriptor rewrites on mobile), synced lyrics, and private on-device listening
  recaps. Online artwork, lyrics, Discord Rich Presence, and YouTube Music are disabled until enabled.

---

## Platforms

| Platform | Audio Backend | OS Integration | Distribution |
|---|---|---|---|
| **Linux** (`x86_64`) | In-process `libmpv` (PipeWire / PulseAudio / ALSA), Direct ALSA `hw:` bit-perfect + optional PipeWire volume bridge | MPRIS2, StatusNotifierItem tray, XDG Portals, `power-profiles-daemon`, hybrid GPU policy, single-instance socket | `.deb`, `.rpm`, `.pkg.tar.zst`, `.tar.gz`, `PKGBUILD` |
| **Windows** (`x86_64`, Windows 10/11) | In-process bundled `libmpv-2.dll` (WASAPI Shared & Exclusive bit-perfect + `IAudioEndpointVolume` hardware mixer) | WinRT SMTC, Win32 system tray, borderless DWM chrome, mini player, Registry dark/light & wallpaper/DWM accent, COM file pickers, single-instance named pipe | Inno Setup installer (`-setup.exe`), portable `.zip` (app-local VC++ runtime) |
| **Android** (API 28–35, `arm64-v8a` / `x86_64`) | Media3 ExoPlayer + userspace `azurose-usb` (UAC1/UAC2 bit-perfect PCM, native DSD & DoP, hardware volume) | `MediaLibraryService` (Lock Screen, notifications, Android Auto), MediaStore & SAF, in-app document picker | Split-per-ABI & universal signed APKs (in-place upgrade from 1.0.x) |
| **iOS** (15.0+, `arm64`) | `AVAudioEngine` + Rust `IosPcmDecoder` (Symphonia + `symphonia-opus` + DSD→PCM for Ogg/Opus/DSD gapless playback) | `MPNowPlayingInfoCenter`, `MPRemoteCommandCenter`, Files sharing & security-scoped folder bookmarks | Unsigned IPA for free-Apple-ID sideloading ([guide](docs/IOS_SIDELOAD.md)) |

---

## Features

### Playback and audio engine

| Capability | Details |
|---|---|
| **Gapless playback** | Next track is pre-queued inside the native backend (`libmpv` on Linux & Windows, Media3 on Android, shared `AVAudioPlayerNode` / `AVQueuePlayer` on iOS) so transitions are seamless. |
| **Crossfade** | 2–12 s equal-power overlap (spare `libmpv` stream on Linux & Windows; backend-driven dual-player fade on mobile). Same-album consecutive tracks remain gapless, and crossfade is automatically bypassed in Direct/Exclusive bit-perfect modes. |
| **Bit-perfect output** | **Linux:** exclusive `alsa/hw:` output with D-Bus device reservation (`org.freedesktop.ReserveDevice1`), live path verification, DAC hardware mixer sync, and an optional PipeWire virtual volume sink (`azurose-direct-bridge`) with crash-safe default-sink recovery.<br>**Windows:** exclusive WASAPI output (`wasapi-exclusive/{endpoint}`) with live path verification and `IAudioEndpointVolume` hardware volume/mute control.<br>**Android:** userspace USB Audio Class 1.0/2.0 over `usbdevfs` (`azurose-usb`) supporting bit-exact PCM, native DSD and DoP, async isochronous feedback, and UAC hardware volume. |
| **32-band parametric EQ** | Peaking, low/high shelf, and low/high pass RBJ biquads; interactive frequency-response curve; automatic preamp headroom; built-in presets; up to 64 custom profiles; and Equalizer APO / AutoEQ `.txt` import & export. |
| **ReplayGain 2.0** | Off, Track, or Album gain (applied in hardware on supported Direct ALSA / WASAPI Exclusive DACs), plus built-in library-wide and album-scoped EBU R128 (`-18 LUFS`) scanning with clip prevention — decoded in process with Symphonia + `symphonia-opus` on desktop/iOS and MediaCodec on Android, written to file tags (`REPLAYGAIN_*` / Opus `R128_*`), and cached in `library.json`. |
| **Stream inspector** | Live codec, sample rate, bit depth, bitrate, and verified output-path breakdown. |

### Library, collections and metadata

- **Parallel scanning and safe pruning.** Multi-threaded `rayon` + `lofty` scanner supporting FLAC, MP3, WAV,
  AAC, OGG, M4A, ALAC, Opus, WMA, AIFF, and DSD (`.dsf`/`.dff`). Handles multi-disc sets, compilations, split
  albums, and per-track artists, with source-owned prune safety so unmounted drives or revoked mobile grants
  never wipe your library. Live folder watching runs asynchronously on desktop.
- **Virtualized browse & Unicode search.** Paged album, track, and artist queries backed by NFKC/NFKD Unicode
  folding and word-AND search. Artist pages include top tracks, discographies, and optional portraits from
  NetEase, TheAudioDB, fanart.tv, Discogs, or Deezer.
- **Cover art & tag editing.** SHA-256 content-addressed cover cache (`c_<hex>.<ext>`), single-track and
  whole-album tag editing (`lofty`, with scratch-file atomic rewrites on desktop and `fd-io` on Android/iOS),
  and optional online cover search (iTunes, Deezer, MusicBrainz / Cover Art Archive, Discogs).
- **Playlists, queue & cross-platform backups.** Two-section queue (Play Next + Up Next) with drag-to-reorder
  and timed Undo, Liked Songs, manual playlists, rule-based smart playlists, `.m3u`/`.m3u8` import/export,
  hardened ZIP64 backups (CRC32, path-traversal, ratio-bomb, and encryption guards) interchangeable across
  Linux, Windows, Android, and iOS, plus key-free matching of public Spotify and YouTube playlists.

### YouTube Music (optional, off by default)

- **Pure-Rust stream resolution.** Powered by an in-process InnerTube client and embedded QuickJS cipher
  solver (`PureRustResolver`) — no external `yt-dlp` or JavaScript runtime installation required — with
  pooled TLS pre-warming, singleflight `/next` request coalescing, in-flight next-track pre-resolve
  promotion, and background player-cache persistence.
- **Audio & official music videos.** Browse Home, Explore, Search, and your signed-in library. Switch between
  **Cover** and **Video** in the full-screen player across Linux (`libmpv` VA-API + `FlPixelBufferTexture` with
  automatic letterbox/pillarbox cropping), Windows (`libmpv` D3D11VA + `FlutterDesktopPixelBufferTexture`),
  Android (Media3 `SurfaceProducer`), and iOS (`AVQueuePlayer` + `FlutterTexture`).
- **Timed lyrics, radio & isolated storage.** Timed lyrics fall back cleanly to enabled providers, Autoplay
  Radio extends playback, and session cookies stay local (`0600` permissions, excluded from backups) via
  one-click browser import on Linux or ephemeral in-app WebView sign-in on Windows (WebView2), Android, and
  iOS. YouTube Music items never mix into your local library or collections.

### Listening history, recaps and lyrics

- **Private history & recaps.** Yearly JSON Lines logs (`listens/<year>.jsonl`) with metadata snapshots,
  imports from Spotify, Apple Music, Last.fm, ListenBrainz, and YouTube Music Takeout, CSV/JSONL export,
  period stats, listening-clock/weekday charts, listener persona, monthly cards, and yearly stories.
- **Synced lyrics.** Local `.lrc` sidecars and embedded lyrics with click-to-seek highlighting, plus optional
  per-track or batch lookup from LRCLIB, NetEase, KuGou, and Lyrics.ovh.

---

## Performance and Footprint

Azurose is designed around explicit resource budgets enforced in CI (`tools/perf/budgets.json`) and
architectural discipline across both Rust and Flutter:

| Desktop Budget / Target (Linux & Windows) | Limit | Enforcement |
|---|---:|---|
| Idle CPU (median, % of one core) | `< 1.0 %` | Enforced in CI (`flutter.yml` `perf` job & `windows.yml` self-test) |
| Playing FLAC CPU (median, % of one core) | `<= 2.0 %` | Verified on real audio hardware |
| Cold start (exec → first frame, GPU session) | `<= 639 ms` | Verified on real GPU session (reported in CI under headless/Xvfb) |
| Memory ceilings (Linux PSS / Windows Private Bytes: idle / playing / fullscreen) | `< 270 / 327 / 441 MB` | Verified on real GPU session |

> [!NOTE]
> Final Azurose 2.0 release measurements (Linux PSS/RSS/CPU/cold-start, Windows Private Bytes/Working
> Set/CPU/cold-start, Android cold-start/PSS/split APK sizes, and iOS IPA footprint) will be recorded from
> signed 2.0 release builds using [`tools/perf/linux-measure.sh`](tools/perf/linux-measure.sh),
> [`tools/perf/windows-measure.ps1`](tools/perf/windows-measure.ps1), and
> [`tools/perf/android-measure.sh`](tools/perf/android-measure.sh).

### How Azurose stays lean

- **Rust engine efficiency:** single multi-worker `azurose-engine` runtime (`azurose-rt`), zero-allocation
  field & lenient numeric `serde` visitors for `library.json`, O(1) `track_id -> album` lookup index, async
  background folder-watcher initialization, lazy Windows tray and WASAPI hardware-volume worker threads,
  cached pre-init colour preferences on Linux & Windows, glibc malloc arena cap (`MALLOC_ARENA_MAX=2`) and
  idle `malloc_trim`, `regex-lite` in `azurose-core`, and desktop-only `fs-watch` (omitted on Android/iOS).
- **Lean FFI & Flutter rendering:** paged queries cap rows per call and pass file paths (never raw image
  bytes); `ImageCache` is capped at 48 MB on desktop and 32 MB on mobile (cleared on background/hide); covers
  decode into fixed width buckets (64 px fixed cap for blurred backdrops); per-child `RepaintBoundary` caching
  avoids re-running full-screen blurs during track transitions; position ticks flow through a dedicated
  `ValueNotifier<double>` without rebuilding widget subtrees; and `ThemeData` is cached lazily per active
  brightness.
- **Compact release artifacts:** fat LTO + `codegen-units = 1` + `opt-level = "s"` + symbol stripping
  (`panic = "unwind"` preserved for FFI safety), `--split-debug-info` on Linux/Windows/Android/iOS, MSVC
  `/Gy /Gw /OPT:REF /OPT:ICF` + sidecar exclusion and LZMA2 solid Inno Setup compression on Windows, Android
  R8 code & resource shrinking with split-per-ABI APKs and `en`/`vi` locale filtering, iOS
  `DEAD_CODE_STRIPPING` + `strip -x`, and pinned Roboto (~161 KB) + Material Symbols Rounded (12 KB) font
  subsets.

---

## Installation

### Linux

#### 1. Runtime dependencies

`libmpv` and `libasound` are loaded dynamically at runtime; `libpipewire` and GTK 3 are linked by the bundle.

| Distribution | Required packages |
|---|---|
| **Arch Linux / Manjaro / EndeavourOS** | `sudo pacman -S gtk3 mpv alsa-lib pipewire hicolor-icon-theme` |
| **Debian / Ubuntu / Pop!_OS / Linux Mint** | `sudo apt install libgtk-3-0 libmpv2 libasound2t64 libpipewire-0.3-0` *(use `libasound2` on older releases)* |
| **Fedora / Nobara / RHEL** *(RHEL needs EPEL + RPM Fusion for `mpv-libs`)* | `sudo dnf install gtk3 mpv-libs alsa-lib pipewire-libs` |
| **openSUSE Tumbleweed / Leap** | `sudo zypper install libgtk-3-0 libmpv2 libasound2 libpipewire-0_3-0` |

> [!NOTE]
> Close-to-tray background playback requires a desktop shell supporting StatusNotifierItem tray icons.

#### 2. Prebuilt packages

Download the matching artifact from [GitHub Releases](https://github.com/Okarin2507/azurose/releases/latest)
and verify against `SHA256SUMS.txt`:

- **Debian / Ubuntu (`.deb`):** `sudo apt install ./azurose_<version>_amd64.deb`
- **Fedora / openSUSE / RHEL (`.rpm`):** `sudo dnf install ./azurose-<version>-1.x86_64.rpm` (or `sudo zypper install --allow-unsigned-rpm ...`)
- **Arch Linux (`.pkg.tar.zst` or `PKGBUILD`):** `sudo pacman -U ./azurose-<version>-1-x86_64.pkg.tar.zst` (or `cd packaging/linux && makepkg -si`)
- **Generic tarball (`.tar.gz`, installs to `~/.local`):** extract and run `./install.sh` (`./install.sh uninstall` keeps `~/.azurose`)

### Windows (`x86_64`)

Download either artifact from [GitHub Releases](https://github.com/Okarin2507/azurose/releases/latest) and
verify against `SHA256SUMS.txt` (both bundle `libmpv-2.dll`, `WebView2Loader.dll`, and app-local Visual C++
runtime DLLs so no separate redistributable install is required):

- **Installer (`azurose-<version>-windows-x64-setup.exe`):** per-user Inno Setup installer (no administrator
  prompt required; uninstall preserves `%APPDATA%\Azurose`).
- **Portable archive (`azurose-<version>-windows-x64.zip`):** extract anywhere and launch `azurose.exe`.

> [!NOTE]
> Windows releases are currently unsigned; SmartScreen may prompt **More info → Run anyway** on first launch.
> See [`packaging/windows/README.md`](packaging/windows/README.md) and
> [`docs/WINDOWS_TEST_CHECKLIST.md`](docs/WINDOWS_TEST_CHECKLIST.md).

### Android

Download the `arm64-v8a` (recommended for modern devices), `x86_64`, or universal APK from
[GitHub Releases](https://github.com/Okarin2507/azurose/releases/latest). Signed releases share the same
`applicationId` (`dev.okarin.azurose`) and signing key as 1.0.x for seamless in-place upgrades.

### iOS (free sideload)

Download the unsigned `.ipa` from [GitHub Releases](https://github.com/Okarin2507/azurose/releases/latest)
and install with SideStore, AltStore, or Sideloader. See [`docs/IOS_SIDELOAD.md`](docs/IOS_SIDELOAD.md) for
setup, 7-day refresh workflow, and Files app integration.

---

## Build from Source

Building requires **Rust 1.89+** (workspace pins `1.99.1` via [`rust-toolchain.toml`](rust-toolchain.toml)),
**Flutter 3.50.3 / Dart 3.14+**, `cmake`, `ninja`, `pkg-config`, `clang` / `libclang`, and platform headers.
See [`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md) for full environment setup.

### Linux build dependencies

| Distribution | Command |
|---|---|
| **Arch Linux** | `sudo pacman -S rustup base-devel cmake ninja clang pkgconf gtk3 pipewire mpv alsa-lib dbus` |
| **Debian / Ubuntu** | `sudo apt install build-essential cmake ninja-build pkg-config clang libclang-dev libgtk-3-dev libpipewire-0.3-dev libspa-0.2-dev libdbus-1-dev libmpv-dev libasound2-dev` |
| **Fedora** | `sudo dnf install gcc-c++ cmake ninja-build clang clang-devel pkgconf-pkg-config gtk3-devel pipewire-devel dbus-devel mpv-libs-devel alsa-lib-devel` |
| **openSUSE** | `sudo zypper install gcc-c++ cmake ninja clang llvm-devel pkg-config gtk3-devel pipewire-devel dbus-1-devel mpv-devel alsa-devel` |

### Build commands

```bash
git clone https://github.com/Okarin2507/azurose.git
cd azurose

# Linux release bundle (Cargokit builds crates/azurose-bridge automatically)
(cd app && flutter pub get && flutter build linux --release --split-debug-info=build/debug-info)

# Linux distribution packages (.tar.gz, .deb, .rpm, .pkg.tar.zst + SHA256SUMS.txt in dist/)
packaging/linux/package-all.sh

# Windows release bundle & packages (PowerShell on Windows x64 with VS C++ Build Tools + Inno Setup 6)
# (cd app && flutter pub get && flutter build windows --release --split-debug-info=build/debug-info)
# pwsh -File packaging\windows\package.ps1 -DistDir dist\windows

# Android split-per-ABI release APKs (unsigned unless AZUROSE_KEYSTORE_* env vars are set)
(cd app && flutter build apk --release --split-per-abi --split-debug-info=build/debug-info \
  --target-platform android-arm64 --target-platform android-x64)

# iOS unsigned release build (macOS + Xcode)
(cd app && flutter build ios --release --no-codesign --split-debug-info=build/debug-info)
```

### Cargo feature flags

`azurose-core` defaults to **no features** (lean portable build): `fs-watch`, `dsd`, `rg-scan`, and `fd-io`.
`azurose-engine` enables `fd-io`, enables `fs-watch` only on desktop targets, and defaults to `rg-scan`.
`azurose-audio-mpv` and `azurose-audio-linux` default to `pipewire-bridge`; `azurose-platform-linux` defaults
to `tray` and `portal`; `azurose-online` gates YouTube Music behind `ytm` (enabled by `azurose-bridge`, with
runtime `ytm_enabled` defaulting to `false`). The release profile keeps `panic = "unwind"` on every platform
so parser `catch_unwind` guards and FFI panic hooks remain active.

---

## Usage

### Keyboard shortcuts (Desktop)

All shortcuts are also visible in **Settings → Shortcuts** and via the `?` overlay.

| Category | Action | Shortcut |
|---|---|---|
| **Playback** | Play / pause | `Space` |
| | Previous / next track *(previous restarts after 3 s)* | `←` / `→`, media keys |
| | Seek −10 s / +10 s | `Shift + ←` / `Shift + →` |
| | Toggle shuffle / cycle repeat mode | `Ctrl + S` / `Ctrl + R` |
| | Mute / volume up / volume down | `M`, `↑` / `↓` or `K` / `J` |
| **Navigation** | Focus search | `/` or `Ctrl + F` |
| | Rescan library | `F5` |
| | Switch primary tabs | `Ctrl + 1` … `Ctrl + 5` |
| | Undo last queue/playlist action | `Ctrl + Z` |
| | Close menu / go back | `Esc` |
| **Full-screen** | Toggle full-screen player | `F` |
| | Toggle Up Next / Lyrics side pane | `Q` / `L` |
| | Toggle Lyrics & Queue cinema panel *(video mode)* | `T` or double-click video |
| **Window** | Toggle mini player | `Ctrl + M` |
| | Shortcuts overlay / quit | `?` / `Ctrl + Q` |

### Desktop integration (Linux & Windows)

- **Linux:** control playback via MPRIS2 from media keys, desktop panels, or CLI (`playerctl -p azurose play-pause`),
  and forward paths/URIs into a running instance automatically via the single-instance Unix socket.
- **Windows:** control playback from Windows media overlay / hardware keys via WinRT SMTC, minimize to the
  Win32 system tray, and forward files/URIs into a running instance via the per-app-dir named pipe.

---

## Data and Privacy

All user data stays local (`~/.azurose` on Linux, `%APPDATA%\Azurose` on Windows, app-private `filesDir` on
Android, Application Support on iOS). Set `AZUROSE_APPDIR=<dir>` on desktop to run an isolated profile.

| Path | Contents |
|---|---|
| `library.json` | Indexed local tracks, albums, and cached ReplayGain measurements |
| `native-settings.json` | Appearance, audio, 32-band PEQ, online-service, and UI preferences |
| `native-collections.json` | Playlists, Liked Songs, and smart playlists |
| `native-stats.json` | Per-track play counts and last-played timestamps |
| `listens/<year>.jsonl` | Private yearly listening history (JSON Lines) |
| `native-session.json`, `native-queue*.json` | Restored two-section playback queue and playback position |
| `covers/`, `artists/`, `listen-art/`, `ytm-art/` | Content-addressed cover art and artwork caches |
| `ytm-auth.json`, `ytm-cookies.txt` | Optional YouTube Music session (`0600`, never included in backups) |
| `native-error.log` | Unexpected errors and panic reports |

Every core JSON store writes atomically via a temp sibling and recovers automatically from `.bak`. Azurose
collects zero telemetry; every online lookup (covers, artist portraits, lyrics, Discord RPC, YouTube Music)
is opt-in.

### Environment variables (Desktop)

| Variable | Effect |
|---|---|
| `AZUROSE_APPDIR=<dir>` | Use an alternate data directory with an isolated single-instance lock |
| `AZUROSE_MPV_LOG=<file>` | Write verbose `libmpv` logs for diagnosing audio or video output |

---

## Tech Stack

| Layer | Technologies |
|---|---|
| **Rust Core & Engine** | [Rust](https://www.rust-lang.org/) 2024 (MSRV 1.89, toolchain 1.99.1), `tokio` 1.50, `rayon` 1.10, `serde` / `serde_json`, `regex-lite`, `unicode-normalization`, `flate2` + `crc32fast` (ZIP64) |
| **FFI Bridges** | [flutter_rust_bridge](https://cjycode.com/flutter_rust_bridge/) 2.13 (Dart ↔ Rust) and [UniFFI](https://mozilla.github.io/uniffi-rs/) 0.32 (Kotlin / Swift ↔ Rust) in one shared native library (`azurose-bridge`) |
| **UI & Theme** | [Flutter](https://flutter.dev/) 3.50+, official `material_ui` 1.13 (Material 3 Expressive), `flutter_riverpod` 3.x, `go_router` 18.x, `material-colors` 0.4, subsetted Roboto & Material Symbols Rounded |
| **Audio, Video & DSP** | Linux: `libmpv` (`libloading`), `pipewire-rs` 0.10, Direct ALSA (`libasound`) · Windows: bundled `libmpv-2.dll`, WASAPI Shared/Exclusive + `IAudioEndpointVolume` · Android: Media3 ExoPlayer 1.11 + userspace `azurose-usb` (UAC1/UAC2) · iOS: `AVAudioEngine` + `AVQueuePlayer` · Shared: 32-band RBJ biquad PEQ, EBU R128, Symphonia 0.6 + `symphonia-opus`, `lofty` 0.25 |
| **Online & Desktop** | `ureq` 3.5 (`rustls`), embedded QuickJS (`rquickjs`) for YTM cipher solving, `zbus` 6.5 (MPRIS2, power profiles, ALSA device reservation), `ksni` 0.3 (SNI tray), `ashpd` 0.14 (XDG Portals), `windows` 0.58 (WinRT SMTC, Win32 tray, COM pickers, Registry theme, named pipes), WebView2 (Windows YTM sign-in) |
| **Imaging & Watching** | `image` 0.25, `fast_image_resize` 6.2, `notify` 9.0 (desktop only: `inotify` / `ReadDirectoryChangesW`) |

### Project layout

```text
azurose/
├── app/                                   # Flutter application (Linux, Windows, Android, iOS runners + Cargokit)
│   ├── lib/
│   │   ├── main.dart                      #   Bootstrap: bridge init, theme setup, runApp
│   │   ├── app/                           #   Composition root: router, shell, shortcuts, lifecycle, shot harness
│   │   ├── core/
│   │   │   ├── bridge/                    #   Typed bridge boundary (api/, models/, frb/, bridge.dart barrel)
│   │   │   ├── state/                     #   Projection store (snapshot + sequenced events) & app preferences
│   │   │   ├── actions/                   #   Unified item/player action catalogue, drag/drop, Undo snackbar
│   │   │   ├── platform/                  #   Platform capabilities & native channel adapters
│   │   │   ├── l10n/                      #   English & Vietnamese ARB strings + generated localizations
│   │   │   └── util/                      #   Formatting & performance logging helpers
│   │   ├── features/                      #   Vertical slices: library, player (widgets/{bar,full_player,queue}),
│   │   │                                  #   playlists, search, stats, settings, onboarding, tag_editor, ytm
│   │   └── src/rust/                      #   Generated flutter_rust_bridge Dart bindings (never edited by hand)
│   ├── linux/ · windows/ · android/ · ios/#   Native runners & platform build scripts
│   └── rust_builder/                      #   Cargokit build hook for crates/azurose-bridge
├── packages/
│   ├── azurose_ui/                        # Material 3 Expressive theme, adaptive scaffold, composites, Lenis scroll, fonts
│   └── azurose_platform/                  # Mobile native plugin (Android Media3/USB/SAF + iOS AVAudioEngine/Files)
├── crates/
│   ├── azurose-core/                      # Domain models, stores, scanner, covers, PEQ, R128/ReplayGain, DSD, ZIP64, traits
│   ├── azurose-engine/                    # Authoritative Command/Event{seq}/Snapshot actor, queue, queries, persistence
│   ├── azurose-bridge/                    # Single native library: FRB (Dart) + UniFFI (Kotlin/Swift) + desktop preinit/video C-ABI
│   ├── azurose-audio-mpv/                 # Desktop PlaybackBackend (libmpv, crossfade, Direct ALSA, WASAPI, SW video)
│   ├── azurose-audio-linux/               # Direct ALSA probing/mixer, PipeWire volume bridge, D-Bus device reservation
│   ├── azurose-online/                    # Artwork, lyrics, playlist import, Discord RPC, pure-Rust YouTube Music (`ytm`)
│   ├── azurose-platform-linux/            # MPRIS2, tray, XDG portals, power profiles, single-instance, GPU & malloc tuning
│   ├── azurose-platform-windows/          # WinRT SMTC, Win32 tray, Registry theme, COM pickers, single-instance named pipe
│   ├── azurose-usb/                       # Userspace UAC1/UAC2 USB DAC driver over usbdevfs (PCM, native DSD/DoP)
│   └── azurose-cli/                       # Headless CLI host & reference engine wiring
├── contracts/fixtures/                    # On-disk format compatibility fixtures (1.0.x & session v2)
├── packaging/
│   ├── linux/                             # .deb, .rpm, .pkg.tar.zst, .tar.gz, PKGBUILD, desktop entry & icons
│   └── windows/                           # Inno Setup installer (.iss), portable ZIP bundler (package.ps1), licenses
├── tools/                                 # Structure linters, perf budgets/measurement, shot harness, mobile binding scripts
├── docs/                                  # Architecture, development guide, ADRs, platform checklists, archive/
├── Guideline.md                           # Contributor & agent handbook
└── Cargo.toml                             # Rust workspace manifest
```

---

## Contributing

Contributions are welcome. Read [`Guideline.md`](Guideline.md) and [`docs/Architect.md`](docs/Architect.md)
before opening a pull request, and verify that Rust tests/clippy, Flutter analyze/tests, and the repository
structure linters pass:

```bash
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
(cd app && flutter analyze && flutter test)
(cd packages/azurose_ui && flutter analyze && flutter test)
dart tools/lint/check_dart_imports.dart && tools/lint/check_crate_deps.sh && tools/lint/check_feature_readmes.sh
```

---

## License

Azurose is licensed under the [European Union Public Licence v1.2](LICENSE) (EUPL-1.2).
Third-party copyright and license notices are listed in [`NOTICE.md`](NOTICE.md).
