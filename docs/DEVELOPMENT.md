# Azurose — Development guide

> **Migration status (G1, 2026-12-12; WP4.1 bridge; WP6.1 USB crate; P8 Windows):** the iced app (`azurose-app`) moved to
> `legacy/desktop-iced/`; it is out of the Cargo workspace and is not built. The workspace now has ten crates
> (`azurose-core`, `azurose-engine`, `azurose-bridge`, `azurose-cli`, `azurose-audio-mpv`, `azurose-audio-linux`,
> `azurose-online`, `azurose-platform-linux`, `azurose-platform-windows`, `azurose-usb`). Everything below about the iced app,
> `cargo build -p azurose-app` and the iced `AZUROSE_SHOT` harness applies to a checkout of the tag
> `legacy-desktop-1.0.0`, where the app is at `crates/azurose-app` (paths below use its new location,
> `legacy/desktop-iced/`). The Flutter app replaces it (`docs/FLUTTER_MIGRATION_PLAN.md`), and
> `packaging/linux/*` now packages the Flutter bundle (§4).

> Tracked in git (public repository): no secrets or personal paths. Covers building, testing, CI, packaging, the
> `AZUROSE_SHOT` screenshot harness and debugging. Architecture lives in `docs/Architect.md`; agent rules in `AGENTS.md`.

---

## 1. Toolchain and system packages

| Need | Why |
|---|---|
| Rust ≥ 1.89 (edition 2024) | MSRV in `Cargo.toml` (`material-colors` stays on 0.4 because 0.5 needs 1.97) |
| `pkg-config`, `clang` / `libclang` | `pipewire-sys` / `libspa-sys` run bindgen |
| PipeWire headers (`libpipewire-0.3-dev`, `libspa-0.2-dev`; Arch: `pipewire`) | `pipewire-bridge` feature |
| `libmpv`, `libasound` | loaded at **runtime** (`libloading`); install the `-dev` packages too if tests should find them |
| Wayland / X11 / xkbcommon / D-Bus dev files | winit, iced, zbus (CI installs `libwayland-dev libxkbcommon-dev libx11-dev libxcursor-dev libxi-dev libxrandr-dev libdbus-1-dev`) |
| Flutter 3.50.3 / Dart 3.14.3 | the app in `app/` and the Dart half of the bridge (`flutter_rust_bridge_codegen` shells out to `dart`) |
| `flutter_rust_bridge_codegen` 2.13.0 | regenerates the bridge bindings; must match the Rust and Dart `flutter_rust_bridge` pins exactly |

---

## 2. Build, test, lint

```bash
cargo build -p azurose-app                     # debug binary: target/debug/azurose
cargo run -p azurose-app                       # run it
cargo test --workspace                         # unit tests (never touch ~/.azurose)
cargo clippy --workspace --all-targets         # repeat with --all-features and --no-default-features
cargo build --release -p azurose-app           # fat LTO, opt-level "s", strip, panic=unwind
```

The iced binary is legacy (§8); for the new engine use `azurose-cli`:

```bash
cargo run -p azurose-cli -- --help
cargo test -p azurose-cli                      # silent backend, generated WAV fixtures, no audio
cargo clippy -p azurose-cli --all-targets -- -D warnings
```

### Flutter bridge (`azurose-bridge`)

The Dart API and the generated bindings are committed. Regenerate them after any change under
`crates/azurose-bridge/src/api/` and commit the result; CI fails when they are stale.

```bash
# One-time tool install (the version is a hard pin; a mismatch fails only at runtime, on the content hash).
cargo install flutter_rust_bridge_codegen --version 2.13.0 --locked
export PATH="$HOME/develop/flutter/bin:$PATH"   # or FLUTTER_ROOT; codegen needs `dart`

# Regenerate from the repository root:
flutter_rust_bridge_codegen generate
#   Rust:  crates/azurose-bridge/src/frb_generated.rs
#   Dart:  app/lib/src/rust/ (committed; only `core/bridge` may import it in P5)

# The same regeneration plus a `git status` check, as CI runs it:
tools/ci/check_frb_codegen.sh

cargo test -p azurose-bridge                     # engine in a scratch dir, never ~/.azurose
cargo clippy -p azurose-bridge --all-targets -- -D warnings
```

- Versions are pinned in three places and must agree: the Rust `flutter_rust_bridge = "=2.13.0"`, the Dart
  `flutter_rust_bridge: 2.13.0` in `app/pubspec.yaml`, and the codegen binary.
- The API uses plain structs and fieldless enums only. A Rust enum with data would make frb emit `freezed`
  classes and require `build_runner`, which §3.8 forbids; events are therefore a flat projection
  (`api/event.rs`), and commands that carry data are functions rather than one payload enum.
- One file per feature slice (§3.8): `api/<feature>.rs`. `api/{mod,engine,event}.rs`, the generated code and
  `app/lib/src/rust/` are shared; the other files belong to one P5 WP each.
- `[profile.release-ffi]` inherits `release` and keeps `panic = "unwind"` (D-11): frb catches panics at the FFI
  boundary and the bridge's panic hook appends them to `native-error.log`.

### Flutter app (`app/`)

The app is a normal Flutter project plus one native build hook. `app/rust_builder` vendors Cargokit and builds
`crates/azurose-bridge` with the workspace's `release-ffi` profile; `app/linux/runner` calls the bridge's Rust
`azurose_preinit` before GTK. Prerequisites are in §1 (Flutter 3.50.3, Rust 1.99.1, `cmake`, `ninja`, `clang`,
GTK 3 development files, `libmpv`).

```bash
cd app
flutter pub get                  # resolves azurose_ui (path) and the rust_builder plugin
flutter gen-l10n                 # lib/core/l10n/app_en.arb -> lib/core/l10n/gen (committed)
flutter analyze                  # zero warnings, generated code excluded
flutter test                     # unit, widget and golden tests (goldens: Linux only)
flutter test --tags golden       # the WP4.5 goldens alone (see §6.2)
flutter build linux --release    # Cargo builds the bridge; bundle in build/linux/x64/release/bundle/

# Run against a scratch library, never ~/.azurose:
AZUROSE_APPDIR=/tmp/azurose-scratch ./build/linux/x64/release/bundle/azurose
```

Android (`app/android/`, WP6.9) builds the same app with Cargokit compiling the bridge for
`arm64-v8a` and `x86_64` (the only shipped ABIs). Prerequisites: an Android SDK with platform
`android-37.2`, build-tools `36.0.0` and NDK `28.2.13676358` (`ANDROID_HOME`, e.g. `~/Android/Sdk`),
JDK 17, and the two Rust Android targets. The repeated `--target-platform` flags pin Flutter's
split set to the shipped ABIs (its default also includes armeabi-v7a):

```bash
cd app
flutter build apk --debug --split-per-abi --target-platform android-arm64 --target-platform android-x64
# APKs (arm64-v8a, x86_64, universal) in build/app/outputs/flutter-apk/; debug builds are
# debug-signed and install beside release builds as dev.okarin.azurose.dev.

# Side-by-side AOT build for real-device scroll/frame profiling on the same dev.okarin.azurose.dev id:
flutter build apk --profile --target-platform android-arm64

# Local release signing uses the legacy environment contract (see
# app/android/app/build.gradle.kts): with all four variables set the release build is signed
# with that keystore; without them it is unsigned. CI never puts AZUROSE_KEY* in the build:
# it builds unsigned APKs and signs them afterwards with apksigner in a separate step, and
# only on workflow_dispatch (push/PR runs always build the debug variant above).
AZUROSE_KEYSTORE_PATH=/path/to/release-keystore.p12 AZUROSE_KEYSTORE_PASSWORD=… \
AZUROSE_KEY_ALIAS=… AZUROSE_KEY_PASSWORD=… \
  flutter build apk --release --split-per-abi --target-platform android-arm64 --target-platform android-x64
```

iOS (`app/ios/`, WP9.1/WP9.3) is the Flutter iOS runner: bundle ID `dev.okarin.azurose`,
minimum iOS 15.0 (`app/ios/Podfile` and `Runner.xcodeproj`), `UIBackgroundModes = [audio]`,
`UIFileSharingEnabled` and `LSSupportsOpeningDocumentsInPlace`. It builds on a macOS host with
Xcode and CocoaPods (CI: `.github/workflows/ios.yml` on free `macos-latest`), producing an
unsigned IPA for free-Apple-ID sideloading — see [`IOS_SIDELOAD.md`](IOS_SIDELOAD.md) for the
refresh-tool comparison, free-account limits, Linux debugging and the device checklist.
`app/rust_builder/ios/rust_lib_azurose.podspec` runs Cargokit's `build_pod.sh` and
force-loads the one static bridge library (both frb and uniffi faces) into the Runner binary;
`tools/ios/generate-uniffi-bindings.sh [--out-dir DIR] [--check]` generates the Swift
bindings from host metadata (no Mac needed so long as the host cdylib builds).

