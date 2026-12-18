<div align="center">

<img src="packaging/linux/icons/hicolor/scalable/apps/azurose.svg" width="96" alt="Azurose logo">

# Azurose

**A native, bit-perfect music player for Linux.**

[![Release](https://img.shields.io/github/v/release/Okarin2507/azurose?style=flat-square&color=4FD6BE&label=release)](https://github.com/Okarin2507/azurose/releases/latest)
[![Platform](https://img.shields.io/badge/platform-Linux-E8C060?style=flat-square&logo=linux&logoColor=white)](#installation)
[![Rust](https://img.shields.io/badge/Rust-2024%20·%201.89+-FF6B35?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/license-EUPL--1.2-6E7781?style=flat-square)](LICENSE)

Gapless and bit-perfect playback on `libmpv`, PipeWire and Direct ALSA · 32-band parametric EQ ·
optional YouTube Music streaming · a GPU-rendered Material 3 Expressive interface built with `iced`.

[Overview](#overview) · [Features](#features) · [Performance](#performance-and-resource-usage) · [Installation](#installation) · [Build from Source](#build-from-source) · [Usage](#usage) · [Data & Privacy](#data-and-privacy) · [Architecture](docs/Architect.md)

<br>

| Library | Full-screen player with synced lyrics |
|:---:|:---:|
| ![Library grid](assets/LibraryGrid.png) | ![Full-screen player with synced lyrics](assets/FullScreen.png) |
| **32-band parametric equalizer** | **Settings** |
| ![32-band parametric equalizer](assets/Equalizer.png) | ![Settings](assets/Settings.png) |

</div>

---

## Overview

Azurose is a desktop music player written in Rust for people who care about how their music
sounds and how their desktop behaves. It ships as a single native executable with no embedded
browser runtime, plays local libraries through an in-process `libmpv` engine, and can hand a USB DAC
an untouched bit-perfect signal while your desktop volume keys keep working.

- **Audio fidelity first.** True gapless playback, equal-power crossfade, ReplayGain playback and
  scanning, a 32-band RBJ biquad parametric equalizer, and a Direct ALSA mode with verified
  bit-perfect output and hardware mixer sync.
- **Light on resources.** About 90 MB of memory at idle, 110–150 MB and 1–2 % of a single CPU
  core while playing local music. See [Performance and Resource Usage](#performance-and-resource-usage) for the
  measured figures.
- **A modern, adaptive interface.** Material 3 Expressive design with Tonal Spot palettes
  generated from the current album cover, dark, light and system themes, consistent motion, and
  virtualized views built for very large libraries.
- **Local first, online when you want it.** Smart grouping of multi-disc sets and compilations,
  inline tag editing, synced lyrics, and private on-device listening statistics. YouTube Music
  streaming and every online lookup are opt-in.
- **Built for the Linux desktop.** MPRIS2, StatusNotifierItem tray, XDG Desktop Portals,
  single-instance forwarding, hybrid-GPU awareness, `power-profiles-daemon` integration, and
  native Wayland and X11 support.

---

## Features

### Playback and audio engine

| Capability | Details |
|---|---|
| **Engine** | In-process `libmpv`, loaded dynamically at runtime. Output goes through PipeWire, with PulseAudio and ALSA as fallbacks. |
| **Gapless playback** | The next track is pre-queued inside mpv so album transitions are seamless. |
| **Crossfade** | 2–12 s equal-power overlap on a secondary `libmpv` instance. Consecutive tracks from the same album stay gapless, and crossfade is bypassed automatically in Direct ALSA mode. |
| **Direct ALSA (bit-perfect)** | Exclusive `alsa/hw:` output with D-Bus device reservation (`org.freedesktop.ReserveDevice1`) and live verification of the sample path. An optional PipeWire virtual sink (`azurose-direct-bridge`) mirrors desktop volume sliders and media keys to the DAC's hardware mixer in both directions, and restores your default sink on exit or crash. |
| **32-band parametric EQ** | Peaking, low/high shelf and low/high pass RBJ biquads; an interactive, antialiased frequency-response graph; automatic preamp headroom; six built-in presets; saved custom profiles; and Equalizer APO / AutoEQ `.txt` import and export. |
| **ReplayGain** | Off, track or album gain (applied in hardware on DACs with dB mixer controls in Direct mode), plus built-in ReplayGain 2.0 scanning: EBU R128 loudness with album pooling and clip prevention, decoded in process with Symphonia on desktop (feature `rg-scan`), written into the file's tags on every platform (Opus `R128_*`) and cached in `library.json`. The external [`rsgain`](https://github.com/complexlogic/rsgain) runner stays behind the `rsgain` feature for the formats Symphonia cannot decode (Opus, WMA, WavPack, APE, TAK, MPC, DSF). |
| **Stream inspector** | Live codec, sample rate, bit depth and bitrate, with a badge that shows the verified output path and a detailed breakdown on hover. |

### Library, collections and metadata

- **Fast scanning and live watching.** A parallel scanner and folder watcher for FLAC, MP3, WAV,
  AAC, OGG, M4A, ALAC, Opus, WMA and AIFF. Multi-disc sets, compilations, split albums and
  per-track artists are grouped correctly, and missing files are reported rather than silently
  dropped.
- **Albums, tracks and artists.** Virtualized views keep scrolling smooth in large libraries.
  Artist pages show top tracks and discographies, with portraits fetched automatically from
  NetEase, TheAudioDB, fanart.tv, Discogs or Deezer and overridable by hand.
- **Cover art and tag editing.** A SHA-256 content-addressed cover cache (`c_<hex>.<ext>`),
  single-track and whole-album tag editing through `lofty`, and online cover search across iTunes,
  Deezer, MusicBrainz / Cover Art Archive and Discogs.
- **Playlists and backups.** Liked Songs, drag-to-reorder playlists, rule-based smart playlists,
  `.m3u` / `.m3u8` import and export, hardened ZIP64 collection backups that are interchangeable
  with **Azurose for Android**, and key-free matching of public Spotify and YouTube playlists
  against your library.

### YouTube Music (optional)

- **Audio and official music videos.** Browse Home, Explore, Search and your signed-in library.
  Switch between **Cover** and **Video** in the full-screen player, with VA-API hardware decoding
  and automatic black-bar cropping.
- **Timed lyrics and radio.** Timed lyrics come straight from YouTube Music and fall back to your
  enabled lyrics providers. Autoplay Radio keeps the music going.
- **Browser sign-in.** One-click session import through `yt-dlp` from Brave, Chrome, Chromium,
  Edge, Opera, Vivaldi, Whale, Firefox, Zen, LibreWolf, Floorp and Waterfox (native, Flatpak and
  Snap builds), or manual import of a `cookies.txt` file or Cookie header. Cookies never leave your
  machine (`0600` permissions), and YouTube Music plays are kept separate from your local library
  and collections.

### Listening history, recaps and lyrics

- **Private history.** Listens are stored on your machine as yearly JSON Lines files
  (`~/.azurose/listens/<year>.jsonl`) with metadata snapshots. History can be imported from
  Spotify, Apple Music, Last.fm, ListenBrainz and YouTube Music Takeout, and exported to CSV or
  JSONL.
- **Statistics and recaps.** Period pickers; top tracks, artists and albums; listening-clock and
  weekday charts; a listener persona; monthly recap cards; and a full-screen yearly story.
- **Synced lyrics.** Local `.lrc` sidecars and embedded lyrics with click-to-seek line
  highlighting, plus optional online lookup from **LRCLIB**, **NetEase**, **KuGou** and
  **Lyrics.ovh**, per track or in batch.

---

## Performance and Resource Usage

Azurose aims to cost no more than a lightweight background utility. The figures below come from a
single session with the **Azurose 1.0.0 release build**.

| State | Memory (PSS) | Memory (RSS) | CPU (one core) | Threads |
|---|---:|---:|---:|---:|
| Idle in the album grid after startup | ~90 MB | ~103 MB | < 1 % | 20 |
| Playing a local FLAC track | ~109 MB | ~123 MB | ~1–2 % | 26 |
| After opening the full-screen player | ~147 MB | ~163 MB | ~1–2 % | 25 |
| Session peak | ~153 MB | ~169 MB | — | — |

<details>
<summary><b>Test setup and methodology</b></summary>

<br>

| | |
|---|---|
| **Build** | Azurose 1.0.0 release binary (fat LTO, stripped) |
| **System** | Intel Core i5-12500H, Intel Iris Xe iGPU (Vulkan, Mesa), 16 GB RAM, CachyOS, Wayland |
| **Library** | 983 tracks in 105 albums |
| **Audio** | FLAC, 44.1 kHz / 16-bit, shared PipeWire output, EQ off |
| **Window** | Near-maximized window (~1900 × 1026), Discord Rich Presence off |
| **Measurement** | PSS, RSS and anonymous memory read once per second from `/proc/<pid>/smaps_rollup`; CPU from `utime + stime` in `/proc/<pid>/stat`, where 100 % equals one fully loaded core |

</details>

**How to read these numbers**

- **PSS** (proportional set size) is the fairest single figure: it charges shared libraries such
  as Mesa, `libmpv` and FFmpeg proportionally. **RSS** counts those shared libraries in full, so it
  overstates the app's real cost.
- The app's own heap (private anonymous memory) grew from about **34 MB** at idle to about
  **63 MB** at the session peak. The rest is mapped code, fonts and GPU driver state.
- Memory stays allocated after you visit heavier views. The full-screen player's blurred
  backdrop and high-resolution artwork, for example, remain cached when you return to the
  library.
- GPU memory is only partly reflected. On a discrete GPU, VRAM usage does not appear in these
  figures at all.
- Not yet measured: YouTube Music streaming, music-video playback (VA-API decoding), very large
  libraries, and multi-hour sessions. Expect higher usage for video.

**Footprint on disk**

| Artifact | Size |
|---|---:|
| Release executable (fonts and icons embedded) | ~25 MB |
| Distribution packages (`.deb`, `.rpm`, `.pkg.tar.zst`, `.tar.gz`) | ~10–11 MB each |

**Why it stays light**

- A single native process with no bundled browser engine. The UI is drawn directly on the GPU
  with `wgpu` (Vulkan or OpenGL).
- Event-driven rendering: the interface redraws only when something changes, so CPU usage drops
  to near zero when nothing on screen is moving.
- Album, track and artist views are virtualized, so only visible rows and covers are built and
  decoded.
- Covers are downscaled with SIMD-accelerated resizing and deduplicated by content hash.
- Integrated-GPU pinning on hybrid laptops, and polling intervals that adapt to the active
  `power-profiles-daemon` profile.

---

## Installation

### 1. Runtime dependencies

`libmpv` and `libasound` are loaded at runtime. `libpipewire` is linked when the default
`pipewire-bridge` feature is enabled.

| Distribution | Required packages | Optional tools (`yt-dlp`, a JS runtime, `rsgain`) |
|---|---|---|
| **Arch Linux / Manjaro / EndeavourOS** | `sudo pacman -S mpv alsa-lib pipewire hicolor-icon-theme` | `sudo pacman -S yt-dlp deno` (and `rsgain` from the AUR) |
| **Debian / Ubuntu / Pop!_OS / Linux Mint** | `sudo apt install libmpv2 libasound2t64 libpipewire-0.3-0` *(use `libasound2` on older releases)* | `sudo apt install yt-dlp nodejs rsgain` |
| **Fedora / Nobara / RHEL** *(RHEL needs EPEL and RPM Fusion for `mpv-libs`)* | `sudo dnf install mpv-libs alsa-lib pipewire-libs` | `sudo dnf install yt-dlp nodejs rsgain` |
| **openSUSE Tumbleweed / Leap** | `sudo zypper install libmpv2 libasound2 libpipewire-0_3-0` | `sudo zypper install yt-dlp nodejs rsgain` |

> [!NOTE]
> Background playback (closing the window while music keeps playing) requires a desktop shell
> that hosts StatusNotifierItem tray icons.

### 2. Prebuilt packages

Download the package for your distribution from
[GitHub Releases](https://github.com/Okarin2507/azurose/releases/latest). Each release includes a
`SHA256SUMS.txt` file for verification.

**Debian / Ubuntu (`.deb`)**

```bash
sudo apt install ./azurose_1.0.0_amd64.deb
```

**Fedora / openSUSE / RHEL (`.rpm`)**

```bash
# Fedora / Nobara / RHEL
sudo dnf install ./azurose-1.0.0-1.x86_64.rpm

# openSUSE
sudo zypper install --allow-unsigned-rpm ./azurose-1.0.0-1.x86_64.rpm
```

**Arch Linux (`.pkg.tar.zst` or `PKGBUILD`)**

```bash
sudo pacman -U ./azurose-1.0.0-1-x86_64.pkg.tar.zst

# Or build from the AUR-ready PKGBUILD. The current PKGBUILD / PKGBUILD-bin target the Flutter
# layout from the next version tag (2.0.0); for the frozen iced 1.0.0 release use that tag's
# packaging files.
cd packaging/linux && makepkg -si
```

**Any distribution (`.tar.gz`, installs to `~/.local`)**

```bash
tar xf azurose-1.0.0-linux-x64.tar.gz
cd azurose-1.0.0-linux-x64 && ./install.sh

# Uninstall (your ~/.azurose data is kept):
./install.sh uninstall
```

## Build distribution packages (Flutter app)

The current branches build the Flutter app (`docs/FLUTTER_MIGRATION_PLAN.md`); the iced 1.0.0
packages come from the `legacy-desktop-1.0.0` tag. The scripts need Flutter 3.50.3, Rust 1.99.1
and the GTK 3 / `libmpv` / ALSA / PipeWire development packages (see
[`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md) §4).

```bash
# Builds the Flutter bundle once; writes .tar.gz, .deb, .rpm, .pkg.tar.zst and SHA256SUMS.txt
# to dist/ (packages install /usr/lib/azurose + /usr/bin/azurose)
packaging/linux/package-all.sh

# Reuse the existing app/build/linux/*/release/bundle:
SKIP_BUILD=1 packaging/linux/package-all.sh
```

---

## Build from Source

> **Note:** the main branches are being migrated to Flutter (`docs/FLUTTER_MIGRATION_PLAN.md`). The iced app now lives
> in `legacy/desktop-iced/` and is not built from them. To build Azurose 1.0.0, check out the release tag first:
> `git checkout legacy-desktop-1.0.0`. The commands below apply to that checkout.

Building requires **Rust 1.89 or newer** (edition 2024), `pkg-config`, `clang` / `libclang`, and
the PipeWire, Wayland, X11 and D-Bus development headers.

### Build dependencies

| Distribution | Command |
|---|---|
| **Arch Linux** | `sudo pacman -S rustup base-devel clang pkgconf pipewire mpv alsa-lib libxkbcommon wayland dbus` |
| **Debian / Ubuntu** | `sudo apt install build-essential pkg-config clang libclang-dev libpipewire-0.3-dev libspa-0.2-dev libwayland-dev libxkbcommon-dev libx11-dev libxcursor-dev libxi-dev libxrandr-dev libdbus-1-dev libmpv2 libasound2t64` |
| **Fedora** | `sudo dnf install gcc clang clang-devel pkgconf-pkg-config pipewire-devel wayland-devel libxkbcommon-devel libX11-devel libXcursor-devel libXi-devel libXrandr-devel dbus-devel mpv-libs alsa-lib` |
| **openSUSE** | `sudo zypper install gcc clang llvm-devel pkg-config pipewire-devel wayland-devel libxkbcommon-devel libX11-devel libXcursor-devel libXi-devel libXrandr-devel dbus-1-devel libmpv2 libasound2` |

### Compile and install

```bash
git clone https://github.com/Okarin2507/azurose.git
cd azurose
git checkout legacy-desktop-1.0.0

# Optimized release binary at target/release/azurose
cargo build --release --locked -p azurose-app

# Install for the current user: ~/.local/opt/azurose, ~/.local/bin/azurose,
# plus the desktop entry and icons
packaging/linux/install.sh
```

### Cargo features

`azurose-core` defaults to **no features** (the lean, portable build). Features are opt-in per
platform: `fs-watch` (folder watcher), `dsd`, `rg-scan` (in-process Symphonia decoding for
ReplayGain), `rsgain` (the legacy external runner) and `fd-io` (Android SAF / iOS tag writing).
The YouTube Music code lives in `azurose-online` behind its `ytm` feature (off by default; `azurose-bridge`
auto-enables `azurose-engine/ytm` on non-iOS targets, while iOS opts in).

The crate defaults are `pipewire-bridge` for `azurose-audio-mpv` and `azurose-audio-linux`, `tray`
and `portal` for `azurose-platform-linux`, `rg-scan` for `azurose-engine` (it has no audio- or
platform-crate dependency to forward `pipewire-bridge`/`tray`/`portal`), and no features for
`azurose-online`.

```bash
# Workspace with the default features
cargo build --workspace

# Workspace with every feature, including `ytm`
cargo build --workspace --all-features

# Core feature matrix
cargo test -p azurose-core                         # no features
cargo test -p azurose-core --all-features
cargo test -p azurose-core --no-default-features
```

`flate2` is required in every build because backup ZIPs need deflate. The release profile uses
`panic = "unwind"` on every platform so core's `catch_unwind` guards around the lofty and
Symphonia parsers work; do not change it to `panic = "abort"`.

---

## Usage

### Keyboard shortcuts

Shortcuts are listed in **Settings → Shortcuts** and in a quick overlay you can open at any time
with `?`.

| Category | Action | Shortcut |
|---|---|---|
| **Playback** | Play / pause | `Space` |
| | Previous / next track *(previous restarts the track after 3 s)* | `←` / `→`, media keys |
| | Seek −10 s / +10 s *(hold to repeat)* | `Shift + ←` / `Shift + →` |
| | Toggle shuffle / cycle repeat mode | `Ctrl + S` / `Ctrl + R` |
| | Mute / volume up / volume down | `M`, `K` / `J` or `↑` / `↓` |
| **Navigation** | Focus library or YouTube Music search | `/` or `Ctrl + F` |
| | Rescan library | `F5` |
| | Close menu / go back | `Esc` |
| **Full-screen** | Toggle the full-screen player | `F` |
| | Toggle the lyrics and queue panel *(video mode)* | `T` or double-click the video |
| **Window** | Toggle the mini player (`400 × 122`) | `Ctrl + M` |
| | Shortcuts overlay / quit | `?` / `Ctrl + Q` |

### Desktop integration

- Control playback from media keys, panel widgets or the command line through MPRIS2, for example
  `playerctl -p azurose play-pause`.
- Drag-and-drop import works on X11 and XWayland. On native Wayland, use **Add music**.

---

## Data and Privacy

All user data lives in `~/.azurose`. Set `AZUROSE_APPDIR=<dir>` to use a separate, isolated
profile.

| Path | Contents |
|---|---|
| `library.json` | Indexed local tracks and albums |
| `native-settings.json` | Appearance, audio, EQ, online-service and system settings |
| `native-collections.json` | Playlists, Liked Songs and smart playlists |
| `native-stats.json` | Per-track play counts and last-played times |
| `listens/<year>.jsonl` | Private listening history |
| `native-session.json`, `native-queue*.json` | The restored playback queue and position |
| `covers/`, `artists/`, `listen-art/`, `ytm-art/` | Content-addressed cover art and artwork caches |
| `ytm-auth.json`, `ytm-cookies.txt` | Optional YouTube Music session (`0600`, never included in backups) |
| `native-error.log` | Unexpected errors and panic reports |

Every core JSON store is written atomically through a temporary file and recovers automatically
from its `.bak` copy. Azurose collects no telemetry. Online features (artwork, artist photos,
lyrics, YouTube Music and Discord Rich Presence) run only after you enable them under
**Settings → Online** or **Settings → General**.

### Environment variables

| Variable | Effect |
|---|---|
| `AZUROSE_APPDIR=<dir>` | Use an alternate data directory with its own single-instance lock |
| `WGPU_BACKEND`, `WGPU_POWER_PREF` | Override the `wgpu` backend (`vulkan`, `gl`) or GPU power preference |
| `VK_DRIVER_FILES`, `VK_ICD_FILENAMES` | Override Vulkan ICD selection |
| `AZUROSE_MPV_LOG=<file>` | Write verbose `libmpv` logs for diagnosing audio or video output |
| `--no-single-instance` | Command-line flag that bypasses the single-instance lock |

---

## Tech Stack

| Layer | Crates and technologies |
|---|---|
| **Language** | [Rust](https://www.rust-lang.org/), 2024 edition (MSRV 1.89) |
| **UI and rendering** | [iced](https://iced.rs) 0.14 (`wgpu` on Vulkan or OpenGL, Wayland and X11), [tiny-skia](https://github.com/RazrFalcon/tiny-skia) 0.11 for antialiased curves and custom controls |
| **Material 3 theming** | In-house Material 3 Expressive UI kit, [material-colors](https://crates.io/crates/material-colors) 0.4 (Tonal Spot schemes), bundled Roboto and Material Symbols Rounded icons |
| **Audio, video and DSP** | [mpv](https://mpv.io/) (`libmpv` through [libloading](https://crates.io/crates/libloading) 0.9), [pipewire](https://gitlab.freedesktop.org/pipewire/pipewire-rs) 0.10 / `libspa` 0.10, Direct ALSA (`libasound`), a 32-band RBJ biquad equalizer, [Symphonia](https://github.com/pdeljanov/Symphonia) 0.6 for in-process ReplayGain decoding (`rg-scan`), optional [`rsgain`](https://github.com/complexlogic/rsgain) |
| **Async and concurrency** | [tokio](https://tokio.rs/) 1.50, [rayon](https://github.com/rayon-rs/rayon) 1.10, [futures-util](https://crates.io/crates/futures-util) 0.3 |
| **Linux desktop** | [zbus](https://github.com/dbus2/zbus) 6.5 (MPRIS2, power profiles, ALSA device reservation), [ksni](https://github.com/iovxw/ksni) 0.3 (StatusNotifierItem tray), [ashpd](https://github.com/bilelmoussaoui/ashpd) 0.14 (XDG Desktop Portals) |
| **Metadata and imaging** | [lofty](https://github.com/Serial-ATA/lofty-rs) 0.25, [image](https://github.com/image-rs/image) 0.25, [fast_image_resize](https://github.com/Cykooz/fast_image_resize) 6.2, [notify](https://github.com/notify-rs/notify) 9.0 |
| **Networking and archives** | [ureq](https://github.com/algesten/ureq) 3.5 (`rustls`, `gzip`), [serde](https://serde.rs/) 1.0 / `serde_json`, [flate2](https://github.com/rust-lang/flate2-rs) 1.1 and [crc32fast](https://crates.io/crates/crc32fast) 1.5 (hardened ZIP64), [regex](https://crates.io/crates/regex) 1.11, [urlencoding](https://crates.io/crates/urlencoding) 2.1 |
| **Observability** | [tracing](https://github.com/tokio-rs/tracing) 0.1, `tracing-subscriber` 0.3, [thiserror](https://github.com/dtolnay/thiserror) 2.0 |

### Project layout

```text
azurose/
├── crates/
│   ├── azurose-audio-linux/ # Direct ALSA output and mixer, PipeWire bridge, device reservation
│   ├── azurose-audio-mpv/   # PlaybackBackend (MpvBackend): libmpv, crossfade, Direct ALSA, video
│   ├── azurose-bridge/      # Flutter (frb v2) host: attach stream, commands, paged queries,
│   │                        #   event projection, settings/PEQ/theme DTOs (cdylib + staticlib)
│   ├── azurose-core/        # Models, atomic JSON stores, scanner, covers, M3U and ZIP64 I/O, smart rules,
│   │                        #   parametric EQ, ReplayGain, listening history and recaps, tag writer, M3 scheme,
│   │                        #   std-only platform services trait (`platform.rs`)
│   ├── azurose-cli/         # Headless host: play, devices, --events, --backend mpv|silent, --platform null|linux
│   ├── azurose-engine/      # Command/Event{seq}/Snapshot protocol, coordinator, two-section queue, handlers,
│   │                        #   crossfade policy, persist worker (UI-agnostic; audio via core::backend)
│   ├── azurose-online/      # Artwork, lyrics, public playlist and YouTube Music lookups, Discord RPC
│   ├── azurose-platform-linux/ # MPRIS2, tray, portals, GPU and power policy, single instance, malloc tuning
│   └── azurose-usb/         # Android/Linux UAC1/UAC2 over usbdevfs: bit-exact PCM, native DSD/DoP,
│                            #   async feedback and hardware volume (the Android bit-perfect path)
├── app/                    # Flutter app (Linux, Android and iOS runners): composition root, core (bridge,
│                           #   state, actions, platform, l10n), feature slices (P4–P5); iOS sideload: docs/IOS_SIDELOAD.md
├── packages/
│   └── azurose_ui/         # Flutter Material 3 Expressive theme, adaptive scaffold, widgets and icons (P4–P7)
├── legacy/
│   ├── android/            # Frozen Compose app 1.0.1 (own Gradle and Rust workspaces)
│   └── desktop-iced/       # Frozen iced app 1.0.0 (`azurose-app`, not built; build from tag legacy-desktop-1.0.0)
├── packaging/linux/        # install.sh, package*.sh, PKGBUILD / PKGBUILD-bin, azurose.spec,
│                           #   desktop entry, hicolor icons and verify-packaging.sh
│                           #   (package the Flutter bundle: /usr/lib/azurose + /usr/bin/azurose)
├── tools/lint/             # §3.8 structure checks: Dart imports, crate dependencies, feature READMEs
├── tools/perf/             # Performance measurement, budgets and baselines (P1 and P4 CI)
├── docs/Architect.md       # Architecture overview, diagrams and subsystem contracts
├── Guideline.md            # Contributor and AI-agent handbook with a quick-reference index
├── assets/                 # Bundled Roboto fonts and screenshots
└── Cargo.toml              # Cargo workspace manifest
```

---

## Contributing

Contributions are welcome. Please read [`Guideline.md`](Guideline.md) and
[`docs/Architect.md`](docs/Architect.md) first, and make sure the full test and lint suite passes
before opening a pull request:

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-features --all-targets -- -D warnings
cargo clippy --workspace --no-default-features --all-targets -- -D warnings
```

---

## Azurose for Android

A native Android companion, built with Jetpack Compose and Media3, with userspace bit-perfect USB
DAC output and shared Rust core contracts. Collection backups move between the two apps in either
direction.

### Platforms

| Platform | Source | Status |
|---|---|---|
| Linux desktop (iced) | [`legacy/desktop-iced`](legacy/desktop-iced) (app), `crates/` (shared libraries) | Current release line (1.0.x), frozen; build from tag `legacy-desktop-1.0.0` |
| Android (Compose) | [`legacy/android`](legacy/android) | Imported from the former `azurose-android` repository, frozen at 1.0.x |

Both apps are frozen while they are rebuilt as a single Rust core + Flutter app for Linux, Android,
Windows and iOS; see [`docs/FLUTTER_MIGRATION_PLAN.md`](docs/FLUTTER_MIGRATION_PLAN.md).

---

## License

Azurose is licensed under the [European Union Public Licence v1.2](LICENSE) (EUPL-1.2).
Third-party copyright and license notices are listed in [`NOTICE.md`](NOTICE.md).
