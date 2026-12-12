#!/usr/bin/env bash
# P1 / WP1.5: every Linux gate-G1 measurement on the owner's main machine, iced 1.0.0 vs the
# Flutter spike, on a scratch copy of the real library. Run from the repo on branch spike/flutter:
#
#   spike/tools/p1-measure.sh [--library DIR] [--out DIR] [--runs N] [--no-build] [--iced-auto]
#
# --iced-auto drives iced through its AZUROSE_SHOT harness instead of asking you: step `play`
# (PlayAllLibrary, so the first library track, not necessarily a 16/44.1 FLAC album) about 6 s
# after the window opens, then `fs` (Now Playing) after the playing window. The harness takes a
# window screenshot between the two measurement windows, never inside one.
#
# What it does:
#   1. Builds iced 1.0.0 (tag legacy-desktop-1.0.0) in a temporary worktree with
#      spike/tools/iced-first-frame.patch, so both apps log `first_frame` at the same point
#      (first view/build with a non-empty library; before raster). Builds the Flutter spike.
#   2. For each app, on a fresh copy of the library: N cold starts (caches dropped when sudo -n
#      allows), 60 s idle, 60 s playing (Flutter starts album 0 itself; for iced you are asked to
#      press play), 60 s fullscreen player (iced only, asked), with linux-measure.sh.
#   3. Flutter only: scripted 1,000-cover scroll (frame timings), Dart->Rust ping (sync and async),
#      50 timed seeks on the first track of the library.
#   4. Writes everything to the --out directory (default /tmp/azurose-p1-<timestamp>) plus
#      summary.md, then deletes the library copies (they can contain YouTube Music auth files).
#
# Never touches ~/.azurose except to read it for the copy. Needs: Flutter 3.50.3 on PATH,
# cargo, cmake, ninja, clang, gtk3, mpv, python3.
set -euo pipefail

REPO=$(git rev-parse --show-toplevel)
LIB="$HOME/.azurose"
OUT="/tmp/azurose-p1-$(date +%Y%m%d-%H%M%S)"
RUNS=3
BUILD=1
ICED_AUTO=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --library) LIB=$2; shift 2 ;;
    --out) OUT=$2; shift 2 ;;
    --runs) RUNS=$2; shift 2 ;;
    --no-build) BUILD=0; shift ;;
    --iced-auto) ICED_AUTO=1; shift ;;
    -h|--help) sed -n '2,28p' "$0"; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
