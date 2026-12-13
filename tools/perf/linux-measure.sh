#!/usr/bin/env bash
# linux-measure.sh - sample a Linux process once per second and summarize it.
#
# Method (the same one documented in README.md, "Performance and Resource
# Usage", and in docs/FLUTTER_MIGRATION_PLAN.md Appendix D):
#   - PSS, RSS and Anonymous memory (kB) from /proc/<pid>/smaps_rollup
#   - CPU % of one core from deltas of utime+stime in /proc/<pid>/stat
#     (jiffies converted with `getconf CLK_TCK`; 100 % = one loaded core)
#   - Thread count from the Threads: line in /proc/<pid>/status
# Only the sampled pid itself is measured. Child processes are NOT summed;
# a warning is printed once if the pid has children.
#
# Cold-start log format (AZUROSE_PERF_LOG):
#   If the environment variable AZUROSE_PERF_LOG points to a file, the app is
#   expected to append one line per event, e.g.:
#
#       first_frame <epoch_ns>
#
#   <epoch_ns> is a decimal integer: nanoseconds since the Unix epoch
#   (CLOCK_REALTIME, the same value `date +%s%N` prints), taken when the
#   first useful frame (album grid) is drawn. The line must be flushed to
#   the file at that moment. With --cmd, this script records the exec
#   timestamp (`date +%s%N`) just before launching, waits up to 30 s for a
#   NEW first_frame line (lines already in the file before launch are
#   ignored), and reports first_frame minus exec in milliseconds.
#
# Startup without app support (--first-window NAME):
#   The Flutter Linux runner shows its GTK window in Flutter's first-frame
#   callback (`app/linux/runner/my_application.cc`), so the window becoming
#   visible is the first-frame point. With --cmd and --first-window, the
#   script polls `xdotool search --onlyvisible --name NAME` every 50 ms for
#   up to 30 s and reports exec -> visible window. Needs DISPLAY (X11 or
#   Xvfb); `unset WAYLAND_DISPLAY; GDK_BACKEND=x11` on a Wayland session.
#   AZUROSE_PERF_LOG takes precedence when it is set.
#
# Machine-readable summary (--summary FILE):
#   Writes `key=value` lines (label, pid, comm, start_kind, samples,
#   duration_s, pss_median_kb, rss_median_kb, anon_median_kb,
#   cpu_median_pct, cpu_p95_pct, threads_max, and cold_start_ms plus
#   cold_start_source when a startup was measured). tools/perf/check_budgets.py
#   reads it and compares it with tools/perf/budgets.json.
#
# Safety:
#   With --cmd this script refuses to launch unless AZUROSE_APPDIR is set
#   to a scratch directory, and refuses if it points at ~/.azurose. It must
#   never touch the real ~/.azurose. With --pid it only reads /proc/<pid>.
#   The launched app's stdout and stderr are redirected to a log file next
#   to the CSV (<csv>.app.log, e.g. idle.csv.app.log) instead of inheriting
#   this script's streams, so a pipeline using this script (e.g.
#   `linux-measure.sh --cmd ... | tail`) is not held open by the app. By
#   default the launched process is terminated when sampling finishes
#   (SIGTERM, up to 5 s, then SIGKILL) and that is printed; --keep-running
#   leaves it running (the old behaviour). Ctrl-C (SIGINT/SIGTERM/SIGHUP)
#   terminates it regardless.
#
# Usage:
#   linux-measure.sh --cmd '/path/to/app [args]' [--label NAME]
#                    [--duration SECS] [--out FILE.csv] [--drop-caches]
#                    [--first-window NAME] [--summary FILE] [--keep-running]
#   linux-measure.sh --pid PID [--label NAME] [--duration SECS]
#                    [--out FILE.csv] [--summary FILE]
#
set -euo pipefail

