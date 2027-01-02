#!/usr/bin/env bash
# §3.8 structure check for the Rust workspace (`docs/FLUTTER_MIGRATION_PLAN.md` §3.4/§3.8).
#
# Dependency direction (cargo metadata --no-deps + jq):
#   - azurose-core has no workspace dependencies.
#   - azurose-engine depends only on azurose-core and azurose-online.
#   - audio-*, platform-* and online crates plug into the engine through traits and depend only
#     on azurose-core. One documented exception: audio-mpv depends on audio-linux on Linux,
#     because the Linux implementation of the mpv backend (Direct ALSA, mixer, PipeWire bridge)
#     lives there.
#   - Only the hosts azurose-bridge and azurose-cli depend on audio/platform crates; nothing
#     depends on a host. azurose-usb is a leaf: it depends on no workspace crate at all.
#   - No crate depends on iced or an iced_* crate. Only azurose-bridge carries flutter_rust_bridge
#     and uniffi (including their _* crates; uniffi lands in P6).
#
# File size (§3.8 Rust rule 4): the soft limit is 600 lines. Files already above it are listed in
# tools/lint/rust_size_allowlist.txt with a comment; a NEW file above the limit fails, and an entry
# that no longer matches an oversized file is stale and fails too. Generated code
# (frb_generated.rs) is exempt.
#
# Usage:
#   tools/lint/check_crate_deps.sh [--strict]
#   tools/lint/check_crate_deps.sh --self-test
#
# Requirements: cargo and jq (ubuntu-latest has both; on Arch: pacman -S jq).
# Exit 0 clean, 1 violations, 2 missing tool or bad usage.
set -euo pipefail

cd "$(dirname "$0")/../.."

SIZE_ALLOWLIST="tools/lint/rust_size_allowlist.txt"
SOFT_LIMIT=600
STRICT=0
SELF_TEST=0
SIZE_ROOT="crates"
METADATA_FILE=""
DEPS_ONLY=0

VIOLATIONS=()
ALLOWED=0
SIZED_FILES=0

usage() {
  cat <<'EOF'
Usage: tools/lint/check_crate_deps.sh [--strict] [--deps-only]
       tools/lint/check_crate_deps.sh --self-test

Checks the §3.8 Rust dependency rules with `cargo metadata --locked --no-deps` and the 600-line file-size
rule (existing offenders are allowlisted in tools/lint/rust_size_allowlist.txt).

  --strict      ignore the file-size allowlist
  --deps-only   skip the file-size scan
  --help        show this help
EOF
}

die_usage() {
  printf 'check_crate_deps: %s\n' "$*" >&2
  exit 2
}

add_violation() {
  VIOLATIONS+=("$1")
}

manifest_line() {
  local importer=$1
  local dep=$2
  local manifest="crates/$importer/Cargo.toml"
  local line=""
  if [[ -f $manifest ]]; then
    line=$(awk -v dep="$dep" 'index($0, dep) && !/^[[:space:]]*#/ { print NR; exit }' "$manifest")
  fi
  printf '%s\n' "${line:-1}"
}

# jq category + rule program. Prints one TSV row per forbidden edge:
#   importer <TAB> dependency <TAB> kind <TAB> target <TAB> reason
read -r -d '' JQ_RULES <<'JQ' || true
def category($n):
  if $n == "azurose-core" then "core"
  elif $n == "azurose-engine" then "engine"
  elif $n == "azurose-online" then "online"
  elif ($n | startswith("azurose-audio-")) then "audio"
  elif ($n | startswith("azurose-platform-")) then "platform"
  elif $n == "azurose-bridge" then "bridge"
  elif $n == "azurose-cli" then "cli"
  elif $n == "azurose-usb" then "usb"
  elif ($n | startswith("azurose-")) then "other"
  else "external" end;