```bash
# On macOS with Xcode + CocoaPods (what ios.yml runs):
cd app && flutter build ios --release --no-codesign
# Package Payload/Runner.app into dist/Azurose-<version>-ios-unsigned.ipa (see ios.yml).
# From Linux, the Rust half is checked directly:
cargo clippy --target aarch64-apple-ios -p azurose-bridge --locked -- -D warnings
cargo check --target aarch64-apple-ios-sim -p azurose-bridge --locked
```

Windows (`app/windows/`, P8) targets `x86_64-pc-windows-msvc` only (D-34). Prerequisites on
Windows: Visual Studio Build Tools (Desktop development with C++ workload + VC++ Redistributable
CRT), Flutter 3.50.3, Rust MSVC (`rust-toolchain.toml`), 7-Zip, and Inno Setup 6.3+ for the
installer. `app/windows/CMakeLists.txt` compiles the Win32 runner with `/W4 /WX` and
`_HAS_EXCEPTIONS=0`, while `app/windows/runner/CMakeLists.txt` links `WebView2Loader.dll.lib`
from the SHA-256-verified `Microsoft.Web.WebView2` NuGet SDK (`app/windows/.webview2-sdk`,
optional for local builds without embedded YTM sign-in). Runtime audio uses a pinned GPL-3.0
`libmpv-2.dll` from `shinchiro/mpv-winbuild-cmake` (SHA-256 verified in
`.github/workflows/windows.yml`, V-09).

```powershell
# Build Windows x64 release bundle (compiles azurose_bridge.dll via Cargokit release-ffi):
cd app
flutter build windows --release
cd ..

# Package portable ZIP + unsigned Inno Setup installer + SHA256SUMS.txt (bundles app-local VC++ DLLs):
pwsh -File packaging\windows\package.ps1 -DistDir dist\windows
```

Manual hardware & WinBoat verification checklist lives in [`WINDOWS_TEST_CHECKLIST.md`](WINDOWS_TEST_CHECKLIST.md).

- **Version codes.** With `--split-per-abi` the app build script overrides Flutter's per-ABI
  versionCode scheme with the legacy multi-APK formula `base * 10 + offset` (universal 0,
  x86_64 1, arm64-v8a 2; base from `-PversionCode` or pubspec). Non-split builds keep the
  exact base. Plan §10.2 derives the base itself (`MAJOR*1_000_000 + MINOR*1_000 + PATCH`) at
  the 2.0.0 bump in P7; until then pubspec gives base 1, i.e. codes 10/11/12 — numerically the
  legacy 1.0.0 published splits, so CI treats them as debug/unsigned-only artifacts and its
  verify step rejects any *signed* build whose `base * 10` does not exceed 22 (the maximum
  published legacy versionCode). **V-13 is confirmed:** Flutter 3.50.3's Gradle plugin
  registers its own `androidComponents.onVariants` callback (setting `ABI_VERSION * 1000 +
  base`), while the app's `androidComponents.onVariants` block at the end of
  `app/android/app/build.gradle.kts` is registered after it and its `output.versionCode.set`
  wins; a Gradle configuration dry check with `-PversionCode=2000000 -Psplit-per-abi=true`
  prints universal `20000000`, x86_64 `20000001`, arm64-v8a `20000002`.
- **Upgrade contract check:** `tools/android/verify-upgrade-contract.sh` (run it with
  `--self-test` first) checks the same `applicationId` / `minSdk` / `targetSdk` / debug `.dev`
  suffix as legacy, the split versionCode formula and 2.0.0 codes against the legacy floor 22,
  the V-13 override, `Context.filesDir` / `app_dir` wiring, on-disk store names, and signing
  secret / CI dispatch-only signing hygiene. The manual 1.0.1 → 2.0.0 upgrade runbook is below.
- **Automated real-device smoke test (`tools/android/test-on-device.sh`):** downloads the
  matching-ABI APK from `android.yml` CI (or installs a local `--apk`), mutes `STREAM_MUSIC`
  to `0` before waking, wakes/dismisses a non-secure lockscreen, installs via `adb install -r -t`,
  runs a cold-start + logcat crash check + screenshot (or a custom command after `--`, or `--perf`
  for `tools/perf/android-measure.sh`), and always force-stops the app, keeps media muted, and puts
  the screen back to sleep (`KEYCODE_SLEEP`) in an `EXIT` trap:
  ```bash
  tools/android/test-on-device.sh --self-test               # offline helper check
  tools/android/test-on-device.sh                           # CI APK -> mute -> wake -> smoke -> sleep
  tools/android/test-on-device.sh --apk path/to/app.apk     # local APK instead of CI
  tools/android/test-on-device.sh --no-install --perf       # re-test installed app + measure cold start/PSS
  ```
- **Plugin unit tests alone** (no app build): `./gradlew testDebugUnitTest` in
  `packages/azurose_platform/android` (standalone project; needs `FLUTTER_ROOT` for the
  embedding compile classpath).
- `packages/azurose_platform` is a path dependency of `app/` (WP6.5): the Android
  plugin registers its Media3 service and channel methods, and its manifest permissions
  merge into the APK.
- Compile SDK is pinned to `release(37)` minor 2 (AndroidX/Media3 2026 require ≥ 37.1; same
  pin as the legacy app and the platform plugin); `minSdk` is 28 and `targetSdk` is pinned to
  35 (plan §1, as in the legacy app) — raising either belongs with the WP6.5 mobile work.