PROG=${0##*/}
SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# Private D-Bus (no service activation), private XDG_RUNTIME_DIR and the silent backend for
# --headless runs. See tools/shot/headless-env.sh.
# shellcheck source=../shot/headless-env.sh
source "$SCRIPT_DIR/../shot/headless-env.sh"
HOME_DIR=${HOME:-}
LABEL=sample
DURATION=60
PID=""
CMD_STRING=""
OUT_FILE=""
DROP_CACHES=0
KEEP_RUNNING=0
APP_LOG_FILE=""
LAUNCHED_OUTCOME=""
LAUNCHED_PID=""
START_KIND="warm start (caches not dropped)"
COLD_START_MS=""
COLD_START_SOURCE=""
FIRST_WINDOW=""
SUMMARY_FILE=""
APPDIR=${AZUROSE_APPDIR:-}
PERF_LOG_FILE=${AZUROSE_PERF_LOG:-}
HEADLESS=0
HEADLESS_BACKEND=auto
XVFB_PID=""
XVFB_DISPLAY=""

usage() {
  cat <<'EOF'
Usage: linux-measure.sh (--pid PID | --cmd 'command ...')
                           [--label NAME] [--duration SECS (default 60)]
                           [--out FILE.csv] [--drop-caches]
                           [--first-window NAME] [--summary FILE]
                           [--headless [--headless-backend auto|gamescope|xvfb]]
                           [--keep-running] [--help]

Samples PSS/RSS/Anonymous memory, CPU % of one core, and thread count
once per second from /proc/<pid>/ (see header of this script for the
method, the AZUROSE_PERF_LOG cold-start format and --first-window).

  --pid PID          Sample an already-running process.
  --cmd 'command ..' Launch the command (via bash -c), record the exec
                     timestamp, and sample that pid. Requires a scratch
                     AZUROSE_APPDIR in the environment. The app's
                     stdout/stderr go to <csv>.app.log next to the CSV,
                     and the app is terminated when sampling finishes
                     (SIGTERM, up to 5 s, then SIGKILL), unless
                     --keep-running is given.
  --label NAME       Human-readable sample name (default: sample).
  --duration SECS    Sampling duration in seconds (default: 60).
  --out FILE.csv     Per-sample CSV output. Default:
                     ./linux-measure-<label>-<pid>-<timestamp>.csv
  --drop-caches      With --cmd, try `sync; echo 3 | sudo -n tee
                     /proc/sys/vm/drop_caches` before launching; on
                     failure continue and mark the result "warm start".
  --first-window NAME
                     With --cmd, measure startup as exec -> the first
                     visible X11 window whose name matches NAME (the
                     Flutter runner shows its window in the first-frame
                     callback). Needs xdotool and DISPLAY; 30 s timeout.
  --headless         With --cmd, run the app on a private 1920x1080
                     headless display: gamescope's headless backend when
                     installed (real GPU, no window on the owner's
                     desktop), otherwise a local Xvfb with llvmpipe.
                     Samples the app process, not the wrapper, and sets
                     AZUROSE_PERF_LOG automatically when unset, so cold
                     start comes from the app's first_frame line.
                     The session is private (no D-Bus service activation,
                     private XDG_RUNTIME_DIR) and uses the silent backend;
                     set HEADLESS_AUDIO=1 for real audio (the host
                     PipeWire/Pulse sockets are exported). --first-window
                     is ignored (no display is exported).
  --headless-backend auto|gamescope|xvfb
                     Pick the headless backend (default: auto).
  --summary FILE     Write the machine-readable key=value summary that
                     tools/perf/check_budgets.py reads.
  --keep-running     With --cmd, leave the launched app running when
                     sampling finishes (the old behaviour; stop it with
                     `kill <pid>`). By default it is terminated instead.
  --help             Show this help.

CSV columns: t_s,pss_kb,rss_kb,anon_kb,cpu_pct,threads
The first sample has cpu_pct 0.00 (no previous sample to diff against)
and is excluded from the CPU median/p95 in the summary.
EOF
}

die() {
  printf '%s: error: %s\n' "$PROG" "$*" >&2
  exit 2
}

warn() {
  printf '%s: warning: %s\n' "$PROG" "$*" >&2
}

on_signal() {
  if [[ -n $LAUNCHED_PID ]] && kill -0 "$LAUNCHED_PID" 2>/dev/null; then
    kill "$LAUNCHED_PID" 2>/dev/null || true
  fi
  exit 130
}
trap on_signal INT TERM HUP

is_alive() {
  local pid=$1
  local state
  [[ -d /proc/$pid ]] || return 1
  state=$(awk '{ line = $0; sub(/^.*\) /, "", line); split(line, f, /[[:space:]]+/); print f[1] }' "/proc/$pid/stat" 2>/dev/null) || return 1
  [[ -n $state && $state != Z ]]
}

# Terminate the process launched with --cmd (SIGTERM, wait up to 5 s,
# then SIGKILL), reap it, and set LAUNCHED_OUTCOME to "terminated",
# "exited" (it had already gone) or "kill-failed". Prints what it did.
terminate_launched() {
  local pid=$LAUNCHED_PID
  local waited_tenths=0
  local kill_tenths=0
  if ! is_alive "$pid"; then
    wait "$pid" 2>/dev/null || true
    LAUNCHED_OUTCOME="exited"
    printf '%s: launched process %s had already exited\n' "$PROG" "$pid" >&2
    return 0
  fi
  printf '%s: terminating launched process %s (SIGTERM, up to 5 s, then SIGKILL)\n' "$PROG" "$pid" >&2
  kill "$pid" 2>/dev/null || true
  while is_alive "$pid" && (( waited_tenths < 50 )); do
    sleep 0.1
    waited_tenths=$((waited_tenths + 1))
  done
  if is_alive "$pid"; then
    printf '%s: launched process %s did not exit within 5 s of SIGTERM; sending SIGKILL\n' "$PROG" "$pid" >&2
    kill -9 "$pid" 2>/dev/null || true
    while is_alive "$pid" && (( kill_tenths < 10 )); do
      sleep 0.1
      kill_tenths=$((kill_tenths + 1))
    done
  fi
  if is_alive "$pid"; then
    LAUNCHED_OUTCOME="kill-failed"
    warn "launched process $pid is still running after SIGKILL; stop it with: kill -9 $pid"
    return 0
  fi
  wait "$pid" 2>/dev/null || true
  LAUNCHED_OUTCOME="terminated"
  printf '%s: terminated launched process %s\n' "$PROG" "$pid" >&2
}

# --- headless helpers (--headless) ---------------------------------------
# The app is a grandchild under gamescope (gamescope -> gamescopereaper -> app), so find the
# reaper first and sample its child; sampling gamescope would measure the compositor instead.
cleanup_headless() {
  if [[ -n $XVFB_PID ]] && kill -0 "$XVFB_PID" 2>/dev/null; then
    kill "$XVFB_PID" 2>/dev/null || true
    wait "$XVFB_PID" 2>/dev/null || true
  fi
  headless_env_cleanup
}
trap cleanup_headless EXIT

headless_child_pid() {
  cat "/proc/$1/task/"*/children 2>/dev/null | tr ' ' '\n' | grep -E '^[0-9]+$' | head -n 1
}

find_gamescope_reaper() {
  local pid=$1 depth=$2 kid comm
  (( depth > 3 )) && return 1
  comm=$(cat "/proc/$pid/comm" 2>/dev/null || true)
  if [[ $comm == gamescopereaper* ]]; then
    printf '%s\n' "$pid"
    return 0
  fi
  while IFS= read -r kid; do
    [[ -n $kid ]] || continue
    if find_gamescope_reaper "$kid" $((depth + 1)); then
      return 0
    fi
  done < <(cat "/proc/$pid/task/"*/children 2>/dev/null | tr ' ' '\n' | grep -E '^[0-9]+$')
  return 1
}

headless_app_pid() {
  local reaper
  if reaper=$(find_gamescope_reaper "$1" 0); then
    headless_child_pid "$reaper"
  else
    return 1
  fi
}

wait_for_headless_app() {
  local parent=$1 deadline=$(( $(date +%s) + 15 )) pid
  while (( $(date +%s) < deadline )); do
    if pid=$(headless_app_pid "$parent"); then
      printf '%s\n' "$pid"
      return 0
    fi
    if ! is_alive "$parent"; then
      return 1
    fi
    sleep 0.1
  done
  return 1
}

# Start a private Xvfb; sets the XVFB_PID/XVFB_DISPLAY globals for the launch and exit trap.
# (Do not call it in $(...): a subshell would own the pid and the trap could not clean it up.)
start_xvfb() {
  local n="" candidate deadline
  for candidate in $(seq 90 120); do
    if [[ ! -e /tmp/.X${candidate}-lock && ! -e /tmp/.X11-unix/X${candidate} ]]; then
      n=$candidate
      break
    fi
  done
  [[ -n $n ]] || return 1
  Xvfb ":$n" -screen 0 1920x1080x24 -nolisten tcp > "${OUT_FILE}.xvfb.log" 2>&1 &
  XVFB_PID=$!
  deadline=$(( $(date +%s) + 10 ))
  while (( $(date +%s) < deadline )); do
    if [[ -e /tmp/.X11-unix/X$n ]] && kill -0 "$XVFB_PID" 2>/dev/null; then
      XVFB_DISPLAY=$n
      return 0
    fi
    if ! is_alive "$XVFB_PID"; then
      XVFB_PID=""
      return 1
    fi
    sleep 0.05
  done
  return 1
}

# column_stat COLUMN SKIP_FIRST PERCENTILE
# Median (50) or p95 of a CSV column; SKIP_FIRST=1 drops the first data row
# (used for cpu_pct, whose first sample is a placeholder 0.00). Prints 0
# when there are no values.
column_stat() {
  local col=$1
  local skip=$2
  local pct=$3
  awk -F, -v c="$col" -v skip="$skip" 'NR > 1 + skip { print $c }' "$OUT_FILE" |
    sort -n |
    awk -v pct="$pct" '
      { a[NR] = $1 }
      END {
        if (NR == 0) { print 0; exit }
        if (pct == 50) {
          if (NR % 2 == 1) print a[(NR + 1) / 2]
          else print (a[NR / 2] + a[NR / 2 + 1]) / 2
        } else {
          idx = int((NR * pct + 99) / 100)
          if (idx < 1) idx = 1
          if (idx > NR) idx = NR
          print a[idx]
        }
      }'
}

column_max() {
  local col=$1
  awk -F, -v c="$col" 'NR > 1 { print $c }' "$OUT_FILE" |
    sort -n |
    awk '{ v = $1 } END { print (NR > 0 ? v : 0) }'
}

mb_of() {
  local kb=$1
  awk -v kb="$kb" 'BEGIN { printf "%.2f", kb / 1024 }'
}

pct_of() {
  local v=$1
  awk -v v="$v" 'BEGIN { printf "%.2f", v }'
}

while (( $# > 0 )); do
  case $1 in
    --pid)
      (( $# >= 2 )) || die "--pid requires a value"
      PID=$2
      shift 2
      ;;
    --cmd)
      (( $# >= 2 )) || die "--cmd requires a value"
      CMD_STRING=$2
      shift 2
      ;;
    --label)
      (( $# >= 2 )) || die "--label requires a value"
      LABEL=$2
      shift 2
      ;;
    --duration)
      (( $# >= 2 )) || die "--duration requires a value"
      DURATION=$2
      shift 2
      ;;
    --out)
      (( $# >= 2 )) || die "--out requires a value"
      OUT_FILE=$2
      shift 2
      ;;
    --first-window)
      (( $# >= 2 )) || die "--first-window requires a value"
      FIRST_WINDOW=$2
      shift 2
      ;;
    --headless)
      HEADLESS=1
      shift
      ;;
    --headless-backend)
      (( $# >= 2 )) || die "--headless-backend requires a value"
      HEADLESS_BACKEND=$2
      shift 2
      ;;
    --summary)
      (( $# >= 2 )) || die "--summary requires a value"
      SUMMARY_FILE=$2
      shift 2
      ;;
    --drop-caches)
      DROP_CACHES=1
      shift
      ;;
    --keep-running)
      KEEP_RUNNING=1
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

if [[ -n $PID && -n $CMD_STRING ]]; then
  die "use only one of --pid and --cmd"
fi
if [[ -z $PID && -z $CMD_STRING ]]; then
  die "either --pid PID or --cmd 'command ...' is required (try --help)"
fi
if [[ -n $PID && ! $PID =~ ^[0-9]+$ ]]; then
  die "--pid must be a positive integer, got: $PID"
fi
if [[ -n $PID && $PID -eq 0 ]]; then
  die "--pid must be a positive integer, got: $PID"
fi
if ! [[ $DURATION =~ ^[0-9]+$ ]] || [[ $((10#$DURATION)) -eq 0 ]]; then
  die "--duration must be a positive integer number of seconds, got: $DURATION"
fi
DURATION=$((10#$DURATION))

if (( KEEP_RUNNING == 1 )) && [[ -n $PID ]]; then
  warn "--keep-running ignored in --pid mode (nothing was launched by this script)"
  KEEP_RUNNING=0
fi

if (( HEADLESS == 1 )) && [[ -z $CMD_STRING ]]; then
  die "--headless only works with --cmd (there is no exec timestamp in --pid mode)"
fi
if (( HEADLESS == 1 )) && (( KEEP_RUNNING == 1 )); then
  die "--headless does not support --keep-running (the private session is cleaned up)"
fi
if (( HEADLESS == 0 )) && [[ $HEADLESS_BACKEND != auto ]]; then
  die "--headless-backend needs --headless"
fi
[[ $HEADLESS_BACKEND =~ ^(auto|gamescope|xvfb)$ ]] \
  || die "--headless-backend must be auto, gamescope or xvfb"
if (( HEADLESS == 1 )) && [[ -n $FIRST_WINDOW ]]; then
  warn "--headless ignores --first-window (the nested display is not exported); cold start uses the app's AZUROSE_PERF_LOG line"
  FIRST_WINDOW=""
fi

if [[ -n $FIRST_WINDOW ]]; then
  if [[ -z $CMD_STRING ]]; then
    die "--first-window only works with --cmd (there is no exec timestamp in --pid mode)"
  fi
  if [[ -z ${DISPLAY:-} ]]; then
    die "--first-window needs DISPLAY (X11 or Xvfb); on Wayland: unset WAYLAND_DISPLAY; export GDK_BACKEND=x11"
  fi
  if ! command -v xdotool >/dev/null 2>&1; then
    die "--first-window needs xdotool (install the xdotool package)"
  fi
  if [[ -n $PERF_LOG_FILE ]]; then
    printf '%s: AZUROSE_PERF_LOG is set; it takes precedence over --first-window\n' "$PROG" >&2
  fi
fi

# resolve_path PATH: print PATH resolved with realpath -m (resolving
# symlinks and "." / ".." / duplicate slashes, even for paths that do not
# exist yet); fall back to readlink -f when realpath is unavailable.
resolve_path() {
  if command -v realpath >/dev/null 2>&1; then
    realpath -m -- "$1"
  elif command -v readlink >/dev/null 2>&1; then
    readlink -f -- "$1" 2>/dev/null || readlink -m -- "$1" 2>/dev/null || printf '%s\n' "$1"
  else
    printf '%s\n' "$1"
  fi
}

# Never launch an app against the real ~/.azurose: --cmd requires a
# scratch AZUROSE_APPDIR (see FLUTTER_MIGRATION_PLAN.md Appendix D).
if [[ -n $CMD_STRING ]]; then
  if [[ -z $APPDIR ]]; then
    die "refusing to launch without AZUROSE_APPDIR: set a scratch directory first, e.g. AZUROSE_APPDIR=/tmp/azurose-perf-scratch $PROG --cmd '...'"
  fi
  APPDIR_INPUT=$APPDIR
  if [[ $APPDIR_INPUT == "~" ]]; then
    APPDIR_INPUT=$HOME_DIR
  elif [[ $APPDIR_INPUT == "~/"* ]]; then
    APPDIR_INPUT=$HOME_DIR/${APPDIR_INPUT#~/}
  fi
  APPDIR_RESOLVED=$(resolve_path "$APPDIR_INPUT" || printf '%s\n' "$APPDIR_INPUT")
  REAL_AZUROSE_RESOLVED=$(resolve_path "$HOME_DIR/.azurose" || printf '%s\n' "$HOME_DIR/.azurose")
  if [[ -z $APPDIR_RESOLVED || -z $REAL_AZUROSE_RESOLVED ]]; then
    APPDIR_RESOLVED=$APPDIR_INPUT
    REAL_AZUROSE_RESOLVED=$HOME_DIR/.azurose
  fi
  if [[ $APPDIR_RESOLVED == "$REAL_AZUROSE_RESOLVED" \
     || $APPDIR_RESOLVED == "$REAL_AZUROSE_RESOLVED"/* \
     || $REAL_AZUROSE_RESOLVED == "$APPDIR_RESOLVED"/* ]]; then
    die "AZUROSE_APPDIR points at ~/.azurose; choose a scratch directory instead"
  fi
  unset APPDIR_INPUT APPDIR_RESOLVED REAL_AZUROSE_RESOLVED
fi

for tool in awk sort date getconf; do
  command -v "$tool" >/dev/null 2>&1 || die "required tool not found: $tool"
done
CLK_TCK=$(getconf CLK_TCK 2>/dev/null || printf '100')
if ! [[ $CLK_TCK =~ ^[0-9]+$ ]] || [[ $CLK_TCK -eq 0 ]]; then
  CLK_TCK=100
fi

if [[ -z $OUT_FILE ]]; then
  LABEL_SAFE=${LABEL//[^A-Za-z0-9._-]/_}
  STAMP=$(date +%Y%m%d-%H%M%S)
  OUT_FILE="linux-measure-${LABEL_SAFE}-$$-${STAMP}.csv"
fi
if ! : > "$OUT_FILE" 2>/dev/null; then
  die "cannot write CSV file: $OUT_FILE"
fi
printf 't_s,pss_kb,rss_kb,anon_kb,cpu_pct,threads\n' > "$OUT_FILE"
if [[ -n $SUMMARY_FILE ]] && ! : > "$SUMMARY_FILE" 2>/dev/null; then
  die "cannot write summary file: $SUMMARY_FILE"
fi
# The launched app's stdout/stderr go here instead of inheriting this
# script's streams, so the app can never hold a pipeline (e.g. `| tail`)
# open after this script exits. Only used in --cmd mode.
if [[ -n $CMD_STRING ]]; then
  APP_LOG_FILE="${OUT_FILE}.app.log"
fi
if (( HEADLESS == 1 )) && [[ -z $PERF_LOG_FILE ]]; then
  # The nested X server is not exported, so xdotool cannot see the window. The app's own
  # first_frame line is the cold-start source in headless mode (it is already implemented).
  PERF_LOG_FILE="${OUT_FILE}.first-frame.log"
  export AZUROSE_PERF_LOG="$PERF_LOG_FILE"
fi

EXEC_NS=""
PERF_LOG_OFFSET=0
if [[ -n $CMD_STRING ]]; then
  if (( DROP_CACHES == 1 )); then
    if sync && echo 3 | sudo -n tee /proc/sys/vm/drop_caches >/dev/null 2>&1; then
      START_KIND="cold start (page caches dropped)"
      printf '%s: dropped page caches (cold start)\n' "$PROG" >&2
    else
      START_KIND="warm start (could not drop caches)"
      warn "could not drop caches (sync / sudo -n tee failed); continuing as warm start"
    fi
  fi
  if [[ -n $PERF_LOG_FILE && -f $PERF_LOG_FILE ]]; then
    PERF_LOG_OFFSET=$(wc -c < "$PERF_LOG_FILE" 2>/dev/null || printf '0')
    PERF_LOG_OFFSET=${PERF_LOG_OFFSET//[[:space:]]/}
    [[ $PERF_LOG_OFFSET =~ ^[0-9]+$ ]] || PERF_LOG_OFFSET=0
  fi
  if ! : > "$APP_LOG_FILE" 2>/dev/null; then
    die "cannot write app log file: $APP_LOG_FILE"
  fi
  if (( HEADLESS == 1 )); then
    headless_env_start || die "could not start the private headless session"
    if [[ $HEADLESS_BACKEND == auto ]]; then
      if command -v gamescope >/dev/null 2>&1; then
        HEADLESS_BACKEND=gamescope
      else
        HEADLESS_BACKEND=xvfb
      fi
    fi
    if [[ $HEADLESS_BACKEND == gamescope ]]; then
      command -v gamescope >/dev/null 2>&1 \
        || die "--headless-backend gamescope: gamescope not found"
      # Record the app's own exec time just before exec, so cold start does not include
      # gamescope/Xwayland startup. Fall back to the wrapper timestamp if the file is missing.
      APP_START_NS_FILE="${OUT_FILE}.app-start-ns"
      rm -f "$APP_START_NS_FILE"
      EXEC_NS=$(date +%s%N)
      GC_APP_START_FILE=$APP_START_NS_FILE \
        env -u WAYLAND_DISPLAY -u DISPLAY GDK_BACKEND=x11 \
        gamescope --backend headless -W 1920 -H 1080 -- bash -c \
        "$HEADLESS_AUDIO_SNIPPET; date +%s%N > \"\$GC_APP_START_FILE\"; exec $CMD_STRING" \
        > "$APP_LOG_FILE" 2>&1 &
      LAUNCHED_PID=$!
      if ! PID=$(wait_for_headless_app "$LAUNCHED_PID"); then
        die "headless: the app did not appear under gamescope (see $APP_LOG_FILE)"
      fi
      if [[ -s $APP_START_NS_FILE ]]; then
        APP_START_NS=$(cat "$APP_START_NS_FILE" 2>/dev/null || true)
        if [[ $APP_START_NS =~ ^[0-9]+$ ]]; then
          EXEC_NS=$APP_START_NS
        fi
      fi
      printf '%s: headless gamescope pid %s, app pid %s (1920x1080, GPU)\n' \
        "$PROG" "$LAUNCHED_PID" "$PID" >&2
    else
      command -v Xvfb >/dev/null 2>&1 \
        || die "--headless-backend xvfb: Xvfb not found"
      start_xvfb || die "could not start Xvfb on a free display"
      EXEC_NS=$(date +%s%N)
      DISPLAY=":$XVFB_DISPLAY" GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1 \
        bash -c "exec $CMD_STRING" > "$APP_LOG_FILE" 2>&1 &
      LAUNCHED_PID=$!
      PID=$LAUNCHED_PID
      printf '%s: headless Xvfb :%s, app pid %s (1920x1080, llvmpipe)\n' \
        "$PROG" "$XVFB_DISPLAY" "$PID" >&2
    fi
  else
    EXEC_NS=$(date +%s%N)
    bash -c "$CMD_STRING" > "$APP_LOG_FILE" 2>&1 &
    LAUNCHED_PID=$!
    PID=$LAUNCHED_PID
  fi
  printf '%s: launched pid %s: %s\n' "$PROG" "$PID" "$CMD_STRING" >&2
  printf '%s: app stdout/stderr -> %s\n' "$PROG" "$APP_LOG_FILE" >&2
elif (( DROP_CACHES == 1 )); then
  warn "--drop-caches ignored in --pid mode (the process is already running)"
  START_KIND="n/a (--pid mode)"
fi

if ! is_alive "$PID"; then
  die "process $PID is not running (or is a zombie)"
fi
COMM=$(cat "/proc/$PID/comm" 2>/dev/null || printf '?')

# Cold start: wait up to 30 s for a new first_frame line (see header).
if [[ -n $CMD_STRING && -n $PERF_LOG_FILE ]]; then
  printf '%s: waiting up to 30 s for first_frame in %s\n' "$PROG" "$PERF_LOG_FILE" >&2
  DEADLINE=$(( $(date +%s) + 30 ))
  FIRST_FRAME_NS=""
  while (( $(date +%s) < DEADLINE )); do
    if [[ -f $PERF_LOG_FILE ]]; then
      PERF_SIZE=$(wc -c < "$PERF_LOG_FILE" 2>/dev/null || printf '0')
      PERF_SIZE=${PERF_SIZE//[[:space:]]/}
      [[ $PERF_SIZE =~ ^[0-9]+$ ]] || PERF_SIZE=0
      if [[ $PERF_SIZE -lt $PERF_LOG_OFFSET ]]; then
        PERF_LOG_OFFSET=0
      fi
      if [[ $PERF_SIZE -gt $PERF_LOG_OFFSET ]]; then
        FIRST_FRAME_NS=$(tail -c "+$((PERF_LOG_OFFSET + 1))" "$PERF_LOG_FILE" 2>/dev/null | awk '$1 == "first_frame" && $2 ~ /^[0-9]+$/ { print $2; exit }' || true)
        if [[ -n $FIRST_FRAME_NS ]]; then
          break
        fi
      fi
    fi
    if ! is_alive "$PID"; then
      warn "process exited before a first_frame line appeared"
      break
    fi
    sleep 0.2
  done
  if [[ -n $FIRST_FRAME_NS ]]; then
    if [[ $FIRST_FRAME_NS -ge $EXEC_NS ]]; then
      COLD_START_MS=$(( (FIRST_FRAME_NS - EXEC_NS) / 1000000 ))
      COLD_START_SOURCE="app-log"
      printf '%s: cold start (exec -> first_frame): %s ms\n' "$PROG" "$COLD_START_MS" >&2
    else
      warn "first_frame timestamp $FIRST_FRAME_NS is before exec timestamp $EXEC_NS; ignoring it"
    fi
  else
    warn "no new 'first_frame <epoch_ns>' line in $PERF_LOG_FILE within 30 s; cold start not measured"
  fi
elif [[ -n $CMD_STRING && -n $FIRST_WINDOW ]]; then
  printf '%s: waiting up to 30 s for a visible X11 window matching "%s"\n' "$PROG" "$FIRST_WINDOW" >&2
  DEADLINE=$(( $(date +%s) + 30 ))
  WINDOW_ID=""
  while (( $(date +%s) < DEADLINE )); do
    WINDOW_ID=$(xdotool search --onlyvisible --name "$FIRST_WINDOW" 2>/dev/null | head -n 1 || true)
    if [[ -n $WINDOW_ID ]]; then
      break
    fi
    if ! is_alive "$PID"; then
      warn "process exited before a window appeared"
      break
    fi
    sleep 0.05
  done
  if [[ -n $WINDOW_ID ]]; then
    WINDOW_NS=$(date +%s%N)
    COLD_START_MS=$(( (WINDOW_NS - EXEC_NS) / 1000000 ))
    COLD_START_SOURCE="x11-window"
    printf '%s: startup (exec -> visible window %s): %s ms\n' "$PROG" "$WINDOW_ID" "$COLD_START_MS" >&2
  else
    warn "no visible X11 window matching \"$FIRST_WINDOW\" within 30 s; startup not measured"
  fi
elif [[ -n $PERF_LOG_FILE ]]; then
  warn "AZUROSE_PERF_LOG is set but --pid mode has no exec timestamp; cold start not measured"
fi

START_NS=$(date +%s%N)
PREV_NS=$START_NS
PREV_JIFFIES=""
SAMPLES=0
WARNED_CHILDREN=0
INCOMPLETE=0
printf '%s: sampling pid %s (%s) for %s s, 1 sample/s -> %s\n' "$PROG" "$PID" "$COMM" "$DURATION" "$OUT_FILE" >&2

while true; do
  NOW_NS=$(date +%s%N)
  ELAPSED_MS=$(( (NOW_NS - START_NS) / 1000000 ))
  if (( ELAPSED_MS >= DURATION * 1000 )) && (( SAMPLES > 0 )); then
    break
  fi
  if ! is_alive "$PID"; then
    warn "process $PID exited after ${ELAPSED_MS} ms; stopping sampling"
    INCOMPLETE=1
    break
  fi

  SMAPS_LINE=$(awk '/^Pss:/ { pss = $2 } /^Rss:/ { rss = $2 } /^Anonymous:/ { anon = $2 } END { printf "%d %d %d", pss + 0, rss + 0, anon + 0 }' "/proc/$PID/smaps_rollup" 2>/dev/null || printf '0 0 0')
  read -r PSS_KB RSS_KB ANON_KB <<< "$SMAPS_LINE"
  JIFFIES=$(awk '{ line = $0; sub(/^.*\) /, "", line); split(line, f, /[[:space:]]+/); print f[12] + f[13] }' "/proc/$PID/stat" 2>/dev/null || printf '0')
  THREADS=$(awk '/^Threads:/ { print $2 }' "/proc/$PID/status" 2>/dev/null || printf '0')
  PSS_KB=${PSS_KB:-0}
  RSS_KB=${RSS_KB:-0}
  ANON_KB=${ANON_KB:-0}
  JIFFIES=${JIFFIES:-0}
  THREADS=${THREADS:-0}

  if [[ -z $PREV_JIFFIES ]]; then
    CPU_PCT="0.00"
  else
    WALL_NS=$((NOW_NS - PREV_NS))
    JIFFY_DELTA=$((JIFFIES - PREV_JIFFIES))
    CPU_PCT=$(awk -v d="$JIFFY_DELTA" -v t="$CLK_TCK" -v w="$WALL_NS" 'BEGIN { if (w <= 0) print "0.00"; else printf "%.2f", (d / t) / (w / 1000000000) * 100 }')
  fi
  PREV_NS=$NOW_NS
  PREV_JIFFIES=$JIFFIES

  T_S=$(awk -v ms="$ELAPSED_MS" 'BEGIN { printf "%d.%03d", int(ms / 1000), ms % 1000 }')
  printf '%s,%s,%s,%s,%s,%s\n' "$T_S" "$PSS_KB" "$RSS_KB" "$ANON_KB" "$CPU_PCT" "$THREADS" >> "$OUT_FILE"

  CHILDREN=$(cat "/proc/${PID}/task/"*/children 2>/dev/null || true)
  if [[ -n $CHILDREN && $WARNED_CHILDREN -eq 0 ]]; then
    WARNED_CHILDREN=1
    CHILDREN_FLAT=$(printf '%s' "$CHILDREN" | tr '\n' ' ')
    CHILDREN_FLAT=${CHILDREN_FLAT% }
    warn "pid $PID has child process(es): $CHILDREN_FLAT; figures above are for pid $PID alone (children are not summed)"
  fi

  SAMPLES=$((SAMPLES + 1))
  sleep 1
done

# End of sampling: terminate the launched process by default (see header);
# --keep-running leaves it up. Done before the summary and the no-samples
# die below so a launched app is never orphaned on those paths either.
if [[ -n $LAUNCHED_PID ]]; then
  if (( KEEP_RUNNING == 1 )); then
    if is_alive "$LAUNCHED_PID"; then
      LAUNCHED_OUTCOME="left-running"
    else
      wait "$LAUNCHED_PID" 2>/dev/null || true
      LAUNCHED_OUTCOME="exited"
    fi
  else
    terminate_launched
  fi
fi

if (( SAMPLES == 0 )); then
  die "no samples collected from pid $PID"
fi

PSS_MED=$(column_stat 2 0 50)
RSS_MED=$(column_stat 3 0 50)
ANON_MED=$(column_stat 4 0 50)
CPU_MED=$(column_stat 5 1 50)
CPU_P95=$(column_stat 5 1 95)
THREADS_MAX=$(column_max 6)

printf '\n== %s summary ==\n' "$PROG"
printf 'Label: %s\n' "$LABEL"
printf 'Pid: %s (%s)\n' "$PID" "$COMM"
printf 'Start kind: %s\n' "$START_KIND"
if [[ -n $COLD_START_MS ]]; then
  if [[ $COLD_START_SOURCE == "x11-window" ]]; then
    printf 'Startup (exec -> visible window): %s ms\n' "$COLD_START_MS"
  else
    printf 'Cold start (exec -> first_frame): %s ms\n' "$COLD_START_MS"
  fi
fi
printf 'Samples: %s (1 s interval, %s s requested)\n' "$SAMPLES" "$DURATION"
printf 'PSS median: %s MB (%s kB)\n' "$(mb_of "$PSS_MED")" "$PSS_MED"
printf 'RSS median: %s MB (%s kB)\n' "$(mb_of "$RSS_MED")" "$RSS_MED"
printf 'Anonymous median: %s MB (%s kB)\n' "$(mb_of "$ANON_MED")" "$ANON_MED"
printf 'CPU (%% of one core): median %s %%, p95 %s %%\n' "$(pct_of "$CPU_MED")" "$(pct_of "$CPU_P95")"
printf 'Threads: max %s\n' "$THREADS_MAX"
printf 'CSV: %s\n' "$OUT_FILE"
if [[ -n $SUMMARY_FILE ]]; then
  {
    printf 'label=%s\n' "$LABEL"
    printf 'pid=%s\n' "$PID"
    printf 'comm=%s\n' "$COMM"
    printf 'start_kind=%s\n' "$START_KIND"
    printf 'duration_s=%s\n' "$DURATION"
    printf 'samples=%s\n' "$SAMPLES"
    printf 'pss_median_kb=%s\n' "$PSS_MED"
    printf 'rss_median_kb=%s\n' "$RSS_MED"
    printf 'anon_median_kb=%s\n' "$ANON_MED"
    printf 'cpu_median_pct=%s\n' "$CPU_MED"
    printf 'cpu_p95_pct=%s\n' "$CPU_P95"
    printf 'threads_max=%s\n' "$THREADS_MAX"
    if [[ -n $COLD_START_MS ]]; then
      printf 'cold_start_ms=%s\n' "$COLD_START_MS"
      printf 'cold_start_source=%s\n' "$COLD_START_SOURCE"
    fi
  } > "$SUMMARY_FILE" 2>/dev/null || die "cannot write summary file: $SUMMARY_FILE"
  printf 'Summary file: %s\n' "$SUMMARY_FILE"
fi
if [[ -n $LAUNCHED_PID ]]; then
  case $LAUNCHED_OUTCOME in
    terminated)
      printf 'Note: launched process %s terminated at end of sampling (SIGTERM, then SIGKILL if still running after 5 s). App stdout/stderr: %s\n' "$LAUNCHED_PID" "$APP_LOG_FILE"
      ;;
    kill-failed)
      printf 'Note: launched process %s could not be terminated (still running after SIGKILL); stop it with: kill -9 %s. App stdout/stderr: %s\n' "$LAUNCHED_PID" "$LAUNCHED_PID" "$APP_LOG_FILE"
      ;;
    left-running)
      printf 'Note: launched process %s left running (--keep-running); stop it with: kill %s. App stdout/stderr: %s\n' "$LAUNCHED_PID" "$LAUNCHED_PID" "$APP_LOG_FILE"
      ;;
    exited)
      printf 'Note: launched process %s has exited. App stdout/stderr: %s\n' "$LAUNCHED_PID" "$APP_LOG_FILE"
      ;;
    *)
      if is_alive "$LAUNCHED_PID"; then
        printf 'Note: launched process %s left running; stop it with: kill %s. App stdout/stderr: %s\n' "$LAUNCHED_PID" "$LAUNCHED_PID" "$APP_LOG_FILE"
      else
        printf 'Note: launched process %s has exited. App stdout/stderr: %s\n' "$LAUNCHED_PID" "$APP_LOG_FILE"
      fi
      ;;
  esac
fi

if (( INCOMPLETE == 1 )); then
  exit 1
fi
