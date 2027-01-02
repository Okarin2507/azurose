#!/usr/bin/env bash
# android-measure.sh - measure an Android app's cold start and PSS memory.
#
# Method (docs/FLUTTER_MIGRATION_PLAN.md Appendix D):
#   - Cold start: `am force-stop`, then `am start -W -n <component>` and
#     parse TotalTime (falling back to WaitTime, which newer Android
#     versions print instead), repeated N times; report each run, the
#     median and the min. The field used is shown per run.
#   - Memory: 10 s after the last start, `dumpsys meminfo <pkg>` TOTAL PSS
#     (handles both the "TOTAL PSS:" summary line and the "TOTAL" table
#     row), reported in kB and MiB. If dumpsys returns no TOTAL PSS at all
#     (observed on Android 16: header only, for every process), fall back
#     in order to: (1) the main process's instantaneous PSS from
#     `dumpsys meminfo --oom` ("Total PSS by OOM adjustment"); then
#     (2) the avg PSS of the TOTAL line for the package's main process in
#     `dumpsys procstats --current <pkg>` (trying `--hours 1 <pkg>`, then
#     unfiltered `--current`, if that yields nothing usable), whose
#     parenthesis is PSS min-avg-max/USS min-avg-max/RSS min-avg-max,
#     e.g. `TOTAL: 100% (38MB-38MB-38MB/...)`; the Markdown table then
#     labels it "procstats avg PSS (sampled by Android, not
#     instantaneous)" because procstats averages samples Android
#     collected over time. Then (3) the Pss line of /proc/<pid>/smaps_rollup
#     read via `run-as`, which only works for debuggable builds. The
#     Markdown table labels the value by source instead of claiming it
#     came from `dumpsys meminfo <pkg>`.
#   - Screen state: wakes the device if it is dozing, temporarily holds
#     the screen on (stay_on_while_plugged_in=7 and a 600 s timeout) and
#     restores the original settings and sleep state on exit.
#   - APK size (optional, --apk): total size plus per-ABI native library
#     sizes from `unzip -l` (lib/<abi>/*.so).
#
# With --playing the memory sample is merely labelled "playing": start
# playback manually on the device and press Enter when ready; the script
# then waits the usual 10 s settle time before sampling. It never starts,
# pauses or controls playback itself.
#
# This script only force-stops and starts the app. It never installs,
# uninstalls or clears app data.
#
# Usage:
#   android-measure.sh --pkg PACKAGE [--activity ACTIVITY]
#                      [--runs N] [--apk path.apk] [--serial SERIAL]
#                      [--playing] [--self-test]
#
set -euo pipefail

PROG=${0##*/}
PKG=""
ACTIVITY=""
COMPONENT=""
RUNS=5
APK=""
SERIAL=""
PLAYING=0
SELF_TEST=0
SAMPLE_LABEL="idle"
TIMES=()
TIMES_FIELD=()
PSS_KB=""
PSS_SOURCE="dumpsys meminfo TOTAL PSS"
APK_SIZE_BYTES=""
declare -A ABI_BYTES=()
declare -A ABI_COUNTS=()
ABI_ORDER=()
APK_LIB_NOTE=""
ORIG_STAY_ON=""
ORIG_SCREEN_OFF_TIMEOUT=""
STAY_ON_CHANGED=0
SCREEN_TIMEOUT_CHANGED=0
WOKE_DEVICE=0

usage() {
  cat <<'EOF'
Usage: android-measure.sh --pkg PACKAGE [--activity ACTIVITY]
                            [--runs N (default 5)] [--apk path.apk]
                            [--serial SERIAL] [--playing] [--self-test] [--help]

  --pkg PACKAGE      Android package name (required).
  --activity ACT     Activity to start. Either ".MainActivity" (relative
                     to the package/applicationId), a full class name, or
                     a full "package/class" component. Note: if the
                     activity class lives in a different namespace than
                     the applicationId (e.g. a ".dev" applicationIdSuffix
                     build), ".MainActivity" expands to a class that does
                     not exist; pass the full class name instead. If
                     omitted, the launcher
                     activity is resolved with:
                       cmd package resolve-activity --brief \
                         -c android.intent.category.LAUNCHER <pkg>
  --runs N           Cold-start repetitions (default: 5).
  --apk path.apk     Also report APK size and per-ABI native lib sizes.
  --serial SERIAL    adb device serial (for multiple devices).
  --playing          Label the memory sample "playing": prompts, waits
                     for Enter (start playback manually first), then
                     waits 10 s before sampling.
  --self-test        Run offline parser self-tests without touching any device.
  --help             Show this help.

Output: per-run cold-start times on stdout as they happen, then a
Markdown table block ready to paste into baselines.md.
EOF
}

die() {
  printf '%s: error: %s\n' "$PROG" "$*" >&2
  exit 2
}

warn() {
  printf '%s: warning: %s\n' "$PROG" "$*" >&2
}

expand_component() {
  local act=$1
  if [[ $act == *"/"* ]]; then
    printf '%s' "$act"
  elif [[ $act == "."* ]]; then
    printf '%s/%s%s' "$PKG" "$PKG" "$act"
  elif [[ $act == *"."* ]]; then
    printf '%s/%s' "$PKG" "$act"
  else
    printf '%s/%s.%s' "$PKG" "$PKG" "$act"
  fi
}

median_of_times() {
  printf '%s\n' "${TIMES[@]}" |
    sort -n |
    awk '{ a[NR] = $1 } END {
      if (NR == 0) print 0
      else if (NR % 2 == 1) print a[(NR + 1) / 2]
      else print (a[NR / 2] + a[NR / 2 + 1]) / 2
    }'
}

