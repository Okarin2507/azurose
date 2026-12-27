#!/bin/sh
# Installs the GitHub Actions Flutter Linux build of the current commit instead of building a
# release locally. Needs the GitHub CLI (`gh`) signed in.
#   packaging/linux/install-from-ci.sh           reuse a successful flutter.yml run for HEAD, or start one
#   packaging/linux/install-from-ci.sh --print-ref  print the ref that would be dispatched and exit
# HEAD must be the tip of a pushed branch (main, dev or the current branch) to start a run.
set -eu
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$HERE/../.." && pwd)
cd "$ROOT"

WORKFLOW=flutter.yml
# Explicit repo: this checkout also has an `upstream` remote that gh may pick by default.
REPO=$(git remote get-url origin | sed -E 's#^(https://github\.com/|git@github\.com:)##; s#\.git$##')
ARTIFACT=azurose-linux-bundle

SHA=$(git rev-parse HEAD)
git fetch -q origin main dev || true

# Only a ref whose tip is exactly HEAD may be dispatched: a branch that merely contains HEAD
# would build a different commit than the one being installed.
select_ref() {
  for candidate in main dev; do
    if git rev-parse -q --verify "origin/$candidate" >/dev/null &&
      [ "$(git rev-parse "origin/$candidate")" = "$SHA" ]; then
      echo "$candidate"
      return 0
    fi
  done
  current=$(git rev-parse --abbrev-ref HEAD 2>/dev/null || true)
  if [ -n "$current" ] && [ "$current" != "HEAD" ] &&
    git rev-parse -q --verify "origin/$current" >/dev/null &&
    [ "$(git rev-parse "origin/$current")" = "$SHA" ]; then
    echo "$current"
    return 0
  fi
  return 1
}

REF=$(select_ref) || REF=""
if [ "${1:-}" = "--print-ref" ]; then
  [ -n "$REF" ] || {
    echo "HEAD ($SHA) is not the tip of origin/main, origin/dev or its own remote branch." >&2
    exit 1
  }
  echo "$REF"
  exit 0
fi

run_for_sha() {
  gh run list -R "$REPO" --workflow "$WORKFLOW" --commit "$SHA" --limit 20 \
    --json databaseId,status,conclusion \
    --jq "[.[] | select($1)][0].databaseId // empty"
}

# A finished successful run, or one still in progress, for this commit. A push only just made
# needs a few seconds before its run is listed, so look for up to ~30 s before starting another.
RUN=""
for _ in 1 2 3 4 5 6 7 8 9 10; do
  RUN=$(run_for_sha '.conclusion == "success"')
  [ -n "$RUN" ] || RUN=$(run_for_sha '.status != "completed"')
  [ -n "$RUN" ] && break
  sleep 3
done
if [ -z "$RUN" ]; then
  [ -n "$REF" ] || {
    echo "No CI run exists for $SHA and it is not the tip of origin/main, origin/dev or its" >&2
    echo "own remote branch, so no ref can be dispatched. Push the branch and retry." >&2
    exit 1
  }
  echo "No CI run for $SHA yet: starting one on $REF."
  gh workflow run -R "$REPO" "$WORKFLOW" --ref "$REF"
  [ "$(git rev-parse "origin/$REF")" = "$SHA" ] || {
    echo "origin/$REF moved past HEAD; check out $REF and retry." >&2
    exit 1
  }
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    sleep 3
    RUN=$(run_for_sha '.status != "completed"')
    [ -n "$RUN" ] && break
  done
  [ -n "$RUN" ] || { echo "could not find the dispatched run" >&2; exit 1; }
fi

echo "Waiting for run $RUN ..."
gh run watch -R "$REPO" "$RUN" --exit-status --interval 20 >/dev/null

TMP=$(mktemp -d "${TMPDIR:-/tmp}/azurose-ci.XXXXXX")
trap 'rm -rf "$TMP"' EXIT
gh run download -R "$REPO" "$RUN" --name "$ARTIFACT" --dir "$TMP/bundle"
[ -x "$TMP/bundle/azurose" ] || chmod +x "$TMP/bundle/azurose"
mkdir -p "$TMP/release"
cp -a "$TMP/bundle/." "$TMP/release/"
install -m 755 "$HERE/install.sh" "$TMP/release/install.sh"
install -m 644 "$HERE/azurose.desktop" "$TMP/release/azurose.desktop"
cp -R "$HERE/icons" "$TMP/release/icons"
install -m 644 "$ROOT/LICENSE" "$TMP/release/LICENSE"
install -m 644 "$ROOT/NOTICE.md" "$TMP/release/NOTICE.md"
install -m 644 "$ROOT/packages/azurose_ui/fonts/roboto/LICENSE.txt" "$TMP/release/Roboto-LICENSE.txt"
"$TMP/release/install.sh"
if [ "${AZUROSE_SKIP_HIGH_HZ_VSYNC:-0}" != "1" ] && [ "$(uname -m)" = "x86_64" ]; then
  if [ -f "$ROOT/tools/linux-engine/install-patched-engine.sh" ] && command -v bash >/dev/null 2>&1; then
    if ! bash "$ROOT/tools/linux-engine/install-patched-engine.sh" --from-ci --repo "$REPO" --bundle "$HOME/.local/opt/azurose"; then
      echo "warning: could not apply high-Hz VSync engine; kept stock 60 Hz engine" >&2
    fi
  fi
fi
echo "Installed the CI bundle from run $RUN."
