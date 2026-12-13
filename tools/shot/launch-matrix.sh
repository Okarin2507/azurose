#!/usr/bin/env bash
# launch-matrix.sh - run the WP4.5 launch regression matrix, headless only.
#
# Four cases, all on a private display (never the owner's session):
#   a  bare Xvfb, no window manager
#   b  Xvfb + openbox (floating X WM)
#   c  weston --backend=headless (floating Wayland compositor)
#   d  gamescope --backend=headless (tiling/nested)
#
# For each case it checks the app's window geometry against the expected size, whether it is
# maximized (X cases), an AZUROSE_SHOT `lib` capture, exit code 0, native-session.json, and
# GTK/Flutter warnings. Each step holds the window open with `lib@6000` so the geometry can be
# read while it is up.
#
# Results go to a fresh <out>/run-<timestamp>-<pid> directory; the script never deletes its
# output root and refuses $HOME, ~/.azurose, /, and their parents as the output directory.
#
# Usage:
#   tools/shot/launch-matrix.sh --bundle app/build/linux/x64/release/bundle/azurose \
#     [--seed DIR] [--out DIR]
#
# The seed dir is generated with tools/perf/gen_library.py when missing. Exit 0 only when all
# four cases pass. Requires Xvfb, xdotool, xprop, openbox, weston and dbus-daemon.
set -euo pipefail