- **Cargokit patches** (toolchain pin 1.99.1, `release-ffi`, artifact naming, Flutter's Dart SDK for the build tool)
  are documented in [`app/rust_builder/README.md`](../app/rust_builder/README.md). Keep the `Azurose patch` markers
  when upgrading.
- **Rust side:** `cargo test -p azurose-bridge` and `cargo clippy -p azurose-bridge --all-targets -- -D warnings`
  cover `preinit` (single instance, args) as well as the frb API.
- **Startup.** `azurose_preinit` runs before `gtk_init`: single-instance check (a second launch forwards its paths
  and exits), glibc arena cap, hybrid-GPU/display environment, and the 250 ms colour-scheme probe that picks the
  first-frame background. `AZUROSE_APPDIR` isolates both the app dir and the single-instance lock.
- **Locales.** The runner pins `LC_NUMERIC=C` in `main.cc` and again after `gtk_init` (in `my_application.cc`):
  libmpv refuses to start under a decimal-comma locale, and GTK resets the locale during startup.
- **Headless smoke test.** Never launch the app on the owner's desktop display: use
  `tools/shot/run-headless.sh` (§6.1). Under Xvfb on a Wayland session, force X11 and hide the
  real compositor: `unset WAYLAND_DISPLAY; export GDK_BACKEND=x11`. Otherwise GTK opens the
  window on the real desktop session and the Xvfb screenshot stays black. `xvfb-run` + `xdotool`
  + ImageMagick `import` are enough to start the app, click an album card and capture the player
  bar; `AZUROSE_SHOT` needs none of that.

- **Features:** the workspace is feature-gated so `azurose-core` defaults to the lean, portable
  build (**no features**) and each platform crate enables what it uses. `azurose-audio-mpv` and
  `azurose-audio-linux` default to `pipewire-bridge`, `azurose-platform-linux` to `tray` and
  `portal`, `azurose-engine` to `rg-scan` (it enables core's `fs-watch` and
  `rg-scan`; it depends only on core and `azurose-online`, never on an audio or platform crate), and `azurose-online` to no features (`ytm` is
  opt-in until P10).

  | Feature | Crate | Enables |
  |---|---|---|
  | `fs-watch` | `azurose-core` | Folder watcher (`notify` + `tokio`), `watcher.rs` |
  | `dsd` | `azurose-core` | DSF/DFF probing and DSD→PCM conversion |
  | `rg-scan` | `azurose-core` | In-process Symphonia decoding for ReplayGain (`replaygain::decode`) |
  | `fd-io` | `azurose-core` | tag_writer fd backend (Android SAF / iOS security scope) and the ReplayGain apply fd path; scratch files are `.tag-work.*`, `.tag-backup.*` (both swept after one hour) and `.tag-keep.*` (a failed restore's kept original, never swept) |
  | `ytm` | `azurose-online` | YouTube Music code bubble (off until P10; the settings contract types stay in every core build) |
  | `pipewire-bridge` | `azurose-audio-mpv`, `azurose-audio-linux` | PipeWire virtual volume bridge sink for Direct ALSA mode |
  | `tray`, `portal` | `azurose-platform-linux` | StatusNotifierItem tray (`ksni`) and XDG Desktop Portals (`ashpd`) |

  ```bash
  cargo test -p azurose-core                       # default: no features
  cargo test -p azurose-core --all-features
  cargo test -p azurose-core --no-default-features
  cargo clippy -p azurose-core --all-targets -- -D warnings
  cargo clippy -p azurose-core --all-targets --all-features -- -D warnings
  cargo check --workspace
  cargo tree -p azurose-core -e normal --depth 1   # default tree: no notify, tokio or symphonia
  ```

  Cross-target check (WP2.9; CI runs the same in the `core-cross-*` jobs, Windows and iOS on their
  own runners). `cargo check` needs only the Rust std for the target, no NDK or SDK:

  ```bash
  rustup target add aarch64-linux-android x86_64-linux-android x86_64-pc-windows-msvc aarch64-apple-ios
  for t in x86_64-unknown-linux-gnu aarch64-linux-android x86_64-linux-android \
           x86_64-pc-windows-msvc aarch64-apple-ios; do
    cargo check -p azurose-core --target "$t"
    cargo clippy -p azurose-core --target "$t" --all-features --lib -- -D warnings
  done
  ```

  `flate2` is deliberately **not** optional: backup ZIPs need deflate on every platform.

- **Panic policy:** `[profile.release]` uses `panic = "unwind"` on every platform, so the core
  `catch_unwind` guards around lofty and Symphonia are effective and no panic can cross a future
  FFI boundary (bridge calls catch and log to `native-error.log`). Do not set `panic = "abort"`.
- **Profiles:** `dev` and `test` have `debug = 0` (no debuginfo; the project is not stepped
  through a debugger), while `[profile.dev]` sets `opt-level = 2` for image/raster/palette
  dependencies so cover decoding and UI rendering stay responsive in dev builds. Release builds
  are slow (fat LTO, one codegen unit).
- **Expect cold builds:** on the owner's machine `target/` is cleared periodically.
- **Don't build release locally to install.** The owner pushes (agents never push), then runs
  `packaging/linux/install-from-ci.sh`, which downloads the `azurose-linux-bundle` artifact from
  `flutter.yml` for the current commit and installs it (needs `gh` signed in).

### Android in-place upgrade test (1.0.1 → 2.0.0)

This is the manual WP6.7 / P7 release check: install the frozen Compose **1.0.1** release APK
(same `dev.okarin.azurose` applicationId and the same release keystore), seed user data in the
app, upgrade in place to the Flutter **2.0.0** release APK with `adb install -r`, and confirm
everything survives. Never run this against a real phone or a real library without a backup,
and never touch `~/.azurose`. Use only synthetic audio files and a scratch emulator.

**Contract pre-check.** Before building the APKs, the static upgrade contract must be green:

```bash
tools/android/verify-upgrade-contract.sh --self-test
tools/android/verify-upgrade-contract.sh
```

**Prerequisites.**

- JDK 17, Android SDK platform 37.2, build-tools 36.0.0, NDK 28.2.13676358 for the Flutter app
  (plus the legacy NDK from `legacy/android` for a local legacy build), platform-tools, emulator,
  and an Android 15 / API 35 `google_apis` x86_64 system image (an AOSP/Google APIs image is
  needed because `adb root` reads the app-private data dir; Play Store images are not rootable):
  ```bash
  sdkmanager "system-images;android-35;google_apis;x86_64"
  ```
- The release keystore (the same one used for legacy 1.0.1 and for Flutter 2.0.0; never rotate
  it) exported as the four local signing variables:
  `AZUROSE_KEYSTORE_PATH`, `AZUROSE_KEYSTORE_PASSWORD`, `AZUROSE_KEY_ALIAS`,
  `AZUROSE_KEY_PASSWORD`. Do not commit them or pass them to a shell you record in logs.
- **Legacy 1.0.1 APK:** an `azurose-*-release.apk` built from the frozen tag
  `legacy-android-1.0.1` (or `.github/workflows/legacy-android-release.yml` dispatched with
  `version=1.0.1`, `version_code=2`), signed with the same release keystore. Its split
  versionCodes with base 2 are universal 20, x86_64 21, arm64-v8a 22 (the legacy floor is 22).
  If building locally from the tag:
  ```bash
  git worktree add /tmp/azurose-legacy-1.0.1 legacy-android-1.0.1
  cd /tmp/azurose-legacy-1.0.1
  ./scripts/build-rust.sh
  (cd android && ./gradlew assembleRelease -PsplitApks=true \
    -PversionName=1.0.1 -PversionCode=2)
  ```
- **Flutter 2.0.0 APK:** built at the cutover where `app/pubspec.yaml` has
  `version: 2.0.0+2000000` (plan §10.1/§10.2). Use a signed **release** build (never the debug
  `.dev` build: its applicationId is different and installs side by side). For a pre-cutover local
  build before `app/pubspec.yaml` is bumped, pass `--build-name=2.0.0 --build-number=2000000` to
  `flutter build apk` (note: `-PversionCode=2000000` applies only to direct `./gradlew`
  invocations, and a signed `workflow_dispatch` of `.github/workflows/android.yml` requires
  `app/pubspec.yaml` to already be at `>= 2.0.0+2000000`):
  ```bash
  (cd app && flutter build apk --release --split-per-abi \
    --build-name=2.0.0 --build-number=2000000 \
    --target-platform android-arm64 --target-platform android-x64)
  ```
  Use the matching ABI APK from `app/build/app/outputs/flutter-apk/`:
  `app-x86_64-release.apk` on the x86_64 emulator, `app-arm64-v8a-release.apk` on an arm64
  device, or `app-release.apk` (universal). Confirm both APKs before installing:
  ```bash
  "$ANDROID_HOME/build-tools/36.0.0/aapt2" dump badging \
    app/build/app/outputs/flutter-apk/app-x86_64-release.apk | head -n1
  # expect package: name='dev.okarin.azurose' versionCode='20000001' versionName='2.0.0'

  # The legacy and Flutter APKs must carry the same signer certificate.
  "$ANDROID_HOME/build-tools/36.0.0/apksigner" verify --print-certs \
    /path/to/legacy/azurose-x86_64-release.apk | grep 'certificate SHA-256 digest'
  "$ANDROID_HOME/build-tools/36.0.0/apksigner" verify --print-certs \
    app/build/app/outputs/flutter-apk/app-x86_64-release.apk | grep 'certificate SHA-256 digest'
  ```

**1. Boot a clean emulator.**

```bash
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$ANDROID_HOME/cmdline-tools/latest/bin:$PATH"

avdmanager create avd -n azurose-upgrade \
  -k "system-images;android-35;google_apis;x86_64" --device pixel_7 --force
emulator -avd azurose-upgrade -no-snapshot -no-boot-anim &
adb wait-for-device
until [[ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" == "1" ]]; do
  sleep 1
done
export SERIAL="$(adb devices | awk 'NR > 1 && $2 == "device" { print $1; exit }')"
echo "$SERIAL"
adb -s "$SERIAL" root
adb -s "$SERIAL" uninstall dev.okarin.azurose >/dev/null 2>&1 || true
```

Use `-s "$SERIAL"` on every `adb` command so a connected phone is never touched.

**2. Install legacy 1.0.1 and seed data.**

```bash
adb -s "$SERIAL" install -r /path/to/legacy/azurose-x86_64-release.apk
adb -s "$SERIAL" shell dumpsys package dev.okarin.azurose \
  | grep -E 'versionCode=|versionName=|signatures'
# package versionName 1.0.1, versionCode 21 (x86_64; universal 20 / arm64-v8a 22)
```

Push a couple of synthetic audio files (no personal library) and launch the legacy app:

```bash
ffmpeg -f lavfi -i "sine=frequency=440:duration=5" \
  -metadata title="Upgrade Tone" -metadata artist="Contract Test" \
  -metadata album="Synthetic Album" /tmp/upgrade-tone.flac
adb -s "$SERIAL" shell mkdir -p /sdcard/Music/AzuroseUpgrade
adb -s "$SERIAL" push /tmp/upgrade-tone.flac /sdcard/Music/AzuroseUpgrade/
adb -s "$SERIAL" shell monkey -p dev.okarin.azurose \
  -c android.intent.category.LAUNCHER 1
```

In the legacy UI:

1. Grant the storage/audio permissions and scan `/sdcard/Music/AzuroseUpgrade` so the synthetic
   album appears in the library.
2. Create a playlist (e.g. `Upgrade Mix`), add the track, add a liked song, and pick a playlist
   cover.
3. Play the track long enough to record a listen and stats entry, then pause/leave it in the
   queue so a session is saved.
4. Change visible settings (e.g. theme, library sort, crossfade, EQ).
5. Close the app normally (background it / swipe it from recents so the session flushes), then
   force-stop it and snapshot the app-private data dir:

```bash
adb -s "$SERIAL" shell am force-stop dev.okarin.azurose
adb -s "$SERIAL" shell 'ls -la /data/user/0/dev.okarin.azurose/files'
adb -s "$SERIAL" shell 'cd /data/user/0/dev.okarin.azurose/files && \
  sha256sum library.json native-collections.json native-stats.json \
    native-settings.json native-session.json listens/*.jsonl covers/*' \
  > /tmp/azurose-upgrade-before.sha256
adb -s "$SERIAL" exec-out tar -C /data/user/0/dev.okarin.azurose/files -cf - . \
  > /tmp/azurose-upgrade-before.tar
cat /tmp/azurose-upgrade-before.sha256
```

The snapshot must contain `library.json`, `native-collections.json`, `native-stats.json`,
`native-settings.json`, `native-session.json`, at least one `listens/<year>.jsonl`, and the
`covers/` files (and may contain `native-queue*.json`). Stop here if any expected store is
missing; the seed step did not complete.

**3. Upgrade in place to Flutter 2.0.0.**

Do **not** uninstall or clear data between the two installs:

```bash
adb -s "$SERIAL" install -r \
  app/build/app/outputs/flutter-apk/app-x86_64-release.apk
adb -s "$SERIAL" shell dumpsys package dev.okarin.azurose \
  | grep -E 'versionCode=|versionName=|signatures'
# expect versionName 2.0.0, versionCode 20000001 (x86_64) / 20000002 (arm64-v8a) / 20000000 (universal)
```

`INSTALL_FAILED_VERSION_DOWNGRADE` or `INSTALL_FAILED_UPDATE_INCOMPATIBLE` means the contract
is broken (wrong versionCode scheme, wrong applicationId, or wrong/missing release keystore
signature): stop and record the failure. Immediately after `install -r`, before launching the
new app, confirm the files are byte-identical:

```bash
adb -s "$SERIAL" shell 'cd /data/user/0/dev.okarin.azurose/files && \
  sha256sum library.json native-collections.json native-stats.json \
    native-settings.json native-session.json listens/*.jsonl covers/*' \
  | diff -u /tmp/azurose-upgrade-before.sha256 -
```

**4. Launch Flutter 2.0.0 and verify every state.**

```bash
adb -s "$SERIAL" shell monkey -p dev.okarin.azurose \
  -c android.intent.category.LAUNCHER 1
adb -s "$SERIAL" logcat -d -s AzurosePlatformPlugin AzuroseMediaService | tail -n 20
```

Check in the UI and in the logs:

- **Library:** the same synthetic album/track is present (a first rescan may legitimately bump
  `scanSchema` from 1 to 2 in `library.json`; album/track IDs and any `replayGain` cache must
  survive).
- **Playlists & favorites:** `Upgrade Mix`, Liked Songs and listings are intact.
- **Stats & listening history:** the seeded play, listens count and recap reflect the legacy
  history; `listens/<year>.jsonl` still holds the same records.
- **Settings:** theme, library sort, crossfade, EQ and audio settings are unchanged (check
  `native-settings.json` / the Settings screens).
- **Session & playback:** the queue/session restores (or starts cleanly where 2.0 dropped a
  legacy field), playback starts, and cover art loads from `covers/` without re-downloading.
- **Files:** the plugin/service logs show the engine initialized with
  `appDir=/data/user/0/dev.okarin.azurose/files`; `native-collections.json`,
  `native-stats.json`, `native-settings.json`, `native-session.json` and `listens/` are still
  present, and `covers/` is unchanged. `library.json` may be rewritten by the first scan, so
  compare its semantic content (same albums/tracks) rather than only its hash after launch.

A failure in any item above is an upgrade blocker: keep `/tmp/azurose-upgrade-before.tar` and
the `adb` output, do not delete the emulator data, and report the store/UI state that differed.

**5. Clean up.**

```bash
adb -s "$SERIAL" emu kill
avdmanager delete avd -n azurose-upgrade
rm -rf /tmp/azurose-upgrade-before.tar /tmp/azurose-upgrade-before.sha256 /tmp/upgrade-tone.flac
unset AZUROSE_KEYSTORE_PATH AZUROSE_KEYSTORE_PASSWORD AZUROSE_KEY_ALIAS AZUROSE_KEY_PASSWORD
```

Only ever run this runbook on a scratch emulator. The legacy and Flutter apps share
`applicationId = dev.okarin.azurose` and `Context.filesDir`; the frozen 1.0.1 data files
(`library.json`, `native-collections.json`, `native-stats.json`, `native-settings.json`,
`native-session.json`, `listens/<year>.jsonl`, `covers/`) are the contract the Flutter build
must read in place.

### Structure checks (WP4.10)

`tools/lint/` enforces §3.8 in CI (job `structure` in `.github/workflows/flutter.yml`). Each
check runs its own fixture self-test first, then the real tree; run both locally (the crate check
also needs `jq`):

```bash
export PATH="$HOME/develop/flutter/bin:$PATH"
dart tools/lint/check_dart_imports.dart --self-test && dart tools/lint/check_dart_imports.dart
tools/lint/check_crate_deps.sh --self-test && tools/lint/check_crate_deps.sh
tools/lint/check_feature_readmes.sh --self-test && tools/lint/check_feature_readmes.sh
```

- `check_dart_imports.dart`: Dart rule 1 import direction, rule 3 file size (warn over 300 lines,
  fail over 500), rule 4 mechanical naming, the §3.8 tree (file placement), rule 6 package
  imports.
- `check_crate_deps.sh`: the crate dependency graph via `cargo metadata --locked --no-deps` and
  jq, plus **new** Rust files over 600 lines (`rust_size_allowlist.txt` records the existing
  ones). An allowlist entry that no longer names an oversized file fails as stale. Needs `jq`.
- `check_feature_readmes.sh`: every feature has a ≤30-line README with the required headings;
  copy `tools/lint/feature_readme_template.md`.
- `dart_allowlist.txt` is empty: both pre-existing P4 findings were fixed before the merge.
  An allowlisted finding prints on every run but does not fail CI; an entry that matches no
  finding fails as stale. `--strict` shows allowlisted findings as failures.

See `tools/lint/README.md` for each rule, the allowlist format and how to fix a finding. Do not
add allowlist entries for new code.

### Performance harness (WP4.6)

The Linux budgets of `docs/FLUTTER_MIGRATION_PLAN.md` §7 live in `tools/perf/budgets.json`, and
the `perf` job in `flutter.yml` measures the release bundle under Xvfb. The same commands locally
(after `flutter build linux --release`):

```bash
python3 tools/perf/gen_library.py --out /tmp/azurose-perf --albums 200 --tracks 3
unset WAYLAND_DISPLAY; export GDK_BACKEND=x11 LC_NUMERIC=C LIBGL_ALWAYS_SOFTWARE=1
AZUROSE_APPDIR=/tmp/azurose-perf \
  xvfb-run -a -s "-screen 0 1440x900x24" \
  tools/perf/linux-measure.sh --cmd "$PWD/app/build/linux/x64/release/bundle/azurose" \
  --first-window Azurose --label local-idle --duration 30 \
  --summary /tmp/azurose-perf/idle.summary --out /tmp/azurose-perf/idle.csv
python3 tools/perf/check_budgets.py --summary /tmp/azurose-perf/idle.summary
```

- `--first-window` measures startup as exec → the visible window, which the Linux runner shows in
  Flutter's first-frame callback. `AZUROSE_PERF_LOG` (an app-written `first_frame <epoch_ns>`
  line) is the app-log alternative and takes precedence when set.
- PSS has no budget yet: D-21 relaxed §7.2 and the owner sets the new number in P4 after this
  measurement. The check reports PSS and fails only on metrics with an enforced number (idle CPU),
  with the 10 % tolerance from the JSON. CI has no audio device, so playing CPU stays a manual
  measurement. Cold start is reported against the §7 number but not enforced in CI
  (`ci_enforced: false`): that budget assumes the owner's GPU session, while the runner uses Xvfb
  and llvmpipe (about 2.9 s for the same build locally). A separate CI ceiling will be set from
  real runner runs later (owner to approve); the P4 exit's cold start is the owner's GPU-session
  measurement. `python3 tools/perf/check_budgets.py --self-test` checks the checker itself.
- `tools/perf/README.md` documents the scripts in full; `baselines.md` holds the P1 baselines.

On **Windows (WP8.6)**, `tools/perf/windows-measure.ps1` mirrors `linux-measure.sh` (Private
Bytes, Working Set, CPU % of one core, max threads, and `AZUROSE_PERF_LOG` / `-WaitFirstWindow`
startup) and `tools/perf/check_budgets.py --platform windows` checks the `"windows"` section of
`tools/perf/budgets.json`:

```powershell
$env:AZUROSE_APPDIR = "$env:TEMP\azurose-perf-scratch"
pwsh -File tools\perf\windows-measure.ps1 `
  -Command app\build\windows\x64\runner\Release\azurose.exe `
  -Label win-idle -Duration 60 `
  -Out "$env:TEMP\win-idle.csv" -Summary "$env:TEMP\win-idle.summary"
python tools\perf\check_budgets.py --platform windows --summary "$env:TEMP\win-idle.summary"
```

### `azurose-cli` (headless engine harness)

`crates/azurose-cli` is a small host for `azurose-engine`: it builds the backend
(`azurose-audio-mpv`) and, optionally, the Linux platform services, sends `Command`s and prints the
event stream. It replaces manual iced-app runs for engine integration tests and hardware checks.

```bash
cargo run -p azurose-cli -- play [OPTIONS] <folder|file>...
cargo run -p azurose-cli -- devices [--app-dir <dir>] [--platform linux]
cargo run -p azurose-cli -- --help
```

- **App dir:** the CLI never uses `~/.azurose` unless you pass `--allow-real-app-dir`. Precedence
  is `--app-dir`, then `$AZUROSE_APPDIR`, then a fresh temporary directory under
  `$XDG_RUNTIME_DIR` (or `/tmp`) that is removed on exit. A kept directory that canonicalizes to
  `~/.azurose` (or the platform default) is refused with exit 2, so a mistyped path cannot rescan
  or rewrite the owner's real library; tests and CI must never need the flag.
  A fresh temporary dir starts from harness defaults (no tray, Discord, folder watcher, startup
  scan or listening history). A kept directory loads its own `native-settings.json` and the CLI
  only overlays the fields its flags set (output/device, volume, crossfade, ReplayGain); it keeps
  its own tray/Discord/watcher/startup-scan/history toggles, because the engine saves settings it
  receives and the run must not rewrite them.
- **Backends:** `--backend mpv` (default) is the real path; `--backend silent` is a deterministic
  in-process backend that reports position and end-of-track without opening a device. Integration
  tests use it, and it is the reason `cargo test -p azurose-cli` needs neither libmpv nor audio.
  The silent backend also simulates output switching: a Direct id (`alsa/hw:...`) reports
  `direct_active: true`, an id containing `fail` fails the switch, and a Direct id containing
  `inactive` succeeds but stays inactive. The tests use those ids for the failure paths below.
- **Platform:** headless by default (`NullPlatform`). `--platform linux` builds
  `LinuxPlatform::without_single_instance` so MPRIS can be checked (`playerctl`, a media applet)
  without claiming single-instance ownership. The tray stays off unless a kept dir turned it on.
- **Events:** `--events` prints one line per event, `seq=<n> <domain>.<event> <json>`; the final
  `status:` block prints the snapshot summary (app dir, state, track, position, output, volume,
  Direct/bit-perfect verdict, audio path, source, library and last notice). `state` is `ended`
  when the queue finished, `playing` while it still plays and `stopped` after an interrupt or
  `--duration`. The CLI uses the attach protocol, so the first printed `seq` can be greater than
  1: events older than the attach snapshot are already folded into that final status.
  `--events` is pipe-friendly: a closed stdout (`… | head`) ends the trace, and the run still
  shuts down cleanly with exit 0.
- **Shutdown:** one SIGINT/SIGTERM listener is installed at the top of `main`, before the app dir
  and the engine exist. An interrupt sends `Engine::Shutdown`, waits for `ShutdownComplete` and
  exits 0. `--duration <secs>` does the same after N seconds **from playback start** (not from
  process start); `--scan-timeout <secs>` (default 600) bounds only the initial scan. Without
  `--duration`, the run lasts until the queue ends; `--repeat one|all` without `--duration`
  therefore runs until Ctrl-C/SIGTERM.
- **End of queue:** the engine has no explicit "queue ended" event. The CLI treats
  `PlaybackState { playing: false }` with `QueueChanged { can_next: false }` as a candidate and
  confirms it after 300 ms without a new `CurrentChanged`; a pause or a repeat restart cancels the
  candidate. `--repeat one` restarts the current track and `--repeat all` keeps `can_next` true,
  so both continue until the shutdown conditions above.
- **Failures:** an `Error` notice aborts the run only once the CLI has started selecting the
  output or playing; during the scan `ScanFinished` is authoritative (an empty scan is exit 3,
  "nothing playable"). Output switch failures arrive as a notice before the engine saves settings,
  so the CLI uses the event kind and the saved device, never the notice text, to fail. `--direct`
  additionally waits for a `DirectStatus { direct_active: true }` and exits 1 when the card did
  not open.
- **Exit codes:** `0` success, `1` engine/scan/output/playback error, `2` invalid command line,
  `3` nothing playable.

Typical runs:

```bash
# play a folder gaplessly, printing every event; Ctrl-C stops it
cargo run -p azurose-cli -- play --events ~/Music/Album

# use a specific shared output and stop after 20 s
cargo run -p azurose-cli -- play --device pipewire/alsa_output.usb-DAC --duration 20 ~/Music/Album

# start at track 3, seek 30 s, crossfade 4 s, ReplayGain album mode
cargo run -p azurose-cli -- play --start 3 --seek 30 --crossfade 4 --replaygain album ~/Music/Album

# scripted CI-style smoke run (no hardware)
cargo run -p azurose-cli -- play --backend silent --duration 3 --events ./fixtures/album
```

#### Direct ALSA bit-perfect check (hardware, not CI)

The owner runs this on the USB DAC; it is not part of CI (CI has no audio device).
`--direct` accepts `hw:N,M` and normalises it to the engine's `alsa/hw:N,M`, or you can paste an
`alsa/hw:...` id from `devices`.

1. List outputs and note the Direct-capable USB card:

   ```bash
   cargo run -p azurose-cli -- devices
   # direct-capable outputs (bit-perfect):
   #   alsa/hw:CARD=Pro,DEV=0   TP35 Pro, USB Audio
   ```

2. Play a 44.1 kHz / 16-bit FLAC with the card opened exclusively, printing events. Either paste
   the id from step 1 (`alsa/hw:CARD=Pro,DEV=0`) or use `--direct hw:N,0`, where `N` is the ALSA
   card number from `cat /proc/asound/cards`:

   ```bash
   cargo run -p azurose-cli -- play --direct alsa/hw:CARD=Pro,DEV=0 --events /music/flac-44-16/album
   ```

3. While it plays, read the card's actual hardware parameters (`N` from step 2):

   ```bash
   cat /proc/asound/cardN/pcm0p/sub0/hw_params
   ```

   Compare `format`, `rate` and `channels` with the file: for the 44.1/16 file expect
   `format: S16_LE`, `rate: 44100`, `channels: 2`. Stop with Ctrl-C.

4. Repeat with a 96 kHz / 24-bit FLAC and expect `format: S24_3LE`, `rate: 96000`,
   `channels: 2`. A rate or format different from the file means something resampled or truncated
   the samples (usually the card does not support it, or another program holds it); the run is not
   bit-perfect then.

5. The final status must show the Direct path and the same formats on both sides:

   ```
   direct: yes
   bit-perfect: perfect (...)
   audio-path: in S24_3LE 96000 Hz/2 ch -> out S24_3LE 96000 Hz/2 ch
   ```

   If `direct: no` or `bit-perfect: not perfect`, check the `last-notice` line: a busy card, a
   non-USB output, or PipeWire holding the device all show up there. `--direct` intentionally
   fails with exit code 1 instead of silently falling back: script-friendly and easy to notice.

### Test conventions

- Tests never use the real data directory: core tests run inside
  `paths::with_test_app_dir` / scratch homes; app runs use `AZUROSE_APPDIR`.
- Tests that need real audio hardware are `#[ignore]`d.
- Network / libmpv video tests are `#[ignore]`d too and opt in by environment:
  `AZUROSE_TEST_NET=1` runs `music_video::finds_a_real_music_video_for_a_song` and
  `video_stream::resolves_a_real_music_video` (the latter writes the two stream URLs to
  `AZUROSE_TEST_VIDEO_OUT` when set); `AZUROSE_TEST_VIDEO=<file>` (a local video, or a text file
  with a video URL line and an audio URL line) runs
  `mpv_engine::renders_video_frames_into_the_slot_and_stops_cleanly`. Run them with
  `cargo test -p <crate> <name> -- --ignored --nocapture`.
- Tests that flip the global `motion::enabled()` flag must take `motion::tests::ENABLED_TEST_LOCK`
  (or use `with_enabled` / `EnabledGuard`), otherwise they race.
- Put unit tests next to the logic they cover (`#[cfg(test)] mod tests`).

---

## 3. CI and releases (`.github/workflows/`)

| Workflow | Trigger | What runs |
|---|---|---|
| `rust.yml` | push or PR to `main`, `dev` or `phase/**` (paths `**` minus `legacy/**` and `app/**`), or `workflow_dispatch` | test (`--locked`) and clippy `-D warnings` (default and `--no-default-features`) on the workspace crates; `azurose-core` with `--all-features` and `--no-default-features`; cross-target checks for Android, Windows and iOS |
| `flutter.yml` | push or PR to `main`, `dev` or `phase/**` touching `app/**`, `packages/**`, `crates/**`, `Cargo.*`, `rust-toolchain.toml`, `flutter_rust_bridge.yaml`, `tools/**` or the workflow itself; `workflow_dispatch` | `changes` (computes the frb-relevant diff), `structure` (§3.8 checks plus every checker self-test), `frb-codegen` (the stale-bindings check; only when `changes` says the mirrored crates, generated Dart, codegen config or `tools/ci/**` changed), `flutter` (`flutter analyze` + `flutter test` in `app/` and `packages/azurose_ui`), `linux-build` (`flutter build linux --release`, bundle artifact kept 7 days), `perf` (Xvfb PSS/CPU/startup against `tools/perf/budgets.json`, posted to the job summary) |
| `android.yml` | push or PR to `main`, `dev` or `phase/**` touching `app/**`, `packages/**`, `crates/**`, `Cargo.*`, `rust-toolchain.toml`, `flutter_rust_bridge.yaml`, `tools/android/**` or the workflow itself; `workflow_dispatch` | `rust-android` (cargo-ndk clippy/check of `azurose-bridge` for both ABIs), `plugin-tests` (`testDebugUnitTest` in `packages/azurose_platform/android`), `apk` (`flutter test`, then split-per-ABI APKs built unsigned and signed afterwards with `apksigner` — `workflow_dispatch` only, from the `ANDROID_*` secrets, which never enter the build; push/PR runs are debug-signed; the verify step asserts the `base*10+{0,1,2}` versionCodes with `aapt2` and, on signed builds, `base*10 > 22` plus the signer certificate SHA-256; artifact `azurose-release-apks`/`azurose-debug-apk` kept 14 days). No emulator job yet (documented TODO in the workflow; needs the WP6.5 integration tests) |
| `ios.yml` | push to `dev`, `phase/p9`, `p9/**` or `v*` tags, PR to `dev`/`phase/p9`, or `workflow_dispatch` (paths `app/**`, `packages/**`, `crates/**`, Cargo/rust-toolchain/frb config, `tools/ios/**`, the workflow) | `rust-ios` (pinned Rust toolchain + iOS device/simulator targets; clippy `aarch64-apple-ios`, check `aarch64-apple-ios-sim`, and asserts YTM stays default-off on iOS per D-24/WP10.3), `ipa` (Flutter 3.50.3 + CocoaPods, `flutter build ios --release --no-codesign`, packages and verifies `Payload/Runner.app` into `Azurose-<version>-ios-unsigned.ipa`, uploads it for 14 days; see `docs/IOS_SIDELOAD.md`) |
| `windows.yml` | push to `main`, `dev`, `phase/**`, `p8/**` or `v*` tags, PR to `main`/`dev`/`phase/**` (Windows-relevant `app/**`, `packages/**`, `crates/**`, `packaging/windows/**`, Windows perf files), or `workflow_dispatch` | single `windows-latest` job: MSVC `cargo clippy -- -D warnings` & `cargo test` across all 6 Windows crates (`azurose-core`, `azurose-audio-mpv`, `azurose-platform-windows`, `azurose-online`, `azurose-engine`, `azurose-bridge`), SHA-256-verified WebView2 SDK + `flutter build windows --release` (Cargokit `release-ffi`), SHA-256-verified GPL-3.0 `libmpv-2.dll` + V-09 licenses, `packaging/windows/package.ps1` (portable ZIP + unsigned Inno Setup installer + byte-verified LF/no-BOM `SHA256SUMS.txt`), `windows-measure.ps1` AST/safety/smoke check + `check_budgets.py --self-test`, uploads `azurose-windows-x64` & `azurose-windows-x64-dist` (14 days) |

`frb-codegen` moved from `rust.yml` to `flutter.yml` in WP4.7 because regenerating the bindings
needs the Flutter/Dart SDK, so it belongs with the Flutter jobs. `rust.yml` no longer runs it and
does not build or read `app/`; the generated Dart is checked by `flutter.yml`, whose `changes` job
restricts the codegen check to `crates/azurose-{bridge,engine,core}/**`, `app/lib/src/rust/**`,
`flutter_rust_bridge.yaml`, `Cargo.toml`, `Cargo.lock` and `tools/ci/**` (the types the bindings
mirror).

Since G1 the CI no longer builds, packages or releases the iced app, and no tag release job runs
yet (it comes back with the Flutter app at P7). The `linux-build` job of `flutter.yml` still
uploads the release bundle as `azurose-linux-bundle`; `packaging/linux/*` packages that bundle,
and a tag release job can be added at P7. In the tag `legacy-desktop-1.0.0` the workflow still
had them:

| Trigger (tag `legacy-desktop-1.0.0`) | What ran |
|---|---|
| push or PR to `main` | test, clippy, release build, `package.sh`, artifact `azurose-linux-x64` (14 days) |
| `workflow_dispatch` with `quick: true` | build and package only (for installing) |
| tag `vX.Y.Z` | the above, then the `release` job creates or refreshes the GitHub release **`Azurose X.Y.Z`** with the tarball |

- Release titles, tag messages and release-note headings are `Azurose X.Y.Z` — never append
  `(Linux)` or `(Linux x64)`.
- **Build-time key:** `AZUROSE_FANART_KEY` (the fanart.tv project key) is read with
  `option_env!` when `azurose-online` compiles. CI's release build sets it from the repository
  secret `FANART_KEY`; test and clippy steps run without it. Never commit it. Builds without it
  work; fanart.tv then needs a personal key in Settings.

---

## 4. Packaging (`packaging/linux/` & `packaging/windows/`)

### Windows (`packaging/windows/`, WP8.5)

| File | Does |
|---|---|
| `package.ps1` | stages the Flutter Windows release bundle, copies app-local Visual C++ Runtime DLLs (`vcruntime140.dll`, `vcruntime140_1.dll`, `msvcp140.dll`, …) from VS Build Tools, builds `dist/windows/azurose-<version>-windows-x64.zip`, invokes Inno Setup 6.3+ (`ISCC.exe`) for `azurose-<version>-windows-x64-setup.exe`, and emits LF no-BOM `SHA256SUMS.txt`. |
| `azurose.iss` | Inno Setup 6.3+ script (`x64compatible`, fixed `AppId`, `PrivilegesRequired=lowest` with optional admin override, `[InstallDelete]` pruning stale `data\flutter_assets` on upgrades, never deleting `%APPDATA%\Azurose`). |
| `LICENSES.txt` / `LICENSE-GPL-3.0.txt` | third-party redistribution notices covering Azurose (EUPL-1.2), pinned `shinchiro/mpv-winbuild-cmake` `libmpv-2.dll` (GPL-3.0, V-09), app-local VC++ Runtime DLLs, and `WebView2Loader.dll`. |
| `README.md` | SmartScreen ("More info → Run anyway") instructions for unsigned releases, SHA-256 verification, and local build steps. |

### Linux (`packaging/linux/`)

| Script | Does |
|---|---|
| `lib.sh` | shared helpers: version, architecture, bundle discovery (`BUNDLE_DIR`), staging, and the `SKIP_BUILD` / `DIST_DIR` / `FLUTTER` overrides. |
| `install.sh` | installs a release bundle in `~/.local/opt/azurose`, a launcher in `~/.local/bin`, `azurose.desktop` and the hicolor icons. It replaces the iced-era `Azurose` binary on upgrade. `install.sh uninstall` removes the app and keeps `~/.azurose`. |
| `package.sh` | packs the bundle, `install.sh`, desktop entry, icons and licenses into `dist/azurose-<version>-linux-<arch>.tar.gz`. |
| `package-deb.sh` | builds `dist/azurose_<version>_<arch>.deb` for Debian / Ubuntu / Mint (`ar` + `tar`, no `dpkg-deb` needed). |
| `package-rpm.sh` | builds `dist/azurose-<version>-1.<arch>.rpm` for Fedora / openSUSE / RHEL (uses `rpmbuild` + `azurose.spec` when available, else portable `rpm-builder.py`). |
| `package-arch.sh` / `PKGBUILD` / `PKGBUILD-bin` | builds `dist/azurose-<version>-1-<arch>.pkg.tar.zst` for Arch Linux (`bsdtar` + `zstd`) or builds/installs from source or the prebuilt tarball via `makepkg -si`. |
| `package-all.sh` | builds the bundle once and generates `.tar.gz`, `.deb`, `.rpm`, `.pkg.tar.zst`, and `dist/SHA256SUMS.txt`. |
| `install-from-ci.sh` | downloads the `azurose-linux-bundle` artifact of `flutter.yml` for the current commit and installs it. |
| `verify-packaging.sh` | packaging smoke test (see below). |

Every script accepts `SKIP_BUILD=1` (reuse `app/build/linux/*/release/bundle`), `BUNDLE_DIR=`
(package an existing bundle), `DIST_DIR=` (output directory) and `FLUTTER=` (Flutter executable).
A release build runs in the foreground with `packaging/linux/package-all.sh`; it needs Flutter
3.50.3, Rust 1.99.1 and the GTK 3 / `libmpv` / ALSA / PipeWire development packages from §1.

### Installed layout

The scripts install the Flutter bundle **unchanged**:

```
/usr/lib/azurose/azurose
/usr/lib/azurose/lib/{libapp.so,libflutter_linux_gtk.so,libazurose_bridge.so}
/usr/lib/azurose/data/{icudtl.dat,flutter_assets/…,fontconfig/azurose-fonts.conf}
/usr/bin/azurose -> ../lib/azurose/azurose
```

`main.cc` resolves `data/fontconfig/azurose-fonts.conf` from `/proc/self/exe` (the kernel follows
the `/usr/bin` symlink) and sets `FONTCONFIG_FILE` unless the user already did. The whole `data/`
tree must stay intact, not only that file: the Flutter engine reads `data/icudtl.dat` and
`data/flutter_assets/` (AOT snapshot, fonts, shaders). `cp -a` also preserves symlinks inside
`lib/`. Packages add the GTK 3 runtime dependency (`libgtk-3-0t64 | libgtk-3-0`, `gtk3`) next to
the existing libmpv, ALSA and PipeWire ones. The `azurose` package name, `azurose.desktop` file
name, MIME types and icon names are unchanged from 1.0.0, so an upgrade happens in place;
`StartupWMClass` now names the Flutter app id (`dev.okarin.azurose`, which `g_set_prgname` sets).

`packaging/linux/verify-packaging.sh` builds all four formats from a synthetic bundle in a
`mktemp` directory and checks the layout, the full `data/`/`lib/` tree, the `/usr/bin` symlink,
the desktop entry and icons, the GTK3 dependency per format, `SHA256SUMS.txt`, and a
`tar.gz` install/upgrade/uninstall in a scratch `HOME`. It needs no root, no Flutter SDK and
never touches `~/.azurose`; run it after changing any packaging file.

### Icons

Installed icons live in `packaging/linux/icons/hicolor/` and are committed. After changing
`hicolor/scalable/apps/azurose.svg`, regenerate the PNGs:

```bash
cd packaging/linux/icons
for n in 16 22 24 32 48 64 128 256 512; do
  rsvg-convert -w $n -h $n hicolor/scalable/apps/azurose.svg -o hicolor/${n}x${n}/apps/azurose.png
done
rsvg-convert -w 128 -h 128 azurose-bare.svg -o tray-pixmap.png
```

The tray asks for `azurose-symbolic` and falls back to the embedded `tray-pixmap.png`.
`azurose-bare.svg` / `azurose-dark.svg` are sources only.

The iOS icons in `app/ios/Runner/Assets.xcassets/AppIcon.appiconset/` come from the same SVG. iOS
rounds the corners itself and rejects transparency, so the background fills the whole square and the
PNGs have no alpha channel:

```bash
cd app/ios/Runner/Assets.xcassets/AppIcon.appiconset
svg=$(git rev-parse --show-toplevel)/packaging/linux/icons/hicolor/scalable/apps/azurose.svg
for f in Icon-App-*.png; do
  px=$(identify -format '%w' "$f")
  sed -e 's/viewBox="0 0 512 512"/viewBox="16 16 480 480"/' -e 's/ rx="120"//' "$svg" |
    rsvg-convert -w $px -h $px |
    magick png:- -background '#EAF1FF' -alpha remove -alpha off -strip "PNG24:$f"
done
```

---

## 5. Environment variables

| Variable | Effect |
|---|---|
| `AZUROSE_APPDIR=<dir>` | data folder (also a separate single instance) |
| `AZUROSE_PERF_LOG=<file>` | Flutter app: append one `first_frame <epoch_ns>` line when the album grid is first painted (`tools/perf/linux-measure.sh` reads it for the cold start) |
| `AZUROSE_SHOT=<dir>`, `AZUROSE_SHOT_STEPS=…` | Flutter screenshot mode (§6.1); requires `AZUROSE_APPDIR` and refuses `~/.azurose`; the iced app used the same names (§6.4) |
| `AZUROSE_SILENT_BACKEND=1` | Flutter app: use the engine's `SilentBackend` + `NullPlatform` (no audio device, MPRIS or tray). Scripted/headless runs set it by default |
| `AZUROSE_THEME=dark\|light\|material-dark\|material-light` | iced 1.0 only: force the color scheme (legacy screenshot harness) |
| `AZUROSE_RECAP=month\|year\|YYYY\|YYYY-MM` | force a recap overlay at startup |
| `AZUROSE_MPV_LOG=<file>` | mpv's verbose log (caution: contains signed `googlevideo.com` URLs during YTM playback — do not share publicly) |
| `AZUROSE_SCROLL_LOG=<file>` | one line per scroll-glide frame: `ms offset target` |
| `AZUROSE_MOTION_LOG=<file>` | motion frame log |
| `AZUROSE_DISCORD_CLIENT_ID` | override the Discord application id |
| `WGPU_BACKEND`, `WGPU_POWER_PREF`, `VK_DRIVER_FILES`, `VK_ICD_FILENAMES` | GPU selection; non-empty values override the GPU policy |
| `ICED_PRESENT_MODE` | iced 1.0 only: override the present mode (default AutoVsync) |
| `RUST_LOG` | tracing filter (default `info`) |
| `--no-single-instance` (flag) | skip the single-instance check |

---

## 6. Screenshot and golden harness

### 6.1 Flutter app: `AZUROSE_SHOT` (WP4.5)

The Flutter app captures its own window, replacing the iced `devshot.rs`. With
`AZUROSE_SHOT=<dir>` and `AZUROSE_SHOT_STEPS=step[@ms],…` it waits for the first library
snapshot, walks the steps, lets each settle (1 500 ms, or `@ms`), saves
`<dir>/<n>-<step>.png` from the root `RepaintBoundary` (`toImage`, no screen grab), and then
shuts down exactly like the window close button: `Engine::Shutdown` →
`ShutdownComplete` → session/listen files written → GTK app quits. An unknown step exits
non-zero before the bridge starts.

| Step | Action |
|---|---|
| `lib` | Library destination |
| `detail` | open the first album |
| `back` | back (Library when there is nothing to pop) |
| `play` | play the first album |
| `toggle` | play / pause (needs `--audio`; the silent backend has no pause event and logs a no-op warning) |
| `next` | next track |
| `search` | Search destination |
| `light` / `dark` | force the colour scheme |
| `pane` | supporting pane open on "Up next" (WP5.1) |
| `pane-lyrics` | supporting pane open on "Lyrics" (WP5.1) |
| `player` | full-player route (WP5.1) |
| `stats` | Stats destination (WP5.7) |
| `stats-recap` | last year's recap story (WP5.7) |

Window size is not a step: the Linux runner sizes the window once and has no resize channel.
It opens maximized, falling back to the monitor work area when no window manager honours the
hint ([`tools/shot/README.md`](../tools/shot/README.md) has the four launch-matrix cases).

**Run it headless, never on the owner's display.** Shot mode requires a scratch
`AZUROSE_APPDIR` and refuses one that resolves to `~/.azurose` (the app checks this before the
bridge starts; `run-headless.sh` checks again). `tools/shot/run-headless.sh` renders into a
private 1920×1080 display with gamescope's headless backend (real GPU), or `xvfb-run` with
llvmpipe when gamescope is missing. It clears `WAYLAND_DISPLAY`/`DISPLAY` and runs the child in
a private session: a D-Bus daemon with **no service activation** (no portals, gvfs or at-spi), a
private `XDG_RUNTIME_DIR` (0700, removed by the trap) and `AZUROSE_SILENT_BACKEND=1` by default
(no speaker output). The trap terminates the child's whole process group on EXIT/INT/TERM, so a
killed run leaves no gamescope, Xvfb, bus or temp directory behind. Pass `--audio` for a
deliberate real-audio test: it keeps the private bus/runtime but exports `PIPEWIRE_REMOTE` and
`PULSE_SERVER` pointing at the owner's real sockets, so audio deliberately goes to their server:

```bash
python3 tools/perf/gen_library.py --out /tmp/az-shot --albums 12 --tracks 3
AZUROSE_APPDIR=/tmp/az-shot AZUROSE_SHOT=/tmp/az-shot/shots \
AZUROSE_SHOT_STEPS="lib,detail,play" \
  tools/shot/run-headless.sh -- app/build/linux/x64/release/bundle/azurose

# A deliberate real-audio run (still on the private bus):
AZUROSE_APPDIR=/tmp/az-shot tools/shot/run-headless.sh --audio -- app/build/.../azurose
```

The mode is free when `AZUROSE_SHOT` is unset: `main.dart` reads the environment once and the
shot host (the only extra `RepaintBoundary` and listener) is never built. Do not use `grim` or
`ffmpeg -f x11grab` against the owner's desktop; the in-app capture needs no screen grab.

The CI `perf` job also runs `lib,detail,play` on the release bundle under Xvfb, asserts the
PNGs and `native-session.json` exist, and uploads the shots as `azurose-linux-shots` (7 days).
`tools/perf/linux-measure.sh --headless` uses the same display split and measures the app, not
the compositor; its cold start is the app's `first_frame` line (see §2 "Performance harness").

### 6.2 Golden tests (WP4.5)

Widget goldens run on Linux only (`@TestOn('linux')`), are tagged `golden`, and are committed
under `app/test/goldens/` and `packages/azurose_ui/test/goldens/`. They load the real Roboto
and Material Symbols subsets at device pixel ratio 1.0 with fake bridge data, so text and icons
are real and results do not depend on the machine. Non-Latin scripts use the system fonts
through fontconfig; the app ships [`app/linux/azurose-fonts.conf`](../app/linux/azurose-fonts.conf)
(installed to `data/fontconfig/`), which includes the system config and rejects non-scalable
(bitmap PCF) fonts, so fontconfig falls through to the installed outline Noto fonts for Thai,
Arabic, Devanagari, Ethiopic and Tibetan. Since WP5.17 it also ranks the Japanese-form CJK
families ahead of the Chinese-form faces for untagged CJK (the owner's library is mostly
Japanese), keeping the Latin families first, so Han and kana render Japanese forms. `main.cc`
sets `FONTCONFIG_FILE` to it before GTK or
Flutter initialise, unless the user already set that variable. The theme deliberately has no
family fallback list (it costs PSS even for a Latin-only library). Sizes: compact 400×800, medium
800×900, large 1440×900 and the primary desktop 1920×1080. (The former O-14 scheme-variant
evidence under `app/test/goldens/scheme_variants/` was removed after Tonal Spot was chosen.)

```bash
(cd app && flutter test --tags golden)

# After an intended UI change, regenerate and review the PNGs:
(cd app && flutter test --update-goldens --tags golden)
(cd packages/azurose_ui && flutter test --update-goldens --tags golden)
```

`flutter test` runs every test including the goldens. macOS/Windows developers can add
`--exclude-tags golden` while iterating; CI renders the committed images on Linux.

### 6.3 Launch matrix (runner window sizing)

The runner opens maximized and, with no window manager, uses the monitor work area so the
window still fills the screen. Re-run the four headless cases after touching
`app/linux/runner/`: bare Xvfb (no WM), Xvfb + openbox, `weston --backend=headless`, and
gamescope headless. `tools/shot/launch-matrix.sh --bundle <bundle>` runs all four in a fresh
`<out>/run-<timestamp>-<pid>` directory (it never deletes its output root), picks free X
displays, and fails a case on the wrong geometry or a missing maximize state. The commands and
checks live in [`tools/shot/README.md`](../tools/shot/README.md).

### 6.4 Legacy iced `AZUROSE_SHOT` (`devshot.rs`, frozen)

This applies only to a checkout of tag `legacy-desktop-1.0.0`. The file is frozen with the rest
of `legacy/`; do not edit it.

With `AZUROSE_SHOT=<dir>` and `AZUROSE_SHOT_STEPS=step,step@ms,…` the app walks through the
steps a few seconds after the window opens, saves the window's own picture as
`<dir>/<n>-<step>.png` after each, and exits. `step@ms` shoots `ms` after the change instead of
waiting for it to settle (default 2200 ms). Always run it against a copy of the data folder
(`AZUROSE_APPDIR`).

```bash
AZUROSE_APPDIR=/tmp/az-seed AZUROSE_SHOT=out AZUROSE_THEME=material-dark \
  AZUROSE_SHOT_STEPS="lib@2000,detail,eqpage,eqpreset,eqband,eqdown,eq" ./target/debug/azurose
```

| Area | Steps |
|---|---|
| Library & pages | `lib`, `tracks`, `artists`, `artist`, `detail`, `unnumbered`, `playlists`, `playlist`, `favorites`, `smart`, `smartpage`, `search`, `ytm`, `empty`, `close` |
| Playback | `play`, `toggle` (play / pause, e.g. a restored session), `next`, `fs` (full-screen), `lyrics`, `queue`, `pladd`, `mini` |
| YouTube Music (network) | `ytmplay` (streams a song that has an official music video), `ytmplay2` (two songs whose music videos have different shapes, for `next` in Video mode), `video` / `cover` (Fullscreen Cover \| Video switch), `fspanel` (hide / show the lyrics & queue panel in video mode), `seek<seconds>` (a seek-bar click at that position, e.g. `seek120`) — e.g. `ytmplay@8000,fs@5000,video@10000` |
| Sound & EQ | `eq` / `output` (toggle the sound popup), `eqpage`, `eqpreset` (EQ on + V-SHAPE), `eqband`, `eqdown` |
| Settings | `settings`, `general`, `settingslibrary`, `settingsonline`, `settingsshortcuts`, `settingsmid`, `settingsend`, `browsers` (opens Online + toggles the YouTube Music browser list) |
| Stats & recaps | `stats`, `statstracks`, `statsartists`, `statsyear`, `statspick`, `statspickyear`, `statspickback`, `recapmonth`, `recapyear`, `recapnext`, `recapclose` |
| Menus & dialogs | `sortmenu`, `addmenu`, `ctxalbum`, `ctxtrack`, `detailmenu`, `confirm`, `bgprompt`, `dismiss`, `shortcuts`, `create`, `like` |
| Editors | `tagalbum`, `tagtrack`, `fetchcover`, `picksecond`, `pickuse`, `pickquery`, `lyricsbatch` |
| Status | `toast`, `toastclose`, `direct` (fake direct status) |
| Input simulation | `wheel`, `wheelup`, `flick`, `hold`, `dragpress`, `dragdown`, `dragdrop`, `hovercard`, `hoverplay`, `hoverback`, `hoverlogo`, `unhover` |
| Window & theme | `narrow` (900×700, the minimum), `wide` (1440×880), `light`, `dark` |

#### Legacy headless / remote machine (iced)

- Run under Xvfb: `xvfb-run -a -s "-screen 0 1440x900x24"` and set **`WGPU_BACKEND=gl`**:
  Vulkan on a real iGPU usually can't present without DRI3, and there is no CPU renderer.
- Use a fresh `AZUROSE_APPDIR` copied from a seed each run: `native-settings.json` with
  `LibraryFolders`, `ScanOnStartup: true`, and tray / Discord off, plus a small tagged
  library (e.g. mp3s and a `cover.jpg` made with ffmpeg).
- Don't run two captures at once: they share the app dir and single instance.
- The debug build presents only 1–3 frames/s under Xvfb, so animations can't be judged and
  `step@ms` shots don't land mid-animation. For motion, build an optimized binary into a
  scratch target dir and record with `ffmpeg -f x11grab`:

  ```bash
  CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
  CARGO_PROFILE_RELEASE_OPT_LEVEL=2 CARGO_PROFILE_RELEASE_PANIC=unwind \
    cargo build --release -p azurose-app --target-dir /path/to/scratch
  ```

  x11grab of GL output can show stale regions; `AZUROSE_SHOT` pictures are the reliable check.
- The window has no MSAA, so canvas paths are jagged by design; anything that needs smooth
  curves rasterizes them itself (the PEQ graph).

---

## 7. Debugging tips

- Errors and panics: `~/.azurose/native-error.log` (or under `AZUROSE_APPDIR`).
- Damaged store: the loader keeps `<file>.corrupt` and restores `<file>.bak`. To reset a store,
  delete both the file and its `.bak`.
- Output problems: `AZUROSE_MPV_LOG`, the sound popup's direct status tooltip, and
  `wpctl status` for the bridge sink `azurose-direct-bridge`.
- "No usable GPU to draw on": check the driver, or try `WGPU_BACKEND=gl`.