[[ -f "$LIB/library.json" ]] || { echo "no library.json in $LIB" >&2; exit 2; }
mkdir -p "$OUT"
OUT=$(realpath "$OUT")
MEASURE="$REPO/tools/perf/linux-measure.sh"
WORK=$(mktemp -d)
ICED_TREE="$WORK/iced"
cleanup() {
  git -C "$REPO" worktree remove --force "$ICED_TREE" >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

log() { printf '\n== %s\n' "$*"; }
fresh_copy() { # $1 = name; prints the path of a fresh library copy
  local d="$WORK/lib-$1"
  rm -rf "$d"; mkdir -p "$d"; cp -r "$LIB/." "$d/"
  printf '%s' "$d"
}

ICED_BIN="$WORK/azurose-1.0.0-firstframe"
FLUTTER_BIN="$REPO/spike/azurose_spike/build/linux/x64/release/bundle/azurose_spike"
if [[ $BUILD -eq 1 ]]; then
  log "Building iced 1.0.0 with the first_frame patch (temporary worktree)"
  git -C "$REPO" worktree add --detach "$ICED_TREE" legacy-desktop-1.0.0 >/dev/null
  git -C "$ICED_TREE" apply "$REPO/spike/tools/iced-first-frame.patch"
  (cd "$ICED_TREE" && cargo build --release --locked -p azurose-app)
  cp "$ICED_TREE/target/release/azurose" "$ICED_BIN"
  log "Building the Flutter spike"
  (cd "$REPO/spike/azurose_spike" && flutter build linux --release --tree-shake-icons --split-debug-info=build/symbols)
else
  [[ -x "${ICED_FIRSTFRAME_BIN:-}" ]] || { echo "--no-build needs ICED_FIRSTFRAME_BIN" >&2; exit 2; }
  cp "$ICED_FIRSTFRAME_BIN" "$ICED_BIN"
fi
du -sh "$REPO/spike/azurose_spike/build/linux/x64/release/bundle" >"$OUT/flutter-bundle-size.txt"
du -sh "$ICED_BIN" >"$OUT/iced-binary-size.txt"

measure_app() { # $1 = label, $2 = binary, $3 = extra env for "playing" (Flutter) or empty
  local label=$1 bin=$2 play_env=$3 d
  for i in $(seq 1 "$RUNS"); do
    log "$label cold start $i/$RUNS"
    d=$(fresh_copy "$label")
    AZUROSE_APPDIR="$d" AZUROSE_PERF_LOG="$OUT/$label-cold-$i.perf.log" \
      "$MEASURE" --cmd "$bin" --label "$label-cold-$i" --duration 5 --drop-caches \
      --out "$OUT/$label-cold-$i.csv" 2>&1 | tee "$OUT/$label-cold-$i.txt"
  done

  log "$label idle 60 s"
  d=$(fresh_copy "$label")
  AZUROSE_APPDIR="$d" "$MEASURE" --cmd "$bin" --label "$label-idle" --duration 60 \
    --out "$OUT/$label-idle.csv" 2>&1 | tee "$OUT/$label-idle.txt"

  log "$label playing 60 s"
  d=$(fresh_copy "$label")
  if [[ -n $play_env ]]; then
    env AZUROSE_APPDIR="$d" AZUROSE_PERF_LOG="$OUT/$label-playing.perf.log" $play_env \
      "$MEASURE" --cmd "$bin" --label "$label-playing" --duration 60 \
      --out "$OUT/$label-playing.csv" 2>&1 | tee "$OUT/$label-playing.txt"
  else
    local shot_env=()
    # play at ~6 s, picture at ~81 s, fs at ~82 s, picture and exit at ~157 s
    [[ $ICED_AUTO -eq 1 ]] && shot_env=(AZUROSE_SHOT="$OUT/$label-shots" AZUROSE_SHOT_STEPS="play@75000,fs@75000")
    env AZUROSE_APPDIR="$d" "${shot_env[@]}" "$MEASURE" --cmd "$bin" --label "$label-started" --duration 5 \
      --keep-running --out "$OUT/$label-started.csv" >"$OUT/$label-started.txt" 2>&1
    local pid
    pid=$(awk '/launched pid/ {gsub(":","",$4); print $4; exit}' "$OUT/$label-started.txt")
    if [[ $ICED_AUTO -eq 1 ]]; then sleep 10; else
      read -r -p "Start playing a 16/44.1 FLAC album in $label (pid $pid), then press Enter... " _
    fi
    "$MEASURE" --pid "$pid" --label "$label-playing" --duration 60 \
      --out "$OUT/$label-playing.csv" 2>&1 | tee "$OUT/$label-playing.txt"
    if [[ $ICED_AUTO -eq 1 ]]; then sleep 13; else
      read -r -p "Open the fullscreen player in $label, then press Enter... " _
    fi
    "$MEASURE" --pid "$pid" --label "$label-fullscreen" --duration 60 \
      --out "$OUT/$label-fullscreen.csv" 2>&1 | tee "$OUT/$label-fullscreen.txt"
    kill "$pid" 2>/dev/null || true
  fi
}

measure_app iced "$ICED_BIN" ""
measure_app flutter "$FLUTTER_BIN" "AZUROSE_SPIKE_PLAY=1"

log "Flutter scroll, ping and seek benchmarks"
d=$(fresh_copy flutter)
SEEK_FILE=$(python3 -I - "$d/library.json" <<'PY'
import json, sys
lib = json.load(open(sys.argv[1]))
for album in lib.values():
    for t in album.get("tracks") or []:
        p = t.get("filePath")
        if p and p.lower().endswith(".flac"):
            print(p); sys.exit()
PY
)
AZUROSE_APPDIR="$d" AZUROSE_PERF_LOG="$OUT/flutter-bench.perf.log" AZUROSE_SPIKE_SCROLL=1 \
  AZUROSE_SPIKE_SEEK="$SEEK_FILE" AZUROSE_SPIKE_FAIL=1 AZUROSE_SPIKE_EXIT=1 \
  "$FLUTTER_BIN" >"$OUT/flutter-bench.app.log" 2>&1 || true

{
  echo "# P1 measurements $(date -Iseconds)"
  echo
  echo "- Machine: $(uname -n), kernel $(uname -r), session ${XDG_SESSION_TYPE:-?} / ${XDG_CURRENT_DESKTOP:-?}"
  echo "- Library: $(python3 -I -c 'import json,sys; l=json.load(open(sys.argv[1])); print(len(l), "albums,", sum(len(a.get("tracks") or []) for a in l.values()), "tracks")' "$LIB/library.json")"
  echo "- Sizes: $(cat "$OUT/iced-binary-size.txt") | $(cat "$OUT/flutter-bundle-size.txt")"
  echo
  for f in "$OUT"/*.txt; do
    case $f in *size.txt|*started.txt) continue ;; esac
    echo "## $(basename "$f" .txt)"
    grep -E 'median|Cold start|CPU|Threads' "$f" | sort -u | sed 's/^/    /'
  done
  echo
  echo "## Flutter benchmarks"
  sed 's/^/    /' "$OUT/flutter-bench.perf.log" 2>/dev/null || echo "    (missing)"
} >"$OUT/summary.md"
log "Done: $OUT/summary.md"
cat "$OUT/summary.md"
