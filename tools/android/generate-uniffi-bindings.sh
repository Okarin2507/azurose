#!/usr/bin/env bash
# Regenerates the Kotlin uniffi bindings for `packages/azurose_platform/android` (WP6.2).
#
# The bindings must describe the *Android* build of `libazurose_bridge`, because the USB
# wrapper module only compiles for `target_os = "android"` (the `azurose-usb` dependency is
# gated the same way). So this script cross-builds the library with `cargo ndk`, then runs
# the host-side `uniffi-bindgen` binary (the optional `bindgen-cli` feature of
# `azurose-bridge`, never shipped in the app) over the arm64 `.so`'s embedded metadata.
#
# Requirements: `cargo-ndk`, an Android SDK/NDK (`ANDROID_HOME` or `ANDROID_NDK_HOME`).
# Run it whenever `crates/azurose-bridge/src/uniffi_api/` changes, and commit the result:
# the generated file under `packages/azurose_platform/android/src/main/kotlin/uniffi/` is
# what the plugin compiles against.
set -euo pipefail

cd "$(dirname "$0")/../.."

if ! command -v cargo-ndk >/dev/null 2>&1; then
  echo "error: cargo-ndk is not installed (cargo install cargo-ndk)" >&2
  exit 2
fi

# Pick an NDK: explicit ANDROID_NDK_HOME wins, else the newest under ANDROID_HOME/ndk.
if [[ -z "${ANDROID_NDK_HOME:-}" ]]; then
  if [[ -n "${ANDROID_HOME:-}" && -d "$ANDROID_HOME/ndk" ]]; then
    ANDROID_NDK_HOME="$(ls -d "$ANDROID_HOME"/ndk/*/ | sort -V | tail -n 1)"
    export ANDROID_NDK_HOME
  else
    echo "error: set ANDROID_NDK_HOME (or ANDROID_HOME with an ndk/ directory)" >&2
    exit 2
  fi
fi
export ANDROID_HOME="${ANDROID_HOME:-$(dirname "$(dirname "$ANDROID_NDK_HOME")")}"
export ANDROID_SDK_ROOT="${ANDROID_SDK_ROOT:-$ANDROID_HOME}"

OUT="$(mktemp -d "${TMPDIR:-/tmp}/azurose-uniffi-gen.XXXXXX")"
trap 'rm -rf "$OUT"' EXIT

echo "==> cargo ndk build (arm64-v8a; the metadata source)"
cargo ndk -t arm64-v8a -o "$OUT/android" build -p azurose-bridge --locked

echo "==> uniffi-bindgen generate (kotlin)"
cargo run --locked -p azurose-bridge --features bindgen-cli --bin uniffi-bindgen -- \
  generate \
  --library "$OUT/android/arm64-v8a/libazurose_bridge.so" \
  --language kotlin \
  --out-dir "$OUT/kt" \
  --no-format

DEST="packages/azurose_platform/android/src/main/kotlin/uniffi/azurose_bridge"
mkdir -p "$(dirname "$DEST")"
rm -rf "$DEST"
cp -R "$OUT/kt/uniffi/azurose_bridge" "$DEST"

echo "==> wrote $DEST/azurose_bridge.kt"
