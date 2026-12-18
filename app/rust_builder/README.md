# rust_lib_azurose

The Flutter build hook for `crates/azurose-bridge`: a Flutter FFI plugin that builds the Rust
`cdylib` with [Cargokit](https://github.com/irondash/cargokit) and bundles it next to the app
binary, so `RustLib.init()` finds `libazurose_bridge.so` in the release bundle.

Linux (P4) and Android (WP6.9). The Android half is `android/build.gradle`, which applies the
vendored Cargokit Gradle plugin; iOS arrives with P9.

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
   and `cargokit/cmake/cargokit.cmake` forwards it as an environment variable.
3. **Gradle glue (Android).** `cargokit/gradle/plugin.gradle` passes `CARGOKIT_CARGO_PROFILE` to
   the build tool the same way, parses only the major API level out of a minor-level
   `compileSdkVersion` (`android-37.2`), and does not add the upstream debug `android-x86`
   target to the build list: the app ships arm64-v8a and x86_64 only.

Both patches are small enough to reapply after a Cargokit upgrade; keep the `Azurose patch`
markers so they stay findable.