def reason($importer; $dep; $kind; $target):
  (category($importer)) as $ic
  | (category($dep)) as $dc
  | if ($dep == "iced" or ($dep | startswith("iced_"))) then
      "no crate depends on iced or iced_*; iced is retired (tag legacy-desktop-1.0.0) (§3.8 Rust rule 1)"
    elif ($dep == "flutter_rust_bridge" or ($dep | startswith("flutter_rust_bridge_"))
          or $dep == "uniffi" or ($dep | startswith("uniffi_")))
         and $importer != "azurose-bridge" then
      "only azurose-bridge carries the frb/uniffi bindings (§3.8 Rust rule 1)"
    elif $dep == "azurose-audio-linux" and $importer == "azurose-audio-mpv"
         and (($target | test("target_os\\s*=\\s*\"linux\"")) | not) then
      "azurose-audio-mpv must depend on azurose-audio-linux only behind cfg(target_os = \"linux\") (§3.8 Rust rule 1)"
    elif $dc == "external" then empty
    elif $ic == "core" then
      "azurose-core depends on no other workspace crate (§3.8 Rust rule 1)"
    elif $ic == "usb" then
      "azurose-usb is a leaf crate: it depends on no workspace crate (it only links libc/thiserror; §3.4)"
    elif $ic == "engine" and $dc != "core" and $dc != "online" then
      "azurose-engine depends only on azurose-core and azurose-online (§3.8 Rust rule 1)"
    elif ($dc == "bridge" or $dc == "cli") then
      "azurose-bridge and azurose-cli are hosts; no crate depends on them (§3.8 Rust rule 1)"
    elif ($dc == "audio" or $dc == "platform")
         and $ic != "bridge" and $ic != "cli" and $ic != "audio" then
      "only the hosts azurose-bridge and azurose-cli depend on audio/platform crates (§3.8 Rust rule 1)"
    elif ($ic == "audio" or $ic == "platform" or $ic == "online")
         and $dc != "core"
         and (($importer == "azurose-audio-mpv" and $dep == "azurose-audio-linux"
               and ($target | test("target_os\\s*=\\s*\"linux\""))) | not) then
      "audio/platform/online crates depend only on azurose-core; audio-mpv -> audio-linux is the one documented Linux edge (§3.8 Rust rule 1)"
    else empty end;

