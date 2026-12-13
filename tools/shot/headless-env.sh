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
  # Fixed short base under /tmp: TMPDIR may be long or contain spaces, and the D-Bus socket
  # path has a Unix-socket length limit. The prefix also lets the orphan check find these
  # buses; the directory is 0700 and removed by the caller's trap.
  HEADLESS_RUNTIME=$(mktemp -d /tmp/azurose-headless.XXXXXX) || return 1
  chmod 700 "$HEADLESS_RUNTIME" || {
    headless_env_cleanup
    return 1
  }
  local config="$HEADLESS_RUNTIME/bus.conf"
  local listen_path
  listen_path=$(printf '%s' "$HEADLESS_RUNTIME" | sed 's/&/\&amp;/g; s/</\&lt;/g; s/>/\&gt;/g; s/"/\&quot;/g')
  cat > "$config" <<EOF
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:dir=$listen_path</listen>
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
      printf '%s: error: the private D-Bus daemon exited\n' "${0##*/}" >&2
      if [[ -f $HEADLESS_RUNTIME/bus.log ]]; then
        sed 's/^/  /' "$HEADLESS_RUNTIME/bus.log" >&2
      fi
      headless_env_cleanup
      return 1
    fi
    sleep 0.05
  done
  if [[ ! -s $HEADLESS_RUNTIME/bus.addr ]]; then
    printf '%s: error: the private D-Bus daemon did not print an address\n' "${0##*/}" >&2
    if [[ -f $HEADLESS_RUNTIME/bus.log ]]; then
      sed 's/^/  /' "$HEADLESS_RUNTIME/bus.log" >&2
    fi
    headless_env_cleanup
    return 1
  fi
  export DBUS_SESSION_BUS_ADDRESS
  DBUS_SESSION_BUS_ADDRESS=$(head -n 1 "$HEADLESS_RUNTIME/bus.addr")
  # Keep the real runtime for the opt-in audio sockets, then switch the session to the private
  # one. In silent mode the audio variables stay unset, so nothing can reach the host's server.
  local real_runtime="${XDG_RUNTIME_DIR:-}"
  if [[ -z $real_runtime || ! -d $real_runtime ]]; then
    real_runtime="/run/user/$(id -u)"
  fi
  export XDG_RUNTIME_DIR="$HEADLESS_RUNTIME"
  # No accessibility bus and no desktop portal on this private session.
  export NO_AT_BRIDGE=1
  export GTK_A11Y=none
  export GTK_USE_PORTAL=0
  if [[ ${HEADLESS_AUDIO:-0} == 1 ]]; then
    # Deliberate real-audio run: point PipeWire and Pulse at the owner's sockets while the
    # session bus/runtime stay private. The app uses the real backend.
    # Exported under private names: only the app command maps them to PIPEWIRE_REMOTE /
    # PULSE_SERVER (headless_audio_env), so gamescope itself never joins the real server.
    export HEADLESS_PIPEWIRE_REMOTE="$real_runtime/pipewire-0"
    export HEADLESS_PULSE_SERVER="unix:$real_runtime/pulse/native"
    unset PIPEWIRE_REMOTE PULSE_SERVER AZUROSE_SILENT_BACKEND
  else
    unset PIPEWIRE_REMOTE PULSE_SERVER HEADLESS_PIPEWIRE_REMOTE HEADLESS_PULSE_SERVER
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

# Shell snippet for the app command only (inside gamescope / xvfb-run): maps the private
# audio names to the real PipeWire/Pulse variables when HEADLESS_AUDIO=1 set them.
HEADLESS_AUDIO_SNIPPET='if [ -n "${HEADLESS_PIPEWIRE_REMOTE:-}" ]; then export PIPEWIRE_REMOTE="$HEADLESS_PIPEWIRE_REMOTE" PULSE_SERVER="$HEADLESS_PULSE_SERVER"; fi'