min_of_times() {
  printf '%s\n' "${TIMES[@]}" | sort -n | awk 'NR == 1 { print $1; exit }'
}

mib_of() {
  local bytes_or_kb=$1
  local divisor=$2
  awk -v v="$bytes_or_kb" -v d="$divisor" 'BEGIN { printf "%.2f", v / d }'
}

# Print the avg PSS (in kB) from `dumpsys procstats` output on stdin, or
# nothing if there is no usable value. The memory parenthesis on a
# process's TOTAL line is PSS min-avg-max/USS min-avg-max/RSS
# min-avg-max (e.g. `TOTAL: 100% (38MB-38MB-38MB/...)`), so the avg PSS
# is the 2nd field of the 1st `/`-separated group. Only the TOTAL line
# of the package's main process is considered: a `* Prc <pkg> /` entry
# (per-package section) wins, else a `* <pkg> /` entry (the unfiltered
# summary at the top of `--current` output, or the "Process summary"
# section). Secondary processes (`<pkg>:...`) never match. A parsed
# value of 0 kB (seen for PSS/USS on some builds) counts as unusable.
parse_procstats() {
  awk -v pkg="$PKG" '
    function size_to_kb(token,    i, ch, num, unit, mult) {
      sub(/^[[:space:]]+/, "", token)
      sub(/[[:space:]]+$/, "", token)
      i = 1
      while (i <= length(token)) {
        ch = substr(token, i, 1)
        if (index("0123456789.", ch) > 0) i++
        else break
      }
      if (i == 1) return ""
      num = substr(token, 1, i - 1) + 0
      unit = toupper(substr(token, i))
      sub(/^[[:space:]]+/, "", unit)
      if (unit == "" || unit == "B") mult = 1 / 1024
      else if (unit == "KB" || unit == "K") mult = 1
      else if (unit == "MB" || unit == "M") mult = 1024
      else if (unit == "GB" || unit == "G") mult = 1024 * 1024
      else if (unit == "TB" || unit == "T") mult = 1024 * 1024 * 1024
      else return ""
      return int(num * mult + 0.5)
    }
    function avg_pss_kb(line,    inside, groups, parts, kb) {
      inside = ""
      if (index(line, "(") == 0) return ""
      inside = substr(line, index(line, "(") + 1)
      if (index(inside, ")") > 0) inside = substr(inside, 1, index(inside, ")") - 1)
      if (split(inside, groups, "/") < 1) return ""
      if (split(groups[1], parts, "-") < 2) return ""
      kb = size_to_kb(parts[2])
      return kb
    }
    {
      if (NF >= 3 && $1 == "*" && $2 == "Prc") {
        cur_kind = "prc"
        cur_name = $3
        next
      }
      if (NF >= 4 && $1 == "*" && $3 == "/") {
        cur_kind = "bullet"
        cur_name = $2
        next
      }
      if (NF >= 1 && $1 == "*") {
        cur_kind = ""
        cur_name = ""
        next
      }
      if ($0 ~ /^[[:space:]]*TOTAL:/ && cur_name == pkg) {
        kb = avg_pss_kb($0)
        if (kb != "" && kb + 0 > 0) {
          if (cur_kind == "prc" && prc_kb == "") prc_kb = kb
          else if (cur_kind == "bullet" && bullet_kb == "") bullet_kb = kb
        }
      }
    }
    END { print (prc_kb != "" ? prc_kb : bullet_kb) }
  '
}

