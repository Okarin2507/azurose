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

| Test | How | Result (2026-12-11, Xiaomi 2201117TG, Android 16) |
|---|---|---|
| (d) one engine instance | logcat: `Dart attached: engine instance 0x…` vs `engine instance (Kotlin view) = 0x…` | **Pass** (two builds; same instance and pid each time) |
| (a) Activity killed while playing → playback continues | play, swipe the app away / `adb shell am kill` while backgrounded | Not run yet (phone was locked) |
| (b) headset/Bluetooth next → Kotlin → Rust → ExoPlayer | `adb shell cmd media_session dispatch next` or a real headset while playing | Not run yet |
| (c) reopen → Flutter re-attaches with the right state | reopen the app; seq and track must match | Not run yet |

Cold start of this release APK (`am start -W`, TotalTime): 988 ms. APK: 17.4 MB (arm64 only).
