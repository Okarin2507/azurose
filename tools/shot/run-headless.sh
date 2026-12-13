#!/usr/bin/env bash
# run-headless.sh - run a GUI command on a private 1920x1080 headless session.
#
# The owner works on a tiling Wayland desktop. Launching the app there steals focus and shows
# windows, so screenshot and measurement runs use this wrapper instead:
#
#   gamescope --backend headless -W 1920 -H 1080 -- env GDK_BACKEND=x11 <app>
#
# gamescope renders with the real GPU (DRI) into a headless backend: the app runs at 1920x1080
# with no window on the owner's session. When gamescope is missing (CI runners), the script
# falls back to `xvfb-run` and the llvmpipe software renderer.
#
# The child runs in a private session (tools/shot/headless-env.sh): a D-Bus daemon with no
# service activation (no portals, gvfs or at-spi), a private XDG_RUNTIME_DIR (0700, removed by
# the trap) and the engine's silent backend + null platform by default. The child's whole
# process group is terminated on EXIT/INT/TERM, so a killed run leaves no game scope, Xvfb,
# D-Bus daemon or temp directory behind. `--audio` keeps the real audio backend (the private
# bus still has no services).
#
# AZUROSE_APPDIR, AZUROSE_SHOT, AZUROSE_SHOT_STEPS and AZUROSE_PERF_LOG pass through. When
# AZUROSE_APPDIR is set it is validated and must not be ~/.azurose (house rule 5); app and shot
# runs require it (shot mode itself refuses to start without it). The script never inherits the
# caller's WAYLAND_DISPLAY or DISPLAY, so nothing can appear on the owner's desktop.
#
# Usage:
#   tools/shot/run-headless.sh [--gamescope | --xvfb] [--width N --height N] [--audio]
#                              -- <command...>
#
# Examples:
#   AZUROSE_APPDIR=/tmp/az-shot AZUROSE_SHOT=/tmp/az-shot/shots \
#   AZUROSE_SHOT_STEPS=lib,detail,play \
#     tools/shot/run-headless.sh -- app/build/linux/x64/release/bundle/azurose
#
set -euo pipefail

PROG=${0##*/}
SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=headless-env.sh
source "$SCRIPT_DIR/headless-env.sh"

BACKEND=auto
WIDTH=1920
HEIGHT=1080
AUDIO=0
STATUS_FILE=""
CHILD_PID=""
FINISHED=0

usage() {
  sed -n '2,34p' "$0" | sed 's/^# \{0,1\}//'
}

die() {
  printf '%s: error: %s\n' "$PROG" "$*" >&2
  exit 2
}

while (( $# > 0 )); do
  case $1 in
    --gamescope)
      BACKEND=gamescope
      shift
      ;;
    --xvfb)
      BACKEND=xvfb
      shift
      ;;
    --backend)
      (( $# >= 2 )) || die "--backend requires a value"
      BACKEND=$2
      shift 2
      ;;
    --width)
      (( $# >= 2 )) || die "--width requires a value"
      WIDTH=$2
      shift 2
      ;;
    --height)
      (( $# >= 2 )) || die "--height requires a value"
      HEIGHT=$2
      shift 2
      ;;
    --audio)
      AUDIO=1
      shift
      ;;
    --)
      shift
      break
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    -*)
      die "unknown argument: $1 (try --help)"
      ;;
    *)
      break
      ;;
  esac
done

