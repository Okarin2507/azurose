#!/usr/bin/env bash
# Installs a CI-built patched `libflutter_linux_gtk.so` (high-refresh-rate VSync)
# into a Flutter Linux release bundle, backing up the stock library so `--restore`
# reverts to stock 60 Hz in one command. Never touches the Flutter SDK cache.
set -euo pipefail

SCRIPT_DIR="$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ENGINE_ENV="${SCRIPT_DIR}/engine.env"

usage() {
  cat <<'EOF'
Usage:
  install-patched-engine.sh <path/to/libflutter_linux_gtk.so> [--bundle <dir>] [--sha256 <hex|SHA256SUMS>]
  install-patched-engine.sh --cached [--bundle <dir>]
  install-patched-engine.sh --from-ci [--bundle <dir>] [--repo <owner/repo>]
  install-patched-engine.sh --restore [--bundle <dir>]

Options:
  --bundle <dir>   Target Azurose bundle directory (default: ~/.local/opt/azurose-dev)
  --sha256 <arg>   Expected SHA-256 hex digest or path to a SHA256SUMS file
  --cached         Install the cached engine matching tools/linux-engine/engine.env
  --from-ci        Reuse cache if valid, else download the latest successful CI artifact via gh
  --repo <slug>    GitHub owner/repo for --from-ci (default: origin remote)
  --restore        Restore libflutter_linux_gtk.so.stock into libflutter_linux_gtk.so
EOF
}

BUNDLE="${HOME}/.local/opt/azurose-dev"
SHA_ARG=""
RESTORE=0
USE_CACHED=0
FROM_CI=0
REPO=""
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
    --cached)
      USE_CACHED=1
      shift
      ;;
    --from-ci)
      FROM_CI=1
      shift
      ;;
    --repo)
      REPO="$2"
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

load_engine_env() {
  if [[ ! -f "$ENGINE_ENV" ]]; then
    echo "engine.env not found at ${ENGINE_ENV}" >&2
    exit 1
  fi
  # shellcheck disable=SC1090
  source "$ENGINE_ENV"
  if [[ -z "${FLUTTER_VERSION:-}" || -z "${FLUTTER_ENGINE_SHA:-}" ]]; then
    echo "engine.env is missing FLUTTER_VERSION or FLUTTER_ENGINE_SHA" >&2
    exit 1
  fi
}

verify_sha256() {
  local file="$1"
  local arg="$2"
  local actual expected
  actual="$(sha256sum "$file" | awk '{print $1}')"
  if [[ -f "$arg" ]]; then
    expected="$(awk '/libflutter_linux_gtk\.so/ {print $1; exit}' "$arg")"
  else
    expected="$arg"
  fi
  if [[ -z "$expected" || "$actual" != "$expected" ]]; then
    echo "SHA-256 mismatch!" >&2
    echo "  expected: ${expected:-<empty>}" >&2
    echo "  actual:   ${actual}" >&2
    return 1
  fi
  echo "SHA-256 verified: ${actual}"
}

snapshot_hash() {
  local file="$1"
  command -v strings >/dev/null 2>&1 || return 0
  local matches count
  matches="$(strings "$file" 2>/dev/null | grep -E '^[0-9a-f]{32}$' || true)"
  count="$(printf '%s\n' "$matches" | grep -cE '^[0-9a-f]{32}$' || true)"
  if [[ "$count" -eq 1 ]]; then
    printf '%s\n' "$matches"
  fi
}

is_patched_engine() {
  grep -a -q 'AZUROSE_DISABLE_HIGH_HZ_VSYNC' "$1" 2>/dev/null
}

has_fontconfig() {
  if command -v readelf >/dev/null 2>&1; then
    readelf -d "$1" 2>/dev/null | grep -q 'libfontconfig\.so\.1' || return 1
  fi
  grep -a -q 'SkFontMgr_fontconfig' "$1" 2>/dev/null
}

cache_dir_for_pin() {
  echo "${XDG_CACHE_HOME:-${HOME}/.cache}/azurose/linux-engine/${FLUTTER_ENGINE_SHA}"
}

cache_is_valid() {
  local dir="$1"
  [[ -f "${dir}/libflutter_linux_gtk.so" && -f "${dir}/SHA256SUMS" ]] || return 1
  verify_sha256 "${dir}/libflutter_linux_gtk.so" "${dir}/SHA256SUMS" >/dev/null 2>&1 || return 1
  is_patched_engine "${dir}/libflutter_linux_gtk.so" || return 1
  has_fontconfig "${dir}/libflutter_linux_gtk.so" || return 1
}

resolve_repo() {
  if [[ -n "$REPO" ]]; then
    return 0
  fi
  local url=""
  url="$(git -C "$SCRIPT_DIR" remote get-url origin 2>/dev/null || true)"
  if [[ -n "$url" ]]; then
    REPO="$(printf '%s\n' "$url" | sed -E 's#^(https://github\.com/|git@github\.com:)##; s#\.git$##')"
  fi
  if [[ -z "$REPO" ]]; then
    echo "Could not determine GitHub repo; pass --repo <owner/repo>." >&2
    exit 1
  fi
}

