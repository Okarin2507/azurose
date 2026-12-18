#!/usr/bin/env bash
# Regenerates the Swift uniffi bindings for `packages/azurose_platform/ios` (WP9.3).
#
# The uniffi (Kotlin/Swift) face of `azurose-bridge` is generated from the metadata embedded
# in a compiled `libazurose_bridge`. The only target-specific uniffi modules are the Android
# USB wrappers (`#[cfg(target_os = "android")]`), which iOS does not compile either, so the
# host build's metadata matches the iOS surface and this script works on Linux (no Mac/Xcode
# needed). It runs the host-side `uniffi-bindgen` binary (the optional `bindgen-cli` feature,
# never shipped in the app) over that library.
#
# Requirements: a host Rust toolchain pinned by rust-toolchain.toml and python3.
# Run it whenever `crates/azurose-bridge/src/uniffi_api/` changes, and commit the result:
# the generated files under `packages/azurose_platform/ios/Generated/` are what the Swift
# platform plugin compiles against (the `--check` mode verifies they are current).
#
# Usage:
#   tools/ios/generate-uniffi-bindings.sh [--out-dir DIR] [--check]
#
#   --out-dir DIR  Write the generated files to DIR (default:
#                  packages/azurose_platform/ios/Generated).
#   --check        Generate into a temp dir and compare with DIR without modifying it; exit 1
#                  when the committed bindings are missing or stale.
set -euo pipefail

cd "$(dirname "$0")/../.."

OUT_DIR="packages/azurose_platform/ios/Generated"
CHECK=0

usage() {
  cat <<'EOF'
Usage: tools/ios/generate-uniffi-bindings.sh [--out-dir DIR] [--check]

  --out-dir DIR  Write the generated files to DIR (default:
                 packages/azurose_platform/ios/Generated).
  --check        Generate into a temp dir and compare with DIR without modifying it; exit 1
                 when the committed bindings are missing or stale.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --out-dir)
      [[ $# -ge 2 ]] || { echo "error: --out-dir needs a directory" >&2; exit 2; }
      OUT_DIR="$2"
      shift 2
      ;;
    --out-dir=*)
      OUT_DIR="${1#--out-dir=}"
      shift
      ;;
    --check)
      CHECK=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "error: unknown argument: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if [[ -z "$OUT_DIR" ]]; then
  echo "error: --out-dir must not be empty" >&2
  exit 2
fi

OUT="$(mktemp -d "${TMPDIR:-/tmp}/azurose-uniffi-ios.XXXXXX")"
trap 'rm -rf "$OUT"' EXIT

echo "==> cargo build (host cdylib; the metadata source)"
cargo build --locked -p azurose-bridge

# Cargo may use a configured shared target directory (.cargo/config.toml), so read the
# target directory from cargo metadata rather than assuming ./target.
TARGET_DIR="$(cargo metadata --locked --no-deps --format-version 1 \
  | python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')"
case "$(uname -s)" in
  Darwin) LIB="$TARGET_DIR/debug/libazurose_bridge.dylib" ;;
  *) LIB="$TARGET_DIR/debug/libazurose_bridge.so" ;;
esac
if [[ ! -f "$LIB" ]]; then
  echo "error: expected the bridge cdylib at $LIB (is this a supported host OS?)" >&2
  exit 1
fi

echo "==> uniffi-bindgen generate (swift) from $LIB"
cargo run --locked -p azurose-bridge --features bindgen-cli --bin uniffi-bindgen -- \
  generate \
  --library "$LIB" \
  --language swift \
  --out-dir "$OUT/swift" \
  --no-format

# Swift bindgen emits these three files for the `azurose_bridge` namespace.
EXPECTED=(azurose_bridge.swift azurose_bridgeFFI.h azurose_bridgeFFI.modulemap)
for file in "${EXPECTED[@]}"; do
  if [[ ! -s "$OUT/swift/$file" ]]; then
    echo "error: uniffi-bindgen did not produce $file" >&2
    exit 1
  fi
done

if [[ "$CHECK" == 1 ]]; then
  if [[ ! -d "$OUT_DIR" ]]; then
    echo "error: $OUT_DIR does not exist; run tools/ios/generate-uniffi-bindings.sh first" >&2
    exit 1
  fi
  stale=0
  for file in "${EXPECTED[@]}"; do
    if [[ ! -f "$OUT_DIR/$file" ]] || ! cmp -s "$OUT/swift/$file" "$OUT_DIR/$file"; then
      echo "stale: $OUT_DIR/$file" >&2
      stale=1
    fi
  done
  if [[ "$stale" != 0 ]]; then
    echo "error: Swift uniffi bindings are stale; run tools/ios/generate-uniffi-bindings.sh and commit the result" >&2
    exit 1
  fi
  echo "==> Swift bindings are current ($OUT_DIR)"
  exit 0
fi

mkdir -p "$OUT_DIR"
for file in "${EXPECTED[@]}"; do
  cp "$OUT/swift/$file" "$OUT_DIR/$file"
done

echo "==> wrote $OUT_DIR/{azurose_bridge.swift,azurose_bridgeFFI.h,azurose_bridgeFFI.modulemap}"
