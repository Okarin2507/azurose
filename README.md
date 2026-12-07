# Azurose for Android

<div align="center">

![Platform](https://img.shields.io/badge/PLATFORM-ANDROID%209%2B%20%7C%20COMPOSE%20%2B%20RUST-4FD6BE?style=for-the-badge&logo=android&logoColor=white)
![Audio](https://img.shields.io/badge/AUDIO-MEDIA3%20%7C%20EXOPLAYER-E8C060?style=for-the-badge)
![Version](https://img.shields.io/badge/VERSION-1.0.0-FF6B35?style=for-the-badge)
![License](https://img.shields.io/badge/LICENSE-MIT-white?style=for-the-badge)

<p align="center">
  <b>Native Android Hi-Res local music player powered by Jetpack Compose, Media3 ExoPlayer, and a Rust core via UniFFI.</b>
</p>

</div>

---

## Key Features

- **Material 3 UI/UX (`Kotlin + Jetpack Compose`):**
  - Material 3 Light, Dark, and System color schemes with HCT tonal palettes generated dynamically from the playing track's cover art, plus an `OverArtwork` dark media scheme for the full-screen player.
  - Responsive portrait & landscape Now Playing layouts, liquid-reveal player overlay, Material Symbols Rounded icons, rounded `AppSlider` controls, and a continuous `SeekBar`.
- **Audiophile Audio Engine (`AndroidX Media3` / `ExoPlayer`):**
  - Gapless playback for sequential album tracks plus configurable crossfade (`0–12 s`).
  - `ReplayGainAudioProcessor` (`Off`, `Track`, `Album`) with built-in EBU R128 / ITU-R BS.1770-4 loudness scanner and a double-precision Parametric EQ (`ParametricEqAudioProcessor`) with Peaking/Shelf/Pass filters, auto-preamp, user profiles, and AutoEQ / Equalizer APO import & export.
  - Userspace UAC1/UAC2 Direct USB DAC driver (`rust/azurose-usb` over `usbdevfs` isochronous transfers, Android 9+): bypasses Android AudioFlinger and the OS resampler completely to preserve native sample rate and bit depth; applies ReplayGain through the DAC's hardware Feature Unit when available while keeping PCM bit-perfect.
    - DSD (`.dsf` / `.dff`, DSD64–DSD512): native DSD on DACs with UAC2 `RAW_DATA` alternate settings, DoP on request, otherwise decoded to PCM by a built-in multi-stage FIR decimator (also used for the phone speaker and Bluetooth).
    - Start-of-track protection: warm-up silence and a muted DAC while it switches rate, silence (not a stopped bus) while waiting for audio, a 60 s hot standby on pause, and seeks that keep the stream running.
    - Robust streaming: median-filtered asynchronous feedback, a host-controller queue limit that is learned instead of dropping audio, the highest thread priority Android allows, and an inaudible keep-alive track plus battery-optimization guidance against OEM background kills.
- **Online Metadata & Artwork Fetchers:**
  - Multi-provider lyrics lookup (**LRCLIB**, **NetEase**, **KuGou**, **Lyrics.ovh**) with per-track picker, persistent cache, and batch missing-lyrics fetch.
  - Multi-provider cover art lookup (**iTunes**, **Deezer**, **MusicBrainz / Cover Art Archive**) in the tag editor, album menu, and batch missing-covers fetch.
  - Multi-source artist portraits (**NetEase**, **TheAudioDB**, **fanart.tv**, **Discogs**, **Deezer**) with custom user picture picking and reset.
- **High-Speed Rust Library Core (`rust/azurose-core` via `UniFFI`):**
  - MediaStore and writable Storage Access Framework (`SAF`) folder scanning with thumbnail/full cover caching (`arm64-v8a` & `x86_64`).
  - Album grid & artist views with sortable collections, multi-disc album tracklists, instant search across albums/artists/tracks, play count/history tracking, and multi-select album removal.
- **Collections & Smart Playlists:**
  - Favorites, custom playlists with custom cover picking, drag-and-drop queue reordering (`QueuePanel`), and rule-based Smart Playlists with live preview matching.
- **Synced Lyrics & In-App Tag Editor:**
  - Embedded and sidecar `.lrc` lyrics viewer (`LyricsPanel`) with smooth edge fading, tap-to-seek lines, and automatic playback follow.
  - Track-level and batch album tag/cover editing (`lofty`) across MediaStore (including API 30+ write request recovery across rotation) and SAF files.
- **Android Integration & Battery Care:**
  - `MediaLibraryService` & `MediaSession` supporting lockscreen controls, media notifications, Bluetooth headsets, and Android Auto.
  - Strict battery-aware animation gating: marquee scrolling, moving shader glow, and lyric polling halt completely when paused, backgrounded, obscured, or in Battery Saver mode.
- **Backup & Sync (`.zip`):**
  - Portable ZIP export/import supporting `MERGE` (add new items & keep higher play counts) and `REPLACE` modes for playlists, favorites, smart playlists, custom covers, play stats, and settings with automatic library path remapping.

---

> **Naming & Migration.** The app is called **Azurose** (like the Linux build), and all internal identifiers
> now use `azurose` too: the `applicationId` `dev.okarin.azurose` (debug builds install beside the release as
> `dev.okarin.azurose.dev`, "Azurose Dev"), the Kotlin package, the `azurose-*` Rust crates and the
> `AZUROSE_KEYSTORE_*` signing variables.
>
> **Upgrading from an older build:** the `applicationId` changed from `dev.okarin.rustygrade` (and, before that,
> `dev.okarin.retrograde`) to `dev.okarin.azurose`, so Android treats Azurose as a new app and will **not** upgrade
> over an old install in place. To keep your data, export a **Backup ZIP** from the old app (Playlists → Backup),
> install Azurose, and import that ZIP in Azurose (Playlists → Backup): it transfers playlists, favorites,
> smart playlists, custom covers, play stats and settings. Uninstall the old app afterwards.
>
> Azurose is based on [retrograde](https://github.com/Misaka545/retrograde) by Misaka545 (MIT License; the
> original copyright notice is kept in `LICENSE.md`).

## Project Structure

```text
azurose-android/
├── android/                  # Jetpack Compose UI, Media3 playback service & SAF storage bridge
├── rust/
│   ├── azurose-core/         # Library scanner, metadata/cover cache, queue, smart rules, lyrics, tags, backup
│   ├── azurose-ffi/          # UniFFI bindings layer exposing core & player APIs to Kotlin
│   ├── azurose-usb/          # Userspace UAC1/UAC2 USB audio driver (usbdevfs isochronous transfers)
│   └── uniffi-bindgen/       # Local UniFFI Kotlin binding generator
├── docs/LINUX_PARITY.md     # Feature parity audit vs the Linux build
├── scripts/
│   ├── build-rust.sh         # Cross-compile .so libraries (arm64-v8a, x86_64) & generate UniFFI bindings
│   ├── verify-all.sh         # Full Rust + Android + R8 split APK/AAB + signing verification pipeline
│   └── device-test.sh        # ADB device helper (wake, install, launch, UI dump, tap, screenshot tour)
├── .github/workflows/
│   ├── android.yml           # CI: clippy + Rust tests, debug/release (R8, ABI split) builds, lint
│   └── release.yml           # Tag-driven release: signed split APKs + AAB, checksums, R8 mapping archive
└── LICENSE.md                # MIT License
```

---

## Build, Verification & Device Testing

### Prerequisites
- Rust toolchain (`1.89+` MSRV; CI pins `1.99.1`) with Android targets (`aarch64-linux-android`, `x86_64-linux-android`) and `cargo-ndk`
- Android SDK (`compileSdk 37.2`, `minSdk 28`, `targetSdk 35`) and Android NDK (`27.3.13750724`)
- JDK 17

### Common Commands

```bash
# Build native Rust .so libraries and regenerate UniFFI Kotlin bindings
./scripts/build-rust.sh

# Run full verification (Rust clippy/tests, JNI symbol check, lint, debug/release splits & AAB)
./scripts/verify-all.sh

# Build & install Debug APK onto connected device (preserves app data)
./scripts/device-test.sh install

# Capture a read-only visual tour across all app screens via ADB
./scripts/device-test.sh tour
```

### Release Builds

```bash
# ABI-split APKs (arm64-v8a, x86_64, universal). versionCode = base * 10 + {universal 0, x86_64 1, arm64-v8a 2}
./gradlew assembleRelease -PsplitApks=true -PversionName=1.0.0 -PversionCode=1

# Play Store bundle (versionCode stays exactly the base value)
./gradlew bundleRelease -PversionName=1.0.0 -PversionCode=1
```

Release signing reads `AZUROSE_KEYSTORE_PATH`, `AZUROSE_KEYSTORE_PASSWORD`, `AZUROSE_KEY_ALIAS` and `AZUROSE_KEY_PASSWORD` from the environment (all four, or the build stays unsigned). Pushing a `v*` tag runs `release.yml` (release title `Azurose X.Y.Z`, files `azurose-<abi>-release.apk`), which requires the four matching `ANDROID_KEYSTORE_*` secrets, verifies every signature, uploads the R8 `mapping.txt` as a private workflow artifact, and publishes the GitHub Release (hyphenated versions such as `1.0.1-rc.1` are marked pre-release).
