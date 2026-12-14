#!/bin/sh
# Installs the GitHub Actions Flutter Linux build of the current commit instead of building a
# release locally. Needs the GitHub CLI (`gh`) signed in.
#   packaging/linux/install-from-ci.sh           reuse a successful flutter.yml run for HEAD, or start one
# HEAD must already be pushed to main or dev (or the current branch).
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
REF=""
for candidate in main dev; do
  if git rev-parse -q --verify "origin/$candidate" >/dev/null &&
    git merge-base --is-ancestor "$SHA" "origin/$candidate"; then
    REF=$candidate
    break
  fi
done
if [ -z "$REF" ]; then
  REF=$(git rev-parse --abbrev-ref HEAD)
  git rev-parse -q --verify "origin/$REF" >/dev/null || {
    echo "HEAD ($SHA) is not on origin/main, origin/dev or origin/$REF: push it first." >&2
    exit 1
  }
  git merge-base --is-ancestor "$SHA" "origin/$REF" || {
    echo "HEAD ($SHA) is not on origin/$REF: push it first." >&2
    exit 1
  }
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
install -m 644 "$ROOT/assets/fonts/Roboto-OFL.txt" "$TMP/release/Roboto-OFL.txt"
"$TMP/release/install.sh"
echo "Installed the CI bundle from run $RUN."
