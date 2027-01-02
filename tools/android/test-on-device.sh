#!/usr/bin/env bash
# test-on-device.sh - automated real-device Android test workflow for Azurose.
#
# Lifecycle (enforced with an EXIT trap so the device always returns to sleep):
#   1. Detect the connected adb device (auto-selects a single attached device,
#      or use --serial / $ANDROID_SERIAL) and download the matching-ABI APK
#      from GitHub Actions (android.yml, default) while the screen stays off.
#   2. Mute STREAM_MUSIC (volume 0) BEFORE waking or launching anything and
#      verify volume == 0.
#   3. Wake the screen, dismiss a non-secure keyguard, and keep the screen
#      awake over USB only for the duration of the run.
#   4. Install the APK (from CI or --apk PATH, or skip with --no-install).
#   5. Run the smoke test (cold start, process liveness, crash logcat check,
#      optional screenshot and --perf), or run a custom command after `--`.
#   6. On exit (success, failure, or interrupt): force-stop the app, keep
#      STREAM_MUSIC muted (unless --restore-volume), restore stay-on setting,
#      and put the screen back to sleep (KEYCODE_SLEEP).
#
# No device serials, personal paths, or secrets are stored in this script.
set -euo pipefail

PROG=${0##*/}
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$HERE/../.." && pwd)

MODE="ci" # ci | apk | no-install
RUN_ID=""
RELEASE=0
APK_PATH=""
PKG=""
SERIAL="${ANDROID_SERIAL:-}"
SMOKE_WAIT=5
SCREENSHOT="/tmp/azurose-android-smoke.png"
RUN_PERF=0
PERF_RUNS=3
RESTORE_VOLUME=0
KEEP_RUNNING=0
KEEP_AWAKE=0
NO_REINSTALL=0
SELF_TEST=0
CUSTOM_CMD=()

# Runtime cleanup state
ADB=()
TMP_DIR=""
DEVICE_TOUCHED=0
ORIG_STAY_ON=""
ORIG_MUSIC_VOL=""
STAY_ON_CHANGED=0
WOKE_DEVICE=0

usage() {
  cat <<'EOF'
Usage: test-on-device.sh [OPTIONS] [-- <custom-command...>]

Automated Android device workflow: mute -> wake -> install -> test -> sleep.

Install source (mutually exclusive; default is --from-ci):
  --from-ci            Download APK matching device ABI from GitHub Actions
                       (android.yml) for HEAD (or --run ID) and install it.
  --run ID             Use a specific GitHub Actions run ID (implies --from-ci).
  --release            Download azurose-release-apks instead of azurose-debug-apk
                       (default package becomes dev.okarin.azurose).
  --apk PATH           Install a local APK file instead of downloading from CI.
  --no-install         Skip install; test the already-installed package.

Device & test options:
  --pkg PACKAGE        Android package name (default: dev.okarin.azurose.dev,
                       or dev.okarin.azurose with --release).
  --serial SERIAL      adb device serial (default: $ANDROID_SERIAL or sole device).
  --smoke-wait SECS    Settle seconds after launch before crash/screenshot check (default: 5).
  --screenshot PATH    Save post-launch screenshot PNG (default: /tmp/azurose-android-smoke.png;
                       use 'none' to skip).
  --perf               Also run tools/perf/android-measure.sh after smoke test.
  --perf-runs N        Cold-start runs for --perf (default: 3).
  --restore-volume     Restore original STREAM_MUSIC volume on exit (default: stay muted).
  --no-reinstall       Never uninstall/reinstall a .dev debug package on signature mismatch.
  --keep-running       Do not force-stop the app on exit.
  --keep-awake         Do not put the screen to sleep on exit.
  --self-test          Run offline helper self-tests without touching any device.
  -h, --help           Show this help.

Custom command:
  Everything after `--` runs instead of the built-in smoke test, with
  ANDROID_SERIAL and AZUROSE_ANDROID_PKG exported while the phone is awake and muted.
EOF
}

log() {
  printf '[%s] %s\n' "$PROG" "$*" >&2
}

die() {
  printf '%s: error: %s\n' "$PROG" "$*" >&2
  exit 2
}

warn() {
  printf '%s: warning: %s\n' "$PROG" "$*" >&2
}

parse_music_volume() {
  # Parses either:
  #   `adb shell cmd audio get-stream-volume 3` -> `AudioManager.getStreamVolume(3) -> 2`
  #   `adb shell cmd media_session volume --stream 3 --get` -> `[V] volume is 2 in range [0..15]`
  awk '
    /getStreamVolume\([0-9]+\) -> [0-9]+/ {
      sub(/.*->[[:space:]]*/, "", $0)
      sub(/[^0-9].*/, "", $0)
      if ($0 ~ /^[0-9]+$/) { print $0; exit }
    }
    /volume is [0-9]+/ {
      for (i = 1; i <= NF; i++) {
        if ($i == "is" && (i + 1) <= NF && $(i + 1) ~ /^[0-9]+$/) {
          print $(i + 1)
          exit
        }
      }
    }
  '
}

select_apk_for_abi() {
  local dir=$1
  local abi=$2
  local match=""
  match=$(find "$dir" -maxdepth 2 -type f -name "*-${abi}-*.apk" | sort | head -n 1 || true)
  if [[ -n $match ]]; then
    printf '%s' "$match"
    return 0
  fi
  match=$(find "$dir" -maxdepth 2 -type f \( -name "app-debug.apk" -o -name "app-release.apk" -o -name "*universal*.apk" \) | sort | head -n 1 || true)
  if [[ -n $match ]]; then
    printf '%s' "$match"
    return 0
  fi
  match=$(find "$dir" -maxdepth 2 -type f -name "*.apk" | sort | head -n 1 || true)
  printf '%s' "$match"
}

is_debug_package() {
  [[ $1 == *.dev ]]
}

install_apk() {
  local out rc
  log "installing ${APK_PATH##*/} onto $SERIAL ..."
  set +e
  out=$("${ADB[@]}" install -r -t "$APK_PATH" 2>&1)
  rc=$?
  set -e
  printf '%s\n' "$out" >&2
  if (( rc == 0 )); then
    return 0
  fi
  if [[ $out == *"INSTALL_FAILED_UPDATE_INCOMPATIBLE"* ]] && (( NO_REINSTALL == 0 )) && is_debug_package "$PKG"; then
    warn "signature mismatch for debug package $PKG (expected across fresh CI runners); uninstalling and reinstalling"
    "${ADB[@]}" uninstall "$PKG" >/dev/null 2>&1 || true
    "${ADB[@]}" install -t "$APK_PATH"
    return 0
  fi
  die "adb install failed (exit $rc)"
}

run_self_test() {
  local v tmp a
  v=$(printf 'AudioManager.getStreamVolume(3) -> 5\n' | parse_music_volume)
  [[ $v == "5" ]] || die "self-test failed: expected volume 5 from cmd audio, got '$v'"
  v=$(printf '[V] will control stream=3 (STREAM_MUSIC)\n[V] volume is 7 in range [0..15]\n' | parse_music_volume)
  [[ $v == "7" ]] || die "self-test failed: expected volume 7, got '$v'"
  v=$(printf '[V] volume is 0 in range [0..15]\n' | parse_music_volume)
  [[ $v == "0" ]] || die "self-test failed: expected volume 0, got '$v'"
  is_debug_package "dev.okarin.azurose.dev" || die "self-test failed: .dev should be debug package"
  ! is_debug_package "dev.okarin.azurose" || die "self-test failed: release pkg must not be debug package"

  tmp=$(mktemp -d "${TMPDIR:-/tmp}/azurose-android-selftest.XXXXXX")
  trap 'rm -rf "$tmp"' RETURN
  touch "$tmp/app-arm64-v8a-debug.apk" "$tmp/app-x86_64-debug.apk" "$tmp/app-debug.apk"
  a=$(select_apk_for_abi "$tmp" "arm64-v8a")
  [[ $a == "$tmp/app-arm64-v8a-debug.apk" ]] || die "self-test failed: expected arm64-v8a apk, got '$a'"
  a=$(select_apk_for_abi "$tmp" "armeabi-v7a")
  [[ $a == "$tmp/app-debug.apk" ]] || die "self-test failed: expected universal fallback, got '$a'"

  log "self-test passed"
  exit 0
}

get_music_volume() {
  local out vol
  out=$("${ADB[@]}" shell cmd audio get-stream-volume 3 2>/dev/null | tr -d '\r' || true)
  vol=$(printf '%s\n' "$out" | parse_music_volume)
  if [[ $vol =~ ^[0-9]+$ ]]; then
    printf '%s' "$vol"
    return 0
  fi
  out=$("${ADB[@]}" shell cmd media_session volume --stream 3 --get 2>/dev/null | tr -d '\r' || true)
  printf '%s\n' "$out" | parse_music_volume
}

set_music_volume() {
  local vol=$1
  if ! "${ADB[@]}" shell cmd audio set-volume 3 "$vol" >/dev/null 2>&1; then
    "${ADB[@]}" shell cmd media_session volume --stream 3 --set "$vol" >/dev/null 2>&1 || true
  fi
}

ensure_muted() {
  # Prefer `cmd audio` (Android 14+/16+; works even when `cmd media_session` fails AppOps),
  # then fall back to `cmd media_session` for older Android releases.
  "${ADB[@]}" shell cmd audio set-volume 3 0 >/dev/null 2>&1 || true
  "${ADB[@]}" shell cmd audio adj-mute 3 >/dev/null 2>&1 || true
  local vol
  vol=$(get_music_volume)
  if [[ $vol != "0" ]]; then
    "${ADB[@]}" shell cmd media_session volume --stream 3 --set 0 >/dev/null 2>&1 || true
    vol=$(get_music_volume)
  fi
  [[ $vol == "0" ]] || die "failed to mute STREAM_MUSIC (current volume: '${vol:-unknown}')"
}

get_wakefulness() {
  "${ADB[@]}" shell dumpsys power 2>/dev/null | tr -d '\r' \
    | awk '/mWakefulness=/ { v = $0; sub(/.*mWakefulness=/, "", v); sub(/[[:space:]].*/, "", v); print v; exit }' || true
}

is_keyguard_showing() {
  local out
  out=$("${ADB[@]}" shell dumpsys window policy 2>/dev/null | tr -d '\r' || true)
  if printf '%s\n' "$out" | grep -Eq 'showing=true|mIsShowing=true|isStatusBarKeyguard=true'; then
    return 0
  fi
  return 1
}

wake_and_unlock() {
  ORIG_STAY_ON=$("${ADB[@]}" shell settings get global stay_on_while_plugged_in 2>/dev/null | tr -d '\r' || true)
  # 7 = AC | USB | wireless. A device connected through a powered hub or
  # charger can report AC (1) rather than USB (2) while still providing adb.
  "${ADB[@]}" shell settings put global stay_on_while_plugged_in 7 >/dev/null 2>&1 || true
  STAY_ON_CHANGED=1

  local state
  state=$(get_wakefulness)
  if [[ $state != "Awake" ]]; then
    log "waking device (was: ${state:-unknown})"
    "${ADB[@]}" shell input keyevent KEYCODE_WAKEUP >/dev/null 2>&1 || true
    WOKE_DEVICE=1
    sleep 1
  fi

  # Dismiss non-secure keyguard if showing.
  "${ADB[@]}" shell wm dismiss-keyguard >/dev/null 2>&1 || true
  sleep 1
  if is_keyguard_showing; then
    local size w h x y1 y2
    size=$("${ADB[@]}" shell wm size 2>/dev/null | tr -d '\r' | awk '/Physical size:/ { print $3; exit }' || true)
    w=${size%x*}
    h=${size#*x}
    if [[ $w =~ ^[0-9]+$ && $h =~ ^[0-9]+$ ]]; then
      x=$((w / 2))
      y1=$((h * 85 / 100))
      y2=$((h * 25 / 100))
      "${ADB[@]}" shell input touchscreen swipe "$x" "$y1" "$x" "$y2" 250 >/dev/null 2>&1 || true
      sleep 1
    fi
  fi

  state=$(get_wakefulness)
  [[ $state == "Awake" ]] || die "device did not wake up (mWakefulness=${state:-unknown})"
  if is_keyguard_showing; then
    die "device is still on lockscreen (PIN/pattern protected); unlock it or disable secure lock on the test device"
  fi
}

cleanup() {
  local rc=$?
  set +e
  if (( DEVICE_TOUCHED == 1 )) && (( ${#ADB[@]} > 0 )); then
    if (( KEEP_RUNNING == 0 )) && [[ -n $PKG ]]; then
      log "stopping $PKG"
      "${ADB[@]}" shell am force-stop "$PKG" >/dev/null 2>&1 || true
    fi

    if (( RESTORE_VOLUME == 1 )) && [[ $ORIG_MUSIC_VOL =~ ^[0-9]+$ ]]; then
      log "restoring STREAM_MUSIC volume to $ORIG_MUSIC_VOL"
      if (( ORIG_MUSIC_VOL > 0 )); then
        "${ADB[@]}" shell cmd audio adj-unmute 3 >/dev/null 2>&1 || true
      fi
      set_music_volume "$ORIG_MUSIC_VOL"
    else
      # Re-assert mute so background audio can never play unexpectedly.
      "${ADB[@]}" shell cmd audio set-volume 3 0 >/dev/null 2>&1 || true
      "${ADB[@]}" shell cmd audio adj-mute 3 >/dev/null 2>&1 || true
      "${ADB[@]}" shell cmd media_session volume --stream 3 --set 0 >/dev/null 2>&1 || true
    fi

    if (( STAY_ON_CHANGED == 1 )); then
      local restore_val="${ORIG_STAY_ON:-0}"
      [[ $restore_val =~ ^[0-9]+$ ]] || restore_val=0
      "${ADB[@]}" shell settings put global stay_on_while_plugged_in "$restore_val" >/dev/null 2>&1 || true
    fi

    if (( KEEP_AWAKE == 0 )); then
      log "putting device screen to sleep (KEYCODE_SLEEP)"
      "${ADB[@]}" shell input keyevent KEYCODE_SLEEP >/dev/null 2>&1 || true
      sleep 1
      local final_state
      final_state=$(get_wakefulness)
      log "device wakefulness is now: ${final_state:-unknown}"
    fi
  fi

  if [[ -n $TMP_DIR && -d $TMP_DIR ]]; then
    rm -rf "$TMP_DIR"
  fi
  exit "$rc"
}
trap cleanup EXIT

detect_serial() {
  command -v adb >/dev/null 2>&1 || die "adb not found in PATH"
  if [[ -n $SERIAL ]]; then
    ADB=(adb -s "$SERIAL")
    "${ADB[@]}" get-state >/dev/null 2>&1 || die "adb device '$SERIAL' is not reachable"
    return 0
  fi

  mapfile -t devices < <(adb devices | awk 'NR > 1 && $2 == "device" { print $1 }')
  if (( ${#devices[@]} == 0 )); then
    die "no Android device connected via adb (run 'adb devices' to check)"
  elif (( ${#devices[@]} > 1 )); then
    die "multiple adb devices connected (${devices[*]}); pass --serial SERIAL or set ANDROID_SERIAL"
  fi
  SERIAL="${devices[0]}"
  ADB=(adb -s "$SERIAL")
}

download_apk_from_ci() {
  command -v gh >/dev/null 2>&1 || die "gh CLI not found in PATH (needed for --from-ci)"
  local repo sha artifact run_id
  repo=$(git -C "$ROOT" remote get-url origin | sed -E 's#^(https://github\.com/|git@github\.com:)##; s#\.git$##')
  sha=$(git -C "$ROOT" rev-parse HEAD)
  artifact="azurose-debug-apk"
  if (( RELEASE == 1 )); then
    artifact="azurose-release-apks"
  fi

  run_id="$RUN_ID"
  if [[ -z $run_id ]]; then
    run_id=$(gh run list -R "$repo" --workflow android.yml --commit "$sha" --limit 20 \
      --json databaseId,status,conclusion \
      --jq '[.[] | select(.conclusion == "success")][0].databaseId // empty')
    if [[ -z $run_id ]]; then
      run_id=$(gh run list -R "$repo" --workflow android.yml --commit "$sha" --limit 20 \
        --json databaseId,status,conclusion \
        --jq '[.[] | select(.status != "completed")][0].databaseId // empty')
    fi
    if [[ -z $run_id ]]; then
      # Fall back to the latest successful android.yml run on the current branch if HEAD has no android run
      # (e.g. when a commit did not touch Android paths).
      local branch
      branch=$(git -C "$ROOT" rev-parse --abbrev-ref HEAD 2>/dev/null || true)
      if [[ -n $branch && $branch != "HEAD" ]]; then
        run_id=$(gh run list -R "$repo" --workflow android.yml --branch "$branch" --limit 20 \
          --json databaseId,conclusion \
          --jq '[.[] | select(.conclusion == "success")][0].databaseId // empty')
      fi
    fi
    [[ -n $run_id ]] || die "no android.yml CI run found for commit $sha (push first or pass --run ID / --apk PATH)"
  fi

  log "waiting for GitHub Actions android.yml run $run_id ..."
  gh run watch -R "$repo" "$run_id" --exit-status --interval 15 >/dev/null

  TMP_DIR=$(mktemp -d "${TMPDIR:-/tmp}/azurose-android-ci.XXXXXX")
  log "downloading artifact '$artifact' from run $run_id"
  gh run download -R "$repo" "$run_id" --name "$artifact" --dir "$TMP_DIR"

  local abi
  abi=$("${ADB[@]}" shell getprop ro.product.cpu.abi 2>/dev/null | tr -d '\r')
  APK_PATH=$(select_apk_for_abi "$TMP_DIR" "$abi")
  [[ -n $APK_PATH && -f $APK_PATH ]] || die "no APK found in downloaded artifact '$artifact' for ABI '$abi'"
  log "selected APK for $abi: ${APK_PATH##*/}"
}

resolve_package_name() {
  if [[ -n $PKG ]]; then
    return 0
  fi
  if [[ -n $APK_PATH ]]; then
    local aapt2=""
    if command -v aapt2 >/dev/null 2>&1; then
      aapt2=$(command -v aapt2)
    elif [[ -d "${ANDROID_HOME:-$HOME/Android/Sdk}/build-tools" ]]; then
      aapt2=$(find "${ANDROID_HOME:-$HOME/Android/Sdk}/build-tools" -maxdepth 2 -name aapt2 2>/dev/null | sort -V | tail -n 1 || true)
    fi
    if [[ -n $aapt2 ]]; then
      PKG=$("$aapt2" dump badging "$APK_PATH" 2>/dev/null | sed -n "s/^package: name='\([^']*\)'.*/\1/p" | head -n 1 || true)
    fi
  fi
  if [[ -z $PKG ]]; then
    if (( RELEASE == 1 )); then
      PKG="dev.okarin.azurose"
    else
      PKG="dev.okarin.azurose.dev"
    fi
  fi
}

run_smoke_test() {
  local resolved component start_out status total_ms pid logs crash_hits
  resolved=$("${ADB[@]}" shell cmd package resolve-activity --brief -c android.intent.category.LAUNCHER "$PKG" 2>/dev/null | tr -d '\r' || true)
  component=$(printf '%s\n' "$resolved" | awk '/\// { c = $NF } END { print c }')
  [[ -n $component ]] || die "could not resolve launcher activity for $PKG (is it installed?)"

  log "running smoke test on $PKG ($component)"
  "${ADB[@]}" shell am force-stop "$PKG" >/dev/null 2>&1 || true
  sleep 1
  "${ADB[@]}" logcat -c >/dev/null 2>&1 || true

  start_out=$("${ADB[@]}" shell am start -W -n "$component" 2>&1 | tr -d '\r' || true)
  status=$(printf '%s\n' "$start_out" | awk '/^Status:/ { print $2; exit }')
  total_ms=$(printf '%s\n' "$start_out" | awk '/^(TotalTime|WaitTime):/ { print $2; exit }')
  if [[ $status != "ok" ]]; then
    printf '%s\n' "$start_out" >&2
    die "failed to launch $component"
  fi
  log "launch ok (${total_ms:-?} ms); settling ${SMOKE_WAIT}s ..."
  sleep "$SMOKE_WAIT"

  pid=$("${ADB[@]}" shell pidof "$PKG" 2>/dev/null | tr -d '\r' | awk '{ print $1 }' || true)
  if [[ ! $pid =~ ^[0-9]+$ ]]; then
    log "process died after launch; recent logcat:"
    "${ADB[@]}" logcat -d -t 80 | grep -iE 'FATAL|AndroidRuntime|azurose|flutter|rust|panic|SIGSEGV|SIGABRT' >&2 || true
    die "$PKG is not running after ${SMOKE_WAIT}s"
  fi
  log "process alive (pid=$pid)"

  if [[ $SCREENSHOT != "none" ]]; then
    "${ADB[@]}" exec-out screencap -p > "$SCREENSHOT"
    log "saved screenshot: $SCREENSHOT"
  fi

  logs=$("${ADB[@]}" logcat -d 2>/dev/null | tr -d '\r' || true)
  crash_hits=$(printf '%s\n' "$logs" | awk -v pkg="$PKG" -v pid="$pid" '
    /FATAL EXCEPTION/ { prev_fatal = $0; fatal_ttl = 3; next }
    fatal_ttl > 0 {
      fatal_ttl--
      if (index($0, "Process: " pkg) > 0 || index($0, "PID: " pid) > 0) {
        print prev_fatal
        print $0
        fatal_ttl = 0
      }
      next
    }
    /Fatal signal/ && (index($0, "(" pkg ")") > 0 || index($0, "pid " pid) > 0) { print; next }
    /panicked at/ && (index($0, pkg) > 0 || index($0, "azurose") > 0 || index($0, " " pid " ") > 0) { print; next }
    /Azurose.*FATAL/ { print; next }
  ' || true)
  if [[ -n $crash_hits ]]; then
    printf '%s\n' "$crash_hits" >&2
    die "crash detected in logcat for $PKG"
  fi

  log "smoke test PASSED (no fatal crashes in logcat)"
}

# --- Parse arguments ---
while (( $# > 0 )); do
  case $1 in
    --from-ci)
      MODE="ci"
      shift
      ;;
    --run)
      (( $# >= 2 )) || die "--run requires a value"
      MODE="ci"
      RUN_ID=$2
      shift 2
      ;;
    --release)
      RELEASE=1
      shift
      ;;
    --apk)
      (( $# >= 2 )) || die "--apk requires a path"
      MODE="apk"
      APK_PATH=$2
      shift 2
      ;;
    --no-install)
      MODE="no-install"
      shift
      ;;
    --pkg)
      (( $# >= 2 )) || die "--pkg requires a value"
      PKG=$2
      shift 2
      ;;
    --serial)
      (( $# >= 2 )) || die "--serial requires a value"
      SERIAL=$2
      shift 2
      ;;
    --smoke-wait)
      (( $# >= 2 )) || die "--smoke-wait requires a value"
      SMOKE_WAIT=$2
      shift 2
      ;;
    --screenshot)
      (( $# >= 2 )) || die "--screenshot requires a value"
      SCREENSHOT=$2
      shift 2
      ;;
    --perf)
      RUN_PERF=1
      shift
      ;;
    --perf-runs)
      (( $# >= 2 )) || die "--perf-runs requires a value"
      PERF_RUNS=$2
      shift 2
      ;;
    --restore-volume)
      RESTORE_VOLUME=1
      shift
      ;;
    --no-reinstall)
      NO_REINSTALL=1
      shift
      ;;
    --keep-running)
      KEEP_RUNNING=1
      shift
      ;;
    --keep-awake)
      KEEP_AWAKE=1
      shift
      ;;
    --self-test)
      SELF_TEST=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    --)
      shift
      CUSTOM_CMD=("$@")
      break
      ;;
    *)
      die "unknown argument: $1 (try --help)"
      ;;
  esac
done

if (( SELF_TEST == 1 )); then
  run_self_test
fi

[[ $SMOKE_WAIT =~ ^[0-9]+$ ]] || die "--smoke-wait must be a non-negative integer"
[[ $PERF_RUNS =~ ^[0-9]+$ && $((10#$PERF_RUNS)) -gt 0 ]] || die "--perf-runs must be a positive integer"

if [[ $MODE == "apk" ]]; then
  [[ -f $APK_PATH ]] || die "--apk file not found: $APK_PATH"
fi

detect_serial

MODEL=$("${ADB[@]}" shell getprop ro.product.model 2>/dev/null | tr -d '\r' || true)
API=$("${ADB[@]}" shell getprop ro.build.version.sdk 2>/dev/null | tr -d '\r' || true)
ABI=$("${ADB[@]}" shell getprop ro.product.cpu.abi 2>/dev/null | tr -d '\r' || true)
log "device: $SERIAL (model=${MODEL:-?}, API ${API:-?}, ABI ${ABI:-?})"

# Step 1: Resolve/download APK while the phone stays asleep (CI watch may take minutes).
if [[ $MODE == "ci" ]]; then
  download_apk_from_ci
fi
resolve_package_name

# From here on, cleanup trap ensures the device is muted, stopped, and put back to sleep.
DEVICE_TOUCHED=1

# Step 2: Mute BEFORE waking or launching anything.
ORIG_MUSIC_VOL=$(get_music_volume)
log "muting STREAM_MUSIC (was: ${ORIG_MUSIC_VOL:-unknown})"
ensure_muted

# Step 3: Wake screen & dismiss lockscreen.
wake_and_unlock
# Re-verify mute after waking in case the system adjusted volume on wake.
ensure_muted
log "device awake and muted (STREAM_MUSIC=0)"

# Step 4: Install APK if requested.
if [[ $MODE != "no-install" ]]; then
  install_apk
fi

# Step 5: Run custom command or built-in smoke test (+ optional perf).
if (( ${#CUSTOM_CMD[@]} > 0 )); then
  log "running custom command: ${CUSTOM_CMD[*]}"
  ANDROID_SERIAL="$SERIAL" AZUROSE_ANDROID_PKG="$PKG" "${CUSTOM_CMD[@]}"
else
  run_smoke_test
  if (( RUN_PERF == 1 )); then
    perf_args=(--pkg "$PKG" --runs "$PERF_RUNS" --serial "$SERIAL")
    if [[ -n $APK_PATH && -f $APK_PATH ]]; then
      perf_args+=(--apk "$APK_PATH")
    fi
    "$ROOT/tools/perf/android-measure.sh" "${perf_args[@]}"
  fi
fi