(( $# >= 1 )) || die "a command is required (try --help)"
[[ $BACKEND =~ ^(auto|gamescope|xvfb)$ ]] || die "--backend must be auto, gamescope or xvfb"
[[ $WIDTH =~ ^[0-9]+$ && $WIDTH -ge 320 ]] || die "--width must be a positive integer"
[[ $HEIGHT =~ ^[0-9]+$ && $HEIGHT -ge 240 ]] || die "--height must be a positive integer"
command -v setsid >/dev/null 2>&1 || die "setsid not found (util-linux)"

# House rule 5: when an app dir is given, never run against the owner's real library. A generic
# command (the trap test) may omit it; the app/shot guards refuse a missing one themselves.
APPDIR=${AZUROSE_APPDIR:-}
if [[ -n $APPDIR ]]; then
  if command -v realpath >/dev/null 2>&1; then
    APPDIR_RESOLVED=$(realpath -m -- "$APPDIR")
    REAL_RESOLVED=$(realpath -m -- "${HOME:-}/.azurose")
  else
    APPDIR_RESOLVED=$APPDIR
    REAL_RESOLVED=${HOME:-}/.azurose
  fi
  if [[ $APPDIR_RESOLVED == "/" \
     || $APPDIR_RESOLVED == "$REAL_RESOLVED" \
     || $APPDIR_RESOLVED == "$REAL_RESOLVED"/* \
     || $REAL_RESOLVED == "$APPDIR_RESOLVED"/* ]]; then
    die "AZUROSE_APPDIR points at / or ~/.azurose; choose a scratch directory instead"
  fi
fi

# Forward the shot/perf variables explicitly; they are inherited, but naming them documents the
# contract and keeps an empty value empty.
for variable in AZUROSE_APPDIR AZUROSE_SHOT AZUROSE_SHOT_STEPS AZUROSE_PERF_LOG; do
  if [[ -n ${!variable:-} ]]; then
    export "$variable"
  fi
done

# Nothing may fall back to the owner's session display.
unset WAYLAND_DISPLAY
unset DISPLAY
export GDK_BACKEND=x11

if [[ $BACKEND == auto ]]; then
  if command -v gamescope >/dev/null 2>&1; then
    BACKEND=gamescope
  else
    BACKEND=xvfb
  fi
fi

if [[ $BACKEND == gamescope ]]; then
  command -v gamescope >/dev/null 2>&1 \
    || die "gamescope not found; use --xvfb or install gamescope"
else
  command -v xvfb-run >/dev/null 2>&1 \
    || die "xvfb-run not found; install xvfb or use --gamescope"
fi

cleanup() {
  local status=$?
  if (( FINISHED == 1 )); then
    return
  fi
  FINISHED=1
  trap - EXIT INT TERM
  # Kill the whole process group even when its leader already exited: a command that
  # backgrounds a child and exits would otherwise leave that child running.
  if [[ -n $CHILD_PID ]]; then
    kill -TERM -- "-$CHILD_PID" 2>/dev/null || kill -TERM "$CHILD_PID" 2>/dev/null || true
    local waited=0
    while { kill -0 -- "-$CHILD_PID" 2>/dev/null || kill -0 "$CHILD_PID" 2>/dev/null; } \
      && (( waited < 50 )); do
      sleep 0.1
      waited=$((waited + 1))
    done
    kill -KILL -- "-$CHILD_PID" 2>/dev/null || true
    wait "$CHILD_PID" 2>/dev/null || true
  fi
  rm -f "$STATUS_FILE"
  headless_env_cleanup
  exit "$status"
}
# Install the traps before the private session exists, so a signal in between cannot leak it.
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

if (( AUDIO == 1 )); then
  HEADLESS_AUDIO=1
fi
headless_env_start || die "could not start the private session"

STATUS_FILE="$HEADLESS_RUNTIME/status"
if [[ $BACKEND == gamescope ]]; then
  # gamescope exits 0 even when the app fails, so capture the app's own status in a temp file.
  GC_STATUS_FILE=$STATUS_FILE \
    setsid -w gamescope --backend headless -W "$WIDTH" -H "$HEIGHT" -- \
    env GDK_BACKEND=x11 bash -c \
    "$HEADLESS_AUDIO_SNIPPET"'; "$@"; status=$?; printf "%s" "$status" > "$GC_STATUS_FILE"' _ "$@" &
  CHILD_PID=$!
  set +e
  wait "$CHILD_PID"
  child_status=$?
  set -e
  status=""
  if [[ -s $STATUS_FILE ]]; then
    status=$(cat "$STATUS_FILE" 2>/dev/null || true)
  fi
  rm -f "$STATUS_FILE"
  if [[ ! $status =~ ^[0-9]+$ ]]; then
    if (( child_status != 0 )); then
      status=$child_status
    else
      printf '%s: error: gamescope exited 0 without running the command (no child status)\n' "$PROG" >&2
      status=1
    fi
  fi
  exit "$status"
fi

setsid -w xvfb-run -a -s "-screen 0 ${WIDTH}x${HEIGHT}x24" \
  env GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1 bash -c "$HEADLESS_AUDIO_SNIPPET"'; exec "$@"' _ "$@" &
CHILD_PID=$!
set +e
wait "$CHILD_PID"
status=$?
set -e
exit "$status"
