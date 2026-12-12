#!/usr/bin/env bash
# P1 / WP1.5: every Linux gate-G1 measurement on the owner's main machine, iced 1.0.0 vs the
# Flutter spike, on a scratch copy of the real library. Run from the repo on branch spike/flutter:
#
#   spike/tools/p1-measure.sh [--library DIR] [--out DIR] [--runs N] [--no-build] [--iced-auto]
#                             [--only iced|flutter]
#
# --iced-auto drives iced through its AZUROSE_SHOT harness instead of asking you. Every iced copy
# opens on the album grid (LibraryView = albums) with a one-track session restored: the first track
# of the first album in library.json, the same track Flutter plays (AZUROSE_SPIKE_PLAY). Steps:
# `toggle` (play) ~6 s after the window opens; a screenshot at ~81 s; `hold` (playing, after the
# screenshot) until a second screenshot at ~102 s; `fs` (the Now Playing tab, iced's full-window
# player) until a last screenshot at ~177 s, then iced exits. Screenshots fall between the
# measurement windows: playing 15-75 s, playing-after-screenshot 84-99 s, Now Playing 108-168 s.
#
# Library copies never include ytm-auth.json or ytm-cookies.txt.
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
ONLY=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --library) LIB=$2; shift 2 ;;
    --out) OUT=$2; shift 2 ;;
    --runs) RUNS=$2; shift 2 ;;
    --no-build) BUILD=0; shift ;;
    --iced-auto) ICED_AUTO=1; shift ;;
    --only) ONLY=$2; shift 2 ;;
    -h|--help) sed -n '2,31p' "$0"; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
[[ -z $ONLY || $ONLY == iced || $ONLY == flutter ]] || { echo "--only takes iced or flutter" >&2; exit 2; }
[[ -f "$LIB/library.json" ]] || { echo "no library.json in $LIB" >&2; exit 2; }
mkdir -p "$OUT"
OUT=$(realpath "$OUT")
MEASURE="$REPO/tools/perf/linux-measure.sh"
WORK=$(mktemp -d)
ICED_TREE="$WORK/iced"
ICED_PID=""
cleanup() {
  [[ -n $ICED_PID ]] && kill "$ICED_PID" 2>/dev/null || true
  git -C "$REPO" worktree remove --force "$ICED_TREE" >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

log() { printf '\n== %s\n' "$*"; }
fresh_copy() { # $1 = name; prints the path of a fresh library copy
  local d="$WORK/lib-$1"
  rm -rf "$d"; mkdir -p "$d"; cp -r "$LIB/." "$d/"
  rm -f "$d/ytm-auth.json" "$d/ytm-cookies.txt" "$d/.instance.lock"
  if [[ $1 == iced && $ICED_AUTO -eq 1 ]]; then
    python3 -I - "$d" <<'PY'
import json, os, sys
d = sys.argv[1]
lib = json.load(open(os.path.join(d, "library.json")))
track = next(iter(lib.values()))["tracks"][0]["filePath"]
path = os.path.join(d, "native-settings.json")
settings = json.load(open(path)) if os.path.exists(path) else {}
settings["LibraryView"] = "albums"
json.dump(settings, open(path, "w"))
json.dump([track], open(os.path.join(d, "native-queue.json"), "w"))
json.dump([], open(os.path.join(d, "native-queue-original.json"), "w"))
json.dump({"CurrentId": track, "Index": 0, "Position": 0.0, "Shuffle": False, "RepeatMode": 1},
          open(os.path.join(d, "native-session.json"), "w"))
bak = os.path.join(d, "native-settings.json.bak")
if os.path.exists(bak):
    os.remove(bak)
PY
  fi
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
    # timeline in the header comment (--iced-auto)
    [[ $ICED_AUTO -eq 1 ]] && shot_env=(AZUROSE_SHOT="$OUT/$label-shots" AZUROSE_SHOT_STEPS="toggle@75000,hold@20000,fs@75000")
    env AZUROSE_APPDIR="$d" "${shot_env[@]}" "$MEASURE" --cmd "$bin" --label "$label-started" --duration 5 \
      --keep-running --out "$OUT/$label-started.csv" >"$OUT/$label-started.txt" 2>&1
    local pid
    pid=$(awk '/launched pid/ {gsub(":","",$4); print $4; exit}' "$OUT/$label-started.txt")
    ICED_PID=$pid
    if [[ $ICED_AUTO -eq 1 ]]; then sleep 10; else
      read -r -p "Start playing a 16/44.1 FLAC album in $label (pid $pid), then press Enter... " _
    fi
    "$MEASURE" --pid "$pid" --label "$label-playing" --duration 60 \
      --out "$OUT/$label-playing.csv" 2>&1 | tee "$OUT/$label-playing.txt"
    if [[ $ICED_AUTO -eq 1 ]]; then
      sleep 8
      "$MEASURE" --pid "$pid" --label "$label-playing-aftershot" --duration 15 \
        --out "$OUT/$label-playing-aftershot.csv" 2>&1 | tee "$OUT/$label-playing-aftershot.txt"
      sleep 8
    else
      read -r -p "Open the fullscreen player in $label, then press Enter... " _
    fi
    "$MEASURE" --pid "$pid" --label "$label-fullscreen" --duration 60 \
      --out "$OUT/$label-fullscreen.csv" 2>&1 | tee "$OUT/$label-fullscreen.txt"
    if [[ $ICED_AUTO -eq 1 ]]; then # let the harness take its last picture and exit
      for _ in $(seq 1 40); do kill -0 "$pid" 2>/dev/null || break; sleep 1; done
    fi
    kill "$pid" 2>/dev/null || true
    ICED_PID=""
  fi
}

[[ $ONLY == flutter ]] || measure_app iced "$ICED_BIN" ""
[[ $ONLY == iced ]] || measure_app flutter "$FLUTTER_BIN" "AZUROSE_SPIKE_PLAY=1"

if [[ $ONLY != iced ]]; then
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

fi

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
