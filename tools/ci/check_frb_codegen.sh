#!/usr/bin/env bash
# Codegen freshness check (WP4.1): regenerate the flutter_rust_bridge bindings and fail when the
# committed output differs. CI runs this on ubuntu; a developer runs it before committing a change
# to `crates/azurose-bridge/src/api/**`.
#
# Requirements:
#   cargo install flutter_rust_bridge_codegen --version 2.13.0 --locked
#   a Dart/Flutter SDK on PATH (or FLUTTER_ROOT set); codegen shells out to `dart`
#
# Exits 2 when the toolchain is missing, 1 when the output is stale.
set -euo pipefail

cd "$(dirname "$0")/../.."

PIN="2.13.0"
CODEGEN="${FLUTTER_RUST_BRIDGE_CODEGEN:-flutter_rust_bridge_codegen}"
GENERATED_RUST="crates/azurose-bridge/src/frb_generated.rs"
GENERATED_DART="app/lib/src/rust"

if ! command -v "$CODEGEN" >/dev/null 2>&1; then
  echo "error: $CODEGEN is not installed." >&2
  echo "       cargo install flutter_rust_bridge_codegen --version $PIN --locked" >&2
  exit 2
fi

version="$("$CODEGEN" --version)"
if [[ "$version" != *" $PIN" ]]; then
  echo "error: $version is installed, but the bridge pins $PIN." >&2
  echo "       cargo install flutter_rust_bridge_codegen --version $PIN --locked --force" >&2
  exit 2
fi

if ! command -v dart >/dev/null 2>&1; then
  if [[ -n "${FLUTTER_ROOT:-}" && -x "$FLUTTER_ROOT/bin/dart" ]]; then
    export PATH="$FLUTTER_ROOT/bin:$PATH"
  else
    echo "error: no Dart SDK on PATH; codegen needs it for the Dart package and formatting." >&2
    echo "       Use the Flutter SDK from docs/DEVELOPMENT.md (FLUTTER_ROOT or PATH)." >&2
    exit 2
  fi
fi

"$CODEGEN" generate

status="$(git status --porcelain -- "$GENERATED_RUST" "$GENERATED_DART")"
if [[ -n "$status" ]]; then
  echo "error: generated frb bindings are stale; regenerate and commit:" >&2
  echo "$status" >&2
  echo >&2
  git diff --stat -- "$GENERATED_RUST" "$GENERATED_DART" >&2 || true
  echo >&2
  echo "Run: flutter_rust_bridge_codegen generate" >&2
  exit 1
fi

echo "frb bindings ($PIN) are up to date."
