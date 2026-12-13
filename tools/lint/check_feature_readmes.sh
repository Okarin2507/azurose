#!/usr/bin/env bash
# §3.8 feature README check (`docs/FLUTTER_MIGRATION_PLAN.md` §3.8, "Dart app layout").
#
# Every app/lib/features/<feature>/ has a README.md of at most 30 lines with:
#   - a level-1 title on the first non-empty line
#   - the required headings: Purpose, Routes, Commands sent, Events read, Selectors
#     (as `**Purpose.**` or `## Purpose`, case-insensitive)
# The template to copy is tools/lint/feature_readme_template.md.
#
# Usage:
#   tools/lint/check_feature_readmes.sh [--features-root DIR]
#   tools/lint/check_feature_readmes.sh --self-test
#
# Exit 0 clean, 1 violations, 2 bad usage.
set -euo pipefail

cd "$(dirname "$0")/../.."

FEATURES_ROOT="app/lib/features"
MAX_LINES=30
SELF_TEST=0

REQUIRED_HEADINGS=("Purpose" "Routes" "Commands sent" "Events read" "Selectors")

usage() {
  cat <<'EOF'
Usage: tools/lint/check_feature_readmes.sh [--features-root DIR]
       tools/lint/check_feature_readmes.sh --self-test

Checks that every feature under app/lib/features/ has a README.md of at most 30 lines with the
required headings (Purpose, Routes, Commands sent, Events read, Selectors) and a level-1 title.
The template is tools/lint/feature_readme_template.md.
EOF
}

die_usage() {
  printf 'check_feature_readmes: %s\n' "$*" >&2
  exit 2
}

# heading_pattern NAME: matches `**Purpose.**`, `**Commands sent**`, `## Purpose`, ...
heading_pattern() {
  local name=$1
  printf '^[[:space:]]*(#{1,6}[[:space:]]+|[[:space:]]*\\*\\*)[[:space:]]*%s' "$name"
}

# scan_features ROOT: print one `path:line: message` line per violation; always returns 0.
scan_features() {
  local root=$1
  local dir name readme lines first heading pattern

  if [[ ! -d $root ]]; then
    printf '%s:1: features directory not found (§3.8 Dart app layout)\n' "$root"
    return 0
  fi

  for dir in "$root"/*/; do
    [[ -d $dir ]] || continue
    dir=${dir%/}
    name=${dir##*/}
    readme="$dir/README.md"

    if [[ ! -f $readme ]]; then
      printf '%s:1: missing README.md for feature "%s" (see tools/lint/feature_readme_template.md)\n' \
        "$readme" "$name"
      continue
    fi

    lines=$(awk 'END { print NR }' "$readme")
    lines=${lines//[[:space:]]/}
    if (( lines > MAX_LINES )); then
      printf '%s:1: %s lines exceeds the %s-line limit (§3.8: purpose, routes, commands sent, events and selectors read)\n' \
        "$readme" "$lines" "$MAX_LINES"
    fi

    first=$(awk 'NF { print; exit }' "$readme")
    if [[ $first != "# "* ]]; then
      printf '%s:1: the first non-empty line must be a level-1 title ("# <Feature>")\n' "$readme"
    fi

    for heading in "${REQUIRED_HEADINGS[@]}"; do
      pattern=$(heading_pattern "$heading")
      if ! grep -Eiq "$pattern" "$readme"; then
        printf '%s:1: missing required heading "%s" (§3.8 feature README)\n' "$readme" "$heading"
      fi
    done
  done
  return 0
}

self_test() {
  local failures=0
  local fixtures="tools/lint/test/fixtures/feature_readmes"
  local out count expected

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

  printf 'check_feature_readmes --self-test\n'

  out=$(scan_features "$fixtures/ok")
  expect "a valid feature README passes" \
    "$([[ -z $out ]] && printf 1 || printf 0)" "$out"

  out=$(scan_features "$fixtures/bad")
  count=$(printf '%s\n' "$out" | awk 'NF { n++ } END { print n + 0 }')
  expect "the broken fixtures report 3 violations" \
    "$([[ $count -eq 3 ]] && printf 1 || printf 0)" "got $count: $out"
  expect "a missing README is reported" \
    "$([[ $out == *"no_readme/README.md"* ]] && printf 1 || printf 0)" "$out"
  expect "an over-long README is reported" \
    "$([[ $out == *"too_long/README.md"* && $out == *"31 lines"* ]] && printf 1 || printf 0)" "$out"
  expect "a missing heading is reported" \
    "$([[ $out == *"missing_heading/README.md"* && $out == *"Selectors"* ]] && printf 1 || printf 0)" \
    "$out"

  out=$(scan_features "$fixtures/prose")
  expect "prose is not mistaken for a heading" \
    "$([[ $out == *"Purpose"* ]] && printf 1 || printf 0)" "$out"

  if (( failures == 0 )); then
    printf 'check_feature_readmes: self-test OK\n'
    return 0
  fi
  printf 'check_feature_readmes: self-test FAILED\n'
  return 1
}

while (( $# > 0 )); do
  case $1 in
    --features-root)
      (( $# >= 2 )) || die_usage "--features-root requires a value"
      FEATURES_ROOT=$2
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

if (( SELF_TEST == 1 )); then
  self_test
  exit $?
fi

violations=$(scan_features "$FEATURES_ROOT")
if [[ -n $violations ]]; then
  printf '%s\n' "$violations"
  printf 'check_feature_readmes: %s violation(s) - FAILED\n' \
    "$(printf '%s\n' "$violations" | awk 'NF { n++ } END { print n + 0 }')"
  exit 1
fi
printf 'check_feature_readmes: 0 violations - OK\n'
