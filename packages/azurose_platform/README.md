# azurose_platform

The Azurose Android platform plugin: everything Android-specific that is **not** Dart.

- `android/` — the Kotlin library (namespace `dev.okarin.azurose.platform`):
  - `dev.okarin.azurose.playback` — the ported "Keep" playback files from the frozen
    Compose app (`AzuroseMediaService`, `AzurosePlayer`, `PlayerFactory`, `MediaItems`,
    `CoverProvider`, `AudioRouteWatcher`, `PlaybackCommands`, plus `usb/`, `dsd/`,
    `dsp/`), adapted in WP6.2 to drive the Rust engine over uniffi instead of the
    legacy Kotlin coordinator.
  - `AzuroseMobileBackend` — the `MobilePlaybackBackend` uniffi foreign trait
    (ExoPlayer/Media3 execution, USB-direct player swaps, position polling, DSP),
    also the session player's hooks and its engine-snapshot sink.
  - `AzuroseMediaService` — the foreground `MediaLibraryService`: browse tree and
    custom commands call the engine directly via uniffi (never through Dart), and the
    service calls `engine_init` itself when started without the UI.
  - `dev.okarin.azurose.platform.AzurosePlatformPlugin` — the Flutter plugin class:
    registers the backend singleton on engine attach (before Dart's first bridge
    `init`, so both faces share the one engine) and serves the `ensureEngine`,
    `engineInstanceId`, `refreshLibraryFeed`, `checkPermissions` and
    `requestPermissions` method-channel calls.
  - `uniffi/azurose_bridge/` — **generated** Kotlin bindings (uniffi). Regenerate with
    `tools/android/generate-uniffi-bindings.sh` whenever `crates/azurose-bridge`'s
    uniffi surface changes; never edit by hand.
  - Manifest merges the media service, cover provider and USB attach activity into the
    app. The app's `applicationId`, signing and `versionCode` are never touched here.
- `lib/azurose_platform.dart` — the small Dart surface (`ensureEngine`,
  `engineInstanceId`, `refreshLibraryFeed`, `checkPermissions`,
  `requestPermissions`).

Deliberately not ported (WP6.3, engine-side): `PlaybackCoordinator`, `CrossfadeFsm`,
`WindowReconciler` queue-window logic. YouTube Music stays parked for P10 (no YTM
commands, data source or artwork URLs in this plugin).

## Build & test

```bash
# Regenerate the uniffi Kotlin bindings (needs cargo-ndk + the Android SDK)
./tools/android/generate-uniffi-bindings.sh

# JVM unit tests (standalone; needs FLUTTER_ROOT for the embedding compile classpath)
cd packages/azurose_platform/android
FLUTTER_ROOT="$HOME/develop/flutter" ANDROID_HOME="$HOME/Android/Sdk" ./gradlew testDebugUnitTest
```

The native library (`libazurose_bridge.so`, arm64-v8a + x86_64) is packaged by the app
build (builds are split by ABI, WP6.9); this directory does not bundle a prebuilt `.so`.
On-device behaviour (DAC, DSD, background controls) is verified on the owner's hardware
per WP6.8 — never by pairing test devices from CI or agent sessions.
