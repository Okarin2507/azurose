# Azurose WP1.4 Android architecture proof (P1, throwaway)

One `cdylib` (`rust/`, `librust_lib_android_proof.so`) exports **both**:

- a flutter_rust_bridge 2.13.0 API (`rust/src/api/proof.rs`) that the Flutter UI uses, and
- a uniffi 0.32 API with a foreign trait `PlaybackBackend` (`rust/src/engine.rs`) that the Kotlin
  `PlaybackService` (media3 1.11.1 `MediaSessionService` + ExoPlayer) implements.

A toy engine singleton in Rust owns a 3-track queue. Every transport command (Flutter buttons, notification,
headset/Bluetooth buttons via a `ForwardingPlayer`) goes to Rust, and Rust drives ExoPlayer through the trait.

## Build and run

```sh
cd spike/android_proof
# Kotlin bindings (checked in; regenerate after changing engine.rs):
(cd rust && cargo build && cargo run --bin uniffi-bindgen -- generate \
  --library target/debug/librust_lib_android_proof.so --language kotlin --out-dir ../android/app/src/main/kotlin)
flutter build apk --release --target-platform android-arm64
adb install -r build/app/outputs/flutter-apk/app-release.apk
adb logcat | grep -E 'AzuroseProof|azurose-proof'
```

## Tests (WP1.4)

| Test | How | Result (2026-12-11; (d) on Xiaomi 2201117TG Android 16 and 25053RT47C Android 17, (a)–(c) on the 25053RT47C) |
|---|---|---|
| (d) one engine instance | logcat: `Dart attached: engine instance 0x…` vs `engine instance (Kotlin view) = 0x…` | **Pass** (two builds; same instance and pid each time) |
| (a) Activity killed while playing → playback continues | play, then Back on the root Activity (finishes it). Not recents swipe: HyperOS force-stops the package | **Pass**: same pid keeps playing |
| (b) headset/Bluetooth next → Kotlin → Rust → ExoPlayer | `adb shell cmd media_session dispatch next` or a real headset while playing | **Pass**, with and without the Activity |
| (c) reopen → Flutter re-attaches with the right state | reopen the app; seq and track must match | **Pass**: same instance and pid, seq 5, track 1/3 |

Cold start of this release APK (`am start -W`, TotalTime, single runs): 988 ms (2201117TG), 406 ms (25053RT47C; 5-run median 210 ms). APK: 17.4 MB = 16.6 MiB (arm64 only).

## Memory probe (P1, RAM comparison with the Compose app)

When `lib/albums.json` exists in the app's external files dir, the app opens an album grid shaped like the Compose
Library screen (`lib/library_probe.dart`); the flask button opens the proof screen. Install and start the app once
(it creates the dir with the right owner), then push a library: `albums.json` is a list of
`{name, artist, year, tracks, cover}` and `covers/` holds the cover files:

```sh
adb push <dir with albums.json and covers/> /sdcard/Android/data/dev.okarin.android_proof/files/
adb shell mv /sdcard/Android/data/dev.okarin.android_proof/files/<dir> /sdcard/Android/data/dev.okarin.android_proof/files/lib
```

Do not push the dir before the app has started once: a dir created by `adb` is owned by the shell and the app cannot
read it. Results: `docs/P1_REPORT.md` section 4.
