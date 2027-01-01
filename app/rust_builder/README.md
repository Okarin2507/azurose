# rust_lib_azurose

The Flutter build hook for `crates/azurose-bridge`: a Flutter FFI plugin that builds the Rust
library with [Cargokit](https://github.com/irondash/cargokit) and bundles it with the app, so
`RustLib.init()` finds `libazurose_bridge.so` on Linux/Android, `azurose_bridge.dll` on Windows,
and the uniffi/frb symbols are linked into the iOS Runner binary (`libazurose_bridge.a`, static
library).

Linux (P4), Android (WP6.9), iOS (WP9.3) and Windows (WP8.1):

- `linux/` — Cargokit CMake glue; links the `cdylib` into the Linux bundle.
- `windows/` — Cargokit CMake glue; builds `azurose_bridge.dll` (`release-ffi`) and bundles it
  next to `azurose.exe`.
- `android/` — `android/build.gradle` applies the vendored Cargokit Gradle plugin.
- `ios/` — `rust_lib_azurose.podspec` runs `cargokit/build_pod.sh` (profile `release-ffi`,
  crate `../../../crates/azurose-bridge`) and `-force_load`s `libazurose_bridge.a` into the
  pod framework, keeping **both** frb (Dart) and uniffi (Swift) symbols in the single Runner
  binary (plan §3.1 principle 3). `Classes/RustLibAzurosePlugin.swift` is a marker class for
  Flutter's plugin loader; there is no method channel.

## Vendored Cargokit

`cargokit/` is vendored from the `flutter_rust_bridge` template (frb 2.13.0, Cargokit as shipped
with it), not fetched at build time: a network-less CI and a pinned toolchain need the build logic
in the repo. Cargokit is MIT licensed (`cargokit/LICENSE`).

Patches on top of upstream, all marked `Azurose patch` in the source:

1. **Toolchain pin.** `build_tool/lib/src/builder.dart` ignores `rust-toolchain.toml` and builds
   with `stable`. `_toolchain` pins `1.99.1` (the repo's toolchain) and honours
   `CARGOKIT_TOOLCHAIN` when it is set. See P1 report risk 5.
2. **Release profile.** A release build passes `--profile release-ffi` (plan D-11:
   `panic = "unwind"` across the FFI boundary) and looks the artifact up in
   `target/<triple>/release-ffi/`. `CARGOKIT_CARGO_PROFILE` selects the profile; unset or empty
   falls back to Cargokit's stock `--release`. `linux/CMakeLists.txt` sets it to `release-ffi`,
   `cargokit/cmake/cargokit.cmake` forwards it as an environment variable, `gradle/plugin.gradle`
   sets it for Android, and the iOS podspec prefixes it on `build_pod.sh`.
3. **Gradle glue (Android).** `cargokit/gradle/plugin.gradle` passes `CARGOKIT_CARGO_PROFILE` to
   the build tool the same way, parses only the major API level out of a minor-level
   `compileSdkVersion` (`android-37.2`), and does not add the upstream debug `android-x86`
   target to the build list: the app ships arm64-v8a and x86_64 only.
4. **Artifact naming (`azurose-bridge` → `azurose_bridge`).** Cargo names the artifact after the
   lib target with dashes replaced by underscores. `build_tool/lib/src/artifacts_provider.dart`
   (local builds) and `build_tool/lib/src/build_pod.dart` normalise the crate package name the
   same way, so Cargokit finds `libazurose_bridge.a` and lipos it to the name the iOS podspec
   expects. Without this patch it looks for `libazurose-bridge.a`/`.so` and fails.
5. **Absolute `manifest_dir` (Windows).** `cargokit/cmake/cargokit.cmake` accepts an absolute
   `manifest_dir` directly so `windows/CMakeLists.txt` can resolve `crates/azurose-bridge` from
   `${CMAKE_SOURCE_DIR}` instead of traversing `..` out of `.plugin_symlinks` junctions (where
   Win32 collapses `..` before reparse points).

These patches are small enough to reapply after a Cargokit upgrade; keep the `Azurose patch`
markers so they stay findable.
