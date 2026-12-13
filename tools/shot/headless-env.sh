#!/usr/bin/env bash
# headless-env.sh - sourceable private session for headless Azurose runs (WP4.5).
#
# Starts a D-Bus session daemon from a generated config with NO
# <standard_session_servicedirs/>: nothing can auto-activate xdg-desktop-portal, gvfs, at-spi
# or any other session service. Combined with a private XDG_RUNTIME_DIR (0700, removed by the
# caller's trap), scripted runs cannot reach the owner's Wayland/PipeWire or leave portal
# processes behind on a private bus.
#
# Usage:
#   source "$(dirname "$0")/headless-env.sh"
#   headless_env_start || die "private session failed"
#   ... run the app ...
#   headless_env_cleanup
#
# Call headless_env_cleanup from the caller's EXIT/INT/TERM trap. `HEADLESS_AUDIO=1` before
# start keeps the real audio backend; the default exports AZUROSE_SILENT_BACKEND=1 (the engine's
# SilentBackend + NullPlatform, so no speakers, MPRIS or tray). The private bus has no services,
# so even --audio cannot register a session MPRIS player.

HEADLESS_RUNTIME=""
HEADLESS_BUS_PID=""

headless_env_start() {
  if [[ -n ${HEADLESS_RUNTIME:-} ]]; then
    return 0
  fi
  command -v dbus-daemon >/dev/null 2>&1 || {
    printf '%s: error: dbus-daemon not found (install dbus)\n' "${0##*/}" >&2
    return 1
  }
  HEADLESS_RUNTIME=$(mktemp -d "${TMPDIR:-/tmp}/azurose-headless.XXXXXX") || return 1
  chmod 700 "$HEADLESS_RUNTIME" || {
    headless_env_cleanup
    return 1
  }
  local config="$HEADLESS_RUNTIME/bus.conf"
  cat > "$config" <<EOF
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:dir=$HEADLESS_RUNTIME</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
EOF
  dbus-daemon --config-file="$config" --print-address=1 --nofork \
    > "$HEADLESS_RUNTIME/bus.addr" 2> "$HEADLESS_RUNTIME/bus.log" &
  HEADLESS_BUS_PID=$!
  local deadline=$(( $(date +%s) + 10 ))
  while (( $(date +%s) < deadline )); do
    if [[ -s $HEADLESS_RUNTIME/bus.addr ]]; then
      break
    fi
    if ! kill -0 "$HEADLESS_BUS_PID" 2>/dev/null; then
      printf '%s: error: the private D-Bus daemon exited (see %s)\n' \
        "${0##*/}" "$HEADLESS_RUNTIME/bus.log" >&2
      headless_env_cleanup
      return 1
    fi
    sleep 0.05
  done
  if [[ ! -s $HEADLESS_RUNTIME/bus.addr ]]; then
    printf '%s: error: the private D-Bus daemon did not print an address\n' "${0##*/}" >&2
    headless_env_cleanup
    return 1
  fi
  export DBUS_SESSION_BUS_ADDRESS
  DBUS_SESSION_BUS_ADDRESS=$(head -n 1 "$HEADLESS_RUNTIME/bus.addr")
  export XDG_RUNTIME_DIR="$HEADLESS_RUNTIME"
  # No accessibility bus and no desktop portal on this private session.
  export NO_AT_BRIDGE=1
  export GTK_A11Y=none
  export GTK_USE_PORTAL=0
  if [[ ${HEADLESS_AUDIO:-0} == 1 ]]; then
    unset AZUROSE_SILENT_BACKEND
  else
    export AZUROSE_SILENT_BACKEND=1
  fi
  return 0
}

headless_env_cleanup() {
  if [[ -n ${HEADLESS_BUS_PID:-} ]] && kill -0 "$HEADLESS_BUS_PID" 2>/dev/null; then
    kill "$HEADLESS_BUS_PID" 2>/dev/null || true
    wait "$HEADLESS_BUS_PID" 2>/dev/null || true
  fi
  HEADLESS_BUS_PID=""
  if [[ -n ${HEADLESS_RUNTIME:-} ]]; then
    rm -rf "$HEADLESS_RUNTIME"
  fi
  HEADLESS_RUNTIME=""
}
