<div align="center">

# Azurose for Android

**A native, bit-perfect music player for Android.**

[![Release](https://img.shields.io/github/v/release/Okarin2507/azurose-android?style=flat-square&color=4FD6BE&label=release)](https://github.com/Okarin2507/azurose-android/releases/latest)
[![Android](https://img.shields.io/badge/Android-9%2B-3DDC84?style=flat-square&logo=android&logoColor=white)](#requirements)
[![Kotlin](https://img.shields.io/badge/Kotlin-Compose-7F52FF?style=flat-square&logo=kotlin&logoColor=white)](https://developer.android.com/compose)
[![Rust](https://img.shields.io/badge/Rust-core-FF6B35?style=flat-square&logo=rust&logoColor=white)](rust/)
[![License](https://img.shields.io/badge/license-EUPL--1.2-6E7781?style=flat-square)](LICENSE)

Gapless playback on Media3 with a Rust core · parametric EQ and ReplayGain · a userspace USB DAC
driver for true bit-perfect output · optional YouTube Music streaming.

[Overview](#overview) · [Features](#features) · [Performance](#performance-and-resource-usage) · [Install](#install) · [Build](#build-from-source) · [Privacy](#data-and-privacy) · [Architecture](docs/Architect.md)

<br>

| Library | Now Playing | Synced lyrics | Equalizer |
|:---:|:---:|:---:|:---:|
| ![Library](assets/screenshots/library.webp) | ![Now Playing](assets/screenshots/now-playing.webp) | ![Synced lyrics](assets/screenshots/lyrics.webp) | ![Equalizer](assets/screenshots/equalizer.webp) |

</div>

---

## Overview

Azurose plays the music on your phone the way a dedicated player should: gapless, with an
accurate parametric EQ, and, with a USB DAC, **bit-perfect**, because it talks to the DAC itself
instead of going through Android's mixer. It is the Android companion of
[Azurose for Linux](https://github.com/Okarin2507/azurose): the same look, the same data formats,
and backups that move between the two in both directions.

YouTube Music is built in but **off by default**. Turn it on to browse, search and stream next to
your local library, with or without a Google account.

---

## Features

### Playback and sound

| | |
|---|---|
| **Engine** | AndroidX Media3 / ExoPlayer in a foreground media service |
| **Gapless & crossfade** | Album tracks play straight through; optional equal-power crossfade (0–12 s) |
| **Parametric EQ** | Double-precision biquads (peaking, shelf, pass), live response curve, auto preamp, presets, user profiles, AutoEQ / Equalizer APO import and export |
| **ReplayGain** | Off, track or album, with a built-in EBU R128 loudness scanner (−18 LUFS) |
| **Direct USB** | Userspace UAC1/UAC2 driver; volume and ReplayGain applied by the DAC's hardware so PCM stays untouched |
| **DSD** | `.dsf` / `.dff` up to DSD512: native DSD or DoP to capable DACs, otherwise a multi-stage FIR decimator |
| **Reliability** | Warm-up and muted rate switches, a hot standby on pause, a keep-alive against aggressive OEM power managers, pause when headphones connect or disconnect |

### Library, playlists and backup

- Scans **MediaStore** and **folders you pick**; multi-disc albums, per-artist credits, sortable
  views and instant search.
- **Tag editor** for one track or a whole album, including cover and lyrics.
- Favorites, playlists with their own covers, drag-to-reorder, and **smart playlists** with a live
  preview.
- **Import** `.m3u` / `.m3u8`, playlist `.zip`, or a public Spotify / YouTube Music playlist link.
- **Backup ZIP** with playlists, favorites, covers, play counts, listening history and settings;
  *merge* or *replace* on import; compatible with Azurose for Linux.

### YouTube Music (optional)

- **Home, Explore and Search** without an account; your **playlists and liked songs** when signed in.
- Sign in inside the app with Google, or import `cookies.txt` (file picker or Android share
  sheet) / paste a `Cookie` header from your browser. Cookies stay on the device and are never
  included in a backup.
- **Stream** songs in Low, Normal or High quality, next to local tracks in the same queue.
- **Autoplay Radio** keeps music going with similar songs when the queue runs out.
- **Timed lyrics** from YouTube Music, falling back to your enabled lyrics providers.
- **Music video**: switch Now Playing from the cover to the song's official video (up to 1080p),
  synced to the music.
- Streams are kept apart from your library: they don't land in playlists or play counts. Plays
  still appear in your listening history.

### Listening history, lyrics and artwork

- Every play that counts (half the track or 4 minutes) is kept as a listen, on the device only.
- A **Stats** page with listening time, top tracks, artists and albums and charts, plus a
  **monthly recap** and a **yearly story**.
- **Import** history from Spotify, Apple Music, Last.fm, ListenBrainz or YouTube Music; **export**
  as JSONL or CSV.
- Synced lyrics from `.lrc` files or tags with tap-to-seek; online lyrics from LRCLIB, NetEase,
  KuGou and Lyrics.ovh.
- Covers from the files or online (iTunes, Deezer, MusicBrainz / Cover Art Archive); artist
  pictures from five services, or one you pick.

### Interface

- Material 3 Expressive in light and dark, coloured by the playing cover, with a morphing
  play/pause control, wavy progress bar and blurred backdrop.
- **Long-press any icon button** to see what it does; every setting has a one-line explanation.
- Notification, lockscreen, Bluetooth controls and **Android Auto** through a media session.
- Battery-aware: animations and the backdrop glow stop when paused, in the background or in
  Battery Saver.

---

## Performance and Resource Usage

> **Measurement pending for 1.0.0.** The table is filled in from a session on a real phone with the
> release-optimised `benchmark` build; run `./scripts/device-test.sh mem` to reproduce it.

| State | Memory (PSS) | Native heap | Java heap | CPU |
|---|---:|---:|---:|---:|
| Idle in the library after startup | — | — | — | — |
| Playing a local FLAC track, screen off | — | — | — | — |
| Now Playing open, synced lyrics | — | — | — | — |
| Streaming from YouTube Music | — | — | — | — |
| YouTube Music music video (720p) | — | — | — | — |

<details>
<summary><b>How these numbers are taken</b></summary>

<br>

- **Build:** `./gradlew assembleBenchmark` (release code with R8, not debuggable).
- **Memory:** `dumpsys meminfo` for the app process. **PSS** charges shared libraries
  proportionally and is the fairest single figure; *native heap* is mostly the Rust core and
  decoders; *Java heap* is the Kotlin/Compose side.
- **CPU:** `top` for the app process, averaged over 30 s, where 100 % is one fully loaded core.

</details>

**Why it stays light**

- The library lives in the Rust core; the UI receives ready-made, sorted snapshots and builds only
  the visible rows.
- ExoPlayer holds just three items (previous, current, next); the queue itself is in Rust.
- Animations, marquees and lyric polling stop when nothing is visible or playback is paused.
- YouTube Music's JavaScript sandbox runs only when a stream needs deciphering and closes after
  three idle minutes; the music-video player exists only while the video is on screen.

---

## Install

Download the APK for your device from the [latest release](https://github.com/Okarin2507/azurose-android/releases/latest):

| File | For |
|---|---|
| `azurose-arm64-v8a-release.apk` | Almost every phone and tablet (recommended) |
| `azurose-x86_64-release.apk` | x86_64 devices and emulators |
| `azurose-universal-release.apk` | Any supported device (larger) |

Each release includes `SHA256SUMS.txt` to verify the download.

> **Coming from a build before 1.0.0?** Version numbering restarted with 1.0.0, so Android will
> not install it over an older build. Export a **Backup ZIP** first (*Playlists → Backup*),
> uninstall the old app, install 1.0.0 and import the ZIP.

### Requirements

- Android 9 (API 28) or newer, `arm64-v8a` or `x86_64`.
- For Direct USB: a USB Audio Class 1.0 or 2.0 DAC and USB host (OTG) support. Allow the USB
  permission when asked and exempt Azurose from battery optimization for uninterrupted playback.
- For YouTube Music: Android System WebView (for in-app sign-in and, when signed in, stream
  deciphering via `JavaScriptSandbox`), or import `cookies.txt` from a browser.

---

## Data and Privacy

Everything stays on your device. Azurose has no accounts of its own, no ads and no analytics.

- **Online lookups** (lyrics, covers, artist pictures, public playlists) only contact the services
  you leave enabled in **Settings**, and only send the names being looked up.
- **Listening history** is kept on the device and in backups you make; it can be turned off.
- **YouTube Music** is off until you turn it on. When signed in, your cookies are stored in an
  app-private folder that Android never backs up and Azurose never exports; they are sent only to
  Google. **Sign out** deletes them.
- Android's own cloud backup is disabled; the Backup ZIP is the only export.

---

## Build from Source

### Prerequisites

| Tool | Version |
|---|---|
| Rust | 1.89+ (CI uses 1.99.1) with targets `aarch64-linux-android`, `x86_64-linux-android` |
| `cargo-ndk` | 4.1.2 |
| Android SDK / NDK | compileSdk 37.2, NDK 27.3.13750724 |
| JDK | 17 |

### Commands

```bash
./scripts/build-rust.sh                 # Rust .so libraries + UniFFI Kotlin bindings
cd android && ./gradlew assembleDebug   # debug APK, installs beside a release as "Azurose Dev"

./scripts/verify-all.sh                 # full check: clippy, tests, lint, unit tests, builds, signing
./scripts/device-test.sh install        # build and install on a connected device (keeps app data)
./scripts/device-test.sh tour           # screenshot tour of every screen over ADB
```

### Release builds

```bash
cd android
./gradlew assembleRelease -PsplitApks=true -PversionName=1.0.0 -PversionCode=1   # per-ABI APKs
./gradlew bundleRelease -PversionName=1.0.0 -PversionCode=1                      # Play Store AAB
```

Pushing a `v*` tag runs the release workflow, which builds signed APKs and the AAB and publishes
the GitHub release **Azurose X.Y.Z**. Signing and versioning are described in
[`docs/Architect.md`](docs/Architect.md#10-build-and-release).

### Project layout

```text
azurose-android/
├── android/app/          # Kotlin: app/, feature/*, ui/, playback/, data/, online/
├── rust/
│   ├── azurose-core/     # Library, scanner, collections, queue, settings, listens, backup, lyrics,
│   │                     #   PEQ, R128, DSD, YouTube Music parsers, Material 3 schemes
│   ├── azurose-ffi/      # UniFFI bridge: AzuroseEngine, PlayerEngine, UsbAudioDriver
│   ├── azurose-usb/      # Userspace UAC1/UAC2 driver over usbdevfs
│   └── uniffi-bindgen/   # Kotlin binding generator
├── scripts/              # build-rust.sh, verify-all.sh, device-test.sh, gen-launcher-icon.py
└── docs/                 # Architect.md, Parity.md
```

---

## Contributing

Contributions are welcome. Read [`Guideline.md`](Guideline.md), [`docs/Architect.md`](docs/Architect.md)
and [`docs/Parity.md`](docs/Parity.md) first, and run `./scripts/verify-all.sh` before opening a
pull request.

---

## Azurose for Linux

The desktop app, a single native binary with libmpv, PipeWire and Direct ALSA output, lives at
[Okarin2507/azurose](https://github.com/Okarin2507/azurose). Backups move between the two apps in
either direction.

---

## License

Azurose is licensed under the [European Union Public Licence v1.2](LICENSE) (EUPL-1.2).
Copyright and third-party notices are in [`NOTICE.md`](NOTICE.md).
