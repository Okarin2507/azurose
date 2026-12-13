#!/usr/bin/env bash
# launch-matrix.sh - run the WP4.5 launch regression matrix, headless only.
#
# Four cases, all on a private display (never the owner's session):
#   a  bare Xvfb, no window manager
#   b  Xvfb + openbox (floating X WM)
#   c  weston --backend=headless (floating Wayland compositor)
#   d  gamescope --backend=headless (tiling/nested)
#
# For each case it checks: the app's window geometry, whether it is maximized (X cases), an
# AZUROSE_SHOT `lib` capture, exit code 0, native-session.json, and GTK/Flutter warnings. Each
# step holds the window open with `lib@6000` so the geometry can be read while it is up.
#
# Usage:
#   tools/shot/launch-matrix.sh --bundle app/build/linux/x64/release/bundle/azurose \
#     [--seed DIR] [--out DIR]
#
# The seed dir is generated with tools/perf/gen_library.py when missing. Exit 0 only when all
# four cases pass. Requires Xvfb, xdotool, openbox and weston; gamescope is skipped with a
# warning when missing.
set -euo pipefail

PROG=${0##*/}
BUNDLE=""
SEED=${TMPDIR:-/tmp}/az-launch-matrix-seed
OUT=${TMPDIR:-/tmp}/az-launch-matrix
STEPS="lib@6000"
FAILURES=0

usage() {
  sed -n '2,22p' "$0" | sed 's/^# \{0,1\}//'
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

for tool in Xvfb xdotool openbox weston; do
  command -v "$tool" >/dev/null 2>&1 || die "missing tool: $tool"
done

if [[ ! -f $SEED/library.json ]]; then
  python3 "$(dirname "$0")/../perf/gen_library.py" --out "$SEED" --albums 12 --tracks 3
fi
rm -rf "$OUT"
mkdir -p "$OUT"

PIDS=()
cleanup() {
  for pid in "${PIDS[@]:-}"; do
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
  done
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

# record_case NAME APPDIR LOGFILE -> checks exit, capture, session, warnings; prints a summary.
record_case() {
  local name=$1 appdir=$2 log=$3 exit_code=$4 png=$5 size=$6 maximized=$7
  local ok=1
  [[ $exit_code -eq 0 ]] || { echo "  FAIL exit code $exit_code"; ok=0; }
  if [[ ! -s $png ]]; then
    echo "  FAIL no non-empty capture"
    ok=0
  fi
  if [[ ! -f $appdir/native-session.json ]]; then
    echo "  FAIL native-session.json missing"
    ok=0
  fi
  if grep -Eq 'Azurose shot harness failed|Gtk-(WARNING|CRITICAL)|CRITICAL \*\*' "$log"; then
    echo "  WARN GTK/Flutter warnings (see $log):"
    grep -E 'Azurose shot harness failed|Gtk-(WARNING|CRITICAL)|CRITICAL \*\*' "$log" | head -5 | sed 's/^/    /'
  fi
  echo "  capture: $png ($(wc -c < "$png" 2>/dev/null || echo 0) bytes)"
  echo "  window:  $size${maximized:+ ($maximized)}"
  echo "  exit:    $exit_code; session: $([[ -f $appdir/native-session.json ]] && echo yes || echo no)"
  (( ok == 1 )) || FAILURES=$((FAILURES + 1))
}

echo "== a: bare Xvfb (no window manager)"
DISPLAY_A=":97"
Xvfb "$DISPLAY_A" -screen 0 1920x1080x24 -nolisten tcp > "$OUT/a.xvfb.log" 2>&1 &
PIDS+=($!)
wait_for_file "/tmp/.X11-unix/X97" 10 || die "Xvfb :97 did not start"
APPDIR_A=$OUT/a-app
cp -a "$SEED" "$APPDIR_A"
DISPLAY="$DISPLAY_A" GDK_BACKEND=x11 \
AZUROSE_APPDIR="$APPDIR_A" \
AZUROSE_SHOT="$APPDIR_A/shots" AZUROSE_SHOT_STEPS="$STEPS" \
  "$BUNDLE" > "$OUT/a.log" 2>&1 &
APP_PID=$!
WINDOW_A=$(wait_for_window "$DISPLAY_A" 20) || die "no window in case a"
GEOM_A=$(DISPLAY="$DISPLAY_A" xdotool getwindowgeometry --shell "$WINDOW_A")
SIZE_A=$(printf '%s\n' "$GEOM_A" | awk -F= '$1=="WIDTH"{w=$2} $1=="HEIGHT"{h=$2} END{print w"x"h}')
set +e
wait "$APP_PID"
EXIT_CODE=$?
set -e
record_case a "$APPDIR_A" "$OUT/a.log" "$EXIT_CODE" "$APPDIR_A/shots/1-lib.png" "$SIZE_A" ""

echo "== b: Xvfb + openbox"
DISPLAY_B=":96"
Xvfb "$DISPLAY_B" -screen 0 1920x1080x24 -nolisten tcp > "$OUT/b.xvfb.log" 2>&1 &
PIDS+=($!)
wait_for_file "/tmp/.X11-unix/X96" 10 || die "Xvfb :96 did not start"
DISPLAY="$DISPLAY_B" openbox > "$OUT/b.openbox.log" 2>&1 &
PIDS+=($!)
sleep 1
APPDIR_B=$OUT/b-app
cp -a "$SEED" "$APPDIR_B"
DISPLAY="$DISPLAY_B" GDK_BACKEND=x11 \
AZUROSE_APPDIR="$APPDIR_B" \
AZUROSE_SHOT="$APPDIR_B/shots" AZUROSE_SHOT_STEPS="$STEPS" \
  "$BUNDLE" > "$OUT/b.log" 2>&1 &
APP_PID=$!
WINDOW_B=$(wait_for_window "$DISPLAY_B" 20) || die "no window in case b"
GEOM_B=$(DISPLAY="$DISPLAY_B" xdotool getwindowgeometry --shell "$WINDOW_B")
SIZE_B=$(printf '%s\n' "$GEOM_B" | awk -F= '$1=="WIDTH"{w=$2} $1=="HEIGHT"{h=$2} END{print w"x"h}')
STATE_B=$(DISPLAY="$DISPLAY_B" xprop -id "$WINDOW_B" _NET_WM_STATE 2>/dev/null | sed 's/^_NET_WM_STATE[^=]*= //')
set +e
wait "$APP_PID"
EXIT_CODE=$?
set -e
record_case b "$APPDIR_B" "$OUT/b.log" "$EXIT_CODE" "$APPDIR_B/shots/1-lib.png" "$SIZE_B" "$STATE_B"

echo "== c: weston headless"
RUNTIME="$OUT/weston-runtime"
mkdir -p "$RUNTIME"
chmod 700 "$RUNTIME"
XDG_RUNTIME_DIR="$RUNTIME" weston --backend=headless --width=1920 --height=1080 \
  --socket=az-matrix > "$OUT/c.weston.log" 2>&1 &
PIDS+=($!)
wait_for_file "$RUNTIME/az-matrix" 10 || die "weston did not start"
APPDIR_C=$OUT/c-app
cp -a "$SEED" "$APPDIR_C"
set +e
XDG_RUNTIME_DIR="$RUNTIME" WAYLAND_DISPLAY=az-matrix GDK_BACKEND=wayland \
  AZUROSE_APPDIR="$APPDIR_C" \
  AZUROSE_SHOT="$APPDIR_C/shots" AZUROSE_SHOT_STEPS="$STEPS" \
  "$BUNDLE" > "$OUT/c.log" 2>&1
EXIT_CODE=$?
set -e
SIZE_C=$(sed -n 's/.*Azurose shot: window \([0-9]*x[0-9]*\) dp.*/\1/p' "$OUT/c.log" | head -n 1)
record_case c "$APPDIR_C" "$OUT/c.log" "$EXIT_CODE" "$APPDIR_C/shots/1-lib.png" "${SIZE_C:-unknown}" ""

echo "== d: gamescope headless"
APPDIR_D=$OUT/d-app
cp -a "$SEED" "$APPDIR_D"
set +e
AZUROSE_APPDIR="$APPDIR_D" \
AZUROSE_SHOT="$APPDIR_D/shots" AZUROSE_SHOT_STEPS="$STEPS" \
  "$(dirname "$0")/run-headless.sh" -- "$BUNDLE" > "$OUT/d.log" 2>&1
EXIT_CODE=$?
set -e
SIZE_D=$(sed -n 's/.*Azurose shot: window \([0-9]*x[0-9]*\) dp.*/\1/p' "$OUT/d.log" | head -n 1)
record_case d "$APPDIR_D" "$OUT/d.log" "$EXIT_CODE" "$APPDIR_D/shots/1-lib.png" "${SIZE_D:-unknown}" ""

echo
if (( FAILURES == 0 )); then
  echo "launch matrix: all four cases passed (artifacts in $OUT)"
  exit 0
fi
echo "launch matrix: $FAILURES case(s) failed (artifacts in $OUT)"
exit 1