# Parse the instantaneous PSS (kB) of the main process for $PKG from
# `dumpsys meminfo --oom` output on stdin ("Total PSS by OOM adjustment").
# The RSS table that precedes it and secondary processes ($PKG:name) are
# ignored.
parse_meminfo_oom() {
  local pkg=$1
  awk -v pkg="$pkg" '
    /^Total PSS by OOM adjustment:/ { in_pss = 1; next }
    in_pss {
      line = $0
      if (line ~ /^[[:space:]]*$/) next
      if (line !~ /^[[:space:]]/) { in_pss = 0; next }
      if (line !~ /^[[:space:]]*[0-9,]+K:[[:space:]]+/) next
      kb = line
      sub(/^[[:space:]]*/, "", kb)
      sub(/K:.*/, "", kb)
      gsub(/,/, "", kb)
      name = line
      sub(/^[[:space:]]*[0-9,]+K:[[:space:]]+/, "", name)
      sub(/[[:space:]].*/, "", name)
      if (name == pkg) { print kb; exit }
    }
  '
}

get_wakefulness() {
  "${ADB[@]}" shell dumpsys power 2>/dev/null | tr -d '\r' \
    | awk '/mWakefulness=/ { v = $0; sub(/.*mWakefulness=/, "", v); sub(/[[:space:]].*/, "", v); print v; exit }' || true
}

restore_measurement_state() {
  local rc=$?
  set +e
  if (( STAY_ON_CHANGED == 1 )); then
    if [[ $ORIG_STAY_ON =~ ^-?[0-9]+$ ]]; then
      "${ADB[@]}" shell settings put global stay_on_while_plugged_in "$ORIG_STAY_ON" >/dev/null 2>&1 || true
    else
      "${ADB[@]}" shell settings delete global stay_on_while_plugged_in >/dev/null 2>&1 || true
    fi
  fi
  if (( SCREEN_TIMEOUT_CHANGED == 1 )); then
    if [[ $ORIG_SCREEN_OFF_TIMEOUT =~ ^-?[0-9]+$ ]]; then
      "${ADB[@]}" shell settings put system screen_off_timeout "$ORIG_SCREEN_OFF_TIMEOUT" >/dev/null 2>&1 || true
    else
      "${ADB[@]}" shell settings delete system screen_off_timeout >/dev/null 2>&1 || true
    fi
  fi
  if (( WOKE_DEVICE == 1 )); then
    "${ADB[@]}" shell input keyevent KEYCODE_SLEEP >/dev/null 2>&1 || true
  fi
  exit "$rc"
}

ensure_device_ready_for_measurement() {
  local state
  state=$(get_wakefulness)
  if [[ -n $state && $state != Awake ]]; then
    warn "device wakefulness is '$state' (not Awake); waking and holding screen on for measurement"
    "${ADB[@]}" shell input keyevent KEYCODE_WAKEUP >/dev/null 2>&1 || true
    WOKE_DEVICE=1
    "${ADB[@]}" shell wm dismiss-keyguard >/dev/null 2>&1 || true
    sleep 1
    state=$(get_wakefulness)
    if [[ -n $state && $state != Awake ]]; then
      die "device is still '$state' after wakeup; unlock it (or disable secure lock) and retry"
    fi
  else
    warn "keeping screen awake for measurement (temporary stay_on/screen timeout; restored on exit)"
  fi

  ORIG_STAY_ON=$("${ADB[@]}" shell settings get global stay_on_while_plugged_in 2>/dev/null | tr -d '\r' || true)
  STAY_ON_CHANGED=1
  # 7 = AC | USB | wireless; devices behind a powered hub or charger can
  # report AC rather than USB while still providing adb.
  "${ADB[@]}" shell settings put global stay_on_while_plugged_in 7 >/dev/null 2>&1 || true

  ORIG_SCREEN_OFF_TIMEOUT=$("${ADB[@]}" shell settings get system screen_off_timeout 2>/dev/null | tr -d '\r' || true)
  if [[ $ORIG_SCREEN_OFF_TIMEOUT =~ ^[0-9]+$ ]] && (( ORIG_SCREEN_OFF_TIMEOUT < 600000 )); then
    SCREEN_TIMEOUT_CHANGED=1
    "${ADB[@]}" shell settings put system screen_off_timeout 600000 >/dev/null 2>&1 || true
  fi
  trap restore_measurement_state EXIT
}