.packages[] as $pkg
| $pkg.dependencies[] as $dep
| (reason($pkg.name; $dep.name; ($dep.kind // "normal"); ($dep.target // "all"))) as $why
| select($why != null)
| [$pkg.name, $dep.name, ($dep.kind // "normal"), ($dep.target // "all"), $why]
| @tsv
JQ

run_deps() {
  local metadata_file=$1
  local metadata
  if [[ -n $metadata_file ]]; then
    metadata=$(<"$metadata_file")
  else
    metadata=$(cargo metadata --format-version 1 --locked --no-deps)
  fi
  local rows
  if ! rows=$(jq -r "$JQ_RULES" <<<"$metadata"); then
    printf 'check_crate_deps: error: the jq rule program failed\n' >&2
    exit 2
  fi
  [[ -z $rows ]] && return 0

  while IFS=$'\t' read -r importer dep kind target why; do
    [[ -z $importer ]] && continue
    local line file
    line=$(manifest_line "$importer" "$dep")
    file="crates/$importer/Cargo.toml"
    add_violation "$file:$line: crate-deps: $importer must not depend on $dep ($kind, $target): $why"
  done <<<"$rows"
}

run_size_scan() {
  local root=${1:-$SIZE_ROOT}
  local allowlist=${2:-$SIZE_ALLOWLIST}
  local -A allowed=()
  local -A used=()
  local line path

  if (( STRICT == 0 )) && [[ -f $allowlist ]]; then
    while IFS= read -r line; do
      line=${line%%#*}
      line=$(printf '%s' "$line" | sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//')
      [[ -n $line ]] && allowed["$line"]=1
    done <"$allowlist"
  fi

  while IFS= read -r -d '' path; do
    local base=${path##*/}
    [[ $base == "frb_generated.rs" ]] && continue
    local lines
    lines=$(awk 'END { print NR }' "$path")
    (( lines > SOFT_LIMIT )) || continue
    SIZED_FILES=$((SIZED_FILES + 1))
    if (( STRICT == 0 )) && [[ -n ${allowed[$path]+x} ]]; then
      ALLOWED=$((ALLOWED + 1))
      used["$path"]=1
      continue
    fi
    add_violation "$path:1: file-size: $lines lines exceeds the 600-line soft limit (§3.8 Rust rule 4); split it when a WP touches it"
  done < <(find "$root" -type f -name '*.rs' -not -path '*/target/*' -print0 | sort -z)

  # An allowlist entry that no longer matches an oversized file is stale: fail instead of letting
  # the list grow into a list of files that were already split. Skipped with --strict, which
  # ignores the allowlist entirely.
  if (( STRICT == 0 )) && (( ${#allowed[@]} > 0 )); then
    local key
    for key in "${!allowed[@]}"; do
      if [[ -z ${used[$key]+x} ]]; then
        add_violation "tools/lint/rust_size_allowlist.txt:1: allowlist-stale: '$key' matches no file over 600 lines; remove the entry"
      fi
    done
  fi
}

print_report() {
  local v
  for v in "${VIOLATIONS[@]}"; do
    printf '%s\n' "$v"
  done
  if (( ${#VIOLATIONS[@]} == 0 )); then
    printf 'check_crate_deps: 0 violations, %d allowlisted oversized file(s), %d file(s) over 600 lines - OK\n' \
      "$ALLOWED" "$SIZED_FILES"
    return 0
  fi
  printf 'check_crate_deps: %d violation(s), %d allowlisted oversized file(s) - FAILED\n' \
    "${#VIOLATIONS[@]}" "$ALLOWED"
  return 1
}

# self_test: canned cargo metadata and generated size fixtures, no cargo/jq on the real tree.
self_test() {
  local failures=0
  local fixtures="tools/lint/test/fixtures/crate_deps"

  expect() {
    local name=$1
    local condition=$2
    local detail=${3:-}
    if [[ $condition == 1 ]]; then
      printf '  ok   %s\n' "$name"
    else
      failures=$((failures + 1))
      printf '  FAIL %s%s\n' "$name" "${detail:+ ($detail)}"
    fi
  }

  run_case() {
    local name=$1
    local metadata_file=$2
    local expected_count=$3
    local expected_text=$4
    VIOLATIONS=()
    run_deps "$metadata_file"
    local count=${#VIOLATIONS[@]}
    local text
    text=$(printf '%s\n' "${VIOLATIONS[@]:-}")
    expect "$name reports $expected_count violation(s)" \
      "$(( count == expected_count ? 1 : 0 ))" "got $count: $text"
    if [[ -n $expected_text ]]; then
      expect "$name names the rule" \
        "$([[ $text == *"$expected_text"* ]] && printf 1 || printf 0)" "$text"
    fi
  }

  printf 'check_crate_deps --self-test\n'
  run_case "the real workspace layout" "$fixtures/ok.json" 0 ""
  run_case "engine -> audio" "$fixtures/engine_audio.json" 1 "azurose-engine must not depend on azurose-audio-mpv"
  run_case "core -> engine" "$fixtures/core_engine.json" 1 "azurose-core must not depend on azurose-engine"
  run_case "usb -> core" "$fixtures/usb_core.json" 1 "azurose-usb is a leaf crate"
  run_case "any -> iced" "$fixtures/iced.json" 1 "no crate depends on iced"
  run_case "any -> iced_*" "$fixtures/iced_prefix.json" 1 "no crate depends on iced"
  run_case "core -> flutter_rust_bridge" "$fixtures/frb.json" 1 "only azurose-bridge carries"
  run_case "core -> uniffi_*" "$fixtures/uniffi_prefix.json" 1 "only azurose-bridge carries"
  run_case "cli -> bridge" "$fixtures/host_dep.json" 1 "no crate depends on them"
  run_case "audio -> engine" "$fixtures/audio_engine.json" 1 "depend only on azurose-core"
  run_case "platform -> audio" "$fixtures/platform_audio.json" 1 "only the hosts"
  run_case "audio-mpv -> audio-linux without a Linux gate" \
    "$fixtures/audio_linux_ungated.json" 1 "only behind cfg(target_os = \"linux\")"

  local temp
  temp=$(mktemp -d "${TMPDIR:-/tmp}/azurose-crate-deps.XXXXXX")
  trap 'rm -rf "$temp"' RETURN
  mkdir -p "$temp/crates/a/src"
  awk 'BEGIN { for (i = 0; i < 601; i++) print "// filler" }' >"$temp/crates/a/src/big.rs"
  awk 'BEGIN { for (i = 0; i < 600; i++) print "// filler" }' >"$temp/crates/a/src/at_limit.rs"
  awk 'BEGIN { for (i = 0; i < 900; i++) print "// generated" }' >"$temp/crates/a/src/frb_generated.rs"
  printf '%s\n' "$temp/crates/a/src/big.rs" >"$temp/allow.txt"

  VIOLATIONS=()
  ALLOWED=0
  SIZED_FILES=0
  run_size_scan "$temp/crates" "$temp/allow.txt"
  expect "an allowlisted oversized file passes" \
    "$([[ ${#VIOLATIONS[@]} -eq 0 && $ALLOWED -eq 1 && $SIZED_FILES -eq 1 ]] && printf 1 || printf 0)" \
    "violations=${#VIOLATIONS[@]} allowed=$ALLOWED sized=$SIZED_FILES"

  VIOLATIONS=()
  ALLOWED=0
  SIZED_FILES=0
  STRICT=1
  run_size_scan "$temp/crates" "$temp/allow.txt"
  STRICT=0
  expect "--strict flags an allowlisted oversized file" \
    "$([[ ${#VIOLATIONS[@]} -eq 1 && $VIOLATIONS == *"crates/a/src/big.rs"* ]] && printf 1 || printf 0)" \
    "${VIOLATIONS[*]:-}"

  VIOLATIONS=()
  ALLOWED=0
  SIZED_FILES=0
  run_size_scan "$temp/crates" "/dev/null"
  expect "a new oversized file fails" \
    "$([[ ${#VIOLATIONS[@]} -eq 1 && $VIOLATIONS == *"crates/a/src/big.rs"* ]] && printf 1 || printf 0)" \
    "${VIOLATIONS[*]:-}"
  expect "600 lines and generated code are allowed" \
    "$([[ ${#VIOLATIONS[@]} -eq 1 ]] && printf 1 || printf 0)" "${VIOLATIONS[*]:-}"

  printf '%s\n' "$temp/crates/a/src/big.rs" "$temp/crates/a/src/gone.rs" \
    >"$temp/allow-stale.txt"
  VIOLATIONS=()
  ALLOWED=0
  SIZED_FILES=0
  run_size_scan "$temp/crates" "$temp/allow-stale.txt"
  local stale_text="${VIOLATIONS[*]:-}"
  expect "a size allowlist entry with no oversized file is stale" \
    "$([[ ${#VIOLATIONS[@]} -eq 1 && $stale_text == *"allowlist-stale"* && $stale_text == *"gone.rs"* ]] && printf 1 || printf 0)" \
    "$stale_text"

  if (( failures == 0 )); then
    printf 'check_crate_deps: self-test OK\n'
    return 0
  fi
  printf 'check_crate_deps: self-test FAILED\n'
  return 1
}

while (( $# > 0 )); do
  case $1 in
    --strict)
      STRICT=1
      shift
      ;;
    --deps-only)
      DEPS_ONLY=1
      shift
      ;;
    --metadata)
      (( $# >= 2 )) || die_usage "--metadata requires a value"
      METADATA_FILE=$2
      shift 2
      ;;
    --size-root)
      (( $# >= 2 )) || die_usage "--size-root requires a value"
      SIZE_ROOT=$2
      shift 2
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
      die_usage "unknown argument: $1 (try --help)"
      ;;
  esac
done

if ! command -v jq >/dev/null 2>&1; then
  printf 'check_crate_deps: error: jq is required (ubuntu-latest has it; Arch: pacman -S jq)\n' >&2
  exit 2
fi

if (( SELF_TEST == 1 )); then
  self_test
  exit $?
fi

if [[ -z $METADATA_FILE ]] && ! command -v cargo >/dev/null 2>&1; then
  printf 'check_crate_deps: error: cargo is required to read the workspace metadata\n' >&2
  exit 2
fi

run_deps "$METADATA_FILE"
if (( DEPS_ONLY == 0 )); then
  run_size_scan "$SIZE_ROOT"
fi

print_report
exit $?
