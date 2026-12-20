#!/usr/bin/env bash
# Installs a CI-built patched `libflutter_linux_gtk.so` (high-refresh-rate VSync)
# into a Flutter Linux release bundle, backing up the stock library so `--restore`
# reverts to stock 60 Hz in one command. Never touches the Flutter SDK cache.
set -euo pipefail

usage() {
  cat <<'EOF'
Usage:
  install-patched-engine.sh <path/to/libflutter_linux_gtk.so> [--bundle <dir>] [--sha256 <hex|SHA256SUMS>]
  install-patched-engine.sh --restore [--bundle <dir>]

Options:
  --bundle <dir>   Target Azurose bundle directory (default: ~/.local/opt/azurose-dev)
  --sha256 <arg>   Expected SHA-256 hex digest or path to a SHA256SUMS file
  --restore        Restore libflutter_linux_gtk.so.stock into libflutter_linux_gtk.so
EOF
}

BUNDLE="${HOME}/.local/opt/azurose-dev"
SHA_ARG=""
RESTORE=0
SRC=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --bundle)
      BUNDLE="$2"
      shift 2
      ;;
    --sha256)
      SHA_ARG="$2"
      shift 2
      ;;
    --restore)
      RESTORE=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    -*)
      echo "Unknown option: $1" >&2
      usage >&2
      exit 2
      ;;
    *)
      if [[ -n "$SRC" ]]; then
        echo "Unexpected extra argument: $1" >&2
        exit 2
      fi
      SRC="$1"
      shift
      ;;
  esac
done

TARGET="${BUNDLE}/lib/libflutter_linux_gtk.so"
BACKUP="${TARGET}.stock"

if [[ ! -d "${BUNDLE}/lib" ]]; then
  echo "Bundle lib directory not found: ${BUNDLE}/lib" >&2
  exit 1
fi

if [[ "$RESTORE" -eq 1 ]]; then
  if [[ ! -f "$BACKUP" ]]; then
    echo "No stock backup found at ${BACKUP}" >&2
    exit 1
  fi
  cp -a "$BACKUP" "${TARGET}.tmp"
  mv -f "${TARGET}.tmp" "$TARGET"
  echo "Restored stock engine: ${TARGET}"
  exit 0
fi

if [[ -z "$SRC" || ! -f "$SRC" ]]; then
  echo "Patched libflutter_linux_gtk.so not found: ${SRC:-<missing>}" >&2
  usage >&2
  exit 2
fi

if [[ -n "$SHA_ARG" ]]; then
  ACTUAL="$(sha256sum "$SRC" | awk '{print $1}')"
  if [[ -f "$SHA_ARG" ]]; then
    EXPECTED="$(awk '/libflutter_linux_gtk\.so/ {print $1; exit}' "$SHA_ARG")"
  else
    EXPECTED="$SHA_ARG"
  fi
  if [[ -z "$EXPECTED" || "$ACTUAL" != "$EXPECTED" ]]; then
    echo "SHA-256 mismatch!" >&2
    echo "  expected: ${EXPECTED:-<empty>}" >&2
    echo "  actual:   ${ACTUAL}" >&2
    exit 1
  fi
  echo "SHA-256 verified: ${ACTUAL}"
fi

# Verify the binary exports the standard FlView/FlEngine symbols before replacing.
if command -v nm >/dev/null 2>&1; then
  SYMBOLS="$(nm -D "$SRC")"
  for sym in fl_view_new fl_engine_new fl_dart_project_new; do
    if ! grep -qE " T ${sym}(@|$)" <<<"$SYMBOLS"; then
      echo "Sanity check failed: ${SRC} does not export ${sym}" >&2
      exit 1
    fi
  done
fi

if [[ -f "$TARGET" && ! -f "$BACKUP" ]]; then
  cp -a "$TARGET" "$BACKUP"
  echo "Backed up stock engine to ${BACKUP}"
fi

cp -a "$SRC" "${TARGET}.tmp"
chmod 0755 "${TARGET}.tmp"
mv -f "${TARGET}.tmp" "$TARGET"
echo "Installed high-refresh-rate engine into ${TARGET}"
echo "Tip: set AZUROSE_DISABLE_HIGH_HZ_VSYNC=1 to A/B test stock 60 Hz without reinstalling."
