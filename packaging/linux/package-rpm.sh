#!/bin/sh
# Builds a Fedora / openSUSE / RHEL .rpm from the Flutter Linux release bundle:
#   packaging/linux/package-rpm.sh            -> dist/azurose-<version>-1.<arch>.rpm
#   SKIP_BUILD=1 packaging/linux/package-rpm.sh
# Uses native `rpmbuild` when available, otherwise falls back to the portable rpm-builder.py.
#
# Layout: /usr/lib/azurose/{azurose,lib/,data/} with /usr/bin/azurose -> ../lib/azurose/azurose.
set -eu
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$HERE/../.." && pwd)
CALLER_PWD=$PWD
cd "$ROOT"
. "$HERE/lib.sh"
azurose_setup
azurose_build_bundle
azurose_require_bundle

OUT="$DIST/azurose-${VERSION}-1.${RAW_ARCH}.rpm"
WORK="$DIST/.rpm-work-$$"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK"

if command -v rpmbuild >/dev/null 2>&1; then
  mkdir -p "$WORK/SOURCES" "$WORK/SPECS" "$WORK/RPMS" "$WORK/BUILD" "$WORK/BUILDROOT"
  cp -a "$BUNDLE" "$WORK/SOURCES/bundle"
  sed 's|@EXEC@|/usr/bin/azurose|' "$HERE/azurose.desktop" > "$WORK/SOURCES/azurose.desktop"
  cp -R "$HERE/icons/hicolor" "$WORK/SOURCES/hicolor"
  install -m 644 "$ROOT/LICENSE" "$WORK/SOURCES/LICENSE"
  install -m 644 "$ROOT/NOTICE.md" "$WORK/SOURCES/NOTICE.md"
  install -m 644 "$ROOT/packages/azurose_ui/fonts/roboto/LICENSE.txt" "$WORK/SOURCES/Roboto-LICENSE.txt"
  sed "s|@VERSION@|$VERSION|g" "$HERE/azurose.spec" > "$WORK/SPECS/azurose.spec"
  rpmbuild --define "_topdir $WORK" -bb "$WORK/SPECS/azurose.spec" >/dev/null
  RPM_BUILT=$(find "$WORK/RPMS" -name "azurose-${VERSION}-*.${RAW_ARCH}.rpm" | head -n 1)
  [ -n "$RPM_BUILT" ] || { echo "rpmbuild did not produce expected RPM" >&2; exit 1; }
  cp "$RPM_BUILT" "$OUT"
else
  STAGE="$WORK/root"
  azurose_stage_root "$STAGE" "$STAGE/usr/share/licenses/azurose"
  python3 "$HERE/rpm-builder.py" \
    --root "$STAGE" \
    --name azurose \
    --version "$VERSION" \
    --release 1 \
    --arch "$RAW_ARCH" \
    --output "$OUT"
fi

echo "$OUT"