PROG=${0##*/}
SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=headless-env.sh
source "$SCRIPT_DIR/headless-env.sh"

BUNDLE=""
SEED=${TMPDIR:-/tmp}/az-launch-matrix-seed
OUT=${TMPDIR:-/tmp}/az-launch-matrix
STEPS="lib@6000"
FAILURES=0

usage() {
  sed -n '2,25p' "$0" | sed 's/^# \{0,1\}//'
}

die() {
  printf '%s: error: %s\n' "$PROG" "$*" >&2
  exit 2
}

while (( $# > 0 )); do
  case $1 in
    --bundle)
      (( $# >= 2 )) || die "--bundle requires a value"
      BUNDLE=$2
      shift 2
      ;;
    --seed)
      (( $# >= 2 )) || die "--seed requires a value"
      SEED=$2
      shift 2
      ;;
    --out)
      (( $# >= 2 )) || die "--out requires a value"
      OUT=$2
      shift 2
      ;;
    --help|-h)
      usage
      exit 0
      ;;
    *)
      die "unknown argument: $1 (try --help)"
      ;;
  esac
done

[[ -n $BUNDLE ]] || die "--bundle is required (try --help)"
[[ -x $BUNDLE ]] || die "bundle is not executable: $BUNDLE"

for tool in Xvfb xdotool xprop openbox weston dbus-daemon; do
  command -v "$tool" >/dev/null 2>&1 || die "missing tool: $tool"
done

resolve_path() {
  if command -v realpath >/dev/null 2>&1; then
    realpath -m -- "$1"
  else
    printf '%s\n' "$1"
  fi
}

HOME_DIR=${HOME:-}
HOME_REAL=$(resolve_path "${HOME_DIR:-/nonexistent}")
AZUROSE_REAL=$(resolve_path "${HOME_DIR:-/nonexistent}/.azurose")
OUT_REAL=$(resolve_path "$OUT")
SEED_REAL=$(resolve_path "$SEED")

# Never delete or write into the owner's data, home itself or the filesystem root. The script
# does not delete its output root at all; it only creates one fresh run subdirectory. A subdir
# of $HOME (for example ~/.cache/...) is allowed; ~/.azurose and anything inside it are not.
if [[ $OUT_REAL == "/" || $OUT_REAL == "$HOME_REAL" \
   || $OUT_REAL == "$AZUROSE_REAL" || $OUT_REAL == "$AZUROSE_REAL"/* ]]; then
  die "refusing --out $OUT_REAL: choose a scratch directory outside ~/.azurose"
fi
if [[ $HOME_REAL == "$OUT_REAL"/* || $AZUROSE_REAL == "$OUT_REAL"/* ]]; then
  die "refusing --out $OUT_REAL: it is a parent of $HOME_REAL or $AZUROSE_REAL"
fi
if [[ $SEED_REAL == "$AZUROSE_REAL" || $SEED_REAL == "$AZUROSE_REAL"/* ]]; then
  die "refusing --seed $SEED_REAL: never run the matrix against ~/.azurose"
fi

[[ -f $SEED/library.json ]] \
  || python3 "$(dirname "$0")/../perf/gen_library.py" --out "$SEED" --albums 12 --tracks 3
mkdir -p "$OUT_REAL"
STAMP=$(date +%Y%m%d-%H%M%S)
RUN_DIR="$OUT_REAL/run-$STAMP-$$"
mkdir "$RUN_DIR" || die "cannot create a fresh run directory under $OUT_REAL"
echo "artifacts: $RUN_DIR"

PIDS=()
XVFB_PID=""
XVFB_DISPLAY=""

# headless_env_start also sets these; keep them for the Xvfb/weston infrastructure started
# before the app.
export NO_AT_BRIDGE=1
export GTK_A11Y=none
export GTK_USE_PORTAL=0

cleanup() {
  if [[ -n $XVFB_PID ]] && kill -0 "$XVFB_PID" 2>/dev/null; then
    kill "$XVFB_PID" 2>/dev/null || true
    wait "$XVFB_PID" 2>/dev/null || true
  fi
  for pid in "${PIDS[@]:-}"; do
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
  done
  headless_env_cleanup
}
trap cleanup EXIT

wait_for_file() { # wait_for_file PATH SECONDS
  local path=$1 deadline=$(( $(date +%s) + $2 ))
  while (( $(date +%s) < deadline )); do
    [[ -e $path ]] && return 0
    sleep 0.05
  done
  return 1
}

start_xvfb() {
  local n="" candidate deadline
  for candidate in $(seq 90 140); do
    if [[ ! -e /tmp/.X${candidate}-lock && ! -e /tmp/.X11-unix/X${candidate} ]]; then
      n=$candidate
      break
    fi
  done
  [[ -n $n ]] || return 1
  Xvfb ":$n" -screen 0 1920x1080x24 -nolisten tcp > "$RUN_DIR/xvfb-$n.log" 2>&1 &
  XVFB_PID=$!
  deadline=$(( $(date +%s) + 10 ))
  while (( $(date +%s) < deadline )); do
    if [[ -e /tmp/.X11-unix/X$n ]] && kill -0 "$XVFB_PID" 2>/dev/null; then
      XVFB_DISPLAY=$n
      return 0
    fi
    if ! kill -0 "$XVFB_PID" 2>/dev/null; then
      XVFB_PID=""
      return 1
    fi
    sleep 0.05
  done
  kill "$XVFB_PID" 2>/dev/null || true
  XVFB_PID=""
  return 1
}

stop_xvfb() {
  if [[ -n $XVFB_PID ]] && kill -0 "$XVFB_PID" 2>/dev/null; then
    kill "$XVFB_PID" 2>/dev/null || true
    wait "$XVFB_PID" 2>/dev/null || true
  fi
  XVFB_PID=""
  XVFB_DISPLAY=""
}

wait_for_window() { # wait_for_window DISPLAY SECONDS; prints the window id
  local display=$1 deadline=$(( $(date +%s) + $2 )) window=""
  while (( $(date +%s) < deadline )); do
    window=$(DISPLAY="$display" xdotool search --onlyvisible --name '^Azurose$' 2>/dev/null | head -n 1 || true)
    if [[ -n $window ]]; then
      printf '%s\n' "$window"
      return 0
    fi
    sleep 0.1
  done
  return 1
}

# record_case NAME APPDIR LOG EXIT_CODE PNG SIZE WIDTH MIN_HEIGHT MAX_HEIGHT MAXIMIZED WM_STATE
# SIZE is WxH; MAXIMIZED is "yes" or "no-check"; MAX_HEIGHT may be "-". WM_STATE is the live
# _NET_WM_STATE captured before the app exited (empty when not applicable).
record_case() {
  local name=$1 appdir=$2 log=$3 exit_code=$4 png=$5 size=$6
  local expected_width=$7 min_height=$8 max_height=$9
  local maximized=${10} state=${11}
  local ok=1 width="" height=""
  if [[ $size =~ ^([0-9]+)x([0-9]+)$ ]]; then
    width=${BASH_REMATCH[1]}
    height=${BASH_REMATCH[2]}
  else
    echo "  FAIL no readable window size (got '$size')"
    ok=0
  fi
  if [[ $exit_code -ne 0 ]]; then
    echo "  FAIL exit code $exit_code"
    ok=0
  fi
  if [[ ! -s $png ]]; then
    echo "  FAIL no non-empty capture"
    ok=0
  fi
  if [[ ! -f $appdir/native-session.json ]]; then
    echo "  FAIL native-session.json missing"
    ok=0
  fi
  if [[ -n $width ]]; then
    if [[ $width -ne $expected_width ]]; then
      echo "  FAIL width $width, expected $expected_width"
      ok=0
    fi
    if [[ $height -lt $min_height ]]; then
      echo "  FAIL height $height, expected at least $min_height"
      ok=0
    fi
    if [[ $max_height != "-" && $height -gt $max_height ]]; then
      echo "  FAIL height $height, expected at most $max_height"
      ok=0
    fi
  fi
  if [[ $maximized == yes ]]; then
    if [[ $state != *"_NET_WM_STATE_MAXIMIZED_VERT"* \
       || $state != *"_NET_WM_STATE_MAXIMIZED_HORZ"* ]]; then
      echo "  FAIL window is not maximized (state: ${state:-empty})"
      ok=0
    fi
  fi
  # Only the app's own warnings. `atk_socket_embed` is a known headless artifact (Flutter's
  # embedder asks for an accessibility socket that bare Xvfb/weston do not provide); filter it
  # so real warnings stand out.
  local warning_pattern='^\(dev\.okarin\.azurose:.*(WARNING|CRITICAL)|Azurose shot harness failed|^\[ERROR:flutter'
  local warnings
  warnings=$(grep -E "$warning_pattern" "$log" 2>/dev/null | grep -v 'atk_socket_embed' || true)
  if [[ -n $warnings ]]; then
    echo "  WARN GTK/Flutter warnings (see $log):"
    printf '%s\n' "$warnings" | head -5 | sed 's/^/    /'
  fi
  echo "  capture: $png ($(wc -c < "$png" 2>/dev/null || echo 0) bytes)"
  echo "  window:  $size${state:+ (${state#*# })}"
  echo "  exit:    $exit_code; session: $([[ -f $appdir/native-session.json ]] && echo yes || echo no)"
  if (( ok == 1 )); then
    echo "  PASS $name"
  else
    FAILURES=$((FAILURES + 1))
    echo "  FAIL $name"
  fi
}

echo "== a: bare Xvfb (no window manager)"
headless_env_start || die "could not start the private headless session"
start_xvfb || die "could not start Xvfb"
APPDIR_A=$RUN_DIR/a-app
cp -a "$SEED" "$APPDIR_A"
DISPLAY=":$XVFB_DISPLAY" GDK_BACKEND=x11 \
AZUROSE_APPDIR="$APPDIR_A" \
AZUROSE_SHOT="$APPDIR_A/shots" AZUROSE_SHOT_STEPS="$STEPS" \
  timeout 120 "$BUNDLE" > "$RUN_DIR/a.log" 2>&1 &
APP_PID=$!
WINDOW_A=$(wait_for_window ":$XVFB_DISPLAY" 30) || die "no window in case a"
GEOM_A=$(DISPLAY=":$XVFB_DISPLAY" xdotool getwindowgeometry --shell "$WINDOW_A")
SIZE_A=$(printf '%s\n' "$GEOM_A" | awk -F= '$1=="WIDTH"{w=$2} $1=="HEIGHT"{h=$2} END{print w"x"h}')
set +e
wait "$APP_PID"
EXIT_A=$?
set -e
record_case a "$APPDIR_A" "$RUN_DIR/a.log" "$EXIT_A" "$APPDIR_A/shots/1-lib.png" "$SIZE_A" 1920 1080 1080 no-check ""
stop_xvfb
headless_env_cleanup

echo "== b: Xvfb + openbox"
headless_env_start || die "could not start the private headless session"
start_xvfb || die "could not start Xvfb"
DISPLAY=":$XVFB_DISPLAY" openbox > "$RUN_DIR/b.openbox.log" 2>&1 &
PIDS+=("$!")
sleep 1
APPDIR_B=$RUN_DIR/b-app
cp -a "$SEED" "$APPDIR_B"
DISPLAY=":$XVFB_DISPLAY" GDK_BACKEND=x11 \
AZUROSE_APPDIR="$APPDIR_B" \
AZUROSE_SHOT="$APPDIR_B/shots" AZUROSE_SHOT_STEPS="$STEPS" \
  timeout 120 "$BUNDLE" > "$RUN_DIR/b.log" 2>&1 &
APP_PID=$!
WINDOW_B=$(wait_for_window ":$XVFB_DISPLAY" 30) || die "no window in case b"
GEOM_B=$(DISPLAY=":$XVFB_DISPLAY" xdotool getwindowgeometry --shell "$WINDOW_B")
SIZE_B=$(printf '%s\n' "$GEOM_B" | awk -F= '$1=="WIDTH"{w=$2} $1=="HEIGHT"{h=$2} END{print w"x"h}')
STATE_B=$(DISPLAY=":$XVFB_DISPLAY" xprop -id "$WINDOW_B" _NET_WM_STATE 2>/dev/null || true)
set +e
wait "$APP_PID"
EXIT_B=$?
set -e
record_case b "$APPDIR_B" "$RUN_DIR/b.log" "$EXIT_B" "$APPDIR_B/shots/1-lib.png" "$SIZE_B" 1920 1000 - yes "$STATE_B"
stop_xvfb
headless_env_cleanup

echo "== c: weston headless"
headless_env_start || die "could not start the private headless session"
# The socket lives in the short private runtime dir, not under --out (Unix socket path limit).
weston --backend=headless --width=1920 --height=1080 \
  --socket=az-matrix > "$RUN_DIR/c.weston.log" 2>&1 &
WESTON_PID=$!
PIDS+=("$WESTON_PID")
wait_for_file "$XDG_RUNTIME_DIR/az-matrix" 10 || die "weston did not start"
APPDIR_C=$RUN_DIR/c-app
cp -a "$SEED" "$APPDIR_C"
set +e
WAYLAND_DISPLAY=az-matrix GDK_BACKEND=wayland \
  AZUROSE_APPDIR="$APPDIR_C" \
  AZUROSE_SHOT="$APPDIR_C/shots" AZUROSE_SHOT_STEPS="$STEPS" \
  timeout 120 "$BUNDLE" > "$RUN_DIR/c.log" 2>&1
EXIT_C=$?
set -e
SIZE_C=$(sed -n 's/.*Azurose shot: window \([0-9]*x[0-9]*\) dp.*/\1/p' "$RUN_DIR/c.log" | head -n 1)
record_case c "$APPDIR_C" "$RUN_DIR/c.log" "$EXIT_C" "$APPDIR_C/shots/1-lib.png" "${SIZE_C:-unknown}" 1920 1000 - no-check ""
kill "$WESTON_PID" 2>/dev/null || true
wait "$WESTON_PID" 2>/dev/null || true
headless_env_cleanup

echo "== d: gamescope headless"
APPDIR_D=$RUN_DIR/d-app
cp -a "$SEED" "$APPDIR_D"
set +e
AZUROSE_APPDIR="$APPDIR_D" \
AZUROSE_SHOT="$APPDIR_D/shots" AZUROSE_SHOT_STEPS="$STEPS" \
  timeout 120 "$(dirname "$0")/run-headless.sh" -- "$BUNDLE" > "$RUN_DIR/d.log" 2>&1
EXIT_D=$?
set -e
SIZE_D=$(sed -n 's/.*Azurose shot: window \([0-9]*x[0-9]*\) dp.*/\1/p' "$RUN_DIR/d.log" | head -n 1)
record_case d "$APPDIR_D" "$RUN_DIR/d.log" "$EXIT_D" "$APPDIR_D/shots/1-lib.png" "${SIZE_D:-unknown}" 1920 1080 1080 no-check ""

echo
if (( FAILURES == 0 )); then
  echo "launch matrix: all four cases passed (artifacts in $RUN_DIR)"
  exit 0
fi
echo "launch matrix: $FAILURES case(s) failed (artifacts in $RUN_DIR)"
exit 1