run_self_test() {
  local v
  v=$(parse_meminfo_oom "dev.okarin.azurose" <<'EOF'
Applications Memory Usage (in Kilobytes):
Uptime: 1

Total RSS by OOM adjustment:
    439,160K: Native
        213,508K: dev.okarin.azurose (pid 31388 / activities)

Total PSS by OOM adjustment:
    210,556K: Foreground
        142,245K: other.pkg (pid 1 / activities)
        150,000K: dev.okarin.azurose:remote (pid 2 / service)
        131,365K: dev.okarin.azurose (pid 31388 / activities)
Total Other:
EOF
)
  [[ $v == "131365" ]] || die "self-test failed: parse_meminfo_oom returned '$v' (expected 131365)"

  PKG="dev.okarin.azurose"
  v=$(parse_procstats <<'EOF'
  * dev.okarin.azurose / u0a293 / v202:
         TOTAL: 0.83% (0.00-42MB-127MB/0.00-40MB-120MB/209MB-209MB-211MB over 3)
EOF
)
  [[ $v == "43008" ]] || die "self-test failed: parse_procstats returned '$v' (expected 43008)"

  printf '%s: self-test passed\n' "$PROG" >&2
  exit 0
}

while (( $# > 0 )); do
  case $1 in
    --pkg)
      (( $# >= 2 )) || die "--pkg requires a value"
      PKG=$2
      shift 2
      ;;
    --activity)
      (( $# >= 2 )) || die "--activity requires a value"
      ACTIVITY=$2
      shift 2
      ;;
    --runs)
      (( $# >= 2 )) || die "--runs requires a value"
      RUNS=$2
      shift 2
      ;;
    --apk)
      (( $# >= 2 )) || die "--apk requires a value"
      APK=$2
      shift 2
      ;;
    --serial)
      (( $# >= 2 )) || die "--serial requires a value"
      SERIAL=$2
      shift 2
      ;;
    --playing)
      PLAYING=1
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
    *)
      die "unknown argument: $1 (try --help)"
      ;;
  esac
done

if (( SELF_TEST == 1 )); then
  run_self_test
fi

if [[ -z $PKG ]]; then
  die "--pkg PACKAGE is required (try --help)"
fi
if ! [[ $RUNS =~ ^[0-9]+$ ]] || [[ $((10#$RUNS)) -eq 0 ]]; then
  die "--runs must be a positive integer, got: $RUNS"
fi
RUNS=$((10#$RUNS))

if [[ -n $APK && ! -f $APK ]]; then
  die "--apk file not found: $APK"
fi

command -v adb >/dev/null 2>&1 || die "adb not found in PATH"
ADB=(adb)
if [[ -n $SERIAL ]]; then
  ADB+=(-s "$SERIAL")
fi
if ! "${ADB[@]}" get-state >/dev/null 2>&1; then
  die "no Android device/emulator reachable via adb (connect one, or pass --serial; 'adb devices' to list)"
fi

INSTALLED_PATH=$("${ADB[@]}" shell pm path "$PKG" 2>/dev/null | tr -d '\r' || true)
if [[ -z $INSTALLED_PATH ]]; then
  die "package not installed on device: $PKG"
fi

if [[ -n $ACTIVITY ]]; then
  COMPONENT=$(expand_component "$ACTIVITY")
else
  RESOLVED=$("${ADB[@]}" shell cmd package resolve-activity --brief -c android.intent.category.LAUNCHER "$PKG" 2>/dev/null | tr -d '\r' || true)
  COMPONENT=$(printf '%s\n' "$RESOLVED" | awk '/\// { c = $NF } END { print c }')
  if [[ -z $COMPONENT ]]; then
    die "could not resolve a launcher activity for $PKG; pass --activity explicitly"
  fi
fi

CHECK_OUT=$("${ADB[@]}" shell cmd package resolve-activity --brief -n "$COMPONENT" 2>/dev/null | tr -d '\r' || true)
if [[ -z $CHECK_OUT || $CHECK_OUT == *"No activity found"* ]]; then
  LAUNCHER_OUT=$("${ADB[@]}" shell cmd package resolve-activity --brief -c android.intent.category.LAUNCHER "$PKG" 2>/dev/null | tr -d '\r' || true)
  LAUNCHER_COMPONENT=$(printf '%s\n' "$LAUNCHER_OUT" | awk '/\// { c = $NF } END { print c }')
  if [[ -n $LAUNCHER_COMPONENT && $LAUNCHER_COMPONENT != "$COMPONENT" ]]; then
    die "component $COMPONENT does not resolve to an activity on the device; the launcher activity is $LAUNCHER_COMPONENT (pass the full class name or component via --activity)"
  fi
  die "component $COMPONENT does not resolve to an activity on the device; pass a valid --activity"
fi

ensure_device_ready_for_measurement

printf '%s: package %s, component %s, %s cold-start run(s)\n' "$PROG" "$PKG" "$COMPONENT" "$RUNS" >&2

FAILED_RUNS=0
for (( run = 1; run <= RUNS; run++ )); do
  "${ADB[@]}" shell am force-stop "$PKG" >/dev/null 2>&1 || true
  sleep 1
  START_OUT=$("${ADB[@]}" shell am start -W -n "$COMPONENT" 2>&1 | tr -d '\r' || true)
  TOTAL_MS=$(printf '%s\n' "$START_OUT" | awk '/^TotalTime:/ { print $2; exit }')
  TIME_FIELD="TotalTime"
  if ! [[ $TOTAL_MS =~ ^[0-9]+$ ]]; then
    TOTAL_MS=$(printf '%s\n' "$START_OUT" | awk '/^WaitTime:/ { print $2; exit }')
    TIME_FIELD="WaitTime"
  fi
  # A time of 0 after force-stop means the intent was delivered to an
  # existing task instance instead of cold-starting the activity; treat
  # it as a failed run rather than recording a bogus 0 ms.
  if [[ $TOTAL_MS =~ ^[0-9]+$ && $TOTAL_MS != "0" ]]; then
    TIMES+=("$TOTAL_MS")
    TIMES_FIELD+=("$TIME_FIELD")
    printf 'Run %s/%s cold start: %s ms (%s)\n' "$run" "$RUNS" "$TOTAL_MS" "$TIME_FIELD"
  else
    FAILED_RUNS=$((FAILED_RUNS + 1))
    warn "run $run: no usable TotalTime/WaitTime in 'am start -W' output (missing or 0):"
    printf '%s\n' "$START_OUT" >&2
  fi
done

if (( ${#TIMES[@]} == 0 )); then
  die "all $RUNS cold-start run(s) failed; nothing to measure"
fi
if (( FAILED_RUNS > 0 )); then
  warn "$FAILED_RUNS of $RUNS cold-start run(s) failed; continuing with ${#TIMES[@]}"
fi

if (( PLAYING == 1 )); then
  SAMPLE_LABEL="playing"
  if [[ -t 0 ]]; then
    printf '%s: --playing: start playback on the device now, then press Enter to sample... ' "$PROG" >&2
    read -r _ || true
  else
    warn "--playing given but stdin is not a terminal; continuing without waiting for Enter"
  fi
fi

printf '%s: waiting 10 s for the app to settle...\n' "$PROG" >&2
sleep 10

MEMINFO=$("${ADB[@]}" shell dumpsys meminfo "$PKG" 2>&1 | tr -d '\r' || true)
if [[ $MEMINFO == *"No process found"* ]]; then
  die "no running process for $PKG after start; dumpsys meminfo found nothing"
fi
# Prefer the "TOTAL PSS:" summary line, fall back to the TOTAL table row
# (whose first numeric column is PSS).
PSS_KB=$(printf '%s\n' "$MEMINFO" | awk '/TOTAL PSS:/ && $3 ~ /^[0-9]+$/ { print $3; exit }')
if [[ -z $PSS_KB ]]; then
  PSS_KB=$(printf '%s\n' "$MEMINFO" | awk '$1 == "TOTAL" && $2 ~ /^[0-9]+$/ { print $2; exit }')
fi
if [[ -z $PSS_KB ]]; then
  warn "dumpsys meminfo returned no TOTAL PSS for $PKG (empty output is observed on some Android versions/devices); trying dumpsys meminfo --oom fallback"
  OOM_OUT=$("${ADB[@]}" shell dumpsys meminfo --oom 2>/dev/null | tr -d '\r' || true)
  PSS_KB=$(printf '%s\n' "$OOM_OUT" | parse_meminfo_oom "$PKG")
  if [[ $PSS_KB =~ ^[0-9]+$ ]] && (( PSS_KB > 0 )); then
    PSS_SOURCE="dumpsys meminfo --oom PSS by OOM adjustment"
    warn "using dumpsys meminfo --oom fallback PSS for $PKG (instantaneous)"
  else
    PSS_KB=""
  fi
fi
if [[ -z $PSS_KB ]]; then
  warn "dumpsys meminfo and --oom returned no usable PSS for $PKG; trying procstats fallback"
  PROCSTATS_OUT=$("${ADB[@]}" shell dumpsys procstats --current "$PKG" 2>/dev/null | tr -d '\r' || true)
  PSS_KB=$(printf '%s\n' "$PROCSTATS_OUT" | parse_procstats)
  if [[ -z $PSS_KB ]]; then
    PROCSTATS_OUT=$("${ADB[@]}" shell dumpsys procstats --hours 1 "$PKG" 2>/dev/null | tr -d '\r' || true)
    PSS_KB=$(printf '%s\n' "$PROCSTATS_OUT" | parse_procstats)
  fi
  if [[ -z $PSS_KB ]]; then
    # Also try the unfiltered summary, which carries parenthesised
    # memory figures for some processes on builds where the
    # per-package dump shows none.
    PROCSTATS_OUT=$("${ADB[@]}" shell dumpsys procstats --current 2>/dev/null | tr -d '\r' || true)
    PSS_KB=$(printf '%s\n' "$PROCSTATS_OUT" | parse_procstats)
  fi
  if [[ $PSS_KB =~ ^[0-9]+$ ]] && (( PSS_KB > 0 )); then
    PSS_SOURCE="procstats avg PSS (sampled by Android, not instantaneous)"
    warn "using procstats fallback avg PSS for $PKG (sampled by Android, not instantaneous; dumpsys meminfo unavailable)"
  else
    PSS_KB=""
  fi
fi
if [[ -z $PSS_KB ]]; then
  warn "dumpsys meminfo, --oom and procstats returned no usable PSS for $PKG; trying run-as smaps_rollup fallback"
  APP_PID=$("${ADB[@]}" shell pidof "$PKG" 2>/dev/null | tr -d '\r' || true)
  APP_PID=${APP_PID%%[[:space:]]*}
  if [[ $APP_PID =~ ^[0-9]+$ ]]; then
    SMAPS_OUT=$("${ADB[@]}" shell run-as "$PKG" cat "/proc/$APP_PID/smaps_rollup" 2>/dev/null | tr -d '\r' || true)
    PSS_KB=$(printf '%s\n' "$SMAPS_OUT" | awk '/^Pss:/ { print $2; exit }')
    if [[ $PSS_KB =~ ^[0-9]+$ ]]; then
      PSS_SOURCE="smaps_rollup Pss via run-as; dumpsys meminfo and procstats unavailable"
      warn "using run-as fallback PSS for pid $APP_PID (debuggable build only)"
    fi
  fi
fi
if [[ -z $PSS_KB ]]; then
  warn "could not parse TOTAL PSS from dumpsys meminfo for $PKG; first lines were:"
  printf '%s\n' "$MEMINFO" | head -n 5 >&2
  die "memory sample not measured (wake/unlock the device and retry; the --oom, procstats and run-as fallbacks found no usable PSS)"
fi
PSS_MIB=$(mib_of "$PSS_KB" 1024)

if [[ -n $APK ]]; then
  APK_SIZE_BYTES=$(stat -c %s -- "$APK" 2>/dev/null || true)
  if [[ ! $APK_SIZE_BYTES =~ ^[0-9]+$ ]]; then
    warn "could not stat --apk file: $APK"
    APK_SIZE_BYTES=""
  fi
  if command -v unzip >/dev/null 2>&1; then
    UNZIP_RAW=$(unzip -l -- "$APK" 2>/dev/null || true)
    if [[ -z $UNZIP_RAW ]]; then
      warn "unzip -l failed for --apk file: $APK"
      APK_LIB_NOTE="not measured (unzip -l failed)"
    else
      UNZIP_LIST=$(printf '%s\n' "$UNZIP_RAW" | awk '
        NF >= 4 && $NF ~ /^lib\// {
          n = split($NF, p, "/")
          abi = p[2]
          bytes[abi] += $1
          counts[abi]++
        }
        END {
          for (a in bytes) printf "%s %d %d\n", a, bytes[a], counts[a]
        }' | sort || true)
      if [[ -n $UNZIP_LIST ]]; then
        while read -r abi bytes count; do
          ABI_ORDER+=("$abi")
          ABI_BYTES[$abi]=$bytes
          ABI_COUNTS[$abi]=$count
        done <<< "$UNZIP_LIST"
      else
        APK_LIB_NOTE="no lib/<abi>/*.so entries found in APK"
      fi
    fi
  else
    warn "unzip not found; skipping per-ABI native library sizes"
    APK_LIB_NOTE="not measured (unzip not found)"
  fi
fi

MEDIAN_MS=$(median_of_times)
MIN_MS=$(min_of_times)

printf '\n### Android measurement: %s (%s)\n\n' "$PKG" "$SAMPLE_LABEL"
printf '| Metric | Value |\n'
printf '|---|---|\n'
printf '| Package | `%s` |\n' "$PKG"
printf '| Component | `%s` |\n' "$COMPONENT"
if [[ $SAMPLE_LABEL == "playing" ]]; then
  printf '| Sample kind | playing (playback started manually on the device) |\n'
else
  printf '| Sample kind | idle (settled 10 s after start) |\n'
fi
for (( i = 0; i < ${#TIMES[@]}; i++ )); do
  printf '| Cold start run %s (`am start -W` %s) | %s ms |\n' "$((i + 1))" "${TIMES_FIELD[$i]}" "${TIMES[$i]}"
done
printf '| Cold start median | %s ms |\n' "$MEDIAN_MS"
printf '| Cold start min | %s ms |\n' "$MIN_MS"
printf '| Total PSS (%s, %s sample) | %s MiB (%s kB) |\n' "$PSS_SOURCE" "$SAMPLE_LABEL" "$PSS_MIB" "$PSS_KB"
if [[ -n $APK_SIZE_BYTES ]]; then
  printf '| APK size | %s MiB (%s bytes) |\n' "$(mib_of "$APK_SIZE_BYTES" 1048576)" "$APK_SIZE_BYTES"
fi
if (( ${#ABI_ORDER[@]} > 0 )); then
  for abi in "${ABI_ORDER[@]}"; do
    if [[ -z ${ABI_BYTES[$abi]:-} ]]; then
      continue
    fi
    printf '| APK native libs (`%s`, %s .so files) | %s MiB (%s bytes) |\n' \
      "$abi" "${ABI_COUNTS[$abi]}" "$(mib_of "${ABI_BYTES[$abi]}" 1048576)" "${ABI_BYTES[$abi]}"
  done
fi
if [[ -n $APK_LIB_NOTE ]]; then
  printf '| APK native libs per ABI | %s |\n' "$APK_LIB_NOTE"
fi
if [[ -n $APK && -z $APK_SIZE_BYTES ]]; then
  printf '| APK size | not measured (could not stat %s) |\n' "$APK"
fi