download_to_cache() {
  local dir="$1"
  local artifact="azurose-linux-engine-x64-${FLUTTER_VERSION}"
  command -v gh >/dev/null 2>&1 || {
    echo "gh CLI is required for --from-ci" >&2
    return 1
  }
  resolve_repo
  local run_id
  run_id="$(gh run list -R "$REPO" --workflow linux-engine.yml --limit 20 \
    --json databaseId,conclusion \
    --jq '[.[] | select(.conclusion == "success")][0].databaseId // empty')"
  if [[ -z "$run_id" ]]; then
    echo "No successful linux-engine.yml run found in ${REPO}" >&2
    return 1
  fi
  local tmp
  tmp="$(mktemp -d "${TMPDIR:-/tmp}/azurose-engine.XXXXXX")"
  local rc=0
  echo "Downloading ${artifact} from run ${run_id} (${REPO}) ..."
  if ! gh run download -R "$REPO" "$run_id" --name "$artifact" --dir "$tmp"; then
    rm -rf "$tmp"
    return 1
  fi
  if [[ ! -f "${tmp}/libflutter_linux_gtk.so" || ! -f "${tmp}/SHA256SUMS" ]]; then
    echo "Downloaded artifact is missing libflutter_linux_gtk.so or SHA256SUMS" >&2
    rm -rf "$tmp"
    return 1
  fi
  if ! verify_sha256 "${tmp}/libflutter_linux_gtk.so" "${tmp}/SHA256SUMS"; then
    rm -rf "$tmp"
    return 1
  fi
  if ! is_patched_engine "${tmp}/libflutter_linux_gtk.so"; then
    echo "Downloaded engine does not contain the high-Hz VSync patch marker" >&2
    rm -rf "$tmp"
    return 1
  fi
  if ! has_fontconfig "${tmp}/libflutter_linux_gtk.so"; then
    echo "Downloaded engine was built without --enable-fontconfig (CJK/non-Latin text would render blank)" >&2
    rm -rf "$tmp"
    return 1
  fi
  mkdir -p "$dir"
  cp -a "${tmp}/libflutter_linux_gtk.so" "${dir}/libflutter_linux_gtk.so.tmp"
  chmod 0755 "${dir}/libflutter_linux_gtk.so.tmp"
  mv -f "${dir}/libflutter_linux_gtk.so.tmp" "${dir}/libflutter_linux_gtk.so"
  cp -a "${tmp}/SHA256SUMS" "${dir}/SHA256SUMS.tmp"
  mv -f "${dir}/SHA256SUMS.tmp" "${dir}/SHA256SUMS"
  if [[ -f "${tmp}/engine.env" ]]; then
    cp -a "${tmp}/engine.env" "${dir}/engine.env.tmp"
    mv -f "${dir}/engine.env.tmp" "${dir}/engine.env"
  fi
  rm -rf "$tmp"
  return "$rc"
}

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

if [[ "$USE_CACHED" -eq 1 || "$FROM_CI" -eq 1 ]]; then
  if [[ -n "$SRC" ]]; then
    echo "Do not pass a file path with --cached or --from-ci" >&2
    exit 2
  fi
  load_engine_env
  CACHE_DIR="$(cache_dir_for_pin)"
  if ! cache_is_valid "$CACHE_DIR"; then
    if [[ "$FROM_CI" -eq 1 ]]; then
      download_to_cache "$CACHE_DIR"
    else
      echo "No valid cached high-Hz engine for ${FLUTTER_VERSION} (${FLUTTER_ENGINE_SHA}) at ${CACHE_DIR}" >&2
      exit 3
    fi
  fi
  SRC="${CACHE_DIR}/libflutter_linux_gtk.so"
  SHA_ARG="${CACHE_DIR}/SHA256SUMS"
fi

if [[ -z "$SRC" || ! -f "$SRC" ]]; then
  echo "Patched libflutter_linux_gtk.so not found: ${SRC:-<missing>}" >&2
  usage >&2
  exit 2
fi

if [[ -n "$SHA_ARG" ]]; then
  verify_sha256 "$SRC" "$SHA_ARG"
fi

if ! has_fontconfig "$SRC"; then
  echo "Refusing to install ${SRC}: built without --enable-fontconfig (non-Latin/CJK scripts would render blank)." >&2
  exit 1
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

# Refuse to mix an engine built for a different Dart AOT snapshot hash.
if [[ -f "$TARGET" ]]; then
  TARGET_SNAP="$(snapshot_hash "$TARGET")"
  SRC_SNAP="$(snapshot_hash "$SRC")"
  if [[ -n "$TARGET_SNAP" && -n "$SRC_SNAP" && "$TARGET_SNAP" != "$SRC_SNAP" ]]; then
    echo "Dart snapshot hash mismatch (bundle=${TARGET_SNAP}, patched=${SRC_SNAP}); refusing to install." >&2
    exit 4
  fi
fi

# Skip redundant copy when the exact same patched engine is already installed.
if [[ -f "$TARGET" ]] && is_patched_engine "$TARGET"; then
  if [[ "$(sha256sum "$TARGET" | awk '{print $1}')" == "$(sha256sum "$SRC" | awk '{print $1}')" ]]; then
    echo "High-refresh-rate engine is already installed in ${TARGET}"
    exit 0
  fi
fi

# Back up the stock engine whenever the current target is unpatched (keeps .stock matched
# to the current bundle even after a fresh rebuild overwrote lib/).
if [[ -f "$TARGET" ]] && ! is_patched_engine "$TARGET"; then
  cp -a "$TARGET" "$BACKUP"
  echo "Backed up stock engine to ${BACKUP}"
fi

cp -a "$SRC" "${TARGET}.tmp"
chmod 0755 "${TARGET}.tmp"
mv -f "${TARGET}.tmp" "$TARGET"
echo "Installed high-refresh-rate engine into ${TARGET}"
echo "Tip: set AZUROSE_DISABLE_HIGH_HZ_VSYNC=1 to A/B test stock 60 Hz without reinstalling."
