#!/usr/bin/env bash
# run-headless.sh - run a GUI command on a private 1920x1080 headless display.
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
# The app is expected to exit on its own (AZUROSE_SHOT does); the wrapper returns its exit code.
# AZUROSE_APPDIR, AZUROSE_SHOT, AZUROSE_SHOT_STEPS and AZUROSE_PERF_LOG pass through. The script
# refuses ~/.azurose (house rule 5) and never inherits the caller's WAYLAND_DISPLAY or DISPLAY,
# so nothing can appear on the owner's desktop.
#
# Defaults: the engine's silent backend (no audio device, no MPRIS/tray) and a private D-Bus
# session, so nothing registers on the owner's session bus or plays on their speakers. Pass
# `--audio` for a deliberate real-audio test (the private bus still keeps platform services off
# the owner's session).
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
BACKEND=auto
WIDTH=1920
HEIGHT=1080
AUDIO=0

usage() {
  sed -n '2,26p' "$0" | sed 's/^# \{0,1\}//'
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

# House rule 5: never run against the owner's real library.
APPDIR=${AZUROSE_APPDIR:-}
[[ -n $APPDIR ]] || die "AZUROSE_APPDIR must name a scratch app dir (never ~/.azurose)"
if command -v realpath >/dev/null 2>&1; then
  APPDIR_RESOLVED=$(realpath -m -- "$APPDIR")
  REAL_RESOLVED=$(realpath -m -- "${HOME:-}/.azurose")
else
  APPDIR_RESOLVED=$APPDIR
  REAL_RESOLVED=${HOME:-}/.azurose
fi
if [[ $APPDIR_RESOLVED == "$REAL_RESOLVED" \
   || $APPDIR_RESOLVED == "$REAL_RESOLVED"/* \
   || $REAL_RESOLVED == "$APPDIR_RESOLVED"/* ]]; then
  die "AZUROSE_APPDIR points at ~/.azurose; choose a scratch directory instead"
fi

# Forward the shot/perf variables explicitly; they are inherited, but naming them documents the
# contract and keeps an empty value empty.
for variable in AZUROSE_APPDIR AZUROSE_SHOT AZUROSE_SHOT_STEPS AZUROSE_PERF_LOG; do
  if [[ -n ${!variable:-} ]]; then
    export "$variable"
  fi
done

# Scripted runs default to the engine's SilentBackend + NullPlatform: no speaker output, no
# MPRIS player and no tray item. `--audio` is the explicit real-audio opt-in.
if (( AUDIO == 0 )); then
  export AZUROSE_SILENT_BACKEND=1
else
  unset AZUROSE_SILENT_BACKEND
fi

# A private session bus keeps MPRIS, the tray and portals away from the owner's session even if
# the silent backend is overridden.
command -v dbus-run-session >/dev/null 2>&1 \
  || die "dbus-run-session not found; install dbus (the private session bus is required)"

# Nothing may fall back to the owner's session display.
unset WAYLAND_DISPLAY
unset DISPLAY
export GDK_BACKEND=x11
# Headless has no accessibility bus and no desktop portal; these keep GTK from activating them
# on the private session bus (their stub processes otherwise log GTK warnings).
export NO_AT_BRIDGE=1
export GTK_A11Y=none
export GTK_USE_PORTAL=0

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
  # gamescope exits 0 even when the app fails, so capture the app's own status in a temp file.
  STATUS_FILE=$(mktemp "${TMPDIR:-/tmp}/azurose-shot-status.XXXXXX")
  gamescope_status=0
  set +e
  GC_STATUS_FILE=$STATUS_FILE \
    dbus-run-session -- \
    gamescope --backend headless -W "$WIDTH" -H "$HEIGHT" -- \
    env GDK_BACKEND=x11 bash -c \
    '"$@"; status=$?; printf "%s" "$status" > "$GC_STATUS_FILE"' _ "$@"
  gamescope_status=$?
  set -e
  status=""
  if [[ -s $STATUS_FILE ]]; then
    status=$(cat "$STATUS_FILE" 2>/dev/null || true)
  fi
  rm -f "$STATUS_FILE"
  if [[ ! $status =~ ^[0-9]+$ ]]; then
    if (( gamescope_status != 0 )); then
      status=$gamescope_status
    else
      printf '%s: error: gamescope exited 0 without running the command (no child status)\n' "$PROG" >&2
      status=1
    fi
  fi
  exit "$status"
fi

command -v xvfb-run >/dev/null 2>&1 \
  || die "xvfb-run not found; install xvfb or use --gamescope"
exec dbus-run-session -- xvfb-run -a -s "-screen 0 ${WIDTH}x${HEIGHT}x24" \
  env GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1 "$@"
